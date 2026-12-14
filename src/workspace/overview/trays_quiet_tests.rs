//! A helper that has shown nothing for 15 minutes (`build27_helper_quiet`): the card of the Board says `Quiet 15 min` where
//! it says how long it has been at work, a kid of a family says it in place of `Working`, and the words take the amber of text while the
//! picture keeps what the state says. Nothing else says it. The windows are of GPUI's test platform with plain panes (no program starts).

use super::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

/// A Manager (pane 1) at work with two helpers at work (2 and 3) and one that finished (4). The server says that 2 has shown nothing for 17 minutes.
fn family_with_a_quiet_helper(cx: &mut TestAppContext) -> Opened {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let manager = pane_info(1, "claude", Some(status_of(AgentState::Working, "Leading", "Lead the release", 1)));
        attach_tab(&mut ws, &manager, Some("lead"), window, cx);
        for (id, name, state) in [(2, "builder", AgentState::Working), (3, "tester", AgentState::Working), (4, "writer", AgentState::Done)] {
            attach_tab(&mut ws, &pane_info(id, "claude", Some(status_of(state, "On it", "Do the part", 1))), Some(name), window, cx);
            ws.session.set_parent_pane(id, 1);
        }
        ws.session.set_quiet_for_test(2, Some(17));
        // The server says it of a helper that finished too (it may be told late): a card that is not at work never says it.
        ws.session.set_quiet_for_test(4, Some(40));
        ws.active = 0;
        ws
    })
}

fn described(cx: &mut TestAppContext, opened: &Opened) -> String {
    open(cx, opened);
    opened.2.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

/// A `key: value` line under the card of tab `ix` in a dump.
fn line_of(dump: &str, ix: usize, key: &str) -> String {
    let at = dump.lines().position(|line| line.contains(&format!("card {ix}:"))).unwrap_or_else(|| panic!("no card {ix} in:\n{dump}"));
    dump.lines()
        .skip(at + 1)
        .take_while(|line| line.starts_with("      "))
        .find_map(|line| line.trim().strip_prefix(&format!("{key}: ")))
        .unwrap_or_else(|| panic!("no {key} for card {ix} in:\n{dump}"))
        .to_string()
}

#[gpui_kit::test]
fn a_quiet_helper_says_quiet_for_its_minutes_in_its_foot_and_its_word_and_the_others_say_what_they_did(cx: &mut TestAppContext) {
    let opened = family_with_a_quiet_helper(cx);
    let dump = described(cx, &opened);
    assert_eq!(line_of(&dump, 1, "word"), "Quiet 17 min", "a kid says it in place of `Working`:\n{dump}");
    assert!(line_of(&dump, 1, "foot").ends_with("| Quiet 17 min"), "{dump}");
    assert!(line_of(&dump, 1, "foot").starts_with("work | "), "the picture stays the one of work");
    assert_eq!(line_of(&dump, 2, "word"), "Working", "a helper that has printed lately says what it said:\n{dump}");
    assert!(line_of(&dump, 2, "foot").starts_with("work | Working for"), "{dump}");
    assert_eq!(line_of(&dump, 3, "word"), "Done", "a helper that finished is not quiet, whatever a late word says:\n{dump}");
    assert!(!line_of(&dump, 3, "foot").contains("Quiet"), "{dump}");
}

#[gpui_kit::test]
fn the_words_of_a_quiet_helper_take_the_ink_of_a_state_word_and_the_others_do_not(cx: &mut TestAppContext) {
    let opened = family_with_a_quiet_helper(cx);
    let dump = described(cx, &opened);
    let ink = |ix| line_of(&dump, ix, "ink");
    assert!(ink(1).starts_with("hush #"), "{dump}");
    assert!(ink(2).starts_with("quiet #"), "{dump}");
    assert_ne!(ink(1), ink(2));
    opened.2.update(cx, |ws, _| {
        let theme = ws.theme;
        // The amber of text (`warn`), not the dot's `waiting`: look_rules refuses the dot tokens to a word.
        assert_eq!(FootInk::Hush.colour(&theme), theme.warn);
        assert_ne!(FootInk::Hush.colour(&theme), theme.waiting);
    });
}

#[gpui_kit::test]
fn a_helper_that_prints_again_has_no_word_and_a_server_that_never_said_it_has_none(cx: &mut TestAppContext) {
    let opened = family_with_a_quiet_helper(cx);
    opened.2.update(cx, |ws, _| ws.session.set_quiet_for_test(2, None));
    let dump = described(cx, &opened);
    assert_eq!(line_of(&dump, 1, "word"), "Working", "the word is gone with the spell:\n{dump}");
    assert!(!dump.contains("Quiet"), "{dump}");
}

#[test]
fn the_words_say_the_minutes_and_none_for_a_limit_a_script_shortened() {
    assert_eq!(crate::family::quiet_words(15), "Quiet 15 min");
    assert_eq!(crate::family::quiet_words(125), "Quiet 125 min");
    assert_eq!(crate::family::quiet_words(0), "Quiet");
}

/// One silence is told one way: the card of the Board says it in the words that the roster's row has for it (`family::Event::Quiet`, its side of this is `family/quiet_tests.rs`'s), for a
/// minute, a quarter of an hour, the last minute before an hour and the hour, in English and in Russian.
#[gpui_kit::test]
fn the_card_of_the_board_tells_a_silence_as_the_roster_does_in_english_and_in_russian(cx: &mut TestAppContext) {
    use crate::family::Event;
    use crate::i18n::Lang;
    use crate::testkit::i18n::forced;
    let opened = family_with_a_quiet_helper(cx);
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = forced::speak(lang);
        for minutes in [1_u64, 15, 59, 60] {
            opened.2.update(cx, |ws, _| ws.session.set_quiet_for_test(2, Some(minutes)));
            let dump = described(cx, &opened);
            let roster = Event::Quiet(minutes * 60, None).words();
            assert_eq!(line_of(&dump, 1, "word"), roster, "{lang:?}, {minutes} min: the word of the card:\n{dump}");
            assert!(line_of(&dump, 1, "foot").ends_with(&format!("| {roster}")), "{lang:?}, {minutes} min: the foot of the card:\n{dump}");
        }
    }
}
