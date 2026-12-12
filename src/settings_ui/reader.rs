//! What a screen reader finds in the settings window, and where the keys of a list of rows go.
//!
//! GPUI hands a reader the elements that have an id and a role. The kit's own controls (a switch, a button, a chip, a field) carry a role, a name and a state from the kit. What Cursio draws
//! itself carries none: the words over a group of rows are styled text, a card of rows is a box, a row of Customize that opens when it is pressed is a box with a click, and a list that is
//! empty is a block of words. To a reader each of them is silent: it hears a run of switches with no group, no heading to jump to and no word of how many things a list has.
//!
//! This file gives them what they lack, and only while a reader is reading (`reading`: a name costs a pass over the words, and nobody else sees it). Every node wraps what it names and has
//! no look of its own, so no box of the window moves for a reader:
//! - the words over a group are a heading, a level under the page's own title (`heading`);
//! - a card of rows is a list named by the words over it, and each of its rows an item that knows its place (`list`, `item`);
//! - an empty list says why, once it has stood so for half a second (`Quiet`): a search that is typed letter by letter would say it at every letter;
//! - the arrows, Home and End take the keyboard from one row of a list to the next (`SettingsView::walk_rows`, by the one rule of `controls::walk`).

use super::*;
use gpui_kit::Role;
use std::cell::RefCell;
use std::time::{Duration, Instant};

pub(super) use crate::chat_ui::screen_reader::reading;
#[cfg(test)]
pub(super) use crate::chat_ui::screen_reader::hear;

/// What the words over a group are to a reader: the level under the title of the page, which is the first.
pub(super) const GROUP_LEVEL: usize = 2;

/// How long an empty list must stand as it is before a reader is told of it.
pub(super) const QUIET: Duration = Duration::from_millis(500);

/// `element` in a node of `role` that is as wide as it is and has no look of its own; `build` gives the node its name, level or place. The test seam keeps the node, so that a test can read
/// what the window offers a reader.
fn wrap(element: AnyElement, id: impl Into<ElementId>, role: Role, build: impl FnOnce(Stateful<Div>) -> Stateful<Div>) -> AnyElement {
    let node = build(div().id(id).w_full().role(role)).child(element);
    #[cfg(test)]
    let node = gpui_kit::TestSupportExt::test_support(node);
    node.into_any_element()
}

/// The words over a group, as a heading of `level` that a reader can jump to; the element as it was where it has no words.
pub(super) fn heading(element: AnyElement, id: impl Into<ElementId>, words: &str, level: usize) -> AnyElement {
    let words = words.trim().to_string();
    if words.is_empty() {
        return element;
    }
    wrap(element, id, Role::Heading, |node| node.aria_level(level).aria_label(SharedString::from(words)))
}

/// The title of the page, as the one heading of the first level: the title's own box is the node, so that where it stands in the row of the head is as it was.
pub(super) fn page_title(title: Div, words: &str) -> AnyElement {
    let node = title.id("settings-page-title").role(Role::Heading).aria_level(1).aria_label(SharedString::from(words.to_string()));
    #[cfg(test)]
    let node = gpui_kit::TestSupportExt::test_support(node);
    node.into_any_element()
}

/// The press of a row that opens when it is pressed, as the button that a reader finds: it says what the row is and whether it is open. The press itself is the node, so that where it stands and
/// what it holds are as they were.
pub(super) fn pressed(press: Stateful<Div>, words: String, open: bool) -> AnyElement {
    let node = press.role(Role::Button).aria_label(SharedString::from(words)).aria_expanded(open);
    #[cfg(test)]
    let node = gpui_kit::TestSupportExt::test_support(node);
    node.into_any_element()
}

/// A card of rows as a list that the words over it name; a list that has no words over it is read as a list of so many things.
pub(super) fn list(element: AnyElement, id: impl Into<ElementId>, name: &str) -> AnyElement {
    let name = name.trim().to_string();
    wrap(element, id, Role::List, |node| if name.is_empty() { node } else { node.aria_label(SharedString::from(name)) })
}

/// One row of such a list, with its place in it (`at` counts from none, a reader counts from one). It has no name of its own: what a row is called, the control in it says.
pub(super) fn item(element: AnyElement, id: impl Into<ElementId>, at: usize, of: usize) -> AnyElement {
    wrap(element, id, Role::ListItem, |node| node.aria_position_in_set(at + 1).aria_size_of_set(of))
}

/// What a reader is told of an empty list: the words are said once they have stood for `QUIET`, and said again when they change.
#[derive(Default)]
pub(super) struct Quiet {
    /// The words as they stood when they were last drawn, and when they first stood so.
    stood: RefCell<Option<(String, Instant)>>,
}

/// What `Quiet::settle` makes of a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Settled {
    /// The words a reader is to have now: none before they have stood for `QUIET`, and none where the list is not empty.
    pub told: Option<String>,
    /// The words are new in this frame: the window has to be drawn again when `QUIET` is up, for nothing else will make it.
    pub again: bool,
}

impl Quiet {
    /// What the words of the empty list say at `now`, or none where the list has rows.
    pub(super) fn settle(&self, words: Option<&str>, now: Instant) -> Settled {
        let mut stood = self.stood.borrow_mut();
        let Some(words) = words else {
            *stood = None;
            return Settled { told: None, again: false };
        };
        match stood.as_ref() {
            Some((then, since)) if then == words => Settled { told: (now.saturating_duration_since(*since) >= QUIET).then(|| words.to_string()), again: false },
            _ => {
                *stood = Some((words.to_string(), now));
                Settled { told: None, again: true }
            }
        }
    }
}

/// What the empty list is to a reader: a status, whose words are announced when they come and when they change. A reader that is told of a status announces its NAME on Windows and its VALUE on the
/// Mac, so the words are both; before they have stood for `QUIET` the node is there with no words, which a reader says nothing of.
pub(super) fn status(element: AnyElement, id: impl Into<ElementId>, told: Option<&str>) -> AnyElement {
    let words = SharedString::from(told.unwrap_or_default().to_string());
    wrap(element, id, Role::Status, |node| {
        node.aria_label(words.clone()).aria_value(words).a11y_synthetic_children(|subtree| subtree.parent_node().set_live(gpui_kit::accesskit::Live::Polite))
    })
}

/// What the empty words of this frame are to a reader (`Quiet::settle` of the words, or of none where something is shown): the line as a status, and a frame asked for when `QUIET` is up,
/// for nothing else will draw the window again once the words have stood long enough.
pub(super) fn empty_status(
    quiet: &Quiet,
    line: AnyElement,
    id: impl Into<ElementId>,
    words: &str,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let settled = quiet.settle(Some(words), crate::widgets::now());
    if settled.again {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(QUIET).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }
    status(line, id, settled.told.as_deref())
}

impl SettingsView {
    /// A key of the walk of a list whose rows are the stops `names`, when the keyboard is on one of them: the arrows (up and down), Home and End take it to the row they go to, by the one rule of the
    /// arrows (`controls::walk`: they go round, and a key that is held stops at an end). Whether the key was taken. The keys with a modifier, and the left and right arrows, are the controls' own:
    /// a switch at the end of a row, a field.
    pub(super) fn walk_rows(&mut self, names: &[String], event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let held = &event.keystroke.modifiers;
        if held.control || held.alt || held.platform || held.shift {
            return false;
        }
        let key = event.keystroke.key.as_str();
        if !matches!(key, "up" | "down" | "home" | "end") {
            return false;
        }
        let Some(at) = names.iter().position(|name| self.stop(name, cx).is_focused(window)) else { return false };
        let Some(to) = controls::walk(key, at, names.len(), event.is_held) else { return false };
        let stop = self.stop(&names[to], cx);
        window.focus(&stop, cx);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Instant {
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *BASE.get_or_init(Instant::now) + Duration::from_millis(ms)
    }

    #[test]
    fn an_empty_list_is_told_once_it_has_stood_for_half_a_second_and_not_before() {
        let quiet = Quiet::default();
        assert_eq!(quiet.settle(Some("No skills match"), at(0)), Settled { told: None, again: true }, "the first frame draws again when the time is up");
        assert_eq!(quiet.settle(Some("No skills match"), at(499)), Settled { told: None, again: false });
        assert_eq!(quiet.settle(Some("No skills match"), at(500)), Settled { told: Some("No skills match".into()), again: false });
        assert_eq!(quiet.settle(Some("No skills match"), at(9000)).told.as_deref(), Some("No skills match"), "it stays told for as long as it stands");
    }

    #[test]
    fn words_that_change_start_the_half_second_again_and_a_list_with_rows_forgets_them() {
        let quiet = Quiet::default();
        quiet.settle(Some("matches: f"), at(0));
        assert_eq!(quiet.settle(Some("matches: fo"), at(400)), Settled { told: None, again: true }, "a letter more is a new state");
        assert_eq!(quiet.settle(Some("matches: fo"), at(800)).told, None, "400 ms after the new words");
        assert_eq!(quiet.settle(Some("matches: fo"), at(900)).told.as_deref(), Some("matches: fo"));
        assert_eq!(quiet.settle(None, at(1000)), Settled { told: None, again: false }, "rows came back");
        assert_eq!(quiet.settle(Some("matches: fo"), at(1100)), Settled { told: None, again: true }, "and the same words, when they come back, are new again");
    }
}
