//! The shell's side of a Thread whose limit has reset (`shell.rs` takes `WorkspaceEvent::LimitReset`, `asking.rs` does what `Continue` and
//! `Open` ask): the banner it is told with, what each button does, and what the switch of the buttons gives. The shell is GPUI's test
//! platform over a session that is closed, in the offscreen shape; the pane is a stand-in whose program told what an agent tells, nothing
//! is started, and no banner of the system is posted (a scripted shell only keeps the record that it would have). When the window looks at
//! the Thread is told as an argument, as its tick tells it, so no test waits for a clock. What the window decides to tell and when is in
//! `workspace/limit_resume_window_tests.rs`; what the Thread does with `continue` is in `chat_ui/window_tests/banner_continue.rs`.

use super::*;
use crate::chat::{Event, How, Input};
use crate::chat_ui::ChatView;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The pane of the Thread, a number that the window's own first pane does not have (and that `banner_buttons_tests` does not use).
const PANE: u32 = 87;
const NOW: i64 = 1_790_000_000;
const STOPPED: i64 = NOW + 10;
const RESET: i64 = STOPPED + 7200;
const LIMIT: &str = "it failed: You've hit your usage limit. Try again in 2 hours.";

/// The window's shell over a workspace that starts nothing, with this config, and the window away: a banner is told only then.
fn opened(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    crate::notify::pretend_active(Some(false));
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// What the program of a Thread tells when it is up and has done what it was asked. What a Thread has written is kept under its session, its
/// pane and its folder (and by the whole test process), so these have a folder and a session of their own.
fn told() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: format!("/w/limit-shell/{PANE}"), ready: true, session: Some(format!("limit-shell-test-{PANE}")) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Done { how: How::Fine, words: "done".into(), secs: 5 },
    ]
}

/// The Thread's pane is made in a tab of its own, and its program tells these.
fn begin(cx: &mut TestAppContext, o: &Opened, events: Vec<Event>) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.thread_for_test(PANE, &events, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
}

/// The pane's program tells more, and the pane says that it changed.
fn hear(cx: &mut TestAppContext, o: &Opened, events: Vec<Event>) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(PANE).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The window looks at its Threads at the time `now`, as its tick does.
fn look(cx: &mut TestAppContext, o: &Opened, now: i64) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.look_at_limits_at(now, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
}

/// What a script's `banner BUTTON` does. Whether there was a banner to press.
fn press(cx: &mut TestAppContext, o: &Opened, button: &str) -> bool {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.press_banner(button, window, cx))).expect("the window is open")
}

/// What `last` says: the labels of the buttons of the last banner that has a record of its own, and the kind, title and body of the last note.
type Told = (Option<Vec<&'static str>>, Option<(&'static str, String, String)>);

/// The labels of the buttons of the last banner that has a record of its own, and the kind, title and body of the last note told.
fn last(cx: &mut TestAppContext, o: &Opened) -> Told {
    o.shell.read_with(cx, |shell, _| {
        (
            shell.notifier.last_banner_offer().map(|(buttons, _)| buttons),
            shell.notifier.last().map(|note| (note.kind.word(), note.title.clone(), note.body.clone())),
        )
    })
}

fn told_count(cx: &mut TestAppContext, o: &Opened) -> usize {
    o.shell.read_with(cx, |shell, _| shell.notifier.count())
}

/// How many times the Thread was told to go on, in the words the button says.
fn continued() -> usize {
    ChatView::said_so().into_iter().filter(|said| matches!(said, Input::Say { text, .. } if text == "continue")).count()
}

fn notice(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).notice_text_for_test())
}

fn front(cx: &mut TestAppContext, o: &Opened) -> Option<u32> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).front_pane_for_test())
}

/// A shell with a Thread that ran into its limit, which says it resets in two hours, and the window has read it. The Thread is behind
/// another tab, as when the person works elsewhere.
fn stopped(cx: &mut TestAppContext, config: Config) -> Opened {
    let o = opened(cx, config);
    begin(cx, &o, told());
    // The window looks until the Thread is at rest, and then the Thread runs into the limit: that stop is news.
    look(cx, &o, NOW);
    look(cx, &o, NOW + 1);
    hear(cx, &o, vec![Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Done { how: How::Failed, words: LIMIT.into(), secs: 4 }]);
    look(cx, &o, STOPPED);
    ChatView::forget_told();
    o
}

#[gpui_kit::test]
fn the_reset_is_told_once_at_its_time_with_continue_and_open_and_a_script_reads_it(cx: &mut TestAppContext) {
    let o = stopped(cx, Config::default());
    assert_eq!(told_count(cx, &o), 0, "nothing is told while the limit holds");
    look(cx, &o, RESET - 1);
    assert_eq!(told_count(cx, &o), 0);

    look(cx, &o, RESET);
    let (buttons, note) = last(cx, &o);
    assert_eq!(buttons, Some(vec!["Continue", "Open"]), "go on first, then the way to the pane");
    let (kind, title, body) = note.expect("a banner was told");
    assert_eq!(kind, "limit-reset");
    // Mended to the new fact: the title is where the Thread is (its project and its tab) like the title of every banner of a pane, and the body says what happened.
    assert!(!title.trim().is_empty(), "it says where the Thread is: {title}");
    assert!(body.starts_with("Claude Code") && body.ends_with("It stopped at its limit and can go on"), "who it is, then what happened: {body}");
    let report = o.shell.read_with(cx, |shell, cx| shell.report(cx));
    assert!(report.contains("notified: 1\n") && report.contains(&format!("last: limit-reset | - | {title}")), "a script reads it: {report}");
    assert!(report.contains("buttons: Continue, Open\n"), "{report}");

    // Once: not at the next look, not a day later.
    look(cx, &o, RESET + 1);
    look(cx, &o, RESET + 86_400);
    assert_eq!(told_count(cx, &o), 1);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn continue_says_the_word_to_that_thread_once_and_does_not_bring_the_window_forward(cx: &mut TestAppContext) {
    let o = stopped(cx, Config::default());
    look(cx, &o, RESET);
    let before = front(cx, &o);
    assert_ne!(before, Some(PANE), "the Thread is behind another tab");
    assert!(press(cx, &o, "continue"), "there was a banner to press");
    assert_eq!(continued(), 1, "the Thread was told `continue`, as a Send of the person's says it");
    assert_eq!(front(cx, &o), before, "and nothing came to the front for it");
    // The session of this window is down, as a far computer's is when its link drops: the window says that it did not go, and the
    // button is still there to press when the link is back.
    assert_eq!(notice(cx, &o).as_deref(), Some("Not sent: reconnecting"));
    assert!(press(cx, &o, "continue"));
    assert_eq!(continued(), 2, "a press that did not go is not used up");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn open_brings_the_pane_up_and_a_click_does_too(cx: &mut TestAppContext) {
    let o = stopped(cx, Config::default());
    look(cx, &o, RESET);
    assert_ne!(front(cx, &o), Some(PANE));
    assert!(press(cx, &o, "open"));
    assert_eq!(front(cx, &o), Some(PANE), "Open brings the pane that the banner is about");
    assert_eq!(continued(), 0, "and says nothing to the agent");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn continue_is_refused_for_a_thread_that_went_on_after_the_banner_and_says_so_in_the_window(cx: &mut TestAppContext) {
    let o = stopped(cx, Config::default());
    look(cx, &o, RESET);
    // The person sent something of their own after the banner was told, and the agent is at work on it.
    hear(cx, &o, vec![Event::User { text: "do this instead".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }]);
    assert!(press(cx, &o, "continue"));
    assert_eq!(continued(), 0, "nothing was said to the agent");
    assert_eq!(notice(cx, &o).as_deref(), Some("That Thread has gone on since"));
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn with_the_buttons_off_the_reset_is_a_plain_banner_that_a_click_opens(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.notifications.banner_buttons = false;
    let o = stopped(cx, config);
    look(cx, &o, RESET);
    let (buttons, note) = last(cx, &o);
    assert_eq!(buttons, Some(Vec::new()), "told as the other banners are with the buttons off: none");
    assert!(note.is_some_and(|(kind, ..)| kind == "limit-reset"), "it is still told");
    assert!(press(cx, &o, "continue"));
    assert_eq!(continued(), 0, "a button the banner was not told with is never pressed");
    assert!(press(cx, &o, "click"));
    assert_eq!(front(cx, &o), Some(PANE), "the click brings the pane up");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn with_the_switch_of_the_limit_off_nothing_is_told_at_the_reset(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.notifications.limit_reset = false;
    let o = stopped(cx, config);
    look(cx, &o, RESET);
    assert_eq!(told_count(cx, &o), 0, "exactly the banners there were before: none for a limit");
    assert!(!press(cx, &o, "continue"), "and no banner of the kind to press");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_banner_that_the_person_left_to_the_window_coming_back_is_taken_away_and_its_continue_is_dead(cx: &mut TestAppContext) {
    let o = stopped(cx, Config::default());
    look(cx, &o, RESET);
    assert_eq!(told_count(cx, &o), 1);
    // The person comes back to the window: what was said while they were away is out of date.
    o.handle
        .update(cx, |_, _, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.notifier.retract(cx);
            })
        })
        .expect("the window is open");
    assert!(press(cx, &o, "continue"), "the script presses the banner it knew, late");
    assert_eq!(continued(), 0, "and it is dead: nothing was told to the agent");
    crate::notify::pretend_active(None);
}
