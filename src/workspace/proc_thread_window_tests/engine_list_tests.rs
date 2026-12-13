//! A Thread's pane says what runs in it from ONE list: the one its engine keeps (`ChatLog::running`, which the list behind the chip at its foot shows). The line of
//! its menu and the card of its tab count the programs that list holds, as the chip does, and open it, and what the agent keeps for itself
//! (the helpers that the window's sample of the pane holds) is a row in none of them. A Stop in the list is told to the engine, which does it. What a
//! Terminal pane says is its own sample's, and `proc_card_window_tests` pins it.

use super::*;
use crate::chat::{Event, Input};
use crate::chat_ui::ChatView;
use crate::running::{Left, StopState};
use crate::workspace::proc_card_window_tests::{reach_the_stand_in, told};
use crate::workspace::proc_head_window_tests::the_card_of_the_tab;

/// The first program that the engine tells, and the ones after it (one more each): numbers that the window's sample does not hold.
const PROGRAM: i32 = 600;
/// When the first began, in whole seconds since 1970; the next ones began a second later each.
const SINCE: u64 = 1_700_000_000;
/// What the programs are called, in the order they are told.
const NAMES: [&str; 2] = ["npm run dev", "cargo build"];

/// A program as the engine tells it.
fn left(pid: i32, name: &str, since: u64) -> Left {
    Left { pid, name: name.to_string(), folder: Some(format!("/w/{THREAD}")), since, tail: Vec::new(), stop: StopState::Running }
}

/// The engine tells this list, in the place of the one it told before.
fn the_engine_tells(cx: &mut TestAppContext, workspace: &Entity<Workspace>, items: Vec<Left>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Running { items }], cx));
    });
    cx.run_until_parked();
}

/// What the window's sample of the pane holds, which is what the line, the card of the pane and the tab's card counted before: the agent, a build under it and a
/// kernel that it keeps for its tools. The engine lists none of them.
fn the_sample_of_the_pane() -> Vec<ProcStat> {
    let mut procs = the_agent_with_a_build();
    procs.push(proc(310, 300, 90, &["python3", "-m", "ipykernel_launcher", "-f", "/tmp/kernel-1.json"]));
    procs
}

/// A Thread whose sample holds those and whose engine lists `n` programs of its own.
fn a_thread_whose_engine_lists(cx: &mut TestAppContext, n: usize) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = a_thread_that_runs(cx, the_sample_of_the_pane());
    let items = (0..n).map(|at| left(PROGRAM + at as i32, NAMES[at], SINCE + at as u64)).collect();
    the_engine_tells(cx, &workspace, items);
    (guard, handle, workspace)
}

/// What the places that name a Thread's programs say, as (the rows of the list that the chip at the foot of its field opens, the rows of that list after the call that
/// the line of the menu and the row of the tab's card make, the line of its pane's menu, the numbers of the rows of the card of its tab).
fn the_places(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> (usize, usize, Option<String>, Vec<u32>) {
    // The list never opens by itself: it is opened as a hand opens it, where the chip is there.
    if !drawn(cx, handle, "chat-foot-chip-running").is_empty() {
        crate::workspace::popover_kit::open_chip(cx, handle, "chat-foot-chip-running", "chat-tray-row-");
    }
    let by_the_chip = drawn(cx, handle, "chat-tray-row-").len();
    let line = menu_line(cx, workspace, THREAD);
    // A Thread has no card of programs: the line and the row of the tab come to the same list, and leave it open with the same rows.
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_pane_proc_popover(THREAD, cx)));
    let by_the_call = drawn(cx, handle, "chat-tray-row-").len();
    let tab: Vec<u32> = cx.update(|cx| workspace.read(cx).tab_proc_rows(0, &[], cx)).iter().map(|(_, row)| row.pid).collect();
    (by_the_chip, by_the_call, line, tab)
}

/// What the places must say of `n` programs.
fn what_n_programs_say(n: usize) -> (usize, usize, Option<String>, Vec<u32>) {
    let pids: Vec<u32> = (0..n).map(|at| PROGRAM as u32 + at as u32).collect();
    (n, n, (n > 0).then(|| format!("Processes \u{b7} {n}")), pids)
}

#[gpui_kit::test]
fn a_thread_whose_engine_lists_nothing_says_nothing_in_every_place_whatever_its_sample_holds(cx: &mut TestAppContext) {
    // b2647: the build and the kernel are in the window's sample of the pane, and the old count read them (a line `Processes · 1`, a card with the build
    // and a row in the card of the tab) while the list over the field said nothing. The engine lists none, so none of the places has a word.
    let (_guard, handle, workspace) = a_thread_whose_engine_lists(cx, 0);
    assert_eq!(the_places(cx, handle, &workspace), what_n_programs_say(0));
    assert!(drawn(cx, handle, "chat-tray").is_empty(), "and the call of the line and the tab opens no list where there is nothing in it");
    assert!(!drawn(cx, handle, "pane-proc-").contains(&format!("pane-proc-popover-{THREAD}")), "nor a card of the pane");
}

#[gpui_kit::test]
fn a_thread_whose_engine_lists_one_program_says_one_in_every_place(cx: &mut TestAppContext) {
    // b2647: the tray had the row, the menu had NO line (it was there only where the tray was empty) and the tab's card had the build of the sample.
    // MENDED to the new fact: the card of the pane is gone for a Thread, and the call of the line and the tab shows the list that the chip shows.
    let (_guard, handle, workspace) = a_thread_whose_engine_lists(cx, 1);
    assert_eq!(the_places(cx, handle, &workspace), what_n_programs_say(1));
}

#[gpui_kit::test]
fn a_thread_whose_engine_lists_two_programs_says_two_in_every_place_and_the_tab_card_draws_them(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_thread_whose_engine_lists(cx, 2);
    assert_eq!(the_places(cx, handle, &workspace), what_n_programs_say(2));
    // The card of the tab as it is drawn: a row for each program, in one list, and no Stop in it.
    let (card, _view) = the_card_of_the_tab(cx, &workspace);
    let shown = drawn(cx, card, "tab-card-proc");
    assert!(shown.contains(&"tab-card-procs-0".to_string()), "the list: {shown:?}");
    assert_eq!(shown.iter().filter(|name| name.starts_with("tab-card-proc-0-")).count(), 2, "a row for each program that the engine lists: {shown:?}");
    assert!(drawn(cx, card, "pane-proc-").is_empty(), "and the card of a tab stops nothing");
}

#[gpui_kit::test]
fn a_stop_in_the_list_of_a_thread_is_told_to_its_engine_and_the_window_signals_nothing_itself(cx: &mut TestAppContext) {
    // b2647: the Stop of a Terminal's card tells the pane's processes (`stop_row`); the Thread's engine is the one that knows what it listed and how far a
    // Stop has got (`running::Watch::stop`: ask, wait, then Stop anyway), so the press says only WHICH program, as the tray's does (`Input::StopRun`).
    // MENDED to the new fact: a Thread has no card of programs; the call of the line and the tab opens the list behind the chip, and the Stop is pressed there.
    let sample = the_sample_of_the_pane();
    reach_the_stand_in(&sample);
    let (_guard, handle, workspace) = a_thread_that_runs(cx, sample);
    the_engine_tells(cx, &workspace, vec![left(PROGRAM, NAMES[0], SINCE)]);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_pane_proc_popover(THREAD, cx)));
    let stop = "chat-tray-stop-0";
    let shown = drawn(cx, handle, "chat-tray-");
    assert!(shown.iter().any(|name| name == stop), "the program that the engine lists has its Stop in the list: {shown:?}");

    ChatView::forget_told();
    click(cx, handle, "chat-tray-", stop);
    let said = ChatView::said_so();
    assert!(matches!(said.as_slice(), [Input::StopRun { pid: PROGRAM }]), "the press told the Thread which program and no signal: {said:?}");
    assert!(told().is_empty(), "and the window sent no signal of its own to the processes of the pane");

    // What the engine says of the press is what the row says: asked, with nothing to press, and then still there after the wait.
    the_engine_tells(cx, &workspace, vec![Left { stop: StopState::Asked, ..left(PROGRAM, NAMES[0], SINCE) }]);
    let asked = drawn(cx, handle, "chat-tray-");
    assert!(asked.iter().any(|name| name == "chat-tray-state-0"), "asked: the row says how it stands: {asked:?}");
    assert!(!asked.iter().any(|name| name.starts_with("chat-tray-stop-")), "and has no button to press: {asked:?}");
    the_engine_tells(cx, &workspace, vec![Left { stop: StopState::Stuck, ..left(PROGRAM, NAMES[0], SINCE) }]);
    assert!(drawn(cx, handle, "chat-tray-").iter().any(|name| name == stop), "still there after the wait: the row offers Stop anyway");
    ChatView::forget_told();
    click(cx, handle, "chat-tray-", stop);
    let said = ChatView::said_so();
    assert!(matches!(said.as_slice(), [Input::StopRun { pid: PROGRAM }]), "Stop anyway is the same word to the engine, which knows it is the second press: {said:?}");
    assert!(told().is_empty(), "and still nothing was signalled by the window");
}

#[gpui_kit::test]
fn a_list_that_is_told_wrongly_is_read_in_every_place_as_the_tray_reads_it(cx: &mut TestAppContext) {
    // b2647: hostile. The engine's list is told through a wire, so a number that no program has (a signal to it would reach a whole group or every program),
    // a program told twice and a name that is not one plain line must come out as they do in the tray (`chat_ui::tray`): one row, one line.
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_alone());
    let long = "x".repeat(100_000);
    the_engine_tells(
        cx,
        &workspace,
        vec![
            left(0, "a whole group", SINCE),
            left(-1, "every program there is", SINCE),
            left(i32::MIN, "worse", SINCE),
            left(PROGRAM, NAMES[0], SINCE),
            left(PROGRAM, NAMES[0], SINCE),
            left(PROGRAM + 1, "ev\u{202e}il\nname\u{7} with controls", SINCE + 1),
            left(PROGRAM + 2, &long, SINCE + 2),
            left(PROGRAM + 3, "", SINCE + 3),
        ],
    );
    let rows = cx.update(|cx| workspace.read(cx).tab_proc_rows(0, &[], cx));
    let pids: Vec<u32> = rows.iter().map(|(_, row)| row.pid).collect();
    assert_eq!(pids, [600, 601, 602, 603], "no number that is no program's, and a program told twice is one row");
    for (_, row) in &rows {
        assert!(!row.name.is_empty() && !row.name.chars().any(|ch| ch.is_control() || ch == '\u{202e}'), "one plain line: {:?}", row.name);
        assert!(row.name.chars().count() <= 60, "cut whole at a count: {} letters", row.name.chars().count());
    }
    assert_eq!(rows[0].1.name, NAMES[0]);
    assert_eq!(rows[3].1.name, crate::words_running::PROCESSES.unnamed, "a program with no name is said to have none");

    assert_eq!(menu_line(cx, &workspace, THREAD).as_deref(), Some("Processes \u{b7} 4"), "the menu counts the four programs and no more");
    // MENDED to the new fact: a Thread has no card of programs; the call of the line and the tab opens the list, which draws a row for each of the four (numbered from the
    // first, so a number that is no program's has none) and no more.
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_pane_proc_popover(THREAD, cx)));
    let shown = drawn(cx, handle, "chat-tray-row-");
    assert_eq!(shown, ["chat-tray-row-0", "chat-tray-row-1", "chat-tray-row-2", "chat-tray-row-3"], "the list draws four rows: {shown:?}");
}
