//! The words on a tab (b3317). Rex Beta's tab item can say, beside its title, how the program in it stands: a capsule with the state in a word (its corner 7 points, its words 10.5 points) that is not
//! there when the item has no room, and a second capsule with the program's own line, which swaps to a new line over 0.35 s. Ours marked only (the dot, the ring, the dotted loader), and a person who
//! wanted to know what a tab at work does rested on it for its card. This is the first capsule, after the title and before the x: the word of how the tab stands, in the colour of that state. The second
//! has no room on a tab, which is at most 200 points wide and holds its marks, its title and the x: the program's line is said in the place of the title for five seconds when the agent asks
//! (`tab_announce.rs`). It is the second thing the switch `tab_words` turns on, and it is on at first in a person's own window. A pinned tab is its mark and nothing else, a tab that is being renamed has the field, and a tab
//! that says a line has no capsule while it does.

use super::*;
use crate::design;
use crate::design::motion::ms;

/// How long a new word takes to swap in.
pub(super) const SWAP: Duration = ms(350);
/// The least width, in design points, of a tab that the strip gave a width (a cell, or the width of a strip that fills) for the capsule to have room beside a title that can be read: its marks and its
/// x take about 60 of the width, the capsule about 63, so a title keeps about 60.
const CAPSULE_FROM: f32 = 180.0;
/// A tab that hugs its words is as wide as they need, to the most that a tab is (`tabs::FILL_MOST`, 200): with the capsule it has what is left of that when its marks and its x (about 60) and the
/// capsule (about 63) are taken, in points. That is room for about twelve letters of the title's type, and it is the width that is read and not the count: a title of wide letters (CJK, an emoji)
/// has fewer in it and one of narrow letters has more.
const TITLE_ROOM: f32 = crate::tabs::FILL_MOST - 60.0 - 63.0;
/// How high the capsule is, how big its words are (Rex Beta's state capsule: 10.5 points in a pill whose corner is 7) and how much room it leaves at their sides.
const HEIGHT: f32 = 14.0;
const SIZE: f32 = 10.5;
const SIDE: f32 = 6.0;
/// How much of the state's colour is behind the words.
const FILL: f32 = 0.16;

/// Whether a tab has room for the capsule beside its title, from the width the strip gave it (none is a tab that hugs its words) and how wide its title is as it is set (`title_width`).
pub(super) fn has_room(cell: Option<f32>, title: f32) -> bool {
    match cell {
        Some(width) => width >= CAPSULE_FROM,
        None => title <= TITLE_ROOM,
    }
}

/// How wide the title of a tab is as the strip sets it, in points of the design: the name at the size and in the weight of the titles of the strip and, after a gap, the folder in the plain weight
/// (`tab_title::title`). The room for the capsule is read from this and not from a count of letters.
pub(super) fn title_width(window: &Window, name: &str, folder: Option<&str>) -> f32 {
    let part = |text: &str, weight: gpui_kit::FontWeight| -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let mut run = window.text_style().to_run(text.len());
        run.font.weight = weight;
        let line = window.text_system().shape_line(SharedString::from(text.to_string()), crate::scale::px(super::tab_title::SIZE), &[run], None);
        crate::scale::design(f32::from(line.width))
    };
    part(name, gpui_kit::FontWeight::MEDIUM) + folder.map_or(0.0, |folder| super::tab_title::GAP + part(folder, gpui_kit::FontWeight::NORMAL))
}

/// The word of how a tab stands: `Needs you`, `Failed`, `Limit`, `Done` for what finished and was not looked at, `Working`.
pub(super) fn state_word(status: mark::Status) -> &'static str {
    match status {
        mark::Status::Needs => tr!("Needs you"),
        mark::Status::Failed => tr!("Failed"),
        mark::Status::Limit => tr!("Limit"),
        mark::Status::Unseen => tr!("Done"),
        mark::Status::Working => tr!("Working"),
    }
}

/// What the capsule of a tab says: how the tab stands, which is the colour of the capsule, and the word for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Capsule {
    pub status: mark::Status,
    pub text: &'static str,
}

impl Workspace {
    /// What the capsule on the chip of tab `tab` says, when the switch is on, the tab has something to say (`status` is the mark that most wants a look) and `room` is true. A pinned tab says nothing.
    pub(super) fn tab_capsule(&self, tab: &Tab, status: Option<mark::Status>, room: bool) -> Option<Capsule> {
        if !self.config.tab_words() || tab.pinned || !room {
            return None;
        }
        let status = status?;
        Some(Capsule { status, text: state_word(status) })
    }

    /// For a test: what the capsule of the tab at `ix` says on a chip of the width `cell` whose title is `title` points wide, worked out from the panes as the strip works it out.
    #[cfg(test)]
    pub(super) fn tab_capsule_now(&self, ix: usize, cell: Option<f32>, title: f32, cx: &gpui_kit::App) -> Option<Capsule> {
        let tab = self.tabs.get(ix)?;
        let leaves = self.float.panes(tab);
        let badges = self.badges_told_by_program(&leaves, &self.agents(cx), cx);
        let status = mark::Status::most_pressing(badges.iter().map(|badge| badge.status()));
        self.tab_capsule(tab, status, has_room(cell, title))
    }
}

/// The capsule: the word in the state's colour on a fill of that colour, a pill. A new word comes in over `SWAP` where motion is wanted; the capsule is `tab-words-IX` for a script.
pub(super) fn capsule_of(capsule: &Capsule, ix: usize, tab: u64, theme: Theme) -> gpui_kit::AnyElement {
    let corner = px(design::capsule_corner(HEIGHT));
    let pill = div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(HEIGHT))
        .px(px(SIDE))
        .whitespace_nowrap()
        .rounded(corner)
        .bg(capsule.status.colour(theme).opacity(FILL))
        .text_size(px(SIZE))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(capsule.status.word_colour(theme))
        .child(SharedString::from(capsule.text));
    let pill = probe::named(pill, move || format!("tab-words-{ix}"));
    if !widgets::moves() {
        return pill.into_any_element();
    }
    let said = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (tab, capsule.text).hash(&mut hasher);
        hasher.finish()
    };
    pill.with_animation(("tab-words-swap", said), Animation::new(SWAP), |pill, done| pill.opacity(widgets::settle(done))).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Mended to the new fact (b3918): the room of a tab that hugs its title is the width of the title as it is set (points), and no longer how many letters it has.
    #[test]
    fn a_tab_that_hugs_its_words_has_room_by_the_width_of_its_title_and_one_of_a_width_has_room_by_the_width() {
        assert!(has_room(None, TITLE_ROOM / 2.0), "a short title leaves room for the word");
        assert!(has_room(None, TITLE_ROOM), "up to the most");
        assert!(!has_room(None, TITLE_ROOM + 0.5), "a title that would be squeezed out has its mark and nothing else");
        assert!(!has_room(Some(CAPSULE_FROM - 0.5), 1.0), "a narrow tab has its mark, whatever its title");
        assert!(has_room(Some(CAPSULE_FROM), 4.0 * TITLE_ROOM), "a tab of a width keeps its title cut and faded, as it does without the capsule");
        assert!(has_room(Some(crate::tabs::FILL_MOST), TITLE_ROOM / 2.0), "a tab is at most as wide as it is, so a chip of the most has room");
    }

    #[test]
    fn every_mark_that_a_tab_can_wear_has_a_word_that_is_not_the_word_of_another() {
        let all = [mark::Status::Needs, mark::Status::Failed, mark::Status::Limit, mark::Status::Unseen, mark::Status::Working];
        let mut words: Vec<&str> = all.iter().map(|status| state_word(*status)).collect();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), all.len(), "five marks, five words");
        assert!(words.iter().all(|word| !word.is_empty()));
    }

    #[test]
    fn the_word_of_a_mark_is_the_word_the_rail_says_for_the_state_it_stands_for_and_a_limit_is_not_a_failure() {
        let rail = [
            (mark::Status::Needs, AgentState::Waiting),
            (mark::Status::Failed, AgentState::Error),
            (mark::Status::Unseen, AgentState::Done),
            (mark::Status::Working, AgentState::Working),
        ];
        for (status, state) in rail {
            assert_eq!(state_word(status), crate::activity::state_word(Some(state)), "{status:?}: the tab says it with the rail's word");
        }
        assert_ne!(state_word(mark::Status::Limit), state_word(mark::Status::Failed), "a limit has a word of its own: it ends by itself, and nothing is broken");
    }
}
