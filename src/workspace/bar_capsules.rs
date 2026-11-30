//! The two capsules of the bar's right side (b3302: Rex Beta's toolbar draws a capsule behind each group of controls, an effect view with a surface on it, one for the buttons that act on the
//! tabs and another for the window's own; its right-hand buttons are never loose on the bar). The bar's right end has two groups: what is done at once (the search and the Board), and then the
//! panel of files and changes and the one menu. Each is a plate (`Surface::plate`, the one capsule of the window: the pill that comes over the panes while the list is away is made of the
//! same), and what stands in it is a disc that runs round in it (`IconButton::in_plate`, the Board's own corner).
//!
//! A capsule is as thick as the capsules of the row it stands in (`Workspace::capsule_height`) and holds its discs side by side, each as wide as the next one's pitch, as Rex Beta's buttons do
//! (0x1000f52d0, 0x1000f52f4): it is the width that `rhythm::plate_width` says and takes that room in the bar's row, so the room that the bar counts for the buttons (`KEEPS_*`) is an upper bound of it.
//! A group that has nothing in it draws no capsule, and neither does a bar whose buttons lie over the head of the panel (`head_under_the_buttons`): there they are part of that head and wear no plate.

use super::*;
use crate::design::{self, Surface};
use crate::design::{Form, Shaped};

impl Workspace {
    /// Whether the buttons at the right end of the bar stand in capsules: they do unless they lie over the head of the panel of files and changes, which they are part of there.
    pub(super) fn right_buttons_in_capsules(&self) -> bool {
        self.head_under_the_buttons().is_none()
    }

    /// How thick the capsules of this window's bar are: the groups of buttons, the chip of the project and the capsule of the tabs. The strip has a row of capsules of its own, 34 or 32, along the top
    /// (`design::top_row().strip.capsule`, Rex Beta's own: 0x1000a218c) and at the foot (`foot.capsule`, the same numbers: the foot is the bar along the top turned over, his A1176b), and every other
    /// row is a plate's (`design::rhythm::PLATE`, 26: 0x1000c0740, 0x1000c0894): the title row of a window with the list beside it or away.
    pub(super) fn capsule_height(&self) -> f32 {
        if self.vertical() {
            design::rhythm::PLATE
        } else if self.bar_at_foot() {
            design::top_row().foot.capsule
        } else {
            design::top_row().strip.capsule
        }
    }

    /// How thick a tab's chip is where the strip stands flat on the bar (`tabs_hide = "never"`): a chip's own thickness (`design::top_row`), which along the top is less than the capsules of the buttons
    /// beside it (30 where they are 34). Where the strip floats the chip is the table's plate in the capsule (`strip_capsules::plate_in`), and the capsule of the tabs is as thick as the others
    /// (`capsule_height`), so the two agree on every row of the table that has a gap of 2 between them.
    pub(super) fn chip_thickness(&self) -> f32 {
        let rows = design::top_row();
        if self.bar_at_foot() { rows.foot.chip } else { rows.strip.chip }
    }

    /// One group of the bar's right end: its buttons side by side, held as `holding` says. A part that is not drawn is `None`; a group of none is not there at all.
    pub(super) fn bar_group(&self, name: &'static str, holding: Holding, parts: impl IntoIterator<Item = Option<gpui_kit::AnyElement>>) -> Option<gpui_kit::AnyElement> {
        let parts: Vec<gpui_kit::AnyElement> = parts.into_iter().flatten().collect();
        if parts.is_empty() {
            return None;
        }
        let group = div().flex().flex_none().items_center().children(parts);
        match holding {
            Holding::Bare => Some(group.gap(px(design::rhythm::BETWEEN_BUTTONS)).into_any_element()),
            Holding::Shared => Some(group.into_any_element()),
            Holding::Capsule => {
                let thick = self.capsule_height();
                let plate = group.px(px(design::rhythm::room_in(thick, design::rhythm::PLATE_DISC))).plate(&self.theme).h(px(thick)).shaped(Form::Plate);
                Some(probe::named(plate, move || name.to_string()).into_any_element())
            }
        }
    }
}

/// How a group of the bar's right end is held: in a capsule of its own, named for a script (`bar-capsule-actions`, `bar-capsule-window`), with its discs side by side that touch; as the discs of
/// the one capsule that holds the whole right end of a strip that floats (`strip-capsule-buttons`), where they touch too; or bare on the bar, with the table's gap between its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Holding {
    Capsule,
    Shared,
    Bare,
}

impl Holding {
    /// How the groups are held when `capsules` says the right end is one capsule already (a strip that floats), and else whether each stands in a capsule of its own (`in_capsules`).
    pub(super) fn of(in_capsules: bool, capsules: bool) -> Holding {
        if capsules {
            Holding::Shared
        } else if in_capsules {
            Holding::Capsule
        } else {
            Holding::Bare
        }
    }
}
