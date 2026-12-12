use std::collections::HashMap;

use adw::prelude::*;
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::{
    Rc, Window, close_guard::configure_close_responses, conflict_view::ExternalState, gettext, gio,
    glib, workspace_sidebar::isolated_name,
};
use crate::i18n::ngettext;

impl Window {
    pub(super) fn workspace_close_dialog(&self) -> adw::AlertDialog {
        let documents = self.unsaved_documents();
        let base_names: Vec<_> = documents
            .iter()
            .map(|document| display_name(document))
            .collect();
        let counts = |labels: &[String]| {
            let mut counts = HashMap::new();
            for label in labels {
                *counts.entry(label.clone()).or_insert(0) += 1;
            }
            counts
        };
        let base_counts = counts(&base_names);
        let page = self.imp().workspace_page.borrow();
        let mut names: Vec<_> = documents
            .iter()
            .zip(base_names)
            .map(|(document, base)| {
                if base_counts.get(&base) == Some(&1) {
                    return base;
                }
                document_path(document).map_or(base, |path| {
                    let label = page
                        .as_ref()
                        .and_then(|page| page.relative_document_path(&path))
                        .unwrap_or(path);
                    isolated_name(&glib::filename_display_name(label))
                })
            })
            .collect();
        let name_counts = counts(&names);
        for (document, name) in documents.iter().zip(&mut names) {
            if name_counts.get(name) != Some(&1)
                && let Some(path) = document_path(document)
            {
                *name = isolated_name(&glib::filename_display_name(path));
            }
        }
        names.sort_unstable();
        let summary = ngettext(
            "{count} file has unsaved changes.",
            "{count} files have unsaved changes.",
            names.len(),
        )
        .replace("{count}", &names.len().to_string());
        let dialog = adw::AlertDialog::new(Some(&gettext("Save changes?")), Some(&summary));
        let list = gtk::Label::builder()
            .label(names.join("\n"))
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .xalign(0.0)
            .build();
        let scrolled = gtk::ScrolledWindow::builder()
            .max_content_height(180)
            .propagate_natural_height(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&list)
            .build();
        dialog.set_extra_child(Some(&scrolled));
        dialog.add_responses(&[
            ("cancel", &gettext("Cancel")),
            ("discard", &gettext("Discard All")),
            ("save", &gettext("Save All")),
        ]);
        configure_close_responses(&dialog);
        dialog
    }

    pub(super) async fn save_all_workspace_documents(&self) -> bool {
        let active = self.document();
        let mut documents = self.unsaved_documents();
        // The selected document owns any unconfirmed row draft.
        documents.sort_by_cached_key(|document| {
            let is_active = active
                .as_ref()
                .is_some_and(|active| Rc::ptr_eq(active, document));
            (!is_active, display_name(document))
        });
        for document in documents {
            self.show_workspace_document_for_close(document);
            if !self.save_for_close(false).await || self.has_open_draft() {
                return false;
            }
        }
        true
    }
}

fn display_name(document: &ExternalState) -> String {
    let name = document_path(document).map_or_else(
        || gettext("Untitled").into(),
        glib::filename_display_basename,
    );
    isolated_name(&name)
}

fn document_path(document: &ExternalState) -> Option<std::path::PathBuf> {
    gio::File::for_uri(document.session.borrow().resource().uri()).path()
}
