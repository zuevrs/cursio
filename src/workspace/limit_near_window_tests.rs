//! The earlier line of a limit in the Thread in front (`limit_near.rs`, `limits::near`, b2780): a window of the plan that is 80 per cent used is said once in the Thread of that agent, before the
//! limit is hit, and only there. A real window of GPUI's test platform; the Threads are stand-in panes whose program told what an agent tells (nothing real is started and nothing is posted to
//! the system), what the agents said of their limits is handed to the window's look as an argument, as its tick hands it, and what was told is kept in memory or in a folder of the test's own.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit;
use super::*;
use crate::chat::{Event, How, Item};
use crate::limits::{self, Limits, Shown, Window};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

pub(super) type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A moment, on a clock that is the zone of nobody (the offset is 0).
const NOW: i64 = 1_790_000_000;

/// What the program of a Thread of `who` tells when it is up and has answered a message.
pub(super) fn at_rest(who: &str, pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: format!("/w/near/{pane}"), ready: true, session: Some(format!("near-test-{pane}")) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Fine, words: "done".into(), secs: 5 },
    ]
}

/// A window with the Thread of `pane` in front (and, when `behind`, a shell tab in front of it instead), told `then` after it is up.
pub(super) fn window_with_thread(cx: &mut TestAppContext, who: &str, pane: PaneId, behind: bool) -> Opened {
    crate::notify::pretend_active(Some(false));
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[pane - 1], "shell", window, cx);
        tab_of(&mut ws, &[pane], "thread", window, cx);
        ws.active = if behind { 0 } else { 1 };
        ws
    });
    hear(cx, &opened, pane, at_rest(who, pane));
    opened
}

pub(super) fn hear(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, events: Vec<Event>) {
    let terminal = cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// What Claude Code told: the 5 hours `five` used, ending `five_in` seconds after `NOW`, and the week `week` used, ending a day after it. It says no time of its read, so what it said is taken as
/// it is at every moment of a test (a read that is told to be old is not believed: `limits::near`'s own tests hold that).
fn claude_told(five: f32, five_in: i64, week: f32) -> Shown {
    let limits = Limits {
        pools: Vec::new(),
        five_hour: Some(Window { used: five, resets_at: NOW + five_in }),
        week: Some(Window { used: week, resets_at: NOW + 86_400 }),
        month: None,
        seen_at: 0,
        plan: None,
    };
    Shown { claude: Some(limits), codex: None, antigravity: None, cursor: None, grok: None, omp: None }
}

/// The window looks at what the agents said, at `NOW + later`; how many lines it put in Threads.
fn look(cx: &mut TestAppContext, (_, handle, ws): &Opened, shown: &Shown, later: i64) -> usize {
    let told = handle.update(cx, |_, _, cx| ws.update(cx, |ws, cx| ws.look_at_near_limits_with(shown, NOW + later, 0, cx))).expect("the window is open");
    cx.run_until_parked();
    told
}

/// The plain notes that the Thread of `pane` holds, in order.
fn notes(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let terminal = opened.2.read(cx).panes[&pane].terminal.clone();
        let log = terminal.read(cx).chat().expect("a conversation");
        log.items
            .iter()
            .filter_map(|item| match item {
                Item::Note { text, bad: false } => Some(text.clone()),
                _ => None,
            })
            .collect()
    })
}

/// The words of the line for the 5 hours with `used` per cent used, ending `five_in` seconds after `NOW`, when the window looked `later` seconds after `NOW`.
fn five_hour_line(used: u32, five_in: i64, later: i64) -> String {
    let window = Window { used: used as f32, resets_at: NOW + five_in };
    let now = NOW + later;
    format!("5-hour limit is {used}% used. It resets in {} ({}).", limits::reset_in(window, now), crate::testkit::limits::reset_clock(window.resets_at, now, 0))
}

#[gpui_kit::test]
fn a_window_that_is_near_is_told_once_in_the_thread_in_front_and_the_next_window_is_told_again(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, "Claude Code", 91, false);
    assert_eq!(look(cx, &opened, &claude_told(79.9, 3600, 10.0), 0), 0, "79 per cent on the bars is not near");
    assert_eq!(look(cx, &opened, &claude_told(85.0, 3600, 10.0), 1), 1, "80 or more is");
    assert_eq!(notes(cx, &opened, 91), [five_hour_line(85, 3600, 1)], "one plain line in the Thread, with when it resets");
    assert_eq!(look(cx, &opened, &claude_told(97.0, 3600 - 5, 10.0), 6), 0, "the same window read again, a few seconds off, is not told again, whatever it has gone to");
    assert_eq!(look(cx, &opened, &claude_told(10.0, 18_000, 10.0), 3601), 0, "a window that reset is not near");
    assert_eq!(look(cx, &opened, &claude_told(91.0, 7200, 10.0), 7000), 1, "the next five hours are a window of their own, and are told when they come near");
    assert_eq!(notes(cx, &opened, 91).len(), 2);
    assert_eq!(look(cx, &opened, &claude_told(10.0, 7200, 88.0), 7001), 1, "the week is a window as well, told when it comes near");
    assert!(notes(cx, &opened, 91)[2].starts_with("Weekly limit is 88% used. It resets in "), "{:?}", notes(cx, &opened, 91));
}

#[gpui_kit::test]
fn the_line_follows_the_switch_of_what_is_left(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, "Claude Code", 92, false);
    limits::set_showing_left(true);
    assert_eq!(look(cx, &opened, &claude_told(85.0, 3600, 10.0), 0), 1);
    let window = Window { used: 85.0, resets_at: NOW + 3600 };
    assert_eq!(
        notes(cx, &opened, 92),
        [format!("5-hour limit has 15% left. It resets in {} ({}).", limits::reset_in(window, NOW), crate::testkit::limits::reset_clock(window.resets_at, NOW, 0))],
        "what is left, as the bars say it"
    );
}

#[gpui_kit::test]
fn nothing_is_told_with_the_switch_off_and_turning_it_on_says_what_is_near_then(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, "Claude Code", 93, false);
    cx.update(|cx| opened.2.update(cx, |ws, _| ws.config.limit_near = false));
    assert_eq!(look(cx, &opened, &claude_told(95.0, 3600, 10.0), 0), 0, "off: nothing is told");
    assert!(notes(cx, &opened, 93).is_empty());
    cx.update(|cx| opened.2.update(cx, |ws, _| ws.config.limit_near = true));
    assert_eq!(look(cx, &opened, &claude_told(95.0, 3600, 10.0), 5), 1, "off marked nothing as told: the window that is near is told when the switch is turned on");
}

#[gpui_kit::test]
fn only_a_thread_in_front_at_rest_of_the_agent_whose_plan_it_is_is_told(cx: &mut TestAppContext) {
    {
        // The Thread is behind a shell: nobody looks at it.
        let opened = window_with_thread(cx, "Claude Code", 94, true);
        assert_eq!(look(cx, &opened, &claude_told(95.0, 3600, 10.0), 0), 0, "a Thread that is not in front is told nothing");
        cx.update(|cx| opened.2.update(cx, |ws, _| ws.active = 1));
        // A turn is running: a line put into it would be read by nobody and break its rows.
        hear(cx, &opened, 94, vec![Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }]);
        assert_eq!(look(cx, &opened, &claude_told(95.0, 3600, 10.0), 1), 0, "a turn is running");
        hear(cx, &opened, 94, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
        assert_eq!(look(cx, &opened, &claude_told(95.0, 3600, 10.0), 2), 1, "at rest it is told, and what was held back was not marked as told");
    }
    // Another agent's Thread: Claude Code's plan is not Codex's.
    let codex = window_with_thread(cx, "Codex", 95, false);
    assert_eq!(look(cx, &codex, &claude_told(95.0, 3600, 10.0), 0), 0, "Codex told nothing of its limits");
    assert!(notes(cx, &codex, 95).is_empty());
}

/// What the run of a Claude Code Thread tells at its start when it was begun on the account `account` of a store: the name of its folder, and nothing else of it.
pub(super) fn declared_on(account: &str) -> Event {
    use crate::vendors::session_actions::{Route, Said};
    let mut said = Said::starting(1, "claude", Route::Acp);
    said.on_account(Some(&std::path::Path::new("/store/claude").join(account)), true);
    Event::Declared { said }
}

#[gpui_kit::test]
fn a_thread_of_the_first_account_is_not_told_that_the_plan_in_use_is_near_and_is_told_of_its_own_when_it_is_in_use_again(cx: &mut TestAppContext) {
    // Two accounts of Claude Code that are made up, in a store of the test's own: the first is in use when they are added.
    let store = std::env::temp_dir().join(format!("cursio-limit-near-accounts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    std::fs::create_dir_all(&store).unwrap();
    let claude = crate::sessions::Product::Claude;
    crate::accounts::add_in(&store, claude, "first", NOW).unwrap();
    crate::accounts::add_in(&store, claude, "second", NOW).unwrap();
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    let opened = window_with_thread(cx, "Claude Code", 98, false);
    hear(cx, &opened, 98, vec![declared_on("first")]);

    // The second account is in use and what Claude Code told is its plan, near its end: a Thread that was begun on the first is on another plan, and is told nothing of this one.
    crate::accounts::use_profile_in(&store, claude, "second", NOW).unwrap();
    assert_eq!(look(cx, &opened, &claude_told(95.0, 3600, 10.0), 0), 0, "the plan in use is not the Thread's");
    assert!(notes(cx, &opened, 98).is_empty());
    // The first account is in use again, and its plan is near: the Thread is told, once.
    crate::accounts::use_profile_in(&store, claude, "first", NOW).unwrap();
    assert_eq!(look(cx, &opened, &claude_told(85.0, 7200, 10.0), 1), 1, "its own plan");
    assert_eq!(notes(cx, &opened, 98), [five_hour_line(85, 7200, 1)]);
    assert_eq!(look(cx, &opened, &claude_told(86.0, 7200, 10.0), 2), 0, "and not again for the same window");
    let _ = std::fs::remove_dir_all(&store);
}

#[gpui_kit::test]
fn a_thread_that_told_nothing_of_its_account_is_told_of_the_plan_in_use_as_before(cx: &mut TestAppContext) {
    let store = std::env::temp_dir().join(format!("cursio-limit-near-accounts-none-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    std::fs::create_dir_all(&store).unwrap();
    let claude = crate::sessions::Product::Claude;
    crate::accounts::add_in(&store, claude, "first", NOW).unwrap();
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    // No `Declared` is heard: a program of an older build told nothing of its account, and the plan in use is the one that it is taken to be on.
    let opened = window_with_thread(cx, "Claude Code", 99, false);
    assert_eq!(look(cx, &opened, &claude_told(85.0, 3600, 10.0), 0), 1);
    let _ = std::fs::remove_dir_all(&store);
}

#[gpui_kit::test]
fn a_window_that_was_told_before_the_app_was_closed_is_not_told_again_when_it_opens(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("cursio-limit-near-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let _kept_in = crate::testkit::limits::near::keep_in(&dir);
    {
        let opened = window_with_thread(cx, "Claude Code", 96, false);
        assert_eq!(look(cx, &opened, &claude_told(85.0, 3600, 10.0), 0), 1);
    }
    let again = window_with_thread(cx, "Claude Code", 97, false);
    assert_eq!(look(cx, &again, &claude_told(86.0, 3600, 10.0), 30), 0, "the file of what was told says so: the same window is not told twice across a restart");
    assert_eq!(look(cx, &again, &claude_told(86.0, 3600 + 5 * 3600, 10.0), 60), 1, "and the next window is");
    let _ = std::fs::remove_dir_all(&dir);
}
