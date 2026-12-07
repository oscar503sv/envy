//! Measurement hooks for the GTK performance probe.
//!
//! This module lives under `ui` on purpose: the editor's selection helpers are
//! `pub(super)`, so only the presentation module (and its descendants) can
//! exercise the real `filtered_position` path and the real rebuild path.

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use envy::{
    domain::document::{EnvDocument, NodeId, NodeKind},
    services::document_service::{DocumentSession, ExternalChange},
};
use gtk::prelude::*;

use super::editor::EditorView;

pub(crate) struct Populated {
    view: EditorView,
    duration: Duration,
}

impl Populated {
    pub(crate) fn duration(&self) -> Duration {
        self.duration
    }
}

/// Builds the real editor view for the session and times the row population.
pub(crate) fn populate(session: Rc<RefCell<DocumentSession>>) -> Populated {
    let start = Instant::now();
    let view = EditorView::new(session);
    Populated {
        view,
        duration: start.elapsed(),
    }
}

/// Types the shared key prefix one character at a time with a selection near
/// the end of the document. Every intermediate query still matches every row,
/// so each sample pays for the full `filtered_position` scan.
pub(crate) fn keystrokes(
    populated: &Populated,
    session: &Rc<RefCell<DocumentSession>>,
    max_keystrokes: usize,
) -> Vec<Duration> {
    let Some(prefix) = prefix_for(session, max_keystrokes) else {
        return Vec::new();
    };
    let Some(entry) = find_search_entry(populated.view.upcast_ref()) else {
        return Vec::new();
    };
    let selected = {
        let session = session.borrow();
        session.document().and_then(last_assignment)
    };
    let Some(selected) = selected else {
        return Vec::new();
    };

    populated.view.select_visible(Some(selected));
    type_sequence(&entry, &prefix, max_keystrokes)
}

/// Same sequence without a selection, to separate the cost of rebuilding the
/// filtered model from the linear `filtered_position` scan that follows it.
pub(crate) fn keystrokes_without_selection(
    populated: &Populated,
    session: &Rc<RefCell<DocumentSession>>,
    max_keystrokes: usize,
) -> Vec<Duration> {
    let Some(prefix) = prefix_for(session, max_keystrokes) else {
        return Vec::new();
    };
    let Some(entry) = find_search_entry(populated.view.upcast_ref()) else {
        return Vec::new();
    };
    populated.view.select_visible(None);
    entry.set_text("");
    settle();
    type_sequence(&entry, &prefix, max_keystrokes)
}

fn prefix_for(session: &Rc<RefCell<DocumentSession>>, max_keystrokes: usize) -> Option<String> {
    let session = session.borrow();
    session
        .document()
        .and_then(|document| common_prefix(document, max_keystrokes.saturating_add(2)))
}

fn type_sequence(entry: &gtk::SearchEntry, prefix: &str, max_keystrokes: usize) -> Vec<Duration> {
    let mut durations = Vec::new();
    let warm_up: String = prefix.chars().take(2).collect();
    entry.set_text(&warm_up);
    settle();

    let total = prefix.chars().count();
    for length in 3..=total.min(max_keystrokes.saturating_add(2)) {
        let query: String = prefix.chars().take(length).collect();
        let start = Instant::now();
        entry.set_text(&query);
        settle();
        durations.push(start.elapsed());
    }
    durations
}

/// Clears the search so the reload sample measures the rebuild alone instead
/// of also paying for an active filtered model.
pub(crate) fn clear_search(populated: &Populated) {
    if let Some(entry) = find_search_entry(populated.view.upcast_ref()) {
        entry.set_text("");
        settle();
    }
}

pub(crate) struct ReloadTimings {
    pub(crate) observe: Duration,
    pub(crate) install: Duration,
    pub(crate) ui: Duration,
}

/// Reloads the snapshot the caller just published to the session's storage.
pub(crate) fn reload(
    populated: &Populated,
    session: &Rc<RefCell<DocumentSession>>,
) -> Option<ReloadTimings> {
    let start = Instant::now();
    let change = session.borrow_mut().refresh_external().ok()?;
    let observe = start.elapsed();
    if change != ExternalChange::ReloadAvailable {
        return None;
    }

    let start = Instant::now();
    let reloaded = session.borrow_mut().reload_if_clean().ok()?;
    let install = start.elapsed();
    if !reloaded {
        return None;
    }

    let start = Instant::now();
    populated.view.refresh_status(&session.borrow());
    let ui = start.elapsed();

    Some(ReloadTimings {
        observe,
        install,
        ui,
    })
}

fn find_search_entry(widget: &gtk::Widget) -> Option<gtk::SearchEntry> {
    if let Some(entry) = widget.downcast_ref::<gtk::SearchEntry>() {
        return Some(entry.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = find_search_entry(&current) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

/// Runs pending main-context work (filter models update incrementally) until
/// the queue drains. The cap keeps an animated widget from blocking the probe.
fn settle() {
    let context = gtk::glib::MainContext::default();
    for _ in 0..10_000 {
        if !context.pending() {
            break;
        }
        let _ = context.iteration(false);
    }
}

/// Longest shared prefix of every assignment key, capped so the probe types a
/// bounded number of characters. Keys are ASCII in valid dotenv files.
fn common_prefix(document: &EnvDocument, cap: usize) -> Option<String> {
    let mut prefix: Option<Vec<u8>> = None;
    for node in document.nodes() {
        if node.is_removed() {
            continue;
        }
        let NodeKind::Assignment(syntax) = node.kind() else {
            continue;
        };
        let key = syntax.key.expose().as_bytes();
        prefix = Some(match prefix {
            None => key.to_vec(),
            Some(current) => {
                let shared = current
                    .iter()
                    .zip(key.iter())
                    .take_while(|(left, right)| left == right)
                    .count();
                current.into_iter().take(shared).collect()
            }
        });
    }
    let prefix = prefix?;
    let taken: Vec<u8> = prefix.into_iter().take(cap).collect();
    String::from_utf8(taken)
        .ok()
        .filter(|text| text.chars().count() >= 2)
}

fn last_assignment(document: &EnvDocument) -> Option<NodeId> {
    document
        .nodes()
        .iter()
        .rev()
        .find(|node| !node.is_removed() && matches!(node.kind(), NodeKind::Assignment(_)))
        .map(|node| node.id())
}
