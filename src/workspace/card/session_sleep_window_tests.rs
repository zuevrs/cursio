//! Snoozing a session in the window, through the real input path and on clocks that move only when a test moves them: the menu of times and its Undo, the funnel's line for the snoozed ones, a row
//! that comes back at its time (by the window's own timer, and by a look after a night that no timer saw), by a clock that was set back, and early when its agent asks or fails, what ends a snooze
//! (archive, opening, deleting, Unsnooze, another window's change), and what a snooze never touches (the marks of a session, its pane, its agent). The rules are with their code (`session_snooze`,
//! `session_sleep_tests`); these say that the window does what they say. No agent is started: a pane is given a session and a state, as the server tells the window.

use super::past_rows_tests::{column, rows};
use super::session_agent::ANSWER;
use super::session_archive_tests::{described, key, line_of, mark_of, panel, past as archive_past, point_at, settle, ROOT};
use super::session_marks::Edit;
use super::*;
use crate::acp::Kept;
use crate::session_snooze::{self as snooze, Stand, Whose, Why};
use crate::testkit::steps::wait;
use crate::wire::{AgentState, PaneStatus};
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::UNIX_EPOCH;

/// 12:00 on 2026-10-14 for a person whose clock is three hours ahead of UTC (09:00 UTC), in seconds since 1970.
const NOON: u64 = 1_791_968_400;
const HOUR: i64 = 3_600_000;

/// The instant `seconds` after the noon of the test (before it, when negative).
fn wall_at(seconds: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOON.saturating_add_signed(seconds))
}

/// What a test holds while it runs: the wall clock of the lists at the noon of a fixed day, and the person's clock three hours ahead of UTC wherever the test runs, so that the times that the
/// menu offers and the words that say them are the same on every machine. The virtual clock of the window (`widgets::advance_clock`) moves both on.
fn at_noon() -> (impl Sized, impl Sized) {
    (crate::testkit::sessions::pin_wall_in_test(wall_at(0)), crate::testkit::zone::local_in_test(crate::zone::Zone::fixed("test", 3 * 3600)))
}

/// A session of Claude Code that was last at work `minutes` before the noon of the test: its age is counted on the clock that the test pinned.
fn past(id: &str, title: &str, minutes: u64) -> sessions::Past {
    sessions::Past { at: wall_at(0) - Duration::from_secs(60 * minutes), ..archive_past(id, title, minutes) }
}

/// The window counts as the one the person is in while this lives, so that what an agent says is not told to the system's banners.
struct Looking;

impl Looking {
    fn now() -> Looking {
        crate::notify::pretend_active(Some(true));
        Looking
    }
}

impl Drop for Looking {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// The file of the snoozes is the person's one for the whole run of the tests: a test starts with none and leaves none, so that no other test is shown a line of this one's. The windows of
/// the tests take turns (`crate::probe::lock_window`), and this is let go of before the turn is.
struct Fresh;

impl Fresh {
    fn file() -> Fresh {
        let _ = std::fs::remove_file(snooze::path());
        Fresh
    }
}

impl Drop for Fresh {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(snooze::path());
    }
}

/// What the file of the snoozes says of a session now: the file is what every window of the person goes by.
fn stand(session: &sessions::Past) -> Stand {
    let key = key(session);
    snooze::load(&snooze::path()).stand(&Whose { computer: None, account: None, project: &session.cwd, session: &key }, snooze::now_ms())
}

fn asleep(session: &sessions::Past) -> bool {
    matches!(stand(session), Stand::Asleep { .. })
}

/// The row of a session as the list keeps it, asleep or not: what the menu of a row hands to its lines.
fn row(cx: &mut TestAppContext, view: &Entity<Workspace>, session: &sessions::Past) -> (Item, Seen) {
    cx.update(|cx| {
        let cached = view.read(cx).cached_sessions(Path::new(ROOT), cx).expect("the list has been read");
        let at = cached.items.iter().position(|item| item.key == key(session)).expect("the session is an item of the list");
        (cached.items[at].clone(), cached.rows[at].clone())
    })
}

/// A line of the menu of times was chosen for the session: `until` is its time (none: until it needs the person).
fn put_to_sleep(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, session: &sessions::Past, until: Option<i64>) {
    let (item, seen) = row(cx, view, session);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.snooze_session(&item, &seen, until, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Minutes go by, a minute at a time: the timer of the window waits for a minute at most, on the clock of the executor, and the lists are read by the virtual clock.
fn pass(cx: &mut TestAppContext, minutes: u64) {
    for _ in 0..minutes {
        wait(cx, Duration::from_secs(60));
    }
}

/// The window reads its files again now, as it does every few seconds while it is drawn.
fn look(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.marks_at = None;
            ws.card_read_marks(cx);
        })
    });
    cx.run_until_parked();
}

/// Whether the window has set a timer for a snooze that comes to its time.
fn timer_is_set(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).files.card.snooze_wake.is_some())
}

/// The titles of the rows that the list has now, in its order, as the harness tells them.
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    described(cx, view).lines().filter(|line| line.starts_with("session ")).filter_map(|line| Some(line.split_once('"')?.1.split_once('"')?.0.to_string())).collect()
}

/// What the window tells the person in a line at the foot (`WorkspaceEvent::Tell`), from now on.
fn told_from_now_on(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Rc<RefCell<Vec<String>>> {
    let told = Rc::new(RefCell::new(Vec::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    told
}

/// The lines among those told that say that snoozes came back.
fn back_lines(told: &Rc<RefCell<Vec<String>>>) -> Vec<String> {
    told.borrow().iter().filter(|line| line.starts_with("Back from snooze") || line.ends_with("snoozed Threads are back")).cloned().collect()
}

/// The menu of the row at `ix` opened with the pointer on it and a press of its dots, and the names of its lines.
fn menu_of(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> Vec<String> {
    point_at(cx, handle, &format!("session-earlier-{ix}"));
    click(cx, handle, "session-", &format!("session-menu-{ix}"));
    cx.executor().run_until_parked();
    drawn(cx, handle, "session-menu-")
}

/// The menu that is open is put away.
fn close_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_session_menu(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The pane of tab `tab` is in the session `id` and its agent is in `state`, as an agent that was started in a tab by hand says through its hooks.
fn give_session(cx: &mut TestAppContext, view: &Entity<Workspace>, tab: usize, id: &str, state: AgentState) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let pane = ws.tabs[tab].focused;
            let status = PaneStatus {
                state,
                message: None,
                serial: 1,
                task: None,
                activity: None,
                agent: Some("Claude Code".to_string()),
                subagents: Vec::new(),
                session: None,
                doing: None,
            };
            let pane = ws.panes.get_mut(&pane).expect("a pane of the window");
            pane.terminal.update(cx, |terminal, _| {
                terminal.status = Some(status);
                terminal.resumes(id.to_string());
            });
            cx.notify();
        })
    });
}

/// The agent of the pane of tab `tab` says it is in `state`, after it was in `was`, as the server tells the window (`status_changed`).
fn says(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, tab: usize, was: AgentState, state: AgentState) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let pane = ws.tabs[tab].focused;
            let terminal = ws.panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, _| {
                if let Some(status) = terminal.status.as_mut() {
                    status.state = state;
                }
            });
            ws.status_changed(pane, Some(was), window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The program of the pane of tab `tab` is over.
fn end_the_pane(cx: &mut TestAppContext, view: &Entity<Workspace>, tab: usize) {
    cx.update(|cx| {
        let terminal = {
            let ws = view.read(cx);
            ws.panes[&ws.tabs[tab].focused].terminal.clone()
        };
        terminal.update(cx, |terminal, cx| {
            terminal.exited = Some(0);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// How the panes of the window stand: each with its terminal (told apart by the entity that it is) and whether its program is over, and how many tabs there are.
fn the_panes(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Vec<(u64, u64, bool)>, usize) {
    cx.update(|cx| {
        let ws = view.read(cx);
        let mut panes: Vec<(u64, u64, bool)> = ws.panes.iter().map(|(id, pane)| (*id as u64, pane.terminal.entity_id().as_u64(), pane.terminal.read(cx).exited.is_some())).collect();
        panes.sort();
        (panes, ws.tabs.len())
    })
}

#[gpui_kit::test]
fn the_menu_of_a_row_has_snooze_with_times_on_the_persons_clock_and_a_snoozed_row_leaves_the_list_and_an_undo_puts_it_back(cx: &mut TestAppContext) {
    let _noon = at_noon();
    let list = vec![past("nap-a-0", "Fix the loader", 30), past("nap-a-1", "Write the changelog", 90), past("nap-a-2", "Tune the build", 150)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    let _fresh = Fresh::file();
    look(cx, &view);
    settle(cx, handle);
    let told = told_from_now_on(cx, &view);
    assert_eq!(listed(cx, &view), ["Fix the loader", "Write the changelog", "Tune the build"]);

    let lines = menu_of(cx, handle, 1);
    assert!(lines.iter().any(|name| name == "session-menu-snooze"), "the menu has the line: {lines:?}");
    assert!(!lines.iter().any(|name| name == "session-menu-unsnooze"), "and not its opposite: {lines:?}");
    let at = spots(cx, handle, "session-menu-");
    assert!(at["session-menu-hide"][1] < at["session-menu-snooze"][1], "it stands with the lines that put a row away, under Archive: {at:?}");
    click(cx, handle, "session-menu-", "session-menu-snooze");
    cx.executor().run_until_parked();
    let times = drawn(cx, handle, "session-snooze-");
    for name in ["hour", "hours3", "evening", "tomorrow", "week", "event"] {
        assert!(times.contains(&format!("session-snooze-{name}")), "{name} is one of the times: {times:?}");
    }
    click(cx, handle, "session-snooze-", "session-snooze-hour");
    cx.executor().run_until_parked();

    assert_eq!(listed(cx, &view), ["Fix the loader", "Tune the build"], "the row is out of the list and the others stay");
    assert_eq!(rows(cx, handle).len(), 2, "and out of what is drawn");
    assert!(
        matches!(stand(&list[1]), Stand::Asleep { until: Some(until) } if until % 60_000 == 0 && (59 * 60_000..=61 * 60_000).contains(&(until - snooze::now_ms()))),
        "it sleeps for an hour, to a whole minute: {:?}",
        stand(&list[1])
    );
    let said = told.borrow().clone();
    assert_eq!(said.len(), 1, "one line says it: {said:?}");
    assert!(said[0].starts_with("Snoozed until 13:0"), "on the person's clock, which is three hours ahead of UTC: {said:?}");
    let line = cx.update(|cx| view.read(cx).notice_report());
    assert!(line.contains("Snoozed until") && line.contains("button \"Undo\""), "the line has an Undo: {line}");
    assert!(list.iter().all(|session| mark_of(cx, &view, session).is_none()), "a snooze is no archive, no pin and no hiding: no mark was made");

    // A time that went by while the menu stood open is refused with a word, and nothing is made.
    put_to_sleep(cx, handle, &view, &list[2], Some(snooze::now_ms() - 1000));
    assert_eq!(stand(&list[2]), Stand::Awake);
    assert_eq!(told.borrow().last().map(String::as_str), Some("That time has already passed"));

    click(cx, handle, "session-snooze-undo", "session-snooze-undo");
    cx.executor().run_until_parked();
    assert_eq!(stand(&list[1]), Stand::Awake, "the Undo puts it back");
    assert_eq!(listed(cx, &view), ["Fix the loader", "Write the changelog", "Tune the build"], "in the place that its time gives it");
    assert!(line_of(&described(cx, &view), "Write the changelog").starts_with("session 1:"));
}

#[gpui_kit::test]
fn the_funnel_has_a_line_for_the_snoozed_ones_only_while_some_sleep_and_a_row_found_by_it_is_brought_back_by_its_menu(cx: &mut TestAppContext) {
    let _noon = at_noon();
    let list = vec![past("nap-b-0", "Fix the loader", 30), past("nap-b-1", "Write the changelog", 90)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    let _fresh = Fresh::file();
    look(cx, &view);
    settle(cx, handle);

    click(cx, handle, "session", "sessions-filter");
    assert!(!drawn(cx, handle, "sessions-state-").contains(&"sessions-state-snoozed".to_string()), "nothing sleeps: the line would do nothing");
    close_menu(cx, handle, &view);

    put_to_sleep(cx, handle, &view, &list[0], None);
    assert_eq!(listed(cx, &view), ["Write the changelog"], "the snoozed row is out of the list");
    click(cx, handle, "session", "sessions-filter");
    assert!(drawn(cx, handle, "sessions-state-").contains(&"sessions-state-snoozed".to_string()), "the line is there while one sleeps");
    click(cx, handle, "sessions-state-", "sessions-state-snoozed");
    cx.executor().run_until_parked();
    assert_eq!(listed(cx, &view), ["Fix the loader"], "the line lists the snoozed ones, and only them");
    let out = described(cx, &view);
    assert!(out.contains("sessions snoozed: 1 asleep, 0 back, listed"), "{out}");
    assert!(line_of(&out, "Fix the loader").contains("snoozed "), "{out}");

    let lines = menu_of(cx, handle, 0);
    assert!(lines.iter().any(|name| name == "session-menu-unsnooze"), "{lines:?}");
    assert!(!lines.iter().any(|name| name == "session-menu-snooze"), "a row that sleeps is not snoozed again: {lines:?}");
    click(cx, handle, "session-menu-", "session-menu-unsnooze");
    cx.executor().run_until_parked();
    assert_eq!(stand(&list[0]), Stand::Awake);
    assert!(listed(cx, &view).is_empty(), "the funnel still asks for the snoozed ones, and none sleeps");
    click(cx, handle, "session", "sessions-filter");
    assert!(drawn(cx, handle, "sessions-state-").contains(&"sessions-state-snoozed".to_string()), "the line stays while it is chosen, to be let go of");
    click(cx, handle, "sessions-state-", "sessions-state-snoozed");
    cx.executor().run_until_parked();
    assert_eq!(listed(cx, &view), ["Fix the loader", "Write the changelog"], "let go of, both are listed");
}

#[gpui_kit::test]
fn a_snooze_comes_back_at_its_time_by_the_windows_own_timer_once_with_one_line_and_no_timer_waits_while_none_sleeps(cx: &mut TestAppContext) {
    let _noon = at_noon();
    let list: Vec<sessions::Past> = (0..3).map(|n| past(&format!("nap-c-{n}"), &format!("Session nap-c {n}"), 30 + 30 * n)).collect();
    let (_guard, handle, view) = column(cx, false, list.clone());
    let _fresh = Fresh::file();
    look(cx, &view);
    settle(cx, handle);
    let told = told_from_now_on(cx, &view);
    assert!(!timer_is_set(cx, &view), "nothing sleeps, so nothing is waited for");

    let now = snooze::now_ms();
    let (hour, three_hours) = (now + HOUR, now + 3 * HOUR);
    put_to_sleep(cx, handle, &view, &list[0], Some(hour));
    put_to_sleep(cx, handle, &view, &list[1], Some(three_hours));
    assert!(timer_is_set(cx, &view), "a timer waits for the nearer one");
    assert_eq!(rows(cx, handle).len(), 1, "two rows are out of the list of tabs");

    pass(cx, 59);
    assert!(back_lines(&told).is_empty() && rows(cx, handle).len() == 1, "a minute before its time nothing is back: {:?}", back_lines(&told));
    pass(cx, 5);
    assert_eq!(back_lines(&told), ["Back from snooze: Session nap-c 0"], "at its time the window brings it back by itself, with one line");
    assert_eq!(rows(cx, handle).len(), 2);
    assert!(matches!(stand(&list[0]), Stand::Woke(woke) if woke.at == hour && woke.why == Why::Time), "{:?}", stand(&list[0]));
    pass(cx, 30);
    assert_eq!(back_lines(&told).len(), 1, "once: the time is not told again");
    assert!(timer_is_set(cx, &view), "the other still waits");
    pass(cx, 89);
    assert_eq!(back_lines(&told), ["Back from snooze: Session nap-c 0", "Back from snooze: Session nap-c 1"]);
    assert_eq!(rows(cx, handle).len(), 3, "all three are in the list of tabs again");
    assert!(!timer_is_set(cx, &view), "none sleeps any more, so none is waited for");
}

#[gpui_kit::test]
fn a_look_after_a_night_that_no_timer_saw_brings_the_row_back_once_and_a_clock_that_was_set_back_does_too(cx: &mut TestAppContext) {
    let _noon = at_noon();
    let list = vec![past("nap-d-0", "Fix the loader", 30), past("nap-d-1", "Write the changelog", 90), past("nap-d-2", "Tune the build", 150)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    let _fresh = Fresh::file();
    look(cx, &view);
    settle(cx, handle);
    let told = told_from_now_on(cx, &view);
    let until = snooze::now_ms() + 8 * HOUR;
    put_to_sleep(cx, handle, &view, &list[0], Some(until));
    put_to_sleep(cx, handle, &view, &list[1], Some(snooze::now_ms() + 48 * HOUR));
    assert_eq!(listed(cx, &view), ["Tune the build"]);

    // The night: the computer slept, so no timer of the window went off, and the clock moved on all the same.
    crate::widgets::advance_clock(Duration::from_secs(10 * 3600));
    assert_eq!(listed(cx, &view), ["Tune the build"], "nobody has looked: the window has not been asked");
    look(cx, &view);
    assert_eq!(listed(cx, &view), ["Fix the loader", "Tune the build"], "the look brings back what came due in the night");
    assert_eq!(back_lines(&told), ["Back from snooze: Fix the loader"]);
    assert!(matches!(stand(&list[0]), Stand::Woke(woke) if woke.at == until && woke.why == Why::Time), "it says when it was due, and not when it was looked at: {:?}", stand(&list[0]));
    assert!(line_of(&described(cx, &view), "Fix the loader").contains("woke "), "and the row says it came back");
    look(cx, &view);
    look(cx, &view);
    assert_eq!(back_lines(&told).len(), 1, "once, however often it is looked at");

    // The clock is set back to before the moment that the other snooze was made: it comes back at once and says why.
    let _back = crate::testkit::sessions::pin_wall_in_test(wall_at(-3 * 86_400));
    look(cx, &view);
    assert!(matches!(stand(&list[1]), Stand::Woke(woke) if woke.why == Why::Clock), "{:?}", stand(&list[1]));
    assert_eq!(listed(cx, &view), ["Fix the loader", "Write the changelog", "Tune the build"]);
    assert_eq!(back_lines(&told).len(), 2);
}

#[gpui_kit::test]
fn the_words_of_a_snoozes_time_follow_the_persons_clock_and_the_moment_does_not_move(cx: &mut TestAppContext) {
    let _noon = at_noon();
    let list = vec![past("nap-j-0", "Fix the loader", 30)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    let _fresh = Fresh::file();
    look(cx, &view);
    settle(cx, handle);
    put_to_sleep(cx, handle, &view, &list[0], Some(snooze::now_ms() + HOUR));
    let (item, seen) = row(cx, &view, &list[0]);
    let said = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).snooze_meta(&item, &seen, "5m".to_string()));
    let before = stand(&list[0]);
    let here = said(cx);
    assert!(here.starts_with("Until 13:0"), "{here}");
    // The person's clock changes (a flight east): the same moment is read as another hour of the day, and it is still the same moment.
    let _east = crate::testkit::zone::local_in_test(crate::zone::Zone::fixed("east", 5 * 3600));
    let there = said(cx);
    assert!(there.starts_with("Until 15:0"), "{there}");
    assert_eq!(stand(&list[0]), before, "the moment is the same");
}

#[gpui_kit::test]
fn an_agent_that_asks_or_fails_ends_the_snooze_of_its_session_once_work_and_a_finished_turn_do_not_and_no_pane_is_touched(cx: &mut TestAppContext) {
    let _noon = at_noon();
    let list: Vec<sessions::Past> = (0..3).map(|n| past(&format!("nap-e-{n}"), &format!("Session nap-e {n}"), 30 + 30 * n)).collect();
    let (_guard, handle, view) = column(cx, false, list.clone());
    let _fresh = Fresh::file();
    let _looking = Looking::now();
    look(cx, &view);
    settle(cx, handle);
    for session in &list {
        put_to_sleep(cx, handle, &view, session, None);
    }
    assert!(rows(cx, handle).is_empty(), "all three sleep until they need the person");
    // Each is taken up by an agent that was started in a tab by hand and says which session it is: the session of a pane is no past row while the pane lasts.
    for (tab, session) in list.iter().enumerate() {
        give_session(cx, &view, tab, &session.id, AgentState::Working);
    }
    let panes = the_panes(cx, &view);
    // What the agents say has to be later than the snooze.
    wait(cx, Duration::from_secs(60));
    says(cx, handle, &view, 0, AgentState::Working, AgentState::Working);
    says(cx, handle, &view, 1, AgentState::Working, AgentState::Done);
    assert!(list.iter().all(asleep), "a state that did not change and a finished turn wake nobody: {:?}", list.iter().map(stand).collect::<Vec<_>>());
    says(cx, handle, &view, 0, AgentState::Working, AgentState::Waiting);
    says(cx, handle, &view, 2, AgentState::Working, AgentState::Error);
    assert!(matches!(stand(&list[0]), Stand::Woke(woke) if woke.why == Why::Asked), "a question ends it: {:?}", stand(&list[0]));
    assert!(asleep(&list[1]), "the one that only finished a turn still sleeps");
    assert!(matches!(stand(&list[2]), Stand::Woke(woke) if woke.why == Why::Failed), "an error ends it: {:?}", stand(&list[2]));
    let first = stand(&list[0]);
    wait(cx, Duration::from_secs(60));
    says(cx, handle, &view, 0, AgentState::Waiting, AgentState::Working);
    says(cx, handle, &view, 0, AgentState::Working, AgentState::Error);
    assert_eq!(stand(&list[0]), first, "once: it came back for the first thing, and the next changes nothing");
    assert_eq!(the_panes(cx, &view), panes, "no pane was made, closed or ended, and none has another terminal: no agent was touched");

    // The programs are over: the rows that came back are in the list, and the one that still sleeps is not.
    for tab in 0..3 {
        end_the_pane(cx, &view, tab);
    }
    settle(cx, handle);
    assert_eq!(listed(cx, &view), ["Session nap-e 0", "Session nap-e 2"]);
    assert_eq!(rows(cx, handle).len(), 2);
}

#[gpui_kit::test]
fn archiving_opening_deleting_or_unsnoozing_ends_a_snooze_a_pin_is_left_alone_and_another_windows_snooze_is_followed(cx: &mut TestAppContext) {
    let _noon = at_noon();
    let list: Vec<sessions::Past> = (0..6).map(|n| past(&format!("nap-f-{n}"), &format!("Session nap-f {n}"), 30 + 30 * n)).collect();
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    let _fresh = Fresh::file();
    let _looking = Looking::now();
    look(cx, &view);
    settle(cx, handle);

    // A pinned row that is snoozed is out of the list and keeps its pin; it takes its place at the top when it is back.
    cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&list[0]), Edit::Pin(true), cx)));
    put_to_sleep(cx, handle, &view, &list[0], None);
    assert!(!listed(cx, &view).contains(&"Session nap-f 0".to_string()), "a pin does not keep a row in a list that it is put away from");
    let (item, seen) = row(cx, &view, &list[0]);
    cx.update(|cx| view.update(cx, |ws, cx| ws.unsnooze_session(&item, &seen, cx)));
    assert_eq!(stand(&list[0]), Stand::Awake);
    assert!(mark_of(cx, &view, &list[0]).is_some_and(|mark| mark.pinned && !mark.hidden), "the pin is as it was");
    assert_eq!(listed(cx, &view)[0], "Session nap-f 0", "pinned, so first");

    // Archiving a snoozed session ends the snooze: it is in the fold, and not also asleep.
    put_to_sleep(cx, handle, &view, &list[1], None);
    let (item, _) = row(cx, &view, &list[1]);
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_session_archive(&item, cx)));
    assert_eq!(stand(&list[1]), Stand::Awake, "archived: no longer snoozed");
    assert!(mark_of(cx, &view, &list[1]).is_some_and(|mark| mark.hidden), "it is in the fold");

    // Opening a session, whichever way (all come through `session_taken_up`), ends it.
    put_to_sleep(cx, handle, &view, &list[2], None);
    cx.update(|cx| view.update(cx, |ws, cx| ws.session_taken_up(&key(&list[2]), cx)));
    assert_eq!(stand(&list[2]), Stand::Awake, "taken up: no longer snoozed");

    // A snooze that another window made is the list's at its next look.
    let (item, _) = row(cx, &view, &list[4]);
    let made = snooze::edit(&snooze::path(), |all| all.snooze(&Whose { computer: None, account: None, project: &item.cwd, session: &item.key }, None, snooze::now_ms()));
    assert!(made.saved.is_ok(), "the file of the other window is written");
    look(cx, &view);
    assert!(!listed(cx, &view).contains(&"Session nap-f 4".to_string()), "it is out of this window's list too");

    // News of a session that has no snooze writes nothing.
    give_session(cx, &view, 0, &list[5].id, AgentState::Working);
    let before = snooze::load(&snooze::path());
    wait(cx, Duration::from_secs(60));
    says(cx, handle, &view, 0, AgentState::Working, AgentState::Waiting);
    assert_eq!(snooze::load(&snooze::path()), before, "an agent that asks, in a session that sleeps in no list, changes nothing");

    // Deleting it by its agent ends it. A snoozed row is found by the funnel's line, and its menu has the line that deletes.
    put_to_sleep(cx, handle, &view, &list[3], None);
    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "sessions-state-", "sessions-state-snoozed");
    cx.executor().run_until_parked();
    assert_eq!(listed(cx, &view)[0], "Session nap-f 3", "the snoozed ones are listed, the newest first");
    ANSWER.with(|slot| *slot.borrow_mut() = Some(Kept::Done));
    menu_of(cx, handle, 0);
    click(cx, handle, "session-menu-", "session-menu-delete");
    cx.executor().run_until_parked();
    click(cx, handle, "session-delete-", "session-delete-yes");
    cx.executor().run_until_parked();
    ANSWER.with(|slot| *slot.borrow_mut() = None);
    assert_eq!(stand(&list[3]), Stand::Awake, "the agent has deleted it: nothing is left to come back");
}

#[gpui_kit::test]
fn two_folders_that_have_a_thread_of_the_same_name_are_snoozed_one_at_a_time(cx: &mut TestAppContext) {
    let _noon = at_noon();
    let mut first = past("nap-i-0", "Fix the tests", 30);
    first.cwd = PathBuf::from(ROOT).join("a").join("api");
    let mut second = past("nap-i-1", "Fix the tests", 60);
    second.cwd = PathBuf::from(ROOT).join("b").join("api");
    let list = vec![first.clone(), second.clone()];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    let _fresh = Fresh::file();
    look(cx, &view);
    settle(cx, handle);
    assert_eq!(listed(cx, &view), ["Fix the tests", "Fix the tests"]);

    put_to_sleep(cx, handle, &view, &list[0], None);
    assert!(asleep(&list[0]) && stand(&list[1]) == Stand::Awake, "the Thread of the same name in the other folder is awake");
    let shown = cx.update(|cx| view.read(cx).shown_earlier_rows(Path::new(ROOT), cx));
    assert_eq!(shown.iter().map(|(item, _)| item.cwd.clone()).collect::<Vec<_>>(), [second.cwd.clone()], "and it is the one that is listed");
    put_to_sleep(cx, handle, &view, &list[1], None);
    assert!(listed(cx, &view).is_empty(), "both are out of the list once both are snoozed");
    let (item, seen) = row(cx, &view, &list[0]);
    cx.update(|cx| view.update(cx, |ws, cx| ws.unsnooze_session(&item, &seen, cx)));
    let shown = cx.update(|cx| view.read(cx).shown_earlier_rows(Path::new(ROOT), cx));
    assert_eq!(shown.iter().map(|(item, _)| item.cwd.clone()).collect::<Vec<_>>(), [first.cwd.clone()], "unsnoozing one brings back that one");
}
