//! Filter plain rows before GTK requests items, so searching never constructs
//! a GObject for every assignment in the file.

use std::cell::RefCell;
use std::collections::HashMap;

use envy::domain::document::NodeId;
use gtk::{gio, glib, prelude::*, subclass::prelude::*};

use super::{KeyQuery, RowItem, RowModel};

#[derive(Default)]
struct Rows {
    models: Vec<RowModel>,
    query: KeyQuery,
    visible: Option<Vec<usize>>,
}

impl Rows {
    fn filter(&mut self) {
        self.visible = self.query.is_active().then(|| {
            self.models
                .iter()
                .enumerate()
                .filter_map(|(index, row)| self.query.matches(row).then_some(index))
                .collect()
        });
    }

    fn index(&self, position: u32) -> Option<usize> {
        match &self.visible {
            Some(indices) => indices.get(position as usize).copied(),
            None => Some(position as usize),
        }
    }

    fn position(&self, index: usize) -> Option<u32> {
        let position = match &self.visible {
            Some(indices) => indices.binary_search(&index).ok()?,
            None => index,
        };
        u32::try_from(position).ok()
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct RowStore {
        pub(super) rows: RefCell<Rows>,
        pub(super) items: RefCell<HashMap<usize, glib::WeakRef<RowItem>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for RowStore {
        const NAME: &'static str = "EnvyRowStore";
        type Type = super::RowStore;
        type Interfaces = (gio::ListModel,);
    }

    impl ObjectImpl for RowStore {}

    impl gio::subclass::prelude::ListModelImpl for RowStore {
        fn item_type(&self) -> glib::Type {
            RowItem::static_type()
        }

        fn n_items(&self) -> u32 {
            let rows = self.rows.borrow();
            rows.visible.as_ref().map_or(rows.models.len(), Vec::len) as u32
        }

        fn item(&self, position: u32) -> Option<glib::Object> {
            let rows = self.rows.borrow();
            let index = rows.index(position)?;
            let model = rows.models.get(index)?;
            let mut items = self.items.borrow_mut();
            if let Some(item) = items.get(&index).and_then(glib::WeakRef::upgrade) {
                return Some(item.upcast());
            }
            // GListModel requires stable identity while a caller holds the item.
            // Reclaim expired references before growing the cache during scrolling.
            if items.len() == items.capacity() {
                items.retain(|_, item| item.upgrade().is_some());
            }
            let item = RowItem::from_model(model);
            items.insert(index, item.downgrade());
            Some(item.upcast())
        }
    }
}

glib::wrapper! {
    pub struct RowStore(ObjectSubclass<imp::RowStore>) @implements gio::ListModel;
}

impl RowStore {
    pub(super) fn reset(&self, models: Vec<RowModel>) {
        let old = self.n_items();
        self.imp().items.borrow_mut().clear();
        {
            let mut rows = self.imp().rows.borrow_mut();
            rows.models = models;
            rows.filter();
        }
        let new = self.n_items();
        if old != 0 || new != 0 {
            self.items_changed(0, old, new);
        }
    }

    pub(super) fn search(&self, query: KeyQuery) {
        let mut rows = self.imp().rows.borrow_mut();
        let previous = rows.visible.take();
        rows.query = query;
        rows.filter();
        // Unchanged rows keep their widgets, focus and selection. In particular,
        // refining a common prefix can leave the entire result set unchanged.
        let old = previous.as_ref().map_or(rows.models.len(), Vec::len);
        let new = rows.visible.as_ref().map_or(rows.models.len(), Vec::len);
        let same = |a: usize, b: usize| {
            previous.as_ref().map_or(Some(a), |v| v.get(a).copied())
                == rows.visible.as_ref().map_or(Some(b), |v| v.get(b).copied())
        };
        let common = old.min(new);
        let prefix = (0..common).take_while(|&i| same(i, i)).count();
        let suffix = (1..=common - prefix)
            .take_while(|&i| same(old - i, new - i))
            .count();
        drop(rows);
        if prefix != old || prefix != new {
            self.items_changed(
                prefix as u32,
                (old - prefix - suffix) as u32,
                (new - prefix - suffix) as u32,
            );
        }
    }

    pub(super) fn is_searching(&self) -> bool {
        self.imp().rows.borrow().query.is_active()
    }

    #[cfg(test)]
    pub(super) fn source_id(&self, index: u32) -> Option<NodeId> {
        self.imp()
            .rows
            .borrow()
            .models
            .get(index as usize)
            .map(|model| model.id)
    }

    pub(super) fn position(&self, id: NodeId) -> Option<u32> {
        let rows = self.imp().rows.borrow();
        rows.position(rows.models.iter().position(|model| model.id == id)?)
    }

    // Value edits cannot change key membership or duplicate counts.
    pub(super) fn refresh_value(&self, id: NodeId, kind: super::RowKind) {
        let mut rows = self.imp().rows.borrow_mut();
        let Some((index, model)) = rows
            .models
            .iter_mut()
            .enumerate()
            .find(|(_, row)| row.id == id)
        else {
            return;
        };
        model.kind = kind;
        self.imp().items.borrow_mut().remove(&index);
        let position = rows.position(index);
        drop(rows);
        if let Some(position) = position {
            self.items_changed(position, 1, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{test_support::SENTINEL, ui::editor::rows};
    use envy::domain::parser::parse;
    use std::rc::Rc;

    #[test]
    fn search_preserves_live_items_and_notifies_only_changed_ranges() {
        let source = format!("AB=1\nX={SENTINEL}\nABC=3\n");
        let Ok(document) = parse(source.into_bytes()) else {
            panic!("invalid synthetic document");
        };
        let store: RowStore = glib::Object::new();
        store.reset(rows(&document));
        let changes = Rc::new(RefCell::new(Vec::new()));
        let observed = Rc::clone(&changes);
        store.connect_items_changed(move |_, start, removed, added| {
            observed.borrow_mut().push((start, removed, added));
        });
        let Some(last) = store.item(2) else {
            panic!("missing last item");
        };
        let Some(id) = store.source_id(2) else {
            panic!("missing source id");
        };
        store.search(KeyQuery::new("a"));
        store.search(KeyQuery::new("ab"));
        assert!(changes.borrow().as_slice() == [(1, 1, 0)]);
        assert!(store.position(id) == Some(1));
        assert!(store.item(1).as_ref() == Some(&last));
        assert!(store.item(2).is_none());
        store.search(KeyQuery::new(SENTINEL));
        assert!(store.n_items() == 0 && store.position(id).is_none());
        store.search(KeyQuery::default());
        assert!(store.item(2).as_ref() == Some(&last));
        assert!(changes.borrow().as_slice() == [(1, 1, 0), (0, 2, 0), (0, 0, 3)]);
        let weak = last.downgrade();
        drop(last);
        assert!(weak.upgrade().is_none());
    }
}
