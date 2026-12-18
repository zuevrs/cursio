//! A Manager's family on the Board (`build4_orch_small`): the family stays whole in the tray of the member that most wants the person, each
//! card of it says how it stands itself, and the number on the head of that tray is one that can be checked against the cards under it
//! (`2 of 4`). The pure parts are tested on plain tabs, the rest in windows of GPUI's test platform whose panes say how they stand (no
//! program starts).

use super::names_tests::{Opened, attach_seen_tab, attach_tab, open, pane_info, quiet_workspace, status_of};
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

// ---- a family is whole in one tray --------------------------------------------------------------------------------------------------

#[test]
fn a_family_stays_whole_in_the_one_tray_of_the_member_that_most_wants_the_person_whatever_each_member_is_doing() {
    // The Manager at work, one that asks, one that failed and one that finished and was not looked at (it is in the first tray with the family).
    let family = lay_out(&[tab(Working, Running, None), tab(NeedsInput, NeedsYou, Some(0)), tab(NeedsInput, Failed, Some(0)), unread(IdleDone, Some(0))]);
    assert_eq!(family.by_col, [vec![0, 1, 2, 3], vec![], vec![], vec![]], "the Board keeps the family in one tray");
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
                let mut cards: Vec<usize> = family.by_col.iter().flatten().copied().collect();
                cards.sort();
                assert_eq!(cards, [0, 1, 2], "{placed:?}: each tab is one card");
                // All three in the one tray of the member that most wants the person.
                assert_eq!(family.by_col.iter().filter(|tray| !tray.is_empty()).count(), 1, "{placed:?}");
            }
        }
    }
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
    open(cx, &opened);
    let dump = described(cx, &opened);
    // The lanes: the family whole in the first, in its order (the head, then what asks, what failed, what finished), and the other two bare
    // (three lanes, build6_board_lanes: Review is no lane).
    // MENDED to the new fact (build157, item 8): the lane is Working, here and in the pin of the heads below.
    assert!(dump.contains("overview trays: Needs you [0, 1, 2, 3] | Working [] | Done []"), "{dump}");
    // The head says how many of the four cards call for the person: the cards that ask or failed, and not the Manager at work or the child that finished.
    assert!(dump.contains("overview heads: Needs you 2 of 4 | Working 0 | Done 0"), "{dump}");
    assert!(dump.contains("overview hint: 2 tabs need you (badge 2)"), "the bar still says the two: {dump}");
    // Each card under the Manager says how it stands itself at the end of its title, in the words of every list of agents. The Manager says none there:
    // MENDED to the new fact (b5036), its three helpers each have their card under it, so its foot says how it stands (the next test), where its word was the first.
    assert_eq!(words_of(&dump), ["-", "Needs you", "Failed", "Done"], "{dump}");
}

/// The line `      foot: ...` of each card of the dump, in the order of the tabs.
fn foots_in(dump: &str) -> Vec<String> {
    dump.lines().filter_map(|line| line.trim_start().strip_prefix("foot: ")).map(str::to_string).collect()
}

#[gpui_kit::test]
fn the_head_whose_helpers_have_their_cards_under_it_says_how_it_stands_itself_and_one_with_no_card_under_it_counts_them(cx: &mut TestAppContext) {
    let opened = family_window(cx);
    open(cx, &opened);
    let dump = described(cx, &opened);
    // Each of the three helpers that the Manager counts has its card under it, and each card says how it stands: the sum of them over the cards would be
    // the same facts a second time. The foot of the Manager is its own (it is at work, which its ring says), and the sum stays in the data of the card.
    let foots = foots_in(&dump);
    assert!(foots[0].starts_with("work | "), "the ring of the Manager's own work: {foots:?}");
    assert!(!foots[0].contains(&Count { working: 0, asking: 1, failed: 1, done: 1 }.words()), "no count of the cards under it at its foot: {}", foots[0]);
    assert!(dump.contains(&format!("kin: head, {}", Count { working: 0, asking: 1, failed: 1, done: 1 }.words())), "a script is still told the family's count: {dump}");
    drop(opened);
    // A Manager that began no one has nothing to count. MENDED to the new fact (the criticism of its picture): its foot said that nothing runs, under the word
    // of a card at work, and read as the opposite of it; its foot is its own now, the ring and how long it has been at work, as any card's. A script is still told
    // the count, which is none.
    let alone = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let manager = pane_info(1, "claude", Some(status_of(AgentState::Working, "Leading the release", "Lead the release", 1)));
        attach_tab(&mut ws, &manager, Some("claude"), window, cx);
        ws.session.set_manager(1, true);
        ws.active = 0;
        ws
    });
    open(cx, &alone);
    let dump = described(cx, &alone);
    let foots = foots_in(&dump);
    assert!(foots[0].starts_with("work | Working for"), "the ring of its own work and how long: {foots:?}");
    assert!(!foots[0].contains(&Count::default().words()), "no `nothing running` at the foot of a card at work: {}", foots[0]);
    assert!(dump.contains(&format!("kin: head, {}", Count::default().words())), "a script is still told that it counts none: {dump}");
}

/// A window of the tab of a Manager (pane 1, in the state given) with the helpers that it began beside it in the same tab, each saying how it
/// stands, all seen: a tab that has no card for them (`helpers_open = "beside"`).
fn beside_window(cx: &mut TestAppContext, manager: AgentState, beside: &[(u32, AgentState, &'static str)]) -> Opened {
    let beside = beside.to_vec();
    popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let lead = pane_info(1, "claude", Some(status_of(manager, "Leading the release", "Lead the release", 1)));
        attach_seen_tab(&mut ws, &lead, Some("claude"), window, cx);
        ws.session.set_manager(1, true);
        for (id, state, said) in beside {
            let info = pane_info(id, "claude", Some(status_of(state, said, said, 1)));
            let pane = ws.attach_pane(&info, window, cx);
            ws.session.unregister(pane);
            if let Some(shown) = ws.panes.get_mut(&pane) {
                shown.attention = false;
            }
            let root = std::mem::replace(&mut ws.tabs[0].root, Node::Leaf(pane));
            ws.tabs[0].root = Node::Split { axis: Axis::Columns, ratio: 0.5, placed: false, first: Box::new(root), second: Box::new(Node::Leaf(pane)) };
            ws.session.set_parent_pane(id, 1);
        }
        ws.active = 0;
        ws
    })
}

#[gpui_kit::test]
fn the_card_of_a_tab_that_tells_of_the_helper_beside_its_manager_does_not_count_that_helper_again_at_its_foot(cx: &mut TestAppContext) {
    // The Manager at work with the one helper that it began beside it, which asks: the card speaks for that helper (its question, its Answer, the alert),
    // and a foot that said `1 needs you` told the same pane a second time. The foot says how long it has waited, as the foot of any card that asks does.
    let one = beside_window(cx, AgentState::Working, &[(2, AgentState::Waiting, "Run the tests before I merge?")]);
    open(cx, &one);
    let dump = described(cx, &one);
    let foots = foots_in(&dump);
    // MENDED to the new fact: the foot of a card that asks begins with a capital, as every foot of a card does (`Waiting for`, it was `waiting for`).
    assert!(foots[0].starts_with("alert | Waiting for"), "its own foot, with the alert of what it asks: {foots:?}");
    assert!(!foots[0].contains(&Count { working: 0, asking: 1, failed: 0, done: 0 }.words()), "the helper that asks is not counted again: {}", foots[0]);
    drop(one);
    // A second helper beside it that works, which the card does not speak for and no card of its own tells of: the foot counts that one, and only that one.
    let two = beside_window(cx, AgentState::Working, &[(2, AgentState::Waiting, "Run the tests before I merge?"), (3, AgentState::Working, "Writing the page")]);
    open(cx, &two);
    let dump = described(cx, &two);
    assert_eq!(foots_in(&dump), [format!("alert | {}", Count { working: 1, asking: 0, failed: 0, done: 0 }.words())], "{dump}");
    drop(two);
    // The Manager that asks itself: the card speaks for the Manager, which is no helper, so the helper beside it that works is counted as it was.
    let asks = beside_window(cx, AgentState::Waiting, &[(2, AgentState::Working, "Writing the page")]);
    open(cx, &asks);
    let dump = described(cx, &asks);
    assert_eq!(foots_in(&dump), [format!("alert | {}", Count { working: 1, asking: 0, failed: 0, done: 0 }.words())], "{dump}");
}

#[gpui_kit::test]
fn the_pill_of_the_head_is_drawn_wide_enough_for_of_four_and_a_plain_number_is_still_a_dot(cx: &mut TestAppContext) {
    let family = family_window(cx);
    open(cx, &family);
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
    open(cx, &alone);
    let dot = popover_kit::spots(cx, alone.1, "overview-")["overview-count-needs-input"];
    assert!((dot[2] - CHIP_H).abs() < 0.5, "a single digit is a round pill, {} wide", dot[2]);
    assert!(wide[2] > 1.5 * CHIP_H, "`2 of 4` is drawn in a pill of {} points, not in a dot that cuts it", wide[2]);
    assert!((wide[3] - CHIP_H).abs() < 0.5, "and it is as high as the dot, {}", wide[3]);
}

/// What a family cost (`build11_family_cost`): the sum on the Manager's card and in what the bar over a Thread's field is given.
#[path = "family_cost_tests.rs"]
mod cost;

/// What the bar over a Manager's field does with the ask of a helper that is a Thread (`b180`): its offers as buttons, the press the Board's own.
#[path = "family_decide_tests.rs"]
mod decide;

/// A helper that asks a set of questions has one door to its Thread in that bar and no button that looks like an answer; a question asked alone keeps its buttons.
#[path = "family_question_set_tests.rs"]
mod question_set;

/// `Close done` and `Review` in the head of that bar (`build214`): the helpers that are done are closed as a person closes each, and the Board opens on the family.
#[path = "family_close_done_tests.rs"]
mod close_done;

/// A helper that works in another project's folder is in its Manager's family as any other is (`b4713`): the roster, the count and the Board's families read the pane that began it, not a folder.
#[path = "family_other_project_tests.rs"]
mod other_project;
