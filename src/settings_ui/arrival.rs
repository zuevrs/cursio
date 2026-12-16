//! Where the keyboard is when a search has taken a person to a row, and what a reader is told of it.
//!
//! A person who finds a setting with the keyboard (types in the search, goes down the results with the arrows, presses Return) must not have to Tab through the window from its top to the row
//! that was found: the row is lit, and the keyboard is ON it, so that the next Tab is the control of the row and a reader says what the row is. A press on a result with the pointer
//! does not do this (the keys that follow it are the page's, as they always were), nor does a door of the palette.
//!
//! The row that has the keyboard is wrapped in a box that can take it (`anchored`) while the jump stands, and the box has no room of its own; a ring is laid over the row while the keys are the last input. It is a stop that no Tab reaches by
//! itself (`tab_stop` is off): the keys only come to it from a jump, and go on from it into the row's own control, because a box that has the keyboard hands it on to the first stop
//! inside it. The row is looked for in the frames after the jump, the first of which does not know where the page stands; a row that no frame draws (the title of a block, a setting that a
//! block draws inside itself) leaves the keyboard where it was. Nothing is typed into a control by a jump: a field of the row is not entered, so words that were typed stay as they were.

use super::*;
use std::cell::{Cell, RefCell};

/// What a script calls the row that has the keyboard after a jump (`keyboard FILE`).
pub(super) const ANCHOR: &str = "settings-arrived";

/// The frames that are waited for the row to be drawn before the keyboard stays where it was.
const FRAMES: u8 = 8;

/// The state of one jump that a key made.
#[derive(Default)]
pub(super) struct Arrival {
    /// Return was pressed on a result and `open_result` is on its way: the row it lands on is the keyboard's.
    pub(super) armed: bool,
    /// The row that the keyboard is brought to, by its page and the title the page says it with. None until a jump that a key made, and again once another page is open.
    row: Option<(Page, &'static str)>,
    /// The box that takes the keyboard, made once and kept.
    handle: RefCell<Option<FocusHandle>>,
    /// Whether a frame drew the row in its box since the jump, and how many frames went by without it.
    drawn: Cell<bool>,
    waited: Cell<u8>,
    /// Whether the keyboard was brought to the box already.
    taken: bool,
    /// What a reader is told of the jump: the row and the page it is on. Said once, and put away when the row is not lit any more.
    pub(super) told: Option<String>,
    /// Whether the ring is drawn round the row now: the box has the keyboard and a key was the last input (`arrival_ring`, said at the start of each frame).
    ring: Cell<bool>,
}

impl Arrival {
    /// The row that the keyboard was brought to is given up: another page was opened, or a jump was made by another way.
    pub(super) fn leave(&mut self) {
        self.row = None;
        self.taken = false;
        self.told = None;
    }

    /// The row the keyboard is brought to, for the tests.
    #[cfg(test)]
    pub(super) fn row(&self) -> Option<(Page, &'static str)> {
        self.row
    }

    /// Whether the keyboard is on the box of the row that a key found. The box is drawn on that page and nowhere else, so a window that goes to another page, or to results, must take the
    /// keyboard from it: a keyboard left on what is not drawn reaches no key of the window.
    pub(super) fn has_keyboard(&self, window: &Window) -> bool {
        self.handle.borrow().as_ref().is_some_and(|handle| handle.is_focused(window))
    }
}

impl SettingsView {
    /// The row `title` of `page` was gone to and is lit (`light_row`). When a key made the jump the keyboard is brought to the row once it is drawn, and what a reader hears is the row and its page.
    pub(super) fn arrive_by_key(&mut self, page: Page, title: &'static str, cx: &mut Context<Self>) {
        self.arrival.leave();
        if !self.arrival.armed {
            return;
        }
        self.arrival.row = Some((page, title));
        self.arrival.drawn.set(false);
        self.arrival.waited.set(0);
        let handle = self.stop(ANCHOR, cx);
        *self.arrival.handle.borrow_mut() = Some(handle);
        self.arrival.told = Some(format!("{title}, {}", page.title()));
    }

    /// The row of a page, in the box that can take the keyboard where that row is the one the keyboard is brought to; any other row as it is.
    pub(super) fn anchored(&self, page: Page, title: &str, line: AnyElement) -> AnyElement {
        if self.arrival.row.is_none_or(|(on, row)| on != page || row != title) {
            return line;
        }
        let Some(handle) = self.arrival.handle.borrow().clone() else { return line };
        self.arrival.drawn.set(true);
        let theme = self.theme;
        div()
            .id("settings-arrived-box")
            .relative()
            .w_full()
            .flex_none()
            .track_focus(&handle)
            .child(line)
            // The light of the row goes after a moment and the keyboard stays: a person who found it with the keys sees where it is, as on any stop of the window. The ring is laid over the row,
            // which has a fill of its own that would cover one drawn on the box, and it takes no room.
            .when(self.arrival.ring.get(), |boxed| {
                boxed.child(div().absolute().top_0().left_0().size_full().rounded(px(6.0)).shadow(design::focus_ring(&theme)))
            })
            .into_any_element()
    }

    /// Said at the start of a frame, before the rows are laid: whether the ring of the row that has the keyboard is to be drawn (`controls::ring_shown`: only while a key was the last input).
    pub(super) fn arrival_ring(&self, window: &Window) {
        self.arrival.ring.set(controls::ring_shown(self.arrival.has_keyboard(window), window.last_input_was_keyboard()));
    }

    /// After a frame: the keyboard goes to the box of the row once a frame has drawn it, and a row that no frame draws leaves it where it was.
    pub(super) fn arrival_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, _)) = self.arrival.row else { return };
        if page != self.page {
            self.arrival.leave();
            return;
        }
        if self.arrival.taken {
            return;
        }
        if self.arrival.drawn.get() {
            self.arrival.taken = true;
            let handle = self.arrival.handle.borrow().clone();
            if let Some(handle) = handle {
                cx.defer_in(window, move |_, window, cx| window.focus(&handle, cx));
            }
            return;
        }
        let waited = self.arrival.waited.get() + 1;
        self.arrival.waited.set(waited);
        if waited > FRAMES {
            self.arrival.leave();
        } else {
            cx.notify();
        }
    }

    /// What a reader is told of the jump while the row is lit, as a status that is announced when its words come. The node is there for a reader whether it has words or not, so that the words
    /// are heard as they change; a person who has no reader has nothing of it.
    pub(super) fn arrival_status(&self) -> Option<AnyElement> {
        if !self.stops.reading.get() {
            return None;
        }
        Some(reader::status(div().size(px(0.0)).flex_none().into_any_element(), "settings-arrival-status", self.arrival.told.as_deref()))
    }
}
