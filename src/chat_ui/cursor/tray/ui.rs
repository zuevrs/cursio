//! What the tray remembers of how it is held, which is not what it says: whether it is folded to its header and its bar, which part of the context is pointed at, and the stops of the Tab key that
//! its rows and links have. The Thread keeps one (`ChatView`), so that a tray that was folded opens folded, and hands a copy to each tray that it opens; a copy shares what the Thread has.

use super::*;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Clone, Default)]
pub(in crate::chat_ui) struct TrayUi {
    folded: Rc<Cell<bool>>,
    /// The part (its id) that the pointer is on: one at a time, shared by the pieces of the bar and the rows of the legend so that each lights the other.
    pointed: Rc<RefCell<Option<String>>>,
    /// The stops of the Tab key, by name: a stop is made on the first ask and is the same on every later one, so that the keyboard stays on it while the tray is drawn again.
    stops: Rc<RefCell<HashMap<String, FocusHandle>>>,
}

impl TrayUi {
    pub fn folded(&self) -> bool {
        self.folded.get()
    }

    pub fn fold(&self, folded: bool) {
        self.folded.set(folded);
    }

    /// The part that is pointed at, if one is.
    pub fn pointed(&self) -> Option<String> {
        self.pointed.borrow().clone()
    }

    /// The pointer came onto the part `id` (`on`) or left it. A part that is left clears the selection only if it is still the one that is pointed at, so that the pointer that goes from
    /// one row to the next leaves the next one lit and not none.
    pub fn point(&self, id: &str, on: bool) {
        let mut pointed = self.pointed.borrow_mut();
        if on {
            *pointed = Some(id.to_string());
        } else if pointed.as_deref() == Some(id) {
            *pointed = None;
        }
    }

    /// Lets go of what is pointed at: a tray that opens has nothing selected.
    pub fn clear(&self) {
        *self.pointed.borrow_mut() = None;
    }

    /// The stop of the Tab key called `name`.
    pub fn stop(&self, name: &str, cx: &App) -> FocusHandle {
        let mut stops = self.stops.borrow_mut();
        if let Some(handle) = stops.get(name) {
            return handle.clone();
        }
        stops.entry(name.to_string()).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone()
    }

    /// The name of the stop that has the keyboard among `names`, the first if more than one does.
    pub fn focused(&self, names: &[String], window: &Window) -> Option<String> {
        let stops = self.stops.borrow();
        names.iter().find(|name| stops.get(name.as_str()).is_some_and(|handle| handle.is_focused(window))).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_part_is_pointed_at_and_the_one_that_is_left_is_let_go_only_if_it_is_still_the_one() {
        let ui = TrayUi::default();
        assert_eq!(ui.pointed(), None);
        ui.point("tools", true);
        assert_eq!(ui.pointed().as_deref(), Some("tools"));
        // The pointer goes from one row to the next: the next row is entered before or after the first is left, and either way the next stays lit.
        ui.point("rules", true);
        ui.point("tools", false);
        assert_eq!(ui.pointed().as_deref(), Some("rules"));
        ui.point("rules", false);
        assert_eq!(ui.pointed(), None);
        ui.point("rules", true);
        ui.clear();
        assert_eq!(ui.pointed(), None, "a tray that opens has nothing selected");
    }

    #[test]
    fn a_copy_shares_what_the_thread_keeps_so_that_a_folded_tray_stays_folded() {
        let ui = TrayUi::default();
        let copy = ui.clone();
        assert!(!ui.folded());
        copy.fold(true);
        assert!(ui.folded());
        copy.point("skills", true);
        assert_eq!(ui.pointed().as_deref(), Some("skills"));
    }
}
