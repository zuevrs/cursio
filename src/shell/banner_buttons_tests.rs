//! The shell's side of the buttons on a banner (`asking.rs`): what an ask of a Thread is told with, and what a press on a banner does once the
//! queue is asked for the ask. The shell is GPUI's test platform over a session that is closed, in the offscreen shape; the pane is a
//! stand-in whose program told what an agent tells, nothing is started, and no banner of the system is posted (a scripted shell only keeps
//! the record that it would have). The window's own half, which answers the Thread, is in `workspace/notify_actions_window_tests.rs`.

use super::*;
use crate::chat::{AskKind, Detail, Event, Input, Shape};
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

/// The pane of the Thread, a number that the window's own first pane does not have.
const PANE: u32 = 83;
const COMMAND: &str = "cargo test --release";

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

/// What the program of a Thread tells when it is up. What a Thread has written is kept under its session, its pane and its folder (and by
/// the whole test process), so these have a folder and a session of their own.
fn told() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/banner-shell/{PANE}"), ready: true, session: Some(format!("banner-shell-test-{PANE}")) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// What the agent tells when it asks leave to run `command`, the call titled by the program's name: ask `id`.
fn runs(id: u64, command: &str) -> Vec<Event> {
    let program = command.split(' ').next().unwrap_or(command);
    vec![
        Event::ToolBegan { id: format!("call-{id}"), title: program.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id,
            what: AskKind::Permission,
            title: program.into(),
            details: vec![Detail::Output(format!("$ {command}"))],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: Shape::default(),
        },
    ]
}

/// The agent asks something that is no yes or no.
fn asks_which(id: u64) -> Vec<Event> {
    vec![Event::Ask {
        id,
        what: AskKind::Question,
        title: "Which database?".into(),
        details: Vec::new(),
        offers: vec!["Postgres".into(), "SQLite".into()],
        shape: Shape::default(),
    }]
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

/// The queue is put in order, which is when the system is told of what is new.
fn sync(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.sync_asks(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What a script's `banner BUTTON` does. Whether there was a banner to press.
fn press(cx: &mut TestAppContext, o: &Opened, button: &str) -> bool {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.press_banner(button, window, cx))).expect("the window is open")
}

/// What the last banner of an ask offered: the labels of its buttons, and the line a yes would allow.
type Offer = (Vec<&'static str>, Option<String>);

/// The buttons and the line of the last banner of an ask, and the words it was told in.
fn last(cx: &mut TestAppContext, o: &Opened) -> (Option<Offer>, Option<String>) {
    o.shell.read_with(cx, |shell, _| {
        (shell.notifier.last_banner_offer().map(|(buttons, said)| (buttons, said.map(str::to_string))), shell.notifier.last().map(|note| note.body.clone()))
    })
}

/// What the Thread said to the agent in answer to ask `ask`: the choices that were picked (`Allow once` is 0, `Reject` is 2).
fn answers(ask: u64) -> Vec<Option<usize>> {
    ChatView::said_so()
        .into_iter()
        .filter_map(|said| match said {
            Input::Answer { ask: of, choice } if of == ask => Some(choice),
            _ => None,
        })
        .collect()
}

fn notice(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).notice_text_for_test())
}

fn front(cx: &mut TestAppContext, o: &Opened) -> Option<u32> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).front_pane_for_test())
}

fn withdrawn(cx: &mut TestAppContext, o: &Opened) -> usize {
    o.shell.read_with(cx, |shell, _| shell.notifier.withdrawn())
}

/// A shell with a Thread that asks leave to run `COMMAND`, told to the system.
fn asking(cx: &mut TestAppContext, config: Config) -> Opened {
    let o = opened(cx, config);
    begin(cx, &o, told());
    hear(cx, &o, runs(1, COMMAND));
    ChatView::forget_told();
    sync(cx, &o);
    o
}

#[gpui_kit::test]
fn a_short_permission_of_a_thread_is_told_with_allow_deny_and_open_and_a_body_that_says_what_a_yes_allows(cx: &mut TestAppContext) {
    let o = asking(cx, Config::default());
    let (offer, body) = last(cx, &o);
    let (buttons, said) = offer.expect("a banner was told for the ask");
    assert_eq!(buttons, vec!["Allow", "Deny", "Open"], "a decision first, then the way to the pane");
    let said = said.expect("and the line a yes would allow");
    assert!(said.contains(COMMAND), "{said}");
    let body = body.expect("a banner was told");
    // Mended to the new fact: the body says who asks before the word of the ask (where the pane is stands in the title now), and the line whole.
    assert!(body.starts_with("Claude") && body.contains("Permission: ") && body.contains(&said), "the body says who asks, the word of the ask and the line whole: {body}");
    let report = o.shell.read_with(cx, |shell, cx| shell.report(cx));
    assert!(report.contains("buttons: Allow, Deny, Open\n") && report.contains(&format!("allows: {said}\n")), "a script reads it: {report}");
}

#[gpui_kit::test]
fn allow_on_the_banner_is_the_threads_own_allow_once_for_that_ask_and_a_banner_that_was_taken_away_is_dead(cx: &mut TestAppContext) {
    let o = asking(cx, Config::default());
    assert!(press(cx, &o, "allow"), "there was a banner to press");
    assert_eq!(answers(1), vec![Some(0)], "the Thread was told Allow once, and not Allow always");
    assert_ne!(front(cx, &o), Some(PANE), "and the Thread was not brought to the front for it");
    // The session of this window is down, as a far computer's is when its link drops: the window says that it did not go.
    assert_eq!(notice(cx, &o).as_deref(), Some("Not sent: reconnecting"));
    // The agent is answered some other way and says so: the ask is gone from the queue, and its banner is taken away.
    hear(cx, &o, vec![Event::Answered { id: 1, label: Some("Allowed".into()), ok: true }]);
    sync(cx, &o);
    assert_eq!(withdrawn(cx, &o), 1, "the banner of an answered ask is taken away");
    ChatView::forget_told();
    assert!(press(cx, &o, "allow"), "the script presses the banner it knew, late");
    assert!(answers(1).is_empty(), "and it is dead: nothing was told to the agent");
}

#[gpui_kit::test]
fn deny_on_the_banner_is_the_threads_reject(cx: &mut TestAppContext) {
    let o = asking(cx, Config::default());
    assert!(press(cx, &o, "deny"));
    assert_eq!(answers(1), vec![Some(2)]);
}

#[gpui_kit::test]
fn the_window_stays_where_it_was_for_a_yes_and_a_click_and_open_bring_the_thread_up(cx: &mut TestAppContext) {
    let o = asking(cx, Config::default());
    let before = front(cx, &o);
    assert_ne!(before, Some(PANE), "the Thread is behind another tab, as when the person works elsewhere");
    assert!(press(cx, &o, "allow"));
    assert_eq!(front(cx, &o), before, "a yes brings nothing to the front");
    assert!(press(cx, &o, "open"));
    assert_eq!(front(cx, &o), Some(PANE), "Open brings the pane that the banner is about");
}

#[gpui_kit::test]
fn a_click_on_the_banner_itself_is_open_and_works_with_the_buttons_off_too(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.notifications.banner_buttons = false;
    let o = asking(cx, config);
    let (offer, body) = last(cx, &o);
    assert_eq!(offer, Some((Vec::new(), None)), "with the buttons off the banner is told as it was: none");
    // Mended to the new fact: the ask's own words, with who asks before them.
    assert!(body.as_deref().is_some_and(|body| body.starts_with("Claude") && body.ends_with("Permission: cargo")), "the ask's own words under who asks: {body:?}");
    assert!(press(cx, &o, "allow"));
    assert!(press(cx, &o, "deny"));
    assert!(answers(1).is_empty(), "a button the banner was not told with is never pressed");
    assert!(press(cx, &o, "click"));
    assert_eq!(front(cx, &o), Some(PANE), "the click brings the pane up, as it always did");
}

#[gpui_kit::test]
fn a_question_is_told_with_open_only_and_no_yes_can_answer_it(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    begin(cx, &o, told());
    hear(cx, &o, asks_which(1));
    ChatView::forget_told();
    sync(cx, &o);
    let (offer, _) = last(cx, &o);
    assert_eq!(offer, Some((vec!["Open"], None)));
    assert!(press(cx, &o, "allow"));
    assert!(press(cx, &o, "deny"));
    assert!(answers(1).is_empty(), "a question is answered in the Thread");
}

#[gpui_kit::test]
fn a_press_for_an_ask_that_the_queue_lost_says_so_in_the_window_and_sends_nothing(cx: &mut TestAppContext) {
    let o = asking(cx, Config::default());
    // The queue lets go of it without the banner being taken away, as a computer that is reached again might.
    o.shell.update(cx, |shell, _| {
        shell.asks.sync(Vec::new(), Instant::now());
    });
    assert!(press(cx, &o, "allow"));
    assert!(answers(1).is_empty());
    assert_eq!(notice(cx, &o).as_deref(), Some("That is not asked any more"));
}

#[gpui_kit::test]
fn a_press_for_a_pane_that_closed_after_the_banner_is_dropped(cx: &mut TestAppContext) {
    let o = asking(cx, Config::default());
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.close_pane_of_test(PANE, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
    // The pane's ask is gone from the queue and the banner with it, or the queue still holds it for a moment: either way nothing is said.
    assert!(press(cx, &o, "allow"));
    assert!(answers(1).is_empty(), "nobody was there to say it to");
    assert!(press(cx, &o, "open"));
}

// ---- the press that the system reports (`build209`, n2) ----------------------------------------------------------------------------------
//
// A script presses a banner through `press_banner`, which the system never calls. What the system calls is the handler that the app registers
// (`app::answer_banners`), with what it knows of the press: the banner's name and the button's id. These hand it that, as a platform does.

/// The name that the system would give back with a press on the last banner.
fn name_of_banner(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, _| shell.notifier.last_banner_name().map(str::to_string)).expect("a banner was told")
}

/// What the system says when a banner is pressed (`button` is none for the banner's body), handed to the handler of the app.
fn pressed_by_the_system(cx: &mut TestAppContext, o: &Opened, tag: &str, button: Option<&str>) {
    cx.update(|cx| crate::app::answer_banners(o.handle, &o.shell, cx));
    cx.simulate_system_notification_response(gpui_kit::SystemNotificationResponse {
        tag: tag.to_string().into(),
        action_id: button.map(|id| id.to_string().into()),
    });
    cx.run_until_parked();
}

/// The window is put away, as it is when the person has gone elsewhere: the shell does not show it.
fn put_away(cx: &mut TestAppContext, o: &Opened) {
    o.shell.update(cx, |shell, _| shell.visible = false);
}

fn is_shown(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.visible)
}

/// The window is behind another program: the system says that it is not the one in front.
fn behind(cx: &mut TestAppContext, o: &Opened) {
    gpui_kit::VisualTestContext::from_window(o.handle, cx).deactivate_window();
}

fn is_in_front(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.handle.update(cx, |_, window, _| window.is_window_active()).expect("the window is open")
}

fn brings_the_pane_and_the_window_forward(cx: &mut TestAppContext, button: Option<&str>) {
    let o = asking(cx, Config::default());
    let name = name_of_banner(cx, &o);
    put_away(cx, &o);
    assert_ne!(front(cx, &o), Some(PANE), "the Thread is behind another tab, as when the person works elsewhere");
    pressed_by_the_system(cx, &o, &name, button);
    assert_eq!(front(cx, &o), Some(PANE), "{button:?}: the pane that the banner is about comes to the front");
    assert!(is_shown(cx, &o), "{button:?}: and the window is shown again (`Shell::show`, which asks the system for the front)");
}

#[gpui_kit::test]
fn a_press_on_the_body_of_a_banner_that_the_system_reports_brings_the_pane_and_the_window_forward(cx: &mut TestAppContext) {
    brings_the_pane_and_the_window_forward(cx, None);
}

#[gpui_kit::test]
fn the_open_button_of_a_banner_that_the_system_reports_brings_the_pane_and_the_window_forward(cx: &mut TestAppContext) {
    brings_the_pane_and_the_window_forward(cx, Some("open"));
}

#[gpui_kit::test]
fn the_buttons_that_answer_leave_the_window_where_it_was_and_a_press_that_is_not_ours_asks_nothing_of_it(cx: &mut TestAppContext) {
    let o = asking(cx, Config::default());
    let name = name_of_banner(cx, &o);
    put_away(cx, &o);
    let before = front(cx, &o);
    pressed_by_the_system(cx, &o, &name, Some("allow"));
    assert_eq!(answers(1), vec![Some(0)], "the yes was said to the Thread");
    assert_eq!(front(cx, &o), before, "and the pane was not brought");
    assert!(!is_shown(cx, &o), "nor the window: a button that answers is not a way to the window");
    // A button that no list of ours has, and a banner that is no pane's: the window is asked for nothing.
    ChatView::forget_told();
    pressed_by_the_system(cx, &o, &name, Some("snooze"));
    pressed_by_the_system(cx, &o, "elsewhere:1", None);
    assert!(answers(1).is_empty(), "nothing was said to the agent");
    assert_eq!(front(cx, &o), before);
    assert!(!is_shown(cx, &o));
}

#[gpui_kit::test]
fn a_window_behind_another_program_asks_the_system_for_the_front_in_the_style_of_a_window(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    behind(cx, &o);
    assert!(!is_in_front(cx, &o), "the window is behind another program");
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.bring_forward(window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(is_in_front(cx, &o), "the window asked for the front, and the platform gave it");
}

/// Where there is no menu bar to drop from the dropdown is the window as it is: it too is brought to the front, and not only the app named
/// active (Windows has no such word, and ignores it). On a Mac the slide is the system's and a test cannot make it.
#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
fn a_window_behind_another_program_asks_the_system_for_the_front_in_the_style_of_a_dropdown_too(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    o.shell.update(cx, |shell, _| shell.style = SummonStyle::Dropdown);
    behind(cx, &o);
    assert!(!is_in_front(cx, &o), "the window is behind another program");
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.bring_forward(window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(is_in_front(cx, &o), "the window asked for the front, and the platform gave it");
}
