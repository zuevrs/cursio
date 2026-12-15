//! `Fix CI`, `Merge` and `Bring back` by name (`acts_by_name.rs`): where the three rows of the palette are listed, and that a press is the button's own. The rows are listed by what the card that the keys of
//! the Board are on offers (the very `offer` that draws its buttons) and by the helpers that are over under its family; a press of `Bring back` is read against a press of the row's button, which leaves
//! the same words on the same row, and the search that is opened over the Board is read as a person opens it (the Board goes as it opens, the pick comes after). The windows are of GPUI's test platform with
//! plain panes that say how they stand: no program starts and no server is asked, and no pull request is read, so the cards of these windows offer `Fix CI` and `Merge` to nobody (what a card offers by its
//! pull request is `offer`'s, read in `board.rs` and `merge_tests.rs`).

use super::super::board::{Standing, offer};
use super::super::merge::Merge;
use super::super::trays::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::lineage::{End, NoWay};
use crate::palette::{Choice, Entry, PaletteEvent};
use crate::wire::{AgentState, Closed};
use crate::workspace::popover_kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

// ---- what each card offers ---------------------------------------------------------------------------------------------------

#[test]
fn a_row_is_listed_where_the_card_has_the_button_and_only_there() {
    let none = |doors: &Doors| [Command::BoardFixCi, Command::BoardMerge, Command::BoardBringBack].into_iter().all(|command| !doors.lists(command));
    let failing = Standing { ci_failed: true, ..Standing::default() };
    let ready = Standing { task: true, merge: Merge::Ready, ..Standing::default() };
    // A card in Review whose checks fail has Fix CI in the place of Ship.
    let card = Doors::of(0, offer(Column::ReviewReady, failing), None);
    assert!(card.lists(Command::BoardFixCi) && !card.lists(Command::BoardMerge) && !card.lists(Command::BoardBringBack));
    // A task that is done and whose pull request is ready has Merge.
    let card = Doors::of(0, offer(Column::IdleDone, ready), None);
    assert!(card.lists(Command::BoardMerge) && !card.lists(Command::BoardFixCi) && !card.lists(Command::BoardBringBack));
    // Where checks fail and the pull request is ready too, the card offers the one next step, which is the fix: the row follows the card.
    let card = Doors::of(0, offer(Column::ReviewReady, Standing { ci_failed: true, ..ready }), None);
    assert!(card.lists(Command::BoardFixCi) && !card.lists(Command::BoardMerge));
    // A card at work, one that asks, and one with nothing to fix or to merge have none of the three.
    assert!(none(&Doors::of(0, offer(Column::Working, Standing { can_stop: true, ..Standing::default() }), None)));
    assert!(none(&Doors::of(0, offer(Column::NeedsInput, Standing { asking: true, ..Standing::default() }), None)));
    assert!(none(&Doors::of(0, offer(Column::IdleDone, Standing::default()), None)));
}

#[test]
fn bring_back_is_listed_where_a_helper_is_to_be_asked_for_and_says_which_and_no_other_row_is_touched() {
    let back = Some((7, 31, "writer".to_string()));
    let card = Doors::of(0, Offer::default(), back);
    assert!(card.lists(Command::BoardBringBack) && !card.lists(Command::BoardFixCi) && !card.lists(Command::BoardMerge));
    assert_eq!(card.helper(), Some("writer"));
    let bare = Doors::of(0, Offer::default(), None);
    assert!(!bare.lists(Command::BoardBringBack) && bare.helper().is_none());
    // The question is about these three: every other command is as it was.
    assert!(Doors::default().lists(Command::NewTab) && Doors::default().lists(Command::ShowAllTabs));
}

#[test]
fn each_row_is_named_as_its_button_is_to_the_person_and_to_a_script() {
    for (act, command) in [(Act::FixCi, Command::BoardFixCi), (Act::Merge, Command::BoardMerge), (Act::BringBack, Command::BoardBringBack)] {
        assert_eq!(command.title(), act.label(), "the row has the word on the button");
        assert_eq!(command.bind_id(), Some(act.slug()), "and the Keyboard page names it as a script names the button");
    }
}

// ---- the windows ---------------------------------------------------------------------------------------------------------------

/// What the server tells of a helper that is over: it ended `ago` seconds before it told, and has a way back.
fn gone(id: u64, name: &str, ago: u64) -> Closed {
    Closed {
        id,
        name: name.to_string(),
        agent: Some("Claude Code".to_string()),
        how: End::Done,
        at: 1_000,
        told_at: 1_000 + ago,
        said: None,
        folder: Some("/work/app/wt".to_string()),
        way: Some(format!("claude --resume sess-{id}\r")),
        no_way: None,
    }
}

/// The same with no way back.
fn lost(id: u64, name: &str, ago: u64) -> Closed {
    Closed { way: None, no_way: Some(NoWay::Session), ..gone(id, name, ago) }
}

/// A window of two Managers, a tab each (card 0 is pane 1, card 1 is pane 2), with the helpers that the server says are over for the panes given, newest first, and the Board open on the first.
fn managers(cx: &mut TestAppContext, over: Vec<(PaneId, Vec<Closed>)>) -> Opened {
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (id, name) in [(1, "lead"), (2, "other")] {
            let info = pane_info(id, "claude", Some(status_of(AgentState::Working, "Leading", "Lead", id as u64)));
            attach_tab(&mut ws, &info, Some(name), window, cx);
            ws.session.set_manager(id, true);
        }
        for (manager, closed) in over {
            ws.session.set_closed_for_test(manager, closed);
        }
        ws.active = 0;
        ws
    });
    open(cx, &opened);
    opened
}

/// Runs `f` on the workspace with its window.
fn act<R>(cx: &mut TestAppContext, (_, handle, workspace): &Opened, f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R) -> R {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| f(ws, window, cx))).expect("the window is open")
}

/// The row that the palette lists for `command` now, none when it is not listed.
fn row(cx: &mut TestAppContext, (_, _, workspace): &Opened, command: Command) -> Option<Entry> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(command)))
}

/// One frame, as the window draws it: the Board that a search was opened over is put away in it (`overview_settle`).
fn settle(cx: &mut TestAppContext, (_, handle, _): &Opened) {
    cx.executor().advance_clock(std::time::Duration::from_millis(600));
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    cx.update_window(*handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// What `describe` says of the overview as it stands now.
fn dump(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> String {
    workspace.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

/// The lines of a dump that are about the card `ix` and start with `kind`: `closed` for the helpers that are over under it, `said` for what it says under its title.
fn lines_of(dump: &str, ix: usize, kind: &str) -> Vec<String> {
    let at = dump.lines().position(|line| line.contains(&format!("card {ix}:"))).unwrap_or_else(|| panic!("no card {ix} in:\n{dump}"));
    dump.lines().skip(at + 1).take_while(|line| line.starts_with("      ")).map(str::trim).filter(|line| line.starts_with(kind)).map(str::to_string).collect()
}

/// How many parts a line of a helper has: its name, how it ended, its button, and what the server refused it with when it did.
fn parts(line: &str) -> usize {
    line.split(" | ").count()
}

#[gpui_kit::test]
fn bring_back_is_listed_over_a_family_with_a_helper_that_is_over_and_says_which_one_a_press_starts(cx: &mut TestAppContext) {
    // The newest helper has no way back, and the two that follow have: the row is for the newest that can be asked for.
    let opened = managers(cx, vec![(1, vec![lost(6, "tester", 60), gone(7, "writer", 300), gone(8, "builder", 4_000)])]);
    let listed = row(cx, &opened, Command::BoardBringBack).expect("a helper is over under the card that the keys are on");
    let said = listed.detail.expect("the row says which helper");
    assert!(said.contains("writer") && !said.contains("tester") && !said.contains("builder"), "the newest helper that has a way back: {said}");
    // No pull request is read in this window, so no card has Fix CI or Merge to offer.
    assert!(row(cx, &opened, Command::BoardFixCi).is_none() && row(cx, &opened, Command::BoardMerge).is_none());
    // A helper whose press the server holds for a place is not asked twice: the row goes on to the next, and goes when there is none left.
    let held = || crate::wire::StartNews::Waits { ahead: 2, working: 6 };
    act(cx, &opened, |ws, _, _| ws.session.set_back_news_for_test(1, 7, held()));
    let next = row(cx, &opened, Command::BoardBringBack).and_then(|row| row.detail).expect("the next helper");
    assert!(next.contains("builder") && !next.contains("writer"), "{next}");
    act(cx, &opened, |ws, _, _| ws.session.set_back_news_for_test(1, 8, held()));
    assert!(row(cx, &opened, Command::BoardBringBack).is_none(), "every helper that can come back was asked for");
}

#[gpui_kit::test]
fn the_row_is_for_the_card_that_the_keys_are_on_and_follows_them_to_another(cx: &mut TestAppContext) {
    let opened = managers(cx, vec![(1, vec![gone(7, "writer", 300)]), (2, vec![gone(9, "tester", 100)])]);
    let helper = |cx: &mut TestAppContext| row(cx, &opened, Command::BoardBringBack).and_then(|row| row.detail).unwrap_or_default();
    assert!(helper(cx).contains("writer"), "the card in front when the Board opened");
    act(cx, &opened, |ws, _, _| {
        if let Some(overview) = ws.overview.as_mut() {
            overview.cursor = 1;
        }
    });
    let chosen = helper(cx);
    assert!(chosen.contains("tester") && !chosen.contains("writer"), "the card that the keys went to: {chosen}");
    // The press is for that card: its helper's row is the one that answers, and the other family's row is left as it was.
    act(cx, &opened, |ws, window, cx| ws.run_command(Command::BoardBringBack, window, cx));
    let said = dump(cx, &opened);
    assert_eq!(parts(&lines_of(&said, 1, "closed")[1]), 4, "the helper of the card that was chosen has its refusal on its row:\n{said}");
    assert_eq!(parts(&lines_of(&said, 0, "closed")[1]), 3, "the other card's helper was not asked for:\n{said}");
}

#[gpui_kit::test]
fn a_press_of_bring_back_leaves_the_words_on_the_row_that_a_press_of_its_button_leaves_and_the_keys_stay_in_the_board(cx: &mut TestAppContext) {
    let over = || vec![(1, vec![lost(6, "tester", 60), gone(7, "writer", 300)])];
    // The press of the row's button, which is `board_bring_back` for the helper that the row names.
    let by_button = {
        let opened = managers(cx, over());
        act(cx, &opened, |ws, _, cx| ws.board_bring_back(1, 7, cx));
        lines_of(&dump(cx, &opened), 0, "closed")
    };
    let opened = managers(cx, over());
    let before = lines_of(&dump(cx, &opened), 0, "closed");
    // The search took the keyboard to the pane in front when the row was picked (`leave_palette`); the press gives it back to the Board.
    let in_the_board = act(cx, &opened, |ws, window, cx| {
        ws.focus_current(window, cx);
        ws.run_command(Command::BoardBringBack, window, cx);
        ws.overview.as_ref().is_some_and(|overview| overview.focus.is_focused(window))
    });
    let by_name = lines_of(&dump(cx, &opened), 0, "closed");
    assert_ne!(by_name, before, "the press did something to the helper's row");
    assert_eq!(by_name, by_button, "the same row, with the same words, as the button's press leaves");
    assert!(in_the_board, "the keys of the Board work at once");
}

#[gpui_kit::test]
fn a_search_opened_over_the_board_keeps_the_card_that_the_keys_were_on_and_a_pick_presses_the_button_for_it(cx: &mut TestAppContext) {
    let opened = managers(cx, vec![(1, vec![gone(7, "writer", 300)]), (2, vec![gone(9, "tester", 100)])]);
    // The keys are on the second card when the search is opened, and the frame that follows puts the Board away: the search has the keyboard, and the Board has no field of its own.
    act(cx, &opened, |ws, window, cx| {
        if let Some(overview) = ws.overview.as_mut() {
            overview.cursor = 1;
        }
        ws.toggle_palette(window, cx);
    });
    settle(cx, &opened);
    let (searching, board_is_open) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.palette.is_some(), ws.overview.is_some())
    });
    assert!(searching && !board_is_open, "the search is open and the Board went");
    // The row is in the list for the card that the keys were on, and is there when the list is read again while the search is open (`refresh_palette`: more became known).
    let helper = |cx: &mut TestAppContext| row(cx, &opened, Command::BoardBringBack).and_then(|row| row.detail);
    assert!(helper(cx).is_some_and(|said| said.contains("tester") && !said.contains("writer")), "{:?}", helper(cx));
    act(cx, &opened, |ws, _, cx| ws.refresh_palette(cx));
    assert!(helper(cx).is_some_and(|said| said.contains("tester")), "the list read again has the row");
    // A pick, as the search gives it, brings the Board back on that card and presses the button of the helper under it: the refusal of a window with no server stands on its row, and the other card's row is as it was.
    let search = cx.update(|cx| opened.2.read(cx).palette.clone()).expect("the search is open");
    cx.update(|cx| search.update(cx, |_, cx| cx.emit(PaletteEvent::Run { choice: Choice::Command(Command::BoardBringBack), alternate: false, other: false })));
    cx.run_until_parked();
    settle(cx, &opened);
    let (board_is_open, at, kept) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.overview.is_some(), ws.overview.as_ref().map(|overview| overview.cursor), ws.goto.board.is_some())
    });
    assert_eq!((board_is_open, at), (true, Some(1)), "the Board is back, with the keys on the card that the row was for, and stays");
    assert!(!kept, "the card is not kept past the pick: no later key finds it");
    let said = dump(cx, &opened);
    assert_eq!(parts(&lines_of(&said, 1, "closed")[1]), 4, "the helper of that card has its answer on its row:\n{said}");
    assert_eq!(parts(&lines_of(&said, 0, "closed")[1]), 3, "and the other card's is as it was:\n{said}");
}

#[gpui_kit::test]
fn a_search_that_is_put_away_with_no_pick_lets_the_card_go(cx: &mut TestAppContext) {
    let opened = managers(cx, vec![(1, vec![gone(7, "writer", 300)])]);
    act(cx, &opened, |ws, window, cx| ws.toggle_palette(window, cx));
    settle(cx, &opened);
    assert!(row(cx, &opened, Command::BoardBringBack).is_some(), "listed while the search is open");
    act(cx, &opened, |ws, window, cx| ws.dismiss_palette(window, cx));
    assert!(cx.update(|cx| opened.2.read(cx).goto.board.is_none()), "nothing of the Board is kept for a key that comes later");
    assert!(row(cx, &opened, Command::BoardBringBack).is_none(), "and no row is listed over a Board that is shut");
    // A press that a key gives to the row now finds no card: it says so in the pane in front and brings no Board back.
    act(cx, &opened, |ws, window, cx| ws.run_command(Command::BoardBringBack, window, cx));
    cx.update(|cx| {
        let ws = opened.2.read(cx);
        assert!(ws.overview.is_none());
        let pane = ws.tabs[ws.active].focused;
        assert_eq!(ws.panes[&pane].note.as_ref().map(|note| note.text.as_str()), Some(Reason::NoBoardCardForThis.at(Spot::Notice)));
    });
}

#[gpui_kit::test]
fn a_press_where_no_card_offers_the_button_says_why_on_the_card_and_asks_for_nothing(cx: &mut TestAppContext) {
    let opened = managers(cx, vec![(1, vec![gone(7, "writer", 300)])]);
    let tab = cx.update(|cx| opened.2.read(cx).tabs[0].id);
    // The Board is open on a card with no pull request: neither `Fix CI` nor `Merge` is its button. The press (a key given to the row) says so on the card, leaves the Board where it is and opens nothing.
    for command in [Command::BoardFixCi, Command::BoardMerge] {
        act(cx, &opened, |ws, window, cx| ws.run_command(command, window, cx));
        let said = lines_of(&dump(cx, &opened), 0, "said");
        assert_eq!(said, [format!("said: {}", Reason::NoBoardCardForThis.at(Spot::Notice))], "{command:?} says why on the card");
        cx.update(|cx| {
            let ws = opened.2.read(cx);
            assert!(ws.overview.is_some() && ws.task.is_none(), "{command:?} left the Board where it was and opened no sheet");
            assert_eq!(ws.tabs[0].id, tab);
        });
    }
    // The Board shut: no row is listed, and the press says it in the pane in front.
    act(cx, &opened, |ws, window, cx| ws.close_overview(window, cx));
    for command in [Command::BoardFixCi, Command::BoardMerge, Command::BoardBringBack] {
        assert!(row(cx, &opened, command).is_none(), "{command:?} is not listed over a window whose Board is shut");
    }
    act(cx, &opened, |ws, window, cx| ws.run_command(Command::BoardBringBack, window, cx));
    cx.update(|cx| {
        let ws = opened.2.read(cx);
        let pane = ws.tabs[ws.active].focused;
        assert_eq!(ws.panes[&pane].note.as_ref().map(|note| note.text.as_str()), Some(Reason::NoBoardCardForThis.at(Spot::Notice)));
    });
}
