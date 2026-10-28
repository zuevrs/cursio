//! A door that takes the keyboard to a control (fix118 s3: the name of the form that Add a Chat Agent opens, the field of a file that is sent to
//! a computer, the line of a computer that is updated): the control is in sight when the page has come to rest. Nothing is lit there, as it is
//! for a row that the search found (`lit_row.rs`, which has the same way of going to a thing that is drawn inside a long page): the page is taken
//! to the control only when it is not in the page's window, and then to the middle of it.
//!
//! The control tells where it stands as it is drawn (`bring_mark`, put in it by the control's own builder), the next frame decides (`reach`), and
//! the person's own scrolling is let be after that: a door asks once, and it is over when the page has been taken or the control is in sight.

use super::lit_row::{Seen, Stand, in_sight};
use super::{Page, SettingsView};
use gpui_kit::{AnyElement, Context, IntoElement as _, Styled as _, point};
use std::cell::Cell;
use std::rc::Rc;

#[cfg(test)]
use super::lit_row::is_old_way;

/// How many frames a control that a door asked for is waited for: a form that opens as the page does is drawn in the first, and the page knows
/// where it stands in the second.
const BRING_FRAMES: u8 = 6;

/// A control that a door took the keyboard to, and the page that holds it: the page is taken to it once it has been drawn, and nothing is lit.
pub(super) struct Bring {
    page: Page,
    id: String,
    frames: Cell<u8>,
    stand: Rc<Cell<Option<Stand>>>,
}

impl Bring {
    /// The control called `id` (its probe name) of `page`.
    fn new(page: Page, id: impl Into<String>) -> Bring {
        Bring { page, id: id.into(), frames: Cell::new(0), stand: Rc::new(Cell::new(None)) }
    }
}

/// What to do for a control that a door took the keyboard to, from what the frame before knew: nothing where it is in the page's window, and
/// else the offset of the page that puts it in the middle of the window (the form around it is in sight), within what the page can go.
/// `offset` is how far the page was taken down in that frame (a number that is not above nothing) and `seen.group` is not asked.
pub(super) fn reach(seen: Seen, offset: f32, control: Stand) -> Option<f32> {
    if in_sight(control.top + offset, control.height, seen.top, seen.height) {
        return None;
    }
    let most = seen.most.max(0.0);
    let room = ((seen.height - control.height) / 2.0).max(0.0);
    Some((seen.top + room - control.top).clamp(-most, 0.0))
}

impl SettingsView {
    /// A door that takes the keyboard to a control says so (`id` is the control's probe name): the page is taken to it when it is drawn, if it
    /// is not in sight, and the person's own scrolling is let be after.
    pub(super) fn bring_into_sight(&mut self, page: Page, id: impl Into<String>) {
        #[cfg(test)]
        if is_old_way() {
            return;
        }
        self.bring = Some(Bring::new(page, id));
    }

    /// The mark of the control called `id`, which takes no room and draws nothing: where it is asked for by a door it says where the control
    /// stands in what the page lays out (the first one of a frame is kept), as the light of a row does.
    pub(super) fn bring_mark(&self, id: &str) -> Option<AnyElement> {
        let bring = self.bring.as_ref().filter(|bring| bring.page == self.page && bring.id == id)?;
        let (stand, scroll) = (bring.stand.clone(), self.scroll.clone());
        Some(
            gpui_kit::canvas(
                move |control, _, _| {
                    if stand.get().is_none() {
                        stand.set(Some(Stand::of(control, f32::from(scroll.offset().y))));
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .into_any_element(),
        )
    }

    /// Once in each frame, from the render: the page is taken to the control that a door asked for, as soon as the frame before has said where it
    /// stands, and the asking is over. A page that is left, or a control that is not drawn in a few frames, ends it too.
    pub(super) fn follow_bring(&mut self, cx: &mut Context<Self>) {
        let Some(bring) = self.bring.as_ref() else { return };
        if bring.page != self.page {
            self.bring = None;
            return;
        }
        let frames = bring.frames.get() + 1;
        bring.frames.set(frames);
        match bring.stand.take() {
            Some(control) => {
                let window = self.scroll.bounds();
                let seen = Seen { top: f32::from(window.origin.y), height: f32::from(window.size.height), most: f32::from(self.scroll.max_offset().y), group: None };
                if let Some(offset) = reach(seen, f32::from(self.scroll.offset().y), control) {
                    self.scroll.set_offset(point(gpui_kit::px(0.0), gpui_kit::px(offset)));
                }
                self.bring = None;
            }
            None if frames < BRING_FRAMES => cx.notify(),
            None => self.bring = None,
        }
    }
}
