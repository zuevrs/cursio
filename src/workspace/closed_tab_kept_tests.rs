//! A closed tab keeps its programs alive for a while, and `Reopen Closed Tab` brings back the same ones (`closed_tab_keep_secs`; the window's side is `closed_kept.rs`, the server's `server_keep.rs`),
//! through the real window. The panes are stand-ins that no server holds, so what is read is what the window asked of its session (`Session::take_said_for_test`) and which panes the tab that
//! came back shows: a program is the same one when it is the same pane, because a pane's number is its program's for as long as it runs and a new program is given a new number. That a program goes
//! on running through the keeping is the server's own test (`server_keep_tests`).

use super::door_tests::{pane_info, quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::Event;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The pane of the stand-in program, a shell that counts, and the panes that stand beside it.
const COUNTER: PaneId = 7610;
const SECOND: PaneId = 7611;
const THIRD: PaneId = 7612;
/// The pane of the tab that stays open, so that closing the others is closing tabs and not the window's last one.
const STAYS: PaneId = 7619;

/// A window with a tab for each of `tabs` (the panes of each in a row), and the tab that stays after them.
fn open(cx: &mut TestAppContext, tabs: &[&[PaneId]]) -> Scene {
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|panes| panes.to_vec()).collect();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for panes in &tabs {
            tab_of(&mut ws, panes, &format!("tab {}", panes[0]), window, cx);
        }
        tab_of(&mut ws, &[STAYS], "stays", window, cx);
        // Every pane stands in a folder that is there, as a person's panes do: a tab whose folder is gone is not made again as a new shell (`reopen_closed_tab`).
        let folder = std::env::temp_dir();
        for held in ws.panes.values() {
            held.terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.clone()));
        }
        ws.active = 0;
        ws
    })
}

/// What the window does with `ws` in its own turn: the press, then everything it set going.
fn act(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, what: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| what(ws, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The panes of each tab, in the order of the strip.
fn tabs_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<Vec<PaneId>> {
    ws.read_with(cx, |ws, _| ws.tabs.iter().map(|tab| tab.root.leaves()).collect())
}

/// The place of the tab that shows `pane`.
fn place_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Option<usize> {
    ws.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.root.leaves().contains(&pane)))
}

fn close_at(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, ix: usize) {
    act(cx, handle, ws, |ws, window, cx| ws.close_tab_at(ix, window, cx));
}

fn reopen(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    act(cx, handle, ws, |ws, window, cx| ws.reopen_closed_tab(0, window, cx));
}

/// The press that closes a tab, then the press that brings it back, and the panes of the tabs after the two.
fn close_and_reopen(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> Vec<Vec<PaneId>> {
    close_at(cx, handle, ws, 0);
    reopen(cx, handle, ws);
    tabs_of(cx, ws)
}

#[gpui_kit::test]
fn a_closed_tab_comes_back_with_the_program_that_ran_in_it_and_not_a_new_one(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER]]);
    close_at(cx, handle, &ws, 0);
    assert_eq!(tabs_of(cx, &ws), vec![vec![STAYS]], "the tab is closed");
    reopen(cx, handle, &ws);
    let back = tabs_of(cx, &ws);
    assert_eq!(back.len(), 2, "the tab is back: {back:?}");
    assert!(
        back.iter().any(|panes| panes.as_slice() == [COUNTER]),
        "the tab shows the pane whose program ran in it (a pane that is another is a counter that begins again at 1): {back:?}"
    );
    // A tab that is brought back with its programs stands where it stood, as one that is made again does (`ClosedTab::at`): it was the first of the two.
    assert_eq!(back.first().map(Vec::as_slice), Some(&[COUNTER][..]), "{back:?}");
}

/// What the window asked of its session since the last look, as the panes it asked to end and the panes it asked to keep, with the seconds.
fn asked() -> (Vec<PaneId>, Vec<(PaneId, u32)>) {
    let (mut ended, mut kept) = (Vec::new(), Vec::new());
    for request in Session::take_said_for_test() {
        match request {
            Request::Close { pane } => ended.push(pane),
            Request::Keep { pane, secs } => kept.push((pane, secs)),
            _ => {}
        }
    }
    (ended, kept)
}

fn started(said: &[Request]) -> bool {
    said.iter().any(|request| matches!(request, Request::Spawn(_)))
}

#[gpui_kit::test]
fn closing_a_tab_asks_the_server_to_keep_each_of_its_panes_for_the_time_of_the_key_and_ends_none(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER, SECOND]]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.closed_tab_keep_secs = 90));
    let _ = asked();
    close_at(cx, handle, &ws, 0);
    let (ended, kept) = asked();
    assert_eq!(kept, vec![(COUNTER, 90), (SECOND, 90)], "each pane of the tab is kept for the seconds the key says");
    assert!(ended.is_empty(), "no program is ended: {ended:?}");
    assert_eq!(ws.read_with(cx, |ws, _| ws.kept_panes()), vec![COUNTER, SECOND], "the record of the tab names the panes that are kept");
}

#[gpui_kit::test]
fn the_default_key_keeps_the_programs_ten_minutes(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER]]);
    let _ = asked();
    close_at(cx, handle, &ws, 0);
    assert_eq!(asked().1, vec![(COUNTER, 600)]);
}

#[gpui_kit::test]
fn with_the_key_at_nought_closing_ends_the_programs_and_reopening_starts_new_ones_as_it_always_did(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER]]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.closed_tab_keep_secs = 0));
    let _ = asked();
    close_at(cx, handle, &ws, 0);
    let (ended, kept) = asked();
    assert_eq!((ended, kept), (vec![COUNTER], Vec::new()), "the program is ended with the pane, and nothing is kept");
    assert!(ws.read_with(cx, |ws, _| ws.closed[0].kept.is_none()), "the record has no programs to bring back");
    reopen(cx, handle, &ws);
    let said = Session::take_said_for_test();
    assert!(started(&said), "a new program is started: {said:?}");
    assert!(place_of(cx, &ws, COUNTER).is_none(), "and it is not the pane that was closed");
    assert_eq!(tabs_of(cx, &ws).len(), 2, "the tab is back");
}

#[gpui_kit::test]
fn a_server_that_cannot_read_keep_is_asked_to_end_the_programs_as_a_close_always_did(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER]]);
    ws.read_with(cx, |ws, _| ws.session.set_reads_for_test(&[]));
    let _ = asked();
    close_at(cx, handle, &ws, 0);
    let (ended, kept) = asked();
    assert_eq!((ended, kept), (vec![COUNTER], Vec::new()), "a build from before has no such request: the programs end, and the tab is brought back in new ones");
    assert!(ws.read_with(cx, |ws, _| ws.closed[0].kept.is_none()));
}

#[gpui_kit::test]
fn the_panes_of_a_computer_are_kept_on_the_server_of_that_computer_and_ended_where_it_cannot(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER], &[SECOND]]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = Some("elsewhere".into())));
    let _ = asked();
    close_at(cx, handle, &ws, 0);
    assert_eq!(asked(), (Vec::new(), vec![(COUNTER, 600)]), "the Computer's own server is asked, through the session of this window with it");
    reopen(cx, handle, &ws);
    assert!(place_of(cx, &ws, COUNTER).is_some(), "the same pane comes back");
    ws.read_with(cx, |ws, _| ws.session.set_reads_for_test(&[]));
    let _ = asked();
    let at = place_of(cx, &ws, SECOND).expect("the second tab is there");
    close_at(cx, handle, &ws, at);
    assert_eq!(asked(), (vec![SECOND], Vec::new()), "a Computer that runs a build from before ends them as it did");
}

#[gpui_kit::test]
fn a_tab_with_a_program_that_has_ended_is_closed_as_it_always_was(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER, SECOND]]);
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&SECOND].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.exited = Some(0));
    });
    let _ = asked();
    close_at(cx, handle, &ws, 0);
    let (ended, kept) = asked();
    assert_eq!((ended, kept), (vec![COUNTER, SECOND], Vec::new()), "a pane that ended has nothing to keep, and a tab is kept whole or not at all");
}

#[gpui_kit::test]
fn a_tab_that_the_window_closes_by_itself_ends_its_programs(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER]]);
    let _ = asked();
    act(cx, handle, &ws, |ws, window, cx| ws.close_tab_for_good(0, window, cx));
    assert_eq!(asked(), (vec![COUNTER], Vec::new()), "nobody asked for the tab to be brought back");
}

#[gpui_kit::test]
fn reopening_takes_the_keeping_back_and_starts_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER, SECOND]]);
    close_at(cx, handle, &ws, 0);
    let _ = asked();
    reopen(cx, handle, &ws);
    let said = Session::take_said_for_test();
    assert!(!started(&said), "no program is started: {said:?}");
    let kept: Vec<(PaneId, u32)> = said.iter().filter_map(|request| if let Request::Keep { pane, secs } = request { Some((*pane, *secs)) } else { None }).collect();
    assert_eq!(kept, vec![(COUNTER, 0), (SECOND, 0)], "the server is told to let go of each pane, before the window holds it");
    assert!(!said.iter().any(|request| matches!(request, Request::Close { .. })), "and nothing is ended: {said:?}");
    assert_eq!(ws.read_with(cx, |ws, _| (ws.closed.len(), ws.kept_panes())), (0, Vec::new()), "the record is used up");
}

#[gpui_kit::test]
fn the_tab_that_comes_back_stands_as_it_was_closed(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER, SECOND, THIRD]]);
    act(cx, handle, &ws, |ws, _, _| {
        ws.tabs[0].focused = SECOND;
        ws.tabs[0].zoomed = Some(SECOND);
        ws.panes.get_mut(&COUNTER).expect("the pane is there").mark = Mark::parse("coral:rocket");
        ws.panes.get_mut(&THIRD).expect("the pane is there").given_name = Some("build".to_string());
    });
    let before = ws.read_with(cx, |ws, _| ws.tabs[0].root.to_state(&|_| None));
    close_and_reopen(cx, handle, &ws);
    let at = place_of(cx, &ws, COUNTER).expect("the tab is back");
    ws.read_with(cx, |ws, _| {
        let tab = &ws.tabs[at];
        assert_eq!(tab.root.to_state(&|_| None), before, "the panes stand as they stood");
        assert_eq!((tab.focused, tab.zoomed), (SECOND, Some(SECOND)), "the pane in front and the zoom");
        assert_eq!(tab.name.as_deref(), Some(format!("tab {COUNTER}").as_str()), "the tab's own name");
        assert_eq!(ws.panes[&COUNTER].mark, Mark::parse("coral:rocket"), "the mark of a pane");
        assert_eq!(ws.panes[&THIRD].given_name.as_deref(), Some("build"), "the name that a person gave a pane");
        assert_eq!(ws.active, at, "and it is the tab in front");
    });
}

#[gpui_kit::test]
fn a_program_that_ended_meanwhile_is_not_brought_back_and_the_rest_of_the_tab_is(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER, SECOND]]);
    close_at(cx, handle, &ws, 0);
    // The server ended the pane, as it does of a program that exits, and says so to every window.
    act(cx, handle, &ws, |ws, window, cx| ws.on_news(News::Gone(COUNTER), window, cx));
    assert_eq!(ws.read_with(cx, |ws, _| ws.kept_panes()), vec![SECOND], "no record names it as alive");
    let _ = asked();
    reopen(cx, handle, &ws);
    let back = tabs_of(cx, &ws);
    assert!(back.iter().any(|panes| panes.as_slice() == [SECOND]), "the pane that is alive is there, alone: {back:?}");
    assert!(!back.iter().flatten().any(|pane| *pane == COUNTER), "the one that ended is not");
    assert!(!started(&Session::take_said_for_test()), "and nothing is started in its place");
}

#[gpui_kit::test]
fn a_tab_whose_programs_have_all_ended_is_brought_back_in_new_ones_as_it_always_was(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER]]);
    close_at(cx, handle, &ws, 0);
    act(cx, handle, &ws, |ws, window, cx| ws.on_news(News::Gone(COUNTER), window, cx));
    assert!(ws.read_with(cx, |ws, _| ws.closed[0].kept.is_none()), "a record that keeps nothing is a plain one");
    let _ = asked();
    reopen(cx, handle, &ws);
    let said = Session::take_said_for_test();
    assert!(started(&said), "a new program is started: {said:?}");
    let back = tabs_of(cx, &ws);
    assert_eq!(back.len(), 2, "the tab is back: {back:?}");
    assert!(!back.iter().flatten().any(|pane| *pane == COUNTER));
}

#[gpui_kit::test]
fn a_record_of_another_server_is_a_plain_record(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER]]);
    close_at(cx, handle, &ws, 0);
    // The server was started again since: the numbers of its panes mean nothing to the new one.
    act(cx, handle, &ws, |ws, _, _| {
        if let Some(kept) = ws.closed[0].kept.as_mut() {
            kept.server = kept.server.wrapping_add(1);
        }
    });
    let _ = asked();
    reopen(cx, handle, &ws);
    assert!(started(&Session::take_said_for_test()), "it is brought back as it always was");
    assert!(place_of(cx, &ws, COUNTER).is_none());
}

#[gpui_kit::test]
fn a_thread_keeps_its_engine_for_the_tab_is_not_started_again(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER]]);
    let folder = std::env::temp_dir();
    let events = vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: folder.to_string_lossy().into_owned(), ready: true, session: Some("5f2c".into()) }];
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&COUNTER].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, cx| ws.panes[&COUNTER].terminal.read(cx).chat().is_some()), "the pane shows a Thread");
    let _ = asked();
    close_at(cx, handle, &ws, 0);
    let (ended, kept) = asked();
    assert_eq!((ended, kept), (Vec::new(), vec![(COUNTER, 600)]), "the Thread's program is kept, with the engine that is in it");
    reopen(cx, handle, &ws);
    let said = Session::take_said_for_test();
    assert!(!started(&said), "no engine is started: {said:?}");
    assert!(place_of(cx, &ws, COUNTER).is_some(), "the tab shows the pane that the Thread is in");
}

/// The window that did not close the tab: it shows the same panes in a tab, and the server tells it that they are kept now.
fn kept_news(pane: PaneId, secs: u32) -> News {
    News::Appeared(Box::new(PaneInfo { kept_secs: Some(secs), ..pane_info(pane) }))
}

#[gpui_kit::test]
fn the_other_window_of_two_records_the_tab_and_lets_go_of_the_panes_without_ending_them(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER, SECOND]]);
    let _ = asked();
    // The tab was closed in the first window, and the server says to this one that each of its panes is kept.
    act(cx, handle, &ws, |ws, window, cx| ws.on_news(kept_news(COUNTER, 600), window, cx));
    act(cx, handle, &ws, |ws, window, cx| ws.on_news(kept_news(SECOND, 600), window, cx));
    assert_eq!(tabs_of(cx, &ws), vec![vec![STAYS]], "the tab is gone from this window too");
    assert_eq!(ws.read_with(cx, |ws, _| ws.closed.len()), 1, "and it is one record of both panes, not two");
    assert_eq!(ws.read_with(cx, |ws, _| ws.kept_panes()), vec![COUNTER, SECOND]);
    let (ended, kept) = asked();
    assert!(ended.is_empty() && kept.is_empty(), "this window asks nothing of the server: {ended:?} {kept:?}");
    // And it is reopened here: the panes are the same, and this window takes them back.
    reopen(cx, handle, &ws);
    let back = tabs_of(cx, &ws);
    assert!(back.iter().any(|panes| panes.as_slice() == [COUNTER, SECOND]), "the same panes: {back:?}");
    assert_eq!(asked().1, vec![(COUNTER, 0), (SECOND, 0)]);
}

#[gpui_kit::test]
fn a_pane_that_a_window_took_back_is_in_the_record_of_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER]]);
    act(cx, handle, &ws, |ws, window, cx| ws.on_news(kept_news(COUNTER, 600), window, cx));
    assert_eq!(ws.read_with(cx, |ws, _| ws.kept_panes()), vec![COUNTER]);
    // The first window reopened the tab: the server says the pane is not kept now. It is not a new pane to this window, which takes no tab for it.
    act(cx, handle, &ws, |ws, window, cx| ws.on_news(kept_news(COUNTER, 0), window, cx));
    assert!(ws.read_with(cx, |ws, _| ws.closed[0].kept.is_none()), "the record is a plain one");
    assert_eq!(tabs_of(cx, &ws), vec![vec![STAYS]], "no tab was made for the pane");
}

#[gpui_kit::test]
fn a_pane_that_the_server_keeps_for_nobody_here_is_no_stray_tab(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER]]);
    act(cx, handle, &ws, |ws, window, cx| ws.on_news(kept_news(SECOND, 600), window, cx));
    assert_eq!(tabs_of(cx, &ws), vec![vec![COUNTER], vec![STAYS]], "a pane that is kept is in no window, and a window that has no tab of it does nothing");
    assert!(ws.read_with(cx, |ws, _| ws.closed.is_empty()));
    // A pane that is started from outside is still a tab.
    act(cx, handle, &ws, |ws, window, cx| ws.on_news(News::Appeared(Box::new(pane_info(THIRD))), window, cx));
    ws.read_with(cx, |ws, _| ws.session.unregister(THIRD));
    assert_eq!(tabs_of(cx, &ws).len(), 3, "as it always was");
}

#[gpui_kit::test]
fn twenty_tabs_closed_in_a_row_keep_the_last_ten_and_end_the_ten_that_fell_off_the_list(cx: &mut TestAppContext) {
    let panes: Vec<[PaneId; 1]> = (0..20).map(|n| [7640 + n]).collect();
    let rows: Vec<&[PaneId]> = panes.iter().map(|pane| pane.as_slice()).collect();
    let (_guard, handle, ws) = open(cx, &rows);
    let _ = asked();
    for _ in 0..20 {
        close_at(cx, handle, &ws, 0);
    }
    let (ended, kept) = asked();
    assert_eq!(kept, (0..20).map(|n| (7640 + n, 600)).collect::<Vec<_>>(), "each is kept as it is closed");
    assert_eq!(ended, (7640..7650).collect::<Vec<PaneId>>(), "the programs of the tabs that the list has no room for are ended as they leave it");
    assert_eq!(ws.read_with(cx, |ws, _| ws.kept_panes()), (7650..7660).rev().collect::<Vec<PaneId>>(), "the ten that stay in the list are alive, the latest first");
    assert_eq!(ws.read_with(cx, |ws, _| ws.closed.len()), 10);
}

#[gpui_kit::test]
fn a_window_that_is_opened_again_keeps_the_records_whose_panes_the_server_still_keeps_and_only_those(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER], &[SECOND], &[THIRD]]);
    close_at(cx, handle, &ws, 0);
    close_at(cx, handle, &ws, 0);
    close_at(cx, handle, &ws, 0);
    assert_eq!(ws.read_with(cx, |ws, _| ws.kept_panes()), vec![THIRD, SECOND, COUNTER]);
    // The record goes into the file of the window's state and comes back from it.
    let saved = ws.read_with(cx, |ws, cx| ws.state(cx).closed_tabs);
    assert!(saved.iter().all(|closed| closed.kept.is_some()), "the file keeps how to bring each back");
    let json = serde_json::to_string(&saved).expect("the records are written");
    let read: Vec<crate::config::ClosedTab> = serde_json::from_str(&json).expect("and read");
    assert_eq!(read, saved);
    // The server answers for the panes it has: this one holds two of them, for a short time, and the third has gone.
    let live: HashMap<u32, PaneInfo> = [(THIRD, 120), (COUNTER, 300)].into_iter().map(|(pane, secs)| (pane, PaneInfo { kept_secs: Some(secs), ..pane_info(pane) })).collect();
    act(cx, handle, &ws, |ws, _, _| {
        ws.closed = read;
        ws.kept_restored(&live);
    });
    let (kept, until) = ws.read_with(cx, |ws, _| (ws.kept_panes(), ws.closed.iter().map(|closed| closed.kept.as_ref().map(|kept| kept.until)).collect::<Vec<_>>()));
    assert_eq!(kept, vec![THIRD, COUNTER], "the record of the pane that is gone is a plain one");
    let now = tabs::unix_now();
    assert!(until[1].is_none(), "{until:?}");
    assert!(until[0].is_some_and(|at| at.abs_diff(now + 120) <= 5), "the time that is left is the server's: {until:?} at {now}");
    assert!(until[2].is_some_and(|at| at.abs_diff(now + 300) <= 5), "{until:?} at {now}");
}

#[gpui_kit::test]
fn a_window_that_meets_a_server_that_is_another_keeps_no_record_of_programs(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx, &[&[COUNTER]]);
    close_at(cx, handle, &ws, 0);
    act(cx, handle, &ws, |ws, _, _| {
        ws.closed[0].kept.as_mut().expect("the programs are kept").server ^= 1;
        let live: HashMap<u32, PaneInfo> = [(COUNTER, PaneInfo { kept_secs: Some(300), ..pane_info(COUNTER) })].into();
        ws.kept_restored(&live);
    });
    assert!(ws.read_with(cx, |ws, _| ws.closed[0].kept.is_none()), "a pane of the same number is another program there");
}
