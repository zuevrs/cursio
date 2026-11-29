//! The two capsules of the bar's right side (b3302: Rex Beta's toolbar draws a capsule behind each group of controls, an effect view with a surface on it, one for the buttons that act on the
//! tabs and another for the window's own; its right-hand buttons are never loose on the bar). The bar's right end has two groups: what is done at once (the search and the Board), and then the
//! panel of files and changes and the one menu. Each is a plate (`Surface::plate`, the one capsule of the window: the pill that comes over the panes while the list is away is made of the
//! same), and what stands in it is a disc that runs round in it (`IconButton::in_plate`, the Board's own corner).
//!
//! A capsule is a backing and takes no room of its own: it stands out round its buttons by `OUTSET` on each side by a negative margin of that much, so the group is as wide in the bar's row
//! as it was with no capsule, the room that the bar counts for the buttons is the same, and every button stands where it stood (`bar_rhythm_tests` read their gaps). A group that has
//! nothing in it draws no capsule, and neither does a bar whose buttons lie over the head of the panel (`head_under_the_buttons`): there they are part of that head and wear no plate.

use super::*;
use crate::design::{self, Surface};
use crate::design::{Form, Shaped};

/// How far a capsule stands out round the buttons it holds: the room of its plate and the one point of its rim (`Surface::plate`).
const OUTSET: f32 = design::rhythm::PLATE_ROOM + 1.0;

impl Workspace {
    /// Whether the buttons at the right end of the bar stand in capsules: they do unless they lie over the head of the panel of files and changes, which they are part of there.
    pub(super) fn right_buttons_in_capsules(&self) -> bool {
        self.head_under_the_buttons().is_none()
    }

    /// One group of the bar's right end: its buttons side by side with the table's gap, in a capsule named `name` (`bar-capsule-actions`, `bar-capsule-window`) where `capsule` is true and
    /// with no plate where it is not. A part that is not drawn is `None`; a group of none is not there at all.
    pub(super) fn bar_group(&self, name: &'static str, capsule: bool, parts: impl IntoIterator<Item = Option<gpui_kit::AnyElement>>) -> Option<gpui_kit::AnyElement> {
        let parts: Vec<gpui_kit::AnyElement> = parts.into_iter().flatten().collect();
        if parts.is_empty() {
            return None;
        }
        let group = div().flex().flex_none().items_center().gap(px(design::rhythm::BETWEEN_BUTTONS)).children(parts);
        if !capsule {
            return Some(group.into_any_element());
        }
        // As tall as the capsule of a row and the hairline round a family (`strip_capsules::height`, the row's chips with the room of a plate each side), so that every capsule of the bar is one height.
        let height = super::strip_capsules::height(self.chip_height());
        let plate = group.px(px(design::rhythm::PLATE_ROOM)).mx(px(-OUTSET)).plate(&self.theme).h(px(height)).shaped(Form::Plate);
        Some(probe::named(plate, move || name.to_string()).into_any_element())
    }
}
