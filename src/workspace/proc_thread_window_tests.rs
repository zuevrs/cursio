//! What a Thread's pane says of what runs in it, in a window of GPUI's test platform. The agent of a Thread is the pane itself, and the Thread
//! has the agent's Stop, so the agent is no row of the pane's programs, in the list and in the card of the tab alike; what the agent LEFT running is
//! a row with a Stop. The head of a Thread has no word for them (`build157`, item 4). Since b2647 the line of its menu and the card of its tab say what runs in it
//! from the list that its engine keeps (`chat::Event::Running`), the list that the chip at its foot opens, and not from the window's sample of the pane's processes
//! (`proc_rows::rows_of`, whose table is in `proc_rows_tests`); a press on the line or on a row of the tab's card opens that same list, for a Thread has no card of programs
//! under its head. The tests here tell the engine's list and give the sample (nothing is started), and `engine_list_tests` holds the pins of the places counting alike.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, drawn, window};
use super::proc_card_window_tests::{AGENT, SERVER, SHELL, a_pane_with};
use super::proc_rows_tests::{proc, thread_with_a_server};
use super::*;
use crate::project::ProcStat;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The pane that shows the Thread.
pub(super) const THREAD: PaneId = 81;
/// A build that the Thread's agent started.
pub(super) const BUILD: u32 = 500;

/// What a Thread's pane runs when nothing but its agent does: Cursio's `acp` that speaks for it, the agent, and the tools it has.
fn the_agent_alone() -> Vec<ProcStat> {
    vec![
        proc(200, SHELL, 18, &["cursio", "acp", "--name", "omp", "--", "omp"]),
        proc(300, 200, 342, &["omp"]),
        proc(400, 300, 15, &["cursio", "mcp"]),
    ]
}

/// The same, and a build that the agent started.
pub(super) fn the_agent_with_a_build() -> Vec<ProcStat> {
    let mut procs = the_agent_alone();
    procs.push(proc(BUILD, 300, 120, &["cargo", "build"]));
    procs
}

/// A window with one tab of one pane that shows a Thread, whose processes are `procs`.
pub(super) fn a_thread_that_runs(cx: &mut TestAppContext, procs: Vec<ProcStat>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[THREAD], "thread", window, cx);
        // Nothing runs until the pane is a Thread, and that is given before any frame is drawn: a frame that came first looked at the machine
        // for the pane's made-up pid (the pane's number plus 100), and a program that lived under that number for a moment, as one does when
        // the numbers come round again, was a row that said Done after the given ones were put in (`Roster::settle`; both tests failed so
        // once in 20 runs of the whole suite). The given ones cannot come first: a pane that is no Thread yet has the agent for a row.
        super::panes::set_pane_procs_for_test(THREAD, SHELL, Vec::new());
        ws
    });
    // What a program that began a conversation would have told: the pane shows a Thread. What a Thread has written is kept under its session
    // and its folder (and by the whole test process), so these are this test's own.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        let hello = crate::chat::Event::Hello {
            who: "omp".into(),
            cwd: format!("/w/{THREAD}"),
            ready: true,
            session: Some(format!("proc-thread-test-{THREAD}")),
        };
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
    });
    cx.run_until_parked();
    super::panes::set_pane_procs_for_test(THREAD, SHELL, procs);
    assert!(cx.update(|cx| workspace.read(cx).panes[&THREAD].shows_chat()), "the pane shows a Thread");
    (guard, handle, workspace)
}

fn menu_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    let rows = cx.update(|cx| workspace.read(cx).header_menu_rows(pane, cx));
    rows.into_iter().find(|(_, key, _, _)| key == "processes").map(|(words, _, _, _)| words)
}

/// The Thread's engine tells of the build that its agent left running (`the_build_left`), which is the list that the four places read (b2647).
fn the_engine_tells_of_the_build(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Running { items: vec![the_build_left()] }], cx));
    });
    cx.run_until_parked();
}

/// What the engine's account of the build that the agent left running looks like when it tells it (`chat::Event::Running`): the list behind the chip at the Thread's
/// foot has it, and so do the line of the pane's menu and the card of its tab (b2647).
pub(super) fn the_build_left() -> crate::running::Left {
    crate::running::Left {
        pid: BUILD as i32,
        name: "cargo build".into(),
        folder: Some(format!("/w/{THREAD}")),
        since: 1_700_000_000,
        tail: Vec::new(),
        stop: crate::running::StopState::Running,
    }
}

#[gpui_kit::test]
fn a_thread_has_no_head_word_and_says_what_its_tray_lists_in_the_line_of_its_menu(cx: &mut TestAppContext) {
    // build157, Pack 1 item 4: after r190 a Thread said what runs in it twice, in its head (`1 running`, from the window's own sample of the
    // pane's processes) and in its foot (`Running 1`, from what the agent itself told), and the two cards worded one stop two ways. A Thread has
    // no word in its head; its tray (b1422, which took the place of the chip at its foot) lists what the engine told.
    // MENDED to the new fact (b2647): this test said that the menu has NO line where the tray has the row (the line was for the want of the chip, and
    // it counted the window's sample, which could say a number of its own while the tray said another). The line is the tray's count now: one place
    // more that says the same programs, as many as the tray has.
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_with_a_build());
    the_engine_tells_of_the_build(cx, &workspace);
    let left = cx.update(|cx| workspace.read(cx).panes[&THREAD].terminal.read(cx).chat().map_or(0, |log| log.running.len()));
    assert_eq!(left, 1, "the engine told what the agent left running");
    // MENDED to the new fact: the chip `Running 1` in the row of the foot says it, and its list is shut until the person opens it (the tray over the field that stood in the chip's place is gone).
    let foot = drawn(cx, handle, "chat-");
    assert!(foot.iter().any(|name| name == "chat-foot-chip-running") && !foot.iter().any(|name| name.starts_with("chat-tray")), "the chip is there with the list shut: {foot:?}");
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(!shown.contains(&format!("pane-proc-{THREAD}")), "the head has no chip beside it: {shown:?}");
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(THREAD, 800.0, false, cx)), None, "nothing is counted in the head");
    assert_eq!(menu_line(cx, &workspace, THREAD).as_deref(), Some("Processes \u{b7} 1"), "and the menu has the line, which counts the chip's one program");
}

#[gpui_kit::test]
fn a_thread_that_runs_only_its_agent_has_no_word_no_card_and_no_line_in_its_menu(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_alone());
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(!shown.contains(&format!("pane-proc-{THREAD}")), "no word in the head: {shown:?}");
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(THREAD, 800.0, false, cx)), None, "nothing is counted");
    assert_eq!(menu_line(cx, &workspace, THREAD), None, "no line in the menu");
    assert!(cx.update(|cx| workspace.read(cx).settled_rows(THREAD, false, cx)).is_empty(), "and no row for a card to have");
    assert!(cx.update(|cx| workspace.read(cx).tab_proc_rows(0, &[], cx)).is_empty(), "nor for the card of the tab");
}

/// The holder that Cursio keeps in the group of an agent's adapter (`os_process::guard_group_gently`): a `/bin/sh` called `cursio-holder`, which the engine started
/// after the adapter (the group's number is the adapter's), so its own number is the higher: the oldest child of an engine is taken for the agent's first program.
/// A holder is a program of Unix (`os_process::is_holder`): a group on Windows is held by a job, which is in no listing of programs, so the group there has none to leave out.
fn the_holder() -> Option<ProcStat> {
    cfg!(unix).then(|| proc(350, 200, 2, &["/bin/sh", "-c", "read line; kill -TERM -- \"-$1\"", "cursio-holder", "300"]))
}

#[gpui_kit::test]
fn the_holder_of_the_agents_group_is_no_row_no_word_and_no_line_in_the_menu_of_a_thread(cx: &mut TestAppContext) {
    // Every adapter's group on a Unix has one holder in it since the group began to be held: a shell of Cursio's own that nobody started. The card, the card of the tab, the
    // word and the line of the menu listed it, as the one program of a Thread that ran nothing else, and a Thread that ran nothing said `Processes` in its menu.
    let mut procs = the_agent_alone();
    procs.extend(the_holder());
    let (_guard, handle, workspace) = a_thread_that_runs(cx, procs);
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(!shown.contains(&format!("pane-proc-{THREAD}")), "no word in the head: {shown:?}");
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(THREAD, 800.0, false, cx)), None, "nothing is counted");
    assert_eq!(menu_line(cx, &workspace, THREAD), None, "no line in the menu");
    assert!(cx.update(|cx| workspace.read(cx).settled_rows(THREAD, false, cx)).is_empty(), "and no row for a card to have");
    assert!(cx.update(|cx| workspace.read(cx).tab_proc_rows(0, &[], cx)).is_empty(), "nor for the card of the tab");
}

#[gpui_kit::test]
fn with_the_holder_in_the_group_the_build_of_a_thread_is_still_its_one_row(cx: &mut TestAppContext) {
    let mut procs = the_agent_with_a_build();
    procs.extend(the_holder());
    let (_guard, handle, workspace) = a_thread_that_runs(cx, procs);
    drawn(cx, handle, "pane-proc-");
    let card = cx.update(|cx| workspace.read(cx).settled_rows(THREAD, false, cx).iter().map(|row| row.pid).collect::<Vec<_>>());
    assert_eq!(card, [BUILD], "the build is the one row of the card, and the holder is none");
    // MENDED to the new fact (b2647): the line of the menu counts what the engine lists (the tray's rows) and no longer the window's sample, which is
    // where the holder lives; this test gave only the sample, so the line was none. The engine tells of the build as that of a Thread that runs one does.
    the_engine_tells_of_the_build(cx, &workspace);
    assert_eq!(menu_line(cx, &workspace, THREAD).as_deref(), Some("Processes \u{b7} 1"), "and the line of the menu counts one program");
}

#[gpui_kit::test]
fn a_shell_of_the_persons_that_is_only_called_like_the_holder_is_still_a_row_of_a_threads_card(cx: &mut TestAppContext) {
    // The control of the two tests above: the same tree with the same shell in the same place, under another name, is a program with its row in the card. So the holder
    // has no row because it is known for Cursio's own, and not because a shell under the engine is left out of the card.
    let mut procs = the_agent_alone();
    procs.push(proc(350, 200, 2, &["/bin/sh", "-c", "sleep 100", "my-script", "300"]));
    let (_guard, handle, workspace) = a_thread_that_runs(cx, procs);
    drawn(cx, handle, "pane-proc-");
    let card = cx.update(|cx| workspace.read(cx).settled_rows(THREAD, false, cx).iter().map(|row| row.pid).collect::<Vec<_>>());
    assert_eq!(card, [350], "the shell is the one row of the card");
}

#[gpui_kit::test]
fn a_thread_whose_agent_runs_a_build_has_the_build_to_stop_in_the_list_that_a_row_of_the_tab_opens(cx: &mut TestAppContext) {
    // MENDED to the new fact (build157, item 4): this test said that the head of a Thread counts the build (`1 running`), has a line of it in the
    // menu and opens the card by its word. A Thread has the foot's chip for that (`a_thread_has_no_head_word_and_says_what_its_tray_lists_in_the_line_of_its_menu`), so the head
    // says nothing; what is kept is the card, which a press on the build's row in the card of the tab still opens (`open_pane_proc_popover`), with
    // the build and its Stop and not the agent. MENDED again (b948): the agent told nothing of the build, so the foot has no chip, and the menu has
    // the line that opens the card (`a_thread_at_384_points_has_the_line_of_processes_in_its_menu_and_it_opens_the_card` draws and presses it).
    // MENDED again (b2647): the card, the line and the card of the tab read what the engine lists, so the build is told by the engine here (the agent started it in
    // a command and left it); the window's sample, which has it too, is no longer what a Thread's card is made of.
    // MENDED once more to the new fact: a Thread has no card of programs at all; a press on the row of its tab opens the one list behind the chip, with the build and its Stop.
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_with_a_build());
    the_engine_tells_of_the_build(cx, &workspace);
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(!shown.contains(&format!("pane-proc-{THREAD}")), "no word in the head: {shown:?}");
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(THREAD, 800.0, false, cx)), None, "nothing is counted in the head");
    assert_eq!(menu_line(cx, &workspace, THREAD).as_deref(), Some("Processes \u{b7} 1"), "and the menu has the line, which counts the tray's program");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_pane_proc_popover(THREAD, cx)));
    let shown = drawn(cx, handle, "chat-tray");
    assert!(shown.iter().any(|name| name == "chat-tray"), "the row of the tab opened the list: {shown:?}");
    let rows: Vec<&str> = shown.iter().map(String::as_str).filter(|name| name.starts_with("chat-tray-row-")).collect();
    assert_eq!(rows, ["chat-tray-row-0"], "one row, the build's, and none for the agent, whose Stop is the Thread's: {shown:?}");
    assert!(shown.iter().any(|name| name == "chat-tray-stop-0"), "with a Stop: {shown:?}");
    let card = drawn(cx, handle, "pane-proc-");
    assert!(!card.iter().any(|name| name.starts_with("pane-proc-popover") || name.starts_with("pane-proc-row-")), "and no card of the pane beside it: {card:?}");
}

#[gpui_kit::test]
fn the_card_and_the_card_of_the_tab_agree_in_a_thread_and_the_head_says_nothing(cx: &mut TestAppContext) {
    // MENDED to the new fact (build157, item 4): the word of the head and the line of the menu were two more places that agreed with the card
    // and the card of the tab (`Some(1)` and a line that ended `1 running`); a Thread has no word, and the other two still list the build.
    // MENDED again (b948): the line of the menu is back where the foot has no chip, and here it has none (the agent told nothing of the build).
    // MENDED again (b2647): the four places read the list that the engine tells, so the engine tells of the build, and "the card" is what the card is made of
    // (`thread_programs`) and not the window's sample.
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_with_a_build());
    the_engine_tells_of_the_build(cx, &workspace);
    drawn(cx, handle, "pane-proc-");
    let (card, word, tab, line) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (
            ws.thread_programs(THREAD, cx).unwrap_or_default().iter().map(|left| left.pid as u32).collect::<Vec<_>>(),
            ws.pane_running(THREAD, 800.0, false, cx).map(|running| running.count),
            ws.tab_proc_rows(0, &[], cx).iter().map(|(_, row)| row.pid).collect::<Vec<_>>(),
            ws.header_menu_rows(THREAD, cx).iter().any(|(_, key, _, _)| key == "processes"),
        )
    });
    assert_eq!(card, [BUILD], "the card");
    assert_eq!(word, None, "no word in the head");
    assert_eq!(tab, [BUILD], "the card of the tab");
    assert!(line, "the line in the menu, which says what the tray says");
}

#[gpui_kit::test]
fn the_same_agent_on_a_terminal_screen_keeps_its_row_and_its_question(cx: &mut TestAppContext) {
    // The pane of `a_pane_with` is a Terminal's: the agent is a program that the shell started, and its row is the one that asks before it stops.
    let (_guard, handle, workspace, pane) = a_pane_with(cx, thread_with_a_server());
    click(cx, handle, "pane-proc-", &format!("pane-proc-{pane}"));
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(shown.contains(&format!("pane-proc-row-{pane}-{AGENT}")), "the agent has its row: {shown:?}");
    assert!(shown.contains(&format!("pane-proc-row-{pane}-{SERVER}")), "and the server has its own: {shown:?}");
    // MENDED to the new fact (fix212 item 1): the card keeps both rows, and the head counts the server only (the agent is the pane's own).
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)).map(|running| running.count), Some(1));
    click(cx, handle, "pane-proc-", &format!("pane-proc-stop-{pane}-{AGENT}"));
    let asked = drawn(cx, handle, "pane-proc-");
    assert!(asked.contains(&format!("pane-proc-confirm-{pane}-{AGENT}")), "its Stop asks first: {asked:?}");
}

/// The window `width` points wide (and 700 high), drawn once: what a person's drag of its edge does.
fn resize_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The menu that the button of the Thread's head opens.
fn open_head_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.open_head_menu(THREAD, gpui_kit::point(gpui_kit::px(200.0), gpui_kit::px(120.0)), window, cx))
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_thread_at_384_points_has_the_line_of_processes_in_its_menu_and_it_opens_the_list(cx: &mut TestAppContext) {
    // b948 (fix218, Seen, not mended 1): build157 took the word out of a Thread's head and its line out of the menu, because the chip at the Thread's
    // foot counts what the agent left running. In a window of 384 points the card of the tab, which also opens the pane's card, is not there (the strip is
    // one button), so the person had no way to the build and its Stop but the line of the menu.
    // MENDED to the new fact (b2647): this test gave the line for a program that the agent started and did NOT tell of (the sample had it, the engine
    // listed nothing). The engine lists what a command of the agent left, and that is all a Thread says it runs, so here the engine tells of the build; the
    // line, the card and its Stop are as they were.
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_with_a_build());
    the_engine_tells_of_the_build(cx, &workspace);
    resize_to(cx, handle, 384.0);
    // MENDED to the new fact: the chip of the foot is the way in again (the tray that stood in its place is gone), and it is there at this width.
    let foot = drawn(cx, handle, "chat-foot-chip-");
    assert!(foot.iter().any(|name| name == "chat-foot-chip-running"), "the chip of the foot says it: {foot:?}");
    assert!(!drawn(cx, handle, "pane-proc-").contains(&format!("pane-proc-{THREAD}")), "and the head has no word, as the head of a Thread has none");
    assert_eq!(menu_line(cx, &workspace, THREAD).as_deref(), Some("Processes \u{b7} 1"), "the menu has the line, with how many run");
    open_head_menu(cx, handle, &workspace);
    let lines = drawn(cx, handle, "pane-menu-");
    assert!(lines.iter().any(|name| name == "pane-menu-processes"), "the line is drawn in the menu at 384 points: {lines:?}");
    click(cx, handle, "pane-menu-", "pane-menu-processes");
    // MENDED to the new fact: a Thread has no card of programs under its head any more; the line opens the one list behind the chip, with the build for its row and its Stop.
    let shown = drawn(cx, handle, "chat-tray");
    assert!(shown.iter().any(|name| name == "chat-tray"), "the line opened the list: {shown:?}");
    let rows: Vec<&str> = shown.iter().map(String::as_str).filter(|name| name.starts_with("chat-tray-row-")).collect();
    assert_eq!(rows, ["chat-tray-row-0"], "with the build and not the agent, whose Stop is the Thread's: {shown:?}");
    assert!(shown.iter().any(|name| name == "chat-tray-stop-0"), "and its Stop: {shown:?}");
    assert!(!drawn(cx, handle, "pane-proc-").contains(&format!("pane-proc-popover-{THREAD}")), "and no card of the pane beside it");
}

#[gpui_kit::test]
fn a_thread_at_384_points_says_its_program_in_the_chip_and_in_the_line_of_its_menu(cx: &mut TestAppContext) {
    // The tray and the line of the menu are two places that say the same program (`a_thread_has_no_head_word_and_says_what_its_tray_lists_in_the_line_of_its_menu`,
    // at the width that the test above draws).
    // MENDED to the new fact (b2647): this test said that the menu has NO line where the tray has the row ("the line is for the want of the chip, and the menu does
    // not say it a second time"). The line is the tray's own list now, so it is there and counts what the tray has.
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_with_a_build());
    the_engine_tells_of_the_build(cx, &workspace);
    resize_to(cx, handle, 384.0);
    let foot = drawn(cx, handle, "chat-");
    assert!(foot.iter().any(|name| name == "chat-foot-chip-running"), "the chip is in the row at 384 points: {foot:?}");
    assert_eq!(menu_line(cx, &workspace, THREAD).as_deref(), Some("Processes \u{b7} 1"), "and the menu has the line, one program as the chip has");
    open_head_menu(cx, handle, &workspace);
    let lines = drawn(cx, handle, "pane-menu-");
    assert!(lines.iter().any(|name| name == "pane-menu-processes"), "and it is drawn: {lines:?}");
}

#[gpui_kit::test]
fn a_thread_at_384_points_that_runs_only_its_agent_has_no_line_of_processes(cx: &mut TestAppContext) {
    // Nothing to list is no line, whatever the width: the agent is no row of the pane's programs (`proc_rows::rows_of`).
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_alone());
    resize_to(cx, handle, 384.0);
    assert_eq!(menu_line(cx, &workspace, THREAD), None, "no line at 384 points");
    open_head_menu(cx, handle, &workspace);
    assert!(!drawn(cx, handle, "pane-menu-").iter().any(|name| name == "pane-menu-processes"), "and none is drawn");
}

/// What a Thread's agent keeps for itself is no running program of the person's (`fix181_agents_by_hand`, t4).
mod own_machinery_tests;
/// A Thread's pane says what runs in it from the list its engine keeps, in the line of its menu and the card of its tab, and both open the list (b2647).
mod engine_list_tests;
/// What the agent keeps for itself is one line of the list and a word in none of the other places (b2648).
mod own_line_tests;
/// A pointer that comes to the first row of the list at the side lights it and brings the card of its tab: what the list puts away at rest must not take the row from under it.
mod list_hover_tests;
