//! The kit's rules read off what the pages build (`settings_kit_rules`, `build169_settings_kit_select` k3): a card is two to eight rows under a
//! head, and the kinds of control at rest only get fewer. The pages are built at the default settings and not drawn, so the rules do not wait
//! for a font; the table of what stands today is `LATER_CARDS`, and a card that is mended or a kind that is gone must be taken out of it.

use crate::settings_kit_rules::{self as rules, Piece};

use super::*;

/// What a page builds, as the rules read it: a heading with the line about it that follows is one head, a row is a row, and the rest
/// (a form, a list, a line that says what is wrong) stands between cards.
pub(super) fn pieces_of(items: &[Item]) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut after_heading = false;
    for item in items {
        let heading = matches!(item, Item::Heading(_));
        pieces.extend(match item {
            Item::Heading(word) => Some(Piece::Head(word.to_string())),
            Item::About(_) if after_heading => None,
            // MENDED to the new fact (b3327, found by the lane's tables on 2026-11-24): the small picture that stands right under a head, with no label of its own (the tab's marks under
            // `Icons`), is part of the head, as the line about it is: it says what the rows under it are about, and it is no form or list that stands between cards.
            Item::Block { label, .. } if after_heading && label.is_empty() => None,
            Item::Row(row) | Item::Pointer(row) => Some(Piece::Row(row.title.to_string())),
            Item::Break => Some(Piece::Break),
            // A fold of rows is a card of its own; a fold that holds only a block (the Terminal page's history file) has no rows to count.
            Item::Advanced(group) => match group.items.iter().filter(|inner| matches!(inner, Item::Row(_) | Item::Pointer(_))).count() {
                0 => Some(Piece::Other),
                rows => Some(Piece::Fold(group.id.to_string(), rows)),
            },
            Item::About(_) | Item::Block { .. } | Item::Card { .. } | Item::Trouble(_) | Item::Banner(_) => Some(Piece::Other),
            // A setting that a block draws inside its own card (b5001) lays out nothing here: it is no card and no row between cards.
            Item::Within { .. } => None,
        });
        after_heading = heading;
    }
    pieces
}

/// The pieces of the Shortcuts page without its lists of keys (b4004): the heading of each group that the table of keys writes (`keymap::table::Group`, the group of the commands that have no row
/// of their own among them) and the rows that follow it. A group is a list of every command that has a key, to scan: a command that is added to a group is one more row of its list, so it is
/// no card to count, and a group that is added to the table is a list from its first day, with no line to write for it by hand.
fn without_lists_of_keys(pieces: Vec<Piece>) -> Vec<Piece> {
    let lists: Vec<&str> = crate::keymap::table::Group::ALL.iter().map(|group| group.words()).collect();
    let mut inside = false;
    pieces
        .into_iter()
        .filter(|piece| match piece {
            Piece::Head(word) => {
                inside = lists.contains(&word.as_str());
                !inside
            }
            Piece::Row(_) => !inside,
            _ => {
                inside = false;
                true
            }
        })
        .collect()
}

/// The pages that do not depend on what is installed (`today.md` of research40, section 3).
const AT_REST: [Page; 8] =
    [Page::Appearance, Page::Notifications, Page::Shortcuts, Page::Dictation, Page::Projects, Page::Terminal, Page::Rail, Page::About];

#[gpui_kit::test]
fn every_card_of_every_page_has_a_head_and_two_to_eight_rows_outside_the_table(cx: &mut TestAppContext) {
    // The page is what a computer with no agent on it draws: the programs of this one (a `cursor-agent` that tells a plan puts the three settings of the plans on its card) are not its words.
    let _alone = crate::testkit::programs_first::alone();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let mut faults = Vec::new();
    // A line of the table for a page that is not there would never be looked at by the loop below.
    for (page, card, ..) in rules::LATER_CARDS {
        assert!(Page::ALL.iter().any(|known| format!("{known:?}") == *page), "LATER_CARDS names a page that does not exist: {page} ({card})");
    }
    for page in Page::ALL {
        let pieces = cx
            .update_window(handle, |_, window, cx| view.update(cx, |view, cx| pieces_of(&view.items(page, window, cx))))
            .expect("the window is open");
        // The groups of the Keyboard page are lists of keys, each as long as the commands that it holds, which moves with every command that is added: `More commands` is a row for each command of the
        // palette that the table of keys writes none for (`keymap/commands.rs`; b3549), and the others hold the commands that the table does write. None is a card to count (b4004: the lines
        // that the groups had in `LATER_CARDS` are out, and a group that is added to the table needs none).
        let pieces = if page == Page::Shortcuts { without_lists_of_keys(pieces) } else { pieces };
        faults.extend(rules::card_faults(&format!("{page:?}"), &pieces, rules::LATER_CARDS));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[gpui_kit::test]
fn the_kinds_of_control_at_rest_on_the_default_pages_are_what_the_table_says_and_it_only_shrinks(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    BUILT_CHOICES.with(|built| built.borrow_mut().clear());
    for page in AT_REST {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(page, window, cx))).expect("the window is open");
    }
    let choices: Vec<(String, usize, bool)> = BUILT_CHOICES.with(|built| built.borrow().clone());
    assert!(choices.len() > 10, "the pages were built: {choices:?}");
    let tracks = choices.iter().filter(|(_, words, select)| *words >= controls::SELECT_FROM && !*select).count();
    let selects = choices.iter().filter(|(_, words, select)| *words >= controls::SELECT_FROM && *select).count();
    assert!(selects > 0, "the choices of four words or more are selects: {choices:?}");
    let (kind, now) = (rules::TRACK_OF_FOUR, tracks);
    let (_, said, why) = rules::KINDS_AT_REST.iter().find(|(name, ..)| *name == kind).expect("a line of KINDS_AT_REST for each kind");
    assert!(now <= *said, "more {kind} at rest than the table says ({now}, the table says {said}): a new one is not made; {why}");
    assert!(now >= *said, "fewer {kind} at rest than the table says ({now}, the table says {said}): lower the line, the table only shrinks");
}
