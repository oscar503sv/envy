use std::collections::HashMap;

use adw::prelude::*;
use envy::services::{session_registry::SessionKey, storage::ResourceRef};
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::{Cell, Rc, RefCell, Window, conflict_view::ExternalState, gettext, gio, glib};
use crate::{
    application::{OpenResult, open_registered},
    cli,
};

#[derive(Default)]
pub(super) struct WorkspaceSessions {
    documents: RefCell<HashMap<SessionKey, Rc<ExternalState>>>,
    selection_request: Cell<u64>,
    redirect: RefCell<Option<(SessionKey, String)>>,
}

impl Window {
    pub(super) fn workspace_content(&self) -> Option<gtk::Stack> {
        if !self.is_workspace_visible() {
            return None;
        }
        self.imp()
            .workspace_page
            .borrow()
            .as_ref()
            .map(|page| page.content.clone())
    }

    pub(super) fn open_documents(&self) -> Vec<Rc<ExternalState>> {
        let documents = self.imp().workspace_sessions.documents.borrow();
        if documents.is_empty() {
            self.document().into_iter().collect()
        } else {
            documents.values().cloned().collect()
        }
    }

    pub(super) fn release_workspace_documents(&self) {
        let documents = self.imp().workspace_sessions.documents.take();
        if !documents.is_empty() {
            self.imp().document.take();
        }
        if let Some(registry) = self.registry() {
            let mut registry = registry.borrow_mut();
            for key in documents.keys() {
                registry.remove_if(key, |handle| handle.id == self.registry_id());
            }
        }
    }

    fn release_clean_workspace_document(&self) {
        let Some(document) = self.document() else {
            return;
        };
        let session = document.session.borrow();
        if session.is_dirty() || session.is_saving() || session.is_conflicted() {
            return;
        }
        drop(session);
        if let Some(key) = self.workspace_key(&document) {
            self.imp()
                .workspace_sessions
                .documents
                .borrow_mut()
                .remove(&key);
            if let Some(registry) = self.registry() {
                registry
                    .borrow_mut()
                    .remove_if(&key, |handle| handle.id == self.registry_id());
            }
        }
    }

    pub(super) fn workspace_key(&self, document: &Rc<ExternalState>) -> Option<SessionKey> {
        self.imp()
            .workspace_sessions
            .documents
            .borrow()
            .iter()
            .find_map(|(key, current)| Rc::ptr_eq(document, current).then(|| key.clone()))
    }

    pub(super) fn rekey_workspace_document(
        &self,
        old: &SessionKey,
        key: SessionKey,
        resource: &ResourceRef,
    ) {
        let mut documents = self.imp().workspace_sessions.documents.borrow_mut();
        let Some(document) = documents.remove(old) else {
            return;
        };
        let is_active = self
            .document()
            .is_some_and(|active| Rc::ptr_eq(&active, &document));
        documents.insert(key.clone(), document);
        drop(documents);
        if let Some((pending, uri)) = self.imp().workspace_sessions.redirect.borrow_mut().as_mut()
            && pending == old
        {
            *pending = key.clone();
            *uri = resource.uri().to_owned();
        }
        if is_active && let Some(page) = self.imp().workspace_page.borrow_mut().as_mut() {
            page.select_file(resource.uri(), Some(&key), false);
        }
    }

    pub(super) fn open_workspace_file(&self, uri: &str) {
        self.open_workspace_selection(uri, false);
    }

    pub(super) fn has_workspace_selection(&self) -> bool {
        self.imp().workspace_sessions.selection_request.get() != 0
            || self.has_selected_workspace_row()
    }

    fn has_selected_workspace_row(&self) -> bool {
        self.imp()
            .workspace_page
            .borrow()
            .as_ref()
            .is_some_and(|page| page.has_selected_file())
    }

    pub(super) fn open_workspace_selection(&self, uri: &str, is_restore: bool) {
        let Some(registry) = self.registry() else {
            return;
        };
        if is_restore {
            if !self.can_switch_workspace() || self.has_workspace_selection() {
                return;
            }
        } else if !self.prepare_workspace_switch() {
            return;
        }
        self.imp().workspace_sessions.redirect.take();
        self.release_workspace_link();
        let request = self.next_workspace_request();
        let resource = ResourceRef::from_uri(uri);
        let existing = self
            .imp()
            .workspace_sessions
            .documents
            .borrow()
            .iter()
            .find_map(|(key, document)| {
                (document.session.borrow().resource() == &resource)
                    .then(|| (key.clone(), Rc::clone(document)))
            });
        if let Some((key, document)) = existing {
            self.show_workspace_document(&key, uri, document);
            return;
        }

        if !is_restore {
            self.select_workspace_row(uri, None);
            self.set_workspace_status(&gettext("Loading…"), None, None);
        }
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let result = open_registered(&registry, &resource).await;
            let Some(window) =
                weak.upgrade().filter(|window| {
                    !window.is_destroyed()
                        && window.is_workspace_visible()
                        && window.imp().workspace_sessions.selection_request.get() == request
                        && (!is_restore
                            || (!window.has_selected_workspace_row()
                                && window.imp().workspace_page.borrow().as_ref().is_some_and(
                                    |page| page.listed_uri(resource.uri(), None).is_some(),
                                )))
                })
            else {
                return;
            };
            let uri = resource.uri();
            match result {
                OpenResult::Document(session, reservation) => {
                    let document = Rc::new(ExternalState::new(Rc::new(RefCell::new(*session))));
                    window
                        .imp()
                        .workspace_sessions
                        .documents
                        .borrow_mut()
                        .insert(reservation.key.clone(), Rc::clone(&document));
                    reservation.register(&window, true);
                    window.show_workspace_document(&reservation.key, uri, document);
                }
                OpenResult::Occupied(owner, key) if owner.window == window => {
                    if let Some(document) = window.workspace_document(&key) {
                        window.show_workspace_document(&key, uri, document);
                    }
                }
                OpenResult::Occupied(owner, key) => {
                    window.select_workspace_row(uri, Some(&key));
                    let button = gtk::Button::with_label(&gettext("Show Window"));
                    button.add_css_class("suggested-action");
                    button.add_css_class("pill");
                    let owner = owner.window.downgrade();
                    let workspace = window.downgrade();
                    let uri = uri.to_owned();
                    button.connect_clicked(move |_| {
                        if let Some(owner) = owner.upgrade().filter(|owner| !owner.is_destroyed()) {
                            owner.present();
                            owner.request_workspace_session(&key, &uri);
                        } else if let Some(workspace) = workspace.upgrade() {
                            workspace.open_workspace_file(&uri);
                        }
                    });
                    window.show_workspace_status(
                        &gettext("Open in Another Window"),
                        None,
                        Some(&button),
                    );
                }
                // A symlink requires an explicit choice before Envy can show its target.
                OpenResult::Symlink(_) | OpenResult::Failed(_) if is_restore => {}
                OpenResult::Symlink(reservation) => {
                    window.select_workspace_row(uri, Some(&reservation.key));
                    window.set_registry_key(reservation.key.clone());
                    reservation.register(&window, true);
                    let link = gio::File::for_uri(uri);
                    window.show_symlink_notice(&link, resource);
                }
                OpenResult::Failed(error) => {
                    window.show_workspace_status(
                        &gettext("Could Not Open File"),
                        Some(&cli::open_error_message(error)),
                        None,
                    );
                }
            }
        });
    }

    pub(crate) fn request_workspace_session(&self, key: &SessionKey, uri: &str) -> bool {
        if self.workspace_document(key).is_none() {
            if self.is_workspace_visible() && self.imp().registry_key.borrow().as_ref() == Some(key)
            {
                self.select_workspace_row(uri, Some(key));
                self.show_workspace_content();
            }
            return false;
        }
        self.imp()
            .workspace_sessions
            .redirect
            .replace(Some((key.clone(), uri.to_owned())));
        self.apply_workspace_redirect();
        true
    }

    pub(super) fn resume_workspace_redirect(&self) {
        if self.imp().workspace_sessions.redirect.borrow().is_some() && self.can_switch_workspace()
        {
            let weak = self.downgrade();
            glib::idle_add_local_once(move || {
                if let Some(window) = weak.upgrade() {
                    window.apply_workspace_redirect();
                }
            });
        }
    }

    fn apply_workspace_redirect(&self) {
        if !self.can_switch_workspace() {
            return;
        }
        let Some((key, uri)) = self.imp().workspace_sessions.redirect.take() else {
            return;
        };
        if let Some(document) = self.workspace_document(&key)
            && self.prepare_workspace_switch()
        {
            self.next_workspace_request();
            self.show_workspace_document(&key, &uri, document);
        }
    }

    fn workspace_document(&self, key: &SessionKey) -> Option<Rc<ExternalState>> {
        self.imp()
            .workspace_sessions
            .documents
            .borrow()
            .get(key)
            .cloned()
    }

    pub(super) fn show_workspace_document_for_close(&self, document: Rc<ExternalState>) {
        if let Some(key) = self.workspace_key(&document) {
            self.next_workspace_request();
            let uri = document.session.borrow().resource().uri().to_owned();
            self.show_workspace_document(&key, &uri, document);
        }
    }

    fn show_workspace_document(&self, key: &SessionKey, uri: &str, document: Rc<ExternalState>) {
        self.release_workspace_link();
        self.select_workspace_row(uri, Some(key));
        if self
            .document()
            .is_none_or(|active| !Rc::ptr_eq(&active, &document))
        {
            self.release_clean_workspace_document();
            self.show_document_state(Rc::clone(&document));
            self.poll_document(&document);
        } else {
            self.refresh_environment_labels();
        }
        self.show_workspace_content();
        if let (Some(app), Some(state)) = (self.application(), self.workspace_state_writer()) {
            state.record(&app, uri.to_owned());
        }
    }

    pub(super) fn dismiss_workspace_link(&self) {
        self.release_workspace_link();
        if let Some(page) = self.imp().workspace_page.borrow_mut().as_mut() {
            page.clear_file_selection();
        }
    }

    fn release_workspace_link(&self) {
        if self.imp().link.take().is_some() {
            self.release_window_registry_key();
        }
    }

    fn show_workspace_content(&self) {
        if let Some(page) = self.imp().workspace_page.borrow().as_ref() {
            page.split.set_show_content(true);
        }
    }

    fn next_workspace_request(&self) -> u64 {
        let counter = &self.imp().workspace_sessions.selection_request;
        let request = counter.get().wrapping_add(1);
        counter.set(request);
        request
    }

    fn can_switch_workspace(&self) -> bool {
        self.is_workspace_visible()
            && !self.is_destroyed()
            && !self.is_close_pending()
            && !self.is_save_active()
            && !self.is_resolving_external_change()
            && !self.imp().is_paste_pending.get()
            && self.visible_dialog().is_none()
    }

    fn prepare_workspace_switch(&self) -> bool {
        if self.can_switch_workspace() {
            if self.confirm_open_drafts() {
                return true;
            }
            self.toast(&gettext("Finish editing the value before switching files."));
        }
        if let Some(page) = self.imp().workspace_page.borrow_mut().as_mut() {
            page.sync_selection(false);
        }
        false
    }

    fn select_workspace_row(&self, uri: &str, key: Option<&SessionKey>) {
        if let Some(page) = self.imp().workspace_page.borrow_mut().as_mut() {
            page.select_file(uri, key, true);
        }
    }

    pub(in crate::ui) fn has_workspace_sidebar_focus(&self) -> bool {
        self.is_workspace_visible()
            && GtkWindowExt::focus(self).is_some_and(|focus| {
                self.imp()
                    .workspace_page
                    .borrow()
                    .as_ref()
                    .is_some_and(|page| page.has_sidebar_focus(&focus))
            })
    }

    pub(super) fn show_workspace_status(
        &self,
        title: &str,
        description: Option<&str>,
        button: Option<&gtk::Button>,
    ) {
        self.set_workspace_status(title, description, button);
        self.show_workspace_content();
    }

    fn set_workspace_status(
        &self,
        title: &str,
        description: Option<&str>,
        button: Option<&gtk::Button>,
    ) {
        let Some(content) = self.workspace_content() else {
            return;
        };
        self.release_clean_workspace_document();
        self.imp().document.take();
        let editor = self.imp().editor.borrow().clone();
        if let Some(editor) = editor {
            editor.bind_session(None);
        }
        if let Some(previous) = content.child_by_name(super::workspace_sidebar::FILE_STATUS_PAGE) {
            content.remove(&previous);
        }
        let page = adw::StatusPage::builder().title(title).build();
        page.set_description(description);
        page.set_child(button);
        content.add_named(&page, Some(super::workspace_sidebar::FILE_STATUS_PAGE));
        content.set_visible_child_name(super::workspace_sidebar::FILE_STATUS_PAGE);
        self.refresh_status();
    }
}
