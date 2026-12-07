//! Registration of the Workspace Refresh action.
//!
//! The sidebar installs it with [`install_refresh_action`] and wires the
//! callback to its own listing refresh. Shortcuts are handled by ENV-T072, so
//! no accelerator is registered here.

use gio::prelude::*;

/// Window action that asks the sidebar to re-list the registered folders.
pub(crate) const REFRESH_ACTION: &str = "refresh-workspace";

/// Adds `win.refresh-workspace` to `window`; activation calls `on_refresh`.
pub(crate) fn install_refresh_action(
    window: &impl IsA<gio::ActionMap>,
    on_refresh: impl Fn() + 'static,
) {
    let action = gio::SimpleAction::new(REFRESH_ACTION, None);
    action.connect_activate(move |_, _| on_refresh());
    window.add_action(&action);
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gio::prelude::*;

    use super::{REFRESH_ACTION, install_refresh_action};

    #[test]
    fn activating_the_action_calls_the_callback() {
        let group = gio::SimpleActionGroup::new();
        let calls = Rc::new(Cell::new(0_u32));
        let received = Rc::clone(&calls);
        install_refresh_action(&group, move || received.set(received.get() + 1));

        assert!(group.lookup_action(REFRESH_ACTION).is_some());
        group.activate_action(REFRESH_ACTION, None);
        assert!(calls.get() == 1);
    }
}
