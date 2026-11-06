//! A Manager's family on the Board and in the List (`build4_orch_small`): on the Board the family stays whole in the tray of the member that
//! most wants the person, each card of it says how it stands itself, and the number on the head of that tray is one that can be checked against
//! the cards under it (`2 of 4`); in the List each row of the family stands under the heading of its own state, a child with `under <Manager>`
//! beside its name. The pure parts are tested on plain tabs, the rest in windows of GPUI's test platform whose panes say how they stand (no
//! program starts).

use super::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::activity::Stand::{self, *};
use crate::rail::Look;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use Column::*;
use gpui_kit::TestAppContext;

fn laid(tabs: &[(Column, Stand, Option<usize>)]) -> Laid {
    let placed: Vec<Placed> = tabs.iter().map(|&(column, stand, head)| Placed { column, plain: column, stand, head, shell: false }).collect();
    lay_out(&placed)
}

/// A tab that is only unread: it rang or ended while nobody looked, so it is in the first tray, and what it does itself is `plain`.
fn unread(plain: Column, head: Option<usize>) -> Placed {
    Placed { column: NeedsInput, plain, stand: Unread, head, shell: false }
}

fn tab(column: Column, stand: Stand, head: Option<usize>) -> Placed {
    Placed { column, plain: column, stand, head, shell: false }
}

/// The family of the task: tab 0 is the Manager at work, 1 asks, 2 failed, 3 finished and was seen.
fn four() -> Laid {
    laid(&[(Working, Running, None), (NeedsInput, NeedsYou, Some(0)), (NeedsInput, Failed, Some(0)), (IdleDone, Done, Some(0))])
}

#[test]
fn a_family_with_a_child_in_every_state_stays_whole_in_the_tray_of_what_wants_the_person() {
    let family = four();
    assert_eq!(
        family.by_col,
        [vec![0, 1, 2, 3], vec![], vec![], vec![]],
        "the Manager, then the child that asks, the one that failed and the one that finished: one family in one tray, the other three empty"
    );
    assert_eq!(family.kids[0], [1, 2, 3]);
    assert_eq!(family.own, [Working, NeedsInput, NeedsInput, IdleDone], "each card keeps its own state, which its word says");
    // No tray is filled with a card that is not in the family, and none of the four holds a card twice.
    let mut all: Vec<usize> = family.by_col.iter().flatten().copied().collect();
    all.sort();
    assert_eq!(all, [0, 1, 2, 3]);
}

#[test]
fn a_family_is_never_split_over_the_trays_whatever_state_each_of_its_cards_is_in() {
    let states = [(NeedsInput, NeedsYou), (NeedsInput, Failed), (NeedsInput, Unread), (Working, Running), (ReviewReady, Done), (IdleDone, Done)];
    for &head in &states {
        for &first in &states {
            for &second in &states {
                let family = laid(&[(head.0, head.1, None), (first.0, first.1, Some(0)), (second.0, second.1, Some(0))]);
                let used: Vec<usize> = (0..4).filter(|&slot| !family.by_col[slot].is_empty()).collect();
                assert_eq!(used.len(), 1, "{head:?} with {first:?} and {second:?} lies in {used:?}");
                let slot = used[0];
                assert_eq!(family.by_col[slot].len(), 3);
                // The tray is that of the member that most wants the person, and the number on its head is one that is there to be counted.
                let most = [head, first, second].iter().map(|state| Column::ALL.iter().position(|&one| one == state.0).unwrap()).min().unwrap();
                assert_eq!(slot, most, "{head:?} with {first:?} and {second:?}");
                assert!(family.head(slot) >= 1 && family.head(slot) <= 3, "{head:?} with {first:?} and {second:?}: {}", family.head(slot));
            }
        }
    }
}

#[test]
fn the_number_on_the_head_is_the_cards_that_call_for_the_person_and_the_head_says_of_how_many() {
    let family = four();
    assert_eq!((family.head(0), family.by_col[0].len()), (2, 4), "two cards call for the person and the family has four");
    assert_eq!(Alerts::of(&family).asking, 2, "the bar and the button say the same two");
    assert_eq!(head_count(2, 4), "2 of 4");
    assert_eq!(head_as_drawn(NeedsInput, 2, 4), "Needs you 2 of 4");
    // The other three trays have nothing and say what they always said.
    for slot in 1..4 {
        assert_eq!((family.head(slot), family.by_col[slot].len()), (0, 0));
        assert_eq!(head_as_drawn(Column::ALL[slot], 0, 0), format!("{} 0", Column::ALL[slot].label()));
    }
}

#[test]
fn a_head_whose_cards_all_call_says_only_the_number_as_it_always_did() {
    let plain = laid(&[(NeedsInput, NeedsYou, None), (NeedsInput, Failed, None), (Working, Running, None)]);
    assert_eq!(head_as_drawn(NeedsInput, plain.head(0), plain.by_col[0].len()), "Needs you 2");
    // MENDED to the new fact (build157, item 8): the head of the lane of an agent that works says Working.
    assert_eq!(head_as_drawn(Working, plain.head(1), plain.by_col[1].len()), "Working 1");
    assert_eq!(head_count(0, 0), "0");
    assert_eq!(head_count(14, 14), "14");
    // A family whose members all call has no card that is only there with the others: still the number alone.
    let calling = laid(&[(NeedsInput, NeedsYou, None), (NeedsInput, Failed, Some(0)), (NeedsInput, NeedsYou, Some(0))]);
    assert_eq!((calling.head(0), calling.by_col[0].len()), (3, 3));
    assert_eq!(head_as_drawn(NeedsInput, calling.head(0), calling.by_col[0].len()), "Needs you 3");
}

#[test]
fn the_head_never_says_a_number_that_is_more_than_the_cards_or_a_second_number_that_is_not_more_than_the_first() {
    for number in 0..=12 {
        for cards in number..=14 {
            let words = head_count(number, cards);
            assert_eq!(words.contains(" of "), cards > number, "{number} of {cards}: {words:?}");
            assert!(words.starts_with(&number.to_string()), "{words:?}");
            assert!(words.chars().all(|letter| letter.is_ascii_digit() || letter == ' ' || letter == 'o' || letter == 'f'), "only digits and `of`: {words:?}");
        }
    }
}

#[test]
fn the_word_of_a_card_of_a_family_is_one_of_the_five_words_of_every_list_of_agents() {
    // What the panes of the tab make of it (what asks, failed or works) is the word, whatever the front pane's agent says besides.
    assert_eq!(steps::state_word(Some(Look::Waiting), None), "Needs you");
    assert_eq!(steps::state_word(Some(Look::Error), Some(Look::Done)), "Failed");
    assert_eq!(steps::state_word(Some(Look::Working), Some(Look::Idle)), "Working");
    // Where none of those is so it is how the agent of the front pane stands: it finished, or it has said nothing.
    assert_eq!(steps::state_word(None, Some(Look::Done)), "Done");
    assert_eq!(steps::state_word(None, Some(Look::Idle)), "Idle");
    // A tab that has no agent at all (a shell) is idle, and its word is not empty.
    assert_eq!(steps::state_word(None, None), "Idle");
    // They are the words that the rail, the Sessions panel and the tabs use.
    for look in [Look::Waiting, Look::Error, Look::Working, Look::Done, Look::Idle] {
        assert_eq!(steps::state_word(Some(look), None), look.word());
    }
}

// ---- the List: each row under its own state -----------------------------------------------------------------------------------------

#[test]
fn the_list_puts_each_row_of_a_family_under_its_own_state_and_the_board_does_not() {
    // The Manager at work, one that asks, one that failed and one that finished and was not looked at (it is in the first tray with the family).
    let family = lay_out(&[tab(Working, Running, None), tab(NeedsInput, NeedsYou, Some(0)), tab(NeedsInput, Failed, Some(0)), unread(IdleDone, Some(0))]);
    assert_eq!(family.by_col, [vec![0, 1, 2, 3], vec![], vec![], vec![]], "the Board keeps the family in one tray");
    assert_eq!(
        family.by_state,
        [vec![1, 2], vec![0], vec![], vec![3]],
        "the List: what asks and what failed under Needs you, the Manager at work under Running, the one that finished under Done"
    );
    // The same when the one that finished was seen: it is in its own tray already.
    let seen = four();
    assert_eq!(seen.by_state, [vec![1, 2], vec![0], vec![], vec![3]]);
    // A Manager that rang while nobody looked is in the first tray too, and it is still at work: its row is under Running, where its word says it is.
    let rung = lay_out(&[unread(Working, None), tab(NeedsInput, NeedsYou, Some(0)), tab(NeedsInput, Failed, Some(0)), unread(ReviewReady, Some(0))]);
    assert_eq!(rung.by_state, [vec![1, 2], vec![0], vec![3], vec![]], "a child that finished in a folder with changes is for review");
    // Each row is counted as the heading says it: the number is the rows under it.
    assert_eq!((0..4).map(|slot| seen.list_head(slot)).collect::<Vec<_>>(), [2, 1, 0, 1]);
    assert_eq!(head_as_drawn(NeedsInput, seen.list_head(0), seen.by_state[0].len()), "Needs you 2");
}

#[test]
fn a_tab_alone_that_is_unread_stands_under_the_first_heading_in_the_list_as_it_does_on_the_board() {
    let alone = lay_out(&[unread(IdleDone, None), tab(IdleDone, Done, None), tab(Working, Running, None)]);
    assert_eq!(alone.by_state, alone.by_col, "no family: the List and the Board lie alike");
    assert_eq!(alone.by_state, [vec![0], vec![2], vec![], vec![1]]);
    // A family whose members do not ask or fail has each of its rows where the Board would put the card of a tab alone.
    let quiet = laid(&[(Working, Running, None), (IdleDone, Done, Some(0)), (Working, Running, Some(0))]);
    assert_eq!(quiet.by_state, [vec![], vec![0, 2], vec![], vec![1]], "a family's rows stand together where they share a state");
}

#[test]
fn every_tab_is_one_row_of_the_list_and_the_first_heading_holds_only_what_calls_for_the_person() {
    // Column, stand and what the tab does itself: asks, failed, unread (of a tab that works, one for review, one that rests), works, review, done.
    let states = [
        (NeedsInput, NeedsYou, NeedsInput),
        (NeedsInput, Failed, NeedsInput),
        (NeedsInput, Unread, Working),
        (NeedsInput, Unread, ReviewReady),
        (NeedsInput, Unread, IdleDone),
        (Working, Running, Working),
        (ReviewReady, Done, ReviewReady),
        (IdleDone, Done, IdleDone),
    ];
    for &head in &states {
        for &first in &states {
            for &second in &states {
                let placed: Vec<Placed> = [(head, None), (first, Some(0)), (second, Some(0))]
                    .iter()
                    .map(|&((column, stand, plain), head)| Placed { column, plain, stand, head, shell: false })
                    .collect();
                let family = lay_out(&placed);
                let mut rows: Vec<usize> = family.by_state.iter().flatten().copied().collect();
                rows.sort();
                assert_eq!(rows, [0, 1, 2], "{placed:?}: each tab is one row");
                for slot in 0..4 {
                    assert_eq!(family.list_head(slot), family.by_state[slot].len());
                }
                assert!(
                    family.by_state[0].iter().all(|&ix| family.calls[ix]),
                    "{placed:?}: a row under Needs you is one that calls for the person, so the number on the heading is its rows"
                );
                // What does not call is under what it does itself, and what calls is under the first heading.
                for (ix, one) in placed.iter().enumerate() {
                    let want = if family.calls[ix] { 0 } else { Column::ALL.iter().position(|&column| column == one.plain).unwrap() };
                    assert!(family.by_state[want].contains(&ix), "{placed:?}: tab {ix} is under heading {want}");
                }
                // The Board is as it was: all three in the one tray of the member that most wants the person.
                assert_eq!(family.by_col.iter().filter(|tray| !tray.is_empty()).count(), 1, "{placed:?}");
            }
        }
    }
}

#[test]
fn the_keys_of_the_list_go_through_its_rows_in_the_order_they_are_drawn() {
    let family = four();
    // Drawn: Needs you 1, 2, then Working 0, then Done 3. The Board's order would have been 0, 1, 2, 3.
    let mut at = 1;
    let mut walked = vec![at];
    for _ in 0..3 {
        at = step_list(&family.by_state, at, Way::Down);
        walked.push(at);
    }
    assert_eq!(walked, [1, 2, 0, 3]);
    assert_eq!(step_list(&family.by_state, 3, Way::Down), 1, "past the last row it is the first");
    assert_eq!(step_list(&family.by_state, 1, Way::Up), 3);
}

// ---- the Board, in a window ---------------------------------------------------------------------------------------------------------

/// A window of the family of the task: the Manager at work in the first tab and the three tabs of the panes that it began, one that asks, one that
/// failed and one that finished. The first tab is the one in front, so that what finished behind it has not been looked at.
fn family_window(cx: &mut TestAppContext) -> Opened {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let manager = pane_info(1, "claude", Some(status_of(AgentState::Working, "Leading the release", "Lead the release, start the others", 1)));
        attach_tab(&mut ws, &manager, Some("claude"), window, cx);
        let kids = [
            (2, "reviewer", AgentState::Waiting, "Run the tests before I merge?"),
            (3, "fixer", AgentState::Error, "Build failed: missing semicolon in settings.rs"),
            (4, "builder", AgentState::Done, "Settings page written"),
        ];
        for (id, name, state, said) in kids {
            let info = pane_info(id, "claude", Some(status_of(state, said, said, 1)));
            attach_tab(&mut ws, &info, Some(name), window, cx);
            ws.session.set_parent_pane(id, 1);
        }
        ws.active = 0;
        ws
    })
}

/// What the overview says of itself, as a script reads it.
fn described(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> String {
    workspace.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

/// The line `      word: ...` of each card of the dump, in the order of the tabs.
fn words_of(dump: &str) -> Vec<String> {
    dump.lines().filter_map(|line| line.trim_start().strip_prefix("word: ")).map(str::to_string).collect()
}

#[gpui_kit::test]
fn the_board_keeps_the_family_in_one_tray_and_each_card_of_it_says_how_it_stands(cx: &mut TestAppContext) {
    let opened = family_window(cx);
    open(cx, &opened, ViewMode::Board);
    let dump = described(cx, &opened);
    // The lanes: the family whole in the first, in its order (the head, then what asks, what failed, what finished), and the other two bare
    // (three lanes, build6_board_lanes: Review is no lane).
    // MENDED to the new fact (build157, item 8): the lane is Working, here and in the pin of the heads below.
    assert!(dump.contains("overview trays: Needs you [0, 1, 2, 3] | Working [] | Done []"), "{dump}");
    // The head says how many of the four cards call for the person: the cards that ask or failed, and not the Manager at work or the child that finished.
    assert!(dump.contains("overview heads: Needs you 2 of 4 | Working 0 | Done 0"), "{dump}");
    assert!(dump.contains("overview hint: 2 tabs need you (badge 2)"), "the bar still says the two: {dump}");
    // Each card of the family says how it stands itself, in the words of every list of agents.
    assert_eq!(words_of(&dump), ["Working", "Needs you", "Failed", "Done"], "{dump}");
}

#[gpui_kit::test]
fn the_pill_of_the_head_is_drawn_wide_enough_for_of_four_and_a_plain_number_is_still_a_dot(cx: &mut TestAppContext) {
    let family = family_window(cx);
    open(cx, &family, ViewMode::Board);
    let wide = popover_kit::spots(cx, family.1, "overview-")["overview-count-needs-input"];
    // One window at a time: the lock of the test platform is let go before the next is opened.
    drop(family);
    // A card that stands alone in its tray has a plain number in a round pill, which is what the head has always been.
    let alone = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let asking = pane_info(1, "claude", Some(status_of(AgentState::Waiting, "Run the tests?", "Run the tests", 1)));
        attach_tab(&mut ws, &asking, Some("alone"), window, cx);
        ws.active = 0;
        ws
    });
    open(cx, &alone, ViewMode::Board);
    let dot = popover_kit::spots(cx, alone.1, "overview-")["overview-count-needs-input"];
    assert!((dot[2] - CHIP_H).abs() < 0.5, "a single digit is a round pill, {} wide", dot[2]);
    assert!(wide[2] > 1.5 * CHIP_H, "`2 of 4` is drawn in a pill of {} points, not in a dot that cuts it", wide[2]);
    assert!((wide[3] - CHIP_H).abs() < 0.5, "and it is as high as the dot, {}", wide[3]);
}

// ---- the List, in a window ----------------------------------------------------------------------------------------------------------

/// The line `      under: ...` of each row of the dump that has one, with the number of the card above it.
fn unders_of(dump: &str) -> Vec<(usize, String)> {
    let mut card = None;
    let mut found = Vec::new();
    for line in dump.lines() {
        if let Some(rest) = line.trim_start_matches([' ', '>']).strip_prefix("card ") {
            card = rest.split(':').next().and_then(|number| number.trim().parse::<usize>().ok());
        }
        if let (Some(head), Some(ix)) = (line.trim_start().strip_prefix("under: "), card) {
            found.push((ix, head.to_string()));
        }
    }
    found
}

#[gpui_kit::test]
fn the_list_puts_each_row_under_its_own_state_and_says_whose_a_child_is(cx: &mut TestAppContext) {
    let opened = family_window(cx);
    open(cx, &opened, ViewMode::List);
    let dump = described(cx, &opened);
    // What asks and what failed under Needs you, the Manager at work under Running, the one that finished under Done: nothing of the family is
    // left for a tray that says it is something else, and no heading is empty while a row of its state exists.
    // the List in wide rows (build6_board_decide): the List has the Board's three lanes for its three headings, as the Board has, and the one
    // that finished stands under Done; it had a heading Review of its own (four) and Review is no lane.
    // MENDED to the new fact (build157, item 8): the lane is Working, here and in the pins that follow.
    assert!(dump.contains("overview trays: Needs you [1, 2] | Working [0] | Done [3]"), "{dump}");
    assert!(dump.contains("overview heads: Needs you 2 | Working 1 | Done 1"), "{dump}");
    assert!(dump.contains("overview hint: 2 tabs need you (badge 2)"), "{dump}");
    // Each child says whose it is, and the Manager's own row says nothing of the kind.
    assert_eq!(unders_of(&dump), [(1, "claude".to_string()), (2, "claude".to_string()), (3, "claude".to_string())], "{dump}");
    // The Board of the same window is as before: the family whole in the first tray, and no `under` in its dump.
    open(cx, &opened, ViewMode::Board);
    let board = described(cx, &opened);
    assert!(board.contains("overview trays: Needs you [0, 1, 2, 3] | Working [] | Done []"), "{board}");
    assert!(unders_of(&board).is_empty(), "{board}");
}

#[gpui_kit::test]
fn the_down_key_of_the_list_goes_to_the_next_row_under_the_headings_and_not_the_next_card_of_the_family(cx: &mut TestAppContext) {
    let opened = family_window(cx);
    open(cx, &opened, ViewMode::List);
    let cursor = |cx: &mut TestAppContext| opened.2.update(cx, |ws, _| ws.overview.as_ref().map_or(usize::MAX, |overview| overview.cursor));
    assert_eq!(cursor(cx), 0, "the keys begin on the tab in front, the Manager, which stands under Running");
    let down = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("down").expect("a key"), is_held: false, prefer_character_input: false };
    let mut walked = Vec::new();
    for _ in 0..4 {
        opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.overview_key(&down, window, cx))).expect("the window is open");
        walked.push(cursor(cx));
    }
    // Needs you 1, 2 then Working 0 then Done 3: from the Manager the next row is the one that finished, and then round to the first.
    assert_eq!(walked, [3, 1, 2, 0]);
}

/// What a family cost (`build11_family_cost`): the sum on the Manager's card and in what the bar over a Thread's field is given.
#[path = "family_cost_tests.rs"]
mod cost;

/// What the bar over a Manager's field does with the ask of a helper that is a Thread (`b180`): its offers as buttons, the press the Board's own.
#[path = "family_decide_tests.rs"]
mod decide;
