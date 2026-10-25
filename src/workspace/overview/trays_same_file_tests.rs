//! Two helpers whose Worktrees changed one file (`build28_worktree_overlap`): the card of the Board and the row of the List of BOTH say
//! `Same file as NAME` where they say how long they have been at work, with the first path in the card's detail; a clash is said before a quiet
//! word; a card that asks for the person or that failed keeps its own words; the words take `warn` and the picture keeps what the state says.

use super::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::wire::{AgentState, SameFile};
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

fn same(name: &str, path: &str) -> Option<SameFile> {
    Some(SameFile { name: name.into(), path: path.into() })
}

/// A Manager (pane 1) at work with two helpers at work (2 `builder`, 3 `tester`) that share a file, one that waits for the person (4) and one that is
/// at work and shares nothing (5).
fn family_that_clashes(cx: &mut TestAppContext) -> Opened {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let manager = pane_info(1, "claude", Some(status_of(AgentState::Working, "Leading", "Lead the release", 1)));
        attach_tab(&mut ws, &manager, Some("lead"), window, cx);
        for (id, name, state) in
            [(2, "builder", AgentState::Working), (3, "tester", AgentState::Working), (4, "asker", AgentState::Waiting), (5, "writer", AgentState::Working)]
        {
            attach_tab(&mut ws, &pane_info(id, "claude", Some(status_of(state, "On it", "Do the part", 1))), Some(name), window, cx);
            ws.session.set_parent_pane(id, 1);
        }
        ws.session.set_same_file_for_test(2, same("tester", "src/x.rs"));
        ws.session.set_same_file_for_test(3, same("builder", "src/x.rs"));
        // The server may say it of a helper that waits for the person: that card keeps what it asks.
        ws.session.set_same_file_for_test(4, same("builder", "src/x.rs"));
        ws.active = 0;
        ws
    })
}

fn described(cx: &mut TestAppContext, opened: &Opened, mode: ViewMode) -> String {
    open(cx, opened, mode);
    opened.2.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

/// A `key: value` line under the card of tab `ix` in a dump.
fn line_of(dump: &str, ix: usize, key: &str) -> Option<String> {
    let at = dump.lines().position(|line| line.contains(&format!("card {ix}:"))).unwrap_or_else(|| panic!("no card {ix} in:\n{dump}"));
    dump.lines().skip(at + 1).take_while(|line| line.starts_with("      ")).find_map(|line| line.trim().strip_prefix(&format!("{key}: "))).map(str::to_string)
}

#[gpui_kit::test]
fn both_helpers_say_who_they_share_a_file_with_in_the_foot_and_the_word_and_the_detail_says_which(cx: &mut TestAppContext) {
    let opened = family_that_clashes(cx);
    for mode in [ViewMode::Board, ViewMode::List] {
        let dump = described(cx, &opened, mode);
        for (ix, other) in [(1, "tester"), (2, "builder")] {
            let word = line_of(&dump, ix, "word").unwrap();
            assert_eq!(word, format!("Same file as {other}"), "{mode:?} card {ix}:\n{dump}");
            let foot = line_of(&dump, ix, "foot").unwrap();
            assert!(foot.starts_with("play | ") && foot.ends_with(&format!("| Same file as {other}")), "{mode:?}: the picture stays the one of work: {foot}");
            assert_eq!(line_of(&dump, ix, "detail").as_deref(), Some("Both changed src/x.rs"), "{mode:?}: {dump}");
        }
        assert_eq!(line_of(&dump, 4, "word").as_deref(), Some("Working"), "{mode:?}: a helper that clashes with none says what it did:\n{dump}");
        assert!(line_of(&dump, 4, "detail").is_none(), "{mode:?}: {dump}");
    }
}

#[gpui_kit::test]
fn a_card_that_asks_for_the_person_keeps_its_own_words(cx: &mut TestAppContext) {
    let opened = family_that_clashes(cx);
    let dump = described(cx, &opened, ViewMode::Board);
    let word = line_of(&dump, 3, "word").unwrap();
    assert!(!word.contains("Same file"), "a card that asks says what it asks, not a file: {word}\n{dump}");
    assert!(line_of(&dump, 3, "foot").is_some_and(|foot| !foot.contains("Same file")), "{dump}");
    assert!(line_of(&dump, 3, "ink").is_some_and(|ink| ink.starts_with("asks #")), "{dump}");
}

#[gpui_kit::test]
fn a_clash_is_said_before_a_quiet_word_and_the_quiet_word_comes_back_when_the_clash_is_gone(cx: &mut TestAppContext) {
    let opened = family_that_clashes(cx);
    opened.2.update(cx, |ws, _| ws.session.set_quiet_for_test(2, Some(17)));
    let dump = described(cx, &opened, ViewMode::Board);
    assert_eq!(line_of(&dump, 1, "word").as_deref(), Some("Same file as tester"), "{dump}");
    assert!(!dump.contains("Quiet"), "{dump}");
    opened.2.update(cx, |ws, _| ws.session.set_same_file_for_test(2, None));
    let dump = described(cx, &opened, ViewMode::Board);
    assert_eq!(line_of(&dump, 1, "word").as_deref(), Some("Quiet 17 min"), "{dump}");
    assert!(line_of(&dump, 1, "detail").is_none());
    assert_eq!(line_of(&dump, 2, "word").as_deref(), Some("Same file as builder"), "the other card still says it until the server says it is gone");
}

#[gpui_kit::test]
fn the_words_take_the_ink_of_a_state_word_and_the_picture_keeps_the_state(cx: &mut TestAppContext) {
    let opened = family_that_clashes(cx);
    let dump = described(cx, &opened, ViewMode::Board);
    assert!(line_of(&dump, 1, "ink").is_some_and(|ink| ink.starts_with("hush #")), "{dump}");
    assert!(line_of(&dump, 4, "ink").is_some_and(|ink| ink.starts_with("quiet #")), "{dump}");
    assert!(line_of(&dump, 1, "foot").is_some_and(|foot| foot.starts_with("play | ")));
}

#[gpui_kit::test]
fn a_helper_that_is_put_back_has_no_word_and_no_detail(cx: &mut TestAppContext) {
    let opened = family_that_clashes(cx);
    opened.2.update(cx, |ws, _| {
        ws.session.set_same_file_for_test(2, None);
        ws.session.set_same_file_for_test(3, None);
        ws.session.set_same_file_for_test(4, None);
    });
    let dump = described(cx, &opened, ViewMode::Board);
    assert!(!dump.contains("Same file") && !dump.contains("Both changed"), "{dump}");
    assert_eq!(line_of(&dump, 1, "word").as_deref(), Some("Working"));
}

#[test]
fn the_words_cut_a_long_or_odd_name_and_path_at_a_whole_grapheme() {
    let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
    assert_eq!(super::steps::same_file_words("tester"), "Same file as tester");
    assert_eq!(super::steps::same_file_words(" te\nster "), "Same file as te ster");
    let long = super::steps::same_file_words(&family.repeat(10));
    let body = long.strip_prefix("Same file as ").unwrap().strip_suffix('\u{2026}').expect("cut with an ellipsis");
    assert_eq!(body.matches('\u{1F468}').count(), body.matches('\u{1F466}').count(), "no family cut through: {long}");
    assert_eq!(super::steps::same_file_detail("src/x.rs"), "Both changed src/x.rs");
    let deep = super::steps::same_file_detail(&format!("{}/{family}/f.rs", "d".repeat(100)));
    assert!(deep.starts_with("Both changed \u{2026}") && deep.ends_with("/f.rs"), "{deep}");
    assert_eq!(super::steps::same_file_detail("a\nb.rs"), "Both changed a?b.rs");
}
