//! The tile behind the icon of a page in the list of the Settings (his A1119: Rex Beta draws the icon of a page as a picture in colour, where ours was one line glyph in the ink of the row's words).
//!
//! The hue belongs to the group the page is listed in (`Page::group`), so the groups read at a glance, and it is a slot of the scheme's own palette (`Theme::term.ansi`, the slots the focus line of a
//! pane takes too), never a colour of Cursio's own: the tile is the hue at a low fill and the glyph on it is the hue itself, so a light scheme and a dark one read the same way. The pages that say
//! what this Cursio is (About and Diagnostics) have no hue and keep the glyph alone in the ink of their words.

use super::*;
use crate::theme::to_hsla;
use crate::design::{Form, Shaped};

/// How big the tile is: the glyph and two points of air at each side of it.
const TILE: f32 = controls::ICON_SMALL + 8.0;

/// How much of the hue the tile is filled with.
const TINT: f32 = 0.18;

/// How much of a tile is left for a page that a search found nothing in: the faintest page is the faintest tile.
const FAINT: f32 = 0.45;

impl Page {
    /// The slot of the scheme's palette that the page's group is drawn in (1 red, 2 green, 3 yellow, 4 blue, 5 magenta, 6 cyan): none for the pages that name this Cursio.
    fn hue_slot(self) -> Option<usize> {
        match self {
            Page::General | Page::Appearance | Page::Notifications | Page::Shortcuts | Page::Dictation => Some(4),
            Page::Projects | Page::Terminal => Some(2),
            Page::Agents | Page::Rail | Page::Customize | Page::Subscriptions | Page::Accounts => Some(5),
            Page::Tools | Page::Computers | Page::PcSetup | Page::Permissions => Some(6),
            Page::Schedules | Page::Plugins | Page::Places => Some(3),
            Page::About | Page::Diagnostics => None,
        }
    }
}

impl SettingsView {
    /// The icon of a page in the list: its glyph on the tile of its group's hue, or the glyph alone in `ink` for a page that has no hue. `faint` is a page that a search found nothing in.
    pub(super) fn page_icon(&self, page: Page, ink: Hsla, faint: bool) -> AnyElement {
        let theme = self.theme;
        let frame = div().w(px(TILE)).h(px(TILE)).flex_none().flex().items_center().justify_center();
        let Some(slot) = page.hue_slot() else {
            return frame.child(glyph(page.icon(), controls::ICON, ink)).into_any_element();
        };
        let hue = to_hsla(theme.term.ansi[slot]);
        frame
            .shaped(Form::of_side(TILE))
            .bg(Hsla { a: TINT, ..hue })
            .when(faint, |tile| tile.opacity(FAINT))
            .child(glyph(page.icon(), controls::ICON_SMALL, hue))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pages_of_a_group_share_one_hue_and_no_two_groups_share_one() {
        let mut by_group: Vec<(&str, Option<usize>)> = Vec::new();
        for page in Page::ALL {
            let slot = page.hue_slot();
            match by_group.iter().find(|(group, _)| *group == page.group()) {
                Some((_, known)) => assert_eq!(*known, slot, "{page:?} is in the group {} and has another hue than its group's", page.group()),
                None => by_group.push((page.group(), slot)),
            }
        }
        let hues: Vec<usize> = by_group.iter().filter_map(|(_, slot)| *slot).collect();
        for (at, hue) in hues.iter().enumerate() {
            assert!(!hues[..at].contains(hue), "two groups have the slot {hue}: {by_group:?}");
        }
    }

    #[test]
    fn a_hue_is_one_of_the_six_colours_of_the_palette_and_the_pages_about_this_cursio_have_none() {
        for page in Page::ALL {
            match page.hue_slot() {
                Some(slot) => assert!((1..=6).contains(&slot), "{page:?}: slot {slot} is not one of the six hues of the palette"),
                None => assert!(matches!(page, Page::About | Page::Diagnostics), "{page:?} has no hue but is not one of the pages about this Cursio"),
            }
        }
    }
}
