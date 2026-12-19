//! A press that the system reports on a banner, followed through the one handler that the app registers (`app::answer_banners`) to the Thread it comes to, where two projects are
//! called alike in one window and the tabs, the person and the Threads change between the banner and the press.
//!
//! The notifier is one that tells the system, as a window's own does (`Shell::new` makes it so for a window that is no script's), over GPUI's test platform, which keeps a notification
//! center: what is pressed is what that center holds, under the name it holds it by, and what the handler is given is what a Mac's delegate gives it (the banner's name and the
//! button's id, and nothing else). The window itself is the scripted one and the Threads are stand-ins that no server knows, so nothing is put in front of anybody and no program is
//! started; the person's coming back is the window's own change of hands, which the platform reports as the system does. A banner on a screen, the real center and the delegate of a Mac
//! are what a run of the app on a Mac exercises, and none of that is here.

use super::*;
use crate::chat::{AskKind, Detail, Event, Input, Shape};
use crate::chat_ui::ChatView;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, SystemNotification, TestAppContext};

/// The Threads, in panes that no other test of the shell has. `work/api` and `oss/api` are two projects that are both called `api`; `SPARE` is another tab of the second and `HOME`
/// another of the first.
const WORK: u32 = 191;
const OSS: u32 = 192;
const SPARE: u32 = 193;
const HOME: u32 = 194;
const API_WORK: &str = "/w/return/work/api";
const API_OSS: &str = "/w/return/oss/api";
/// An `api` whose folder above it is an address, which a window that hides what is private does not say.
const API_ADDRESS: &str = "/w/return/me@work.com/api";
const COMMAND: &str = "cargo test --release";
/// Shorter than `COMMAND`, so that the line a yes would allow still fits a banner (`notify::fits_a_banner`) with the address in it.
const ADDRESS_COMMAND: &str = "echo me@work.com";

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
    /// The name of the test, which the conversations and the folders of its Threads carry (what a Thread has written is kept by the whole test process).
    name: &'static str,
    /// What the file says of hiding what is private.
    hide: bool,
}

/// The window's shell over a workspace that starts nothing, with the window away: a banner is told only then. The system is told as a window that is no script's tells it.
fn opened(cx: &mut TestAppContext, name: &'static str, hide: bool) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    crate::notify::pretend_active(Some(false));
    ChatView::forget_told();
    let config = Config { hide_private: hide, ..Config::default() };
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        // The platform has a notification center once the app has said who it is, as the app does as it starts.
        crate::os_identity::tell_gpui(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    let o = Opened { _guard: guard, handle, shell, name, hide };
    begins_a_run(cx, &o);
    o
}

/// The shell tells the system, as it does when it is a window's and no script's: the notifier posts to the platform's center, what it says of what is private is what the file says, and the
/// asks are numbered from the clock, so that no run's name is another run's (`Shell::new`). A second call is the app started again over the same Threads.
fn begins_a_run(cx: &mut TestAppContext, o: &Opened) {
    o.shell.update(cx, |shell, _| {
        let mut notifier = Notifier::new(true);
        shell.asks = crate::waiting::Queue::starting_at(notifier.first_ask_number());
        notifier.set_hidden(o.hide);
        shell.notifier = notifier;
    });
}

/// The conversation that the Thread in `pane` holds.
fn thread_of(o: &Opened, pane: u32) -> String {
    format!("return-{}-{pane}", o.name)
}

/// What the program of a Thread tells when it is up.
fn told(o: &Opened, pane: u32, session: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/return/{}/{pane}", o.name), ready: true, session: Some(session.to_string()) },
        Event::User { text: "fix login".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// A Thread in `pane`, in a tab of its own that is kept with the project at `root`, holding the conversation `session`.
fn thread_in(cx: &mut TestAppContext, o: &Opened, pane: u32, root: &str, session: &str) {
    let events = told(o, pane, session);
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.local().update(cx, |ws, cx| {
                    ws.thread_for_test(pane, &events, window, cx);
                    ws.keep_with_for_test(pane, root);
                })
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// The Threads of `places` (a pane, and the project its tab is kept with), each in a tab of its own, in that order.
fn threads(cx: &mut TestAppContext, o: &Opened, places: &[(u32, &str)]) {
    for &(pane, root) in places {
        thread_in(cx, o, pane, root, &thread_of(o, pane));
    }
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

/// The pane's program tells more, and the pane says that it changed.
fn hear(cx: &mut TestAppContext, o: &Opened, pane: u32, events: Vec<Event>) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(pane).expect("the pane is there");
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

/// The agent of the Thread in `pane` asks leave to run `command` (ask `id`) and the system is told.
fn asks(cx: &mut TestAppContext, o: &Opened, pane: u32, id: u64, command: &str) {
    hear(cx, o, pane, runs(id, command));
    sync(cx, o);
}

/// Ask `id` of the Thread in `pane` is answered where the person is, at the keyboard.
fn answered_at_the_keyboard(cx: &mut TestAppContext, o: &Opened, pane: u32, id: u64) {
    hear(cx, o, pane, vec![Event::Answered { id, label: Some("Allow once".into()), ok: true }]);
    sync(cx, o);
}

/// The Thread in `pane` finishes, as the window tells a finish that nobody watches: a banner, the window being away.
fn finishes(cx: &mut TestAppContext, o: &Opened, pane: u32) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.finished_for_test(pane, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
}

/// The Thread in `pane` is closed, with its tab.
fn closes(cx: &mut TestAppContext, o: &Opened, pane: u32) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.close_pane_of_test(pane, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
}

/// The tab of the Thread in `pane` is carried onto the tab of the Thread in `onto`, as the strip carries a tab.
fn carries(cx: &mut TestAppContext, o: &Opened, pane: u32, onto: u32) {
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.drag_tab_for_test(pane, onto, cx)));
    cx.run_until_parked();
}

/// The tab of the Thread in `pane` is the one in front, as the person has left the window.
fn front_is(cx: &mut TestAppContext, o: &Opened, pane: u32) {
    let there = o
        .handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.reveal(pane, window, cx))))
        .expect("the window is open");
    assert!(there, "the pane {pane} is in a tab");
    cx.run_until_parked();
}

// ---- what the center of the system holds, and what the system says of a press ---------------------------------------------------------------

/// The names under which the center holds banners about the pane, in the order they were told (the pane is in the name, `notify::untag`, and nothing else of it).
fn banners_about(cx: &TestAppContext, pane: u32) -> Vec<String> {
    cx.delivered_system_notifications().into_iter().filter(|banner| notify::untag(&banner.tag) == Some((None, pane))).map(|banner| banner.tag.to_string()).collect()
}

/// The name of the one banner that the center holds about the pane.
fn banner_about(cx: &TestAppContext, pane: u32) -> String {
    let mut names = banners_about(cx, pane);
    assert_eq!(names.len(), 1, "the center holds one banner about pane {pane}: {names:?}");
    names.remove(0)
}

fn in_the_center(cx: &TestAppContext, name: &str) -> Option<SystemNotification> {
    cx.delivered_system_notifications().into_iter().find(|banner| &*banner.tag == name)
}

/// The ids of the buttons that the center's banner under `name` was told with, in order.
fn buttons_of(cx: &TestAppContext, name: &str) -> Vec<String> {
    in_the_center(cx, name).map(|banner| banner.actions.iter().map(|action| action.id.to_string()).collect()).unwrap_or_default()
}

/// What the system reports when the banner under `name` is pressed (`button` is none for its body): the handler of the app is handed it, as a Mac's delegate hands it.
fn pressed(cx: &mut TestAppContext, o: &Opened, name: &str, button: Option<&str>) {
    cx.update(|cx| crate::app::answer_banners(o.handle, &o.shell, cx));
    cx.simulate_system_notification_response(gpui_kit::SystemNotificationResponse {
        tag: name.to_string().into(),
        action_id: button.map(|id| id.to_string().into()),
    });
    cx.run_until_parked();
}

/// A press on the body of the banner under `name`, from a window that is put away with the tab of `SPARE` in front: where the window is after it.
fn opens(cx: &mut TestAppContext, o: &Opened, name: &str) -> Option<u32> {
    front_is(cx, o, SPARE);
    put_away(cx, o);
    pressed(cx, o, name, None);
    assert!(window_shown(cx, o), "a press on the body of a banner brings the window ({name})");
    front(cx, o)
}

/// What the Threads said to their agents in answer to an ask since the test began: the conversation that said it, the ask, and the choice (`Allow once` is 0, `Reject` is 2).
fn answered() -> Vec<(String, u64, Option<usize>)> {
    ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(thread, said)| match said {
            Input::Answer { ask, choice } => Some((thread.unwrap_or_default(), ask, choice)),
            _ => None,
        })
        .collect()
}

// ---- the window --------------------------------------------------------------------------------------------------------------------------

fn front(cx: &mut TestAppContext, o: &Opened) -> Option<u32> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).front_pane_for_test())
}

/// The order of the tabs of the Threads of the test: a window begins with a tab of its own, which is none of them.
fn tab_order(cx: &mut TestAppContext, o: &Opened) -> Vec<u32> {
    let all = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).tab_order_for_test());
    all.into_iter().filter(|pane| [WORK, OSS, SPARE, HOME].contains(pane)).collect()
}

fn project_of(cx: &mut TestAppContext, o: &Opened, pane: u32) -> Option<PathBuf> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).project_of_for_test(pane))
}

fn quiet_line(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).quiet_line_for_test())
}

/// The window is put away, as it is when the person has gone elsewhere: the shell does not show it.
fn put_away(cx: &mut TestAppContext, o: &Opened) {
    o.shell.update(cx, |shell, _| shell.visible = false);
}

fn window_shown(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.visible)
}

/// The person comes back to the window: it is put in front, as the system does when it is clicked, and the shell is told that it changed hands.
fn comes_back(cx: &mut TestAppContext, o: &Opened) {
    crate::notify::pretend_active(Some(true));
    cx.update_window(o.handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
}

/// The person goes away again: another program has the keyboard, and the window is put away.
fn goes_away(cx: &mut TestAppContext, o: &Opened) {
    crate::notify::pretend_active(Some(false));
    gpui_kit::VisualTestContext::from_window(o.handle, cx).deactivate_window();
    cx.run_until_parked();
    put_away(cx, o);
}

// ---- among projects that are called alike -------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_press_that_the_system_reports_comes_to_the_thread_of_its_own_banner_where_two_projects_are_called_alike(cx: &mut TestAppContext) {
    let o = opened(cx, "twins", false);
    // The first tab of `oss/api` is not the Thread of its banner, and both Threads ask the same words as the ask of the same number.
    threads(cx, &o, &[(SPARE, API_OSS), (WORK, API_WORK), (OSS, API_OSS)]);
    asks(cx, &o, WORK, 1, COMMAND);
    asks(cx, &o, OSS, 1, COMMAND);
    let (work, oss) = (banner_about(cx, WORK), banner_about(cx, OSS));
    assert_ne!(work, oss, "two banners, two names");
    for (name, pane) in [(&work, WORK), (&oss, OSS)] {
        assert_eq!(buttons_of(cx, name), ["allow", "deny", "open"], "the banner of pane {pane} can be answered");
        // What the system keeps of a banner is its name and its words: nothing of the folder or of the Thread that it is about.
        for word in ["api", "work", "oss", "return", "fix login", thread_of(&o, pane).as_str()] {
            assert!(!name.contains(word), "the name {name:?} says `{word}`");
        }
    }
    // The buttons leave the window where it is, and each is for the Thread of its own banner.
    put_away(cx, &o);
    pressed(cx, &o, &oss, Some("deny"));
    pressed(cx, &o, &work, Some("allow"));
    assert_eq!(answered(), vec![(thread_of(&o, OSS), 1, Some(2)), (thread_of(&o, WORK), 1, Some(0))], "each yes and no went to the Thread of its banner, and to none of the other");
    assert!(!window_shown(cx, &o), "a button that answers is not a way to the window");
    // The bodies, with another tab in front each time.
    assert_eq!(opens(cx, &o, &work), Some(WORK), "the body of the banner of work/api comes to its Thread");
    assert_eq!(opens(cx, &o, &oss), Some(OSS), "and the body of the banner of oss/api to its own, not to the first tab of its project");
}

#[gpui_kit::test]
fn a_press_on_the_banner_of_a_finish_comes_to_its_own_thread_and_a_button_that_it_was_never_told_with_does_nothing(cx: &mut TestAppContext) {
    let o = opened(cx, "finish", false);
    threads(cx, &o, &[(SPARE, API_OSS), (WORK, API_WORK), (OSS, API_OSS)]);
    finishes(cx, &o, WORK);
    finishes(cx, &o, OSS);
    let (work, oss) = (banner_about(cx, WORK), banner_about(cx, OSS));
    assert_ne!(work, oss, "two banners, two names");
    assert!(buttons_of(cx, &work).is_empty() && buttons_of(cx, &oss).is_empty(), "a finish is told with its words only");
    put_away(cx, &o);
    for name in [&work, &oss] {
        for button in ["allow", "deny", "continue", "continue_all"] {
            pressed(cx, &o, name, Some(button));
        }
    }
    assert!(answered().is_empty(), "no button was offered, so none answers");
    assert!(!window_shown(cx, &o), "and none brings the window");
    assert_eq!(opens(cx, &o, &work), Some(WORK));
    assert_eq!(opens(cx, &o, &oss), Some(OSS));
}

// ---- after the tabs were moved --------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn tabs_that_were_moved_or_joined_to_another_project_after_the_banners_were_told_still_come_to_their_own_threads(cx: &mut TestAppContext) {
    let o = opened(cx, "moved", false);
    threads(cx, &o, &[(SPARE, API_OSS), (WORK, API_WORK), (OSS, API_OSS)]);
    asks(cx, &o, WORK, 1, COMMAND);
    finishes(cx, &o, OSS);
    let (work, oss) = (banner_about(cx, WORK), banner_about(cx, OSS));
    assert_eq!(tab_order(cx, &o), vec![SPARE, WORK, OSS], "the tabs stand in the order they were made");
    // The tab of the Thread in oss/api is carried before the other tab of its project: it only moves, and stays in its project.
    carries(cx, &o, OSS, SPARE);
    assert_eq!(tab_order(cx, &o), vec![OSS, SPARE, WORK], "the tabs stand in another order");
    assert_eq!(project_of(cx, &o, OSS), Some(PathBuf::from(API_OSS)));
    // The tab of the Thread in work/api is carried among those of oss/api: it joins that project, which now holds the two Threads that the banners are about.
    carries(cx, &o, WORK, OSS);
    assert_eq!(project_of(cx, &o, WORK), Some(PathBuf::from(API_OSS)), "a tab dropped among the tabs of another project joins it");
    assert_ne!(tab_order(cx, &o), vec![OSS, SPARE, WORK], "and the tabs stand in yet another order");
    // A yes that the banner of work/api says is for its own Thread, wherever its tab is now; the finish of oss/api offered no button, and none is taken from it.
    put_away(cx, &o);
    pressed(cx, &o, &oss, Some("allow"));
    pressed(cx, &o, &work, Some("allow"));
    assert_eq!(answered(), vec![(thread_of(&o, WORK), 1, Some(0))], "the yes went to the Thread of the banner that it was pressed on");
    assert_eq!(opens(cx, &o, &work), Some(WORK), "the body of the banner of work/api comes to its Thread, in the tab of the other project");
    assert_eq!(opens(cx, &o, &oss), Some(OSS), "and the body of the finish of oss/api to its own");
}

// ---- after the person has been back ---------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_banner_that_waited_for_a_person_who_has_been_back_has_no_yes_left_and_a_later_ask_is_not_answered_by_it(cx: &mut TestAppContext) {
    let o = opened(cx, "back", false);
    threads(cx, &o, &[(SPARE, API_OSS), (WORK, API_WORK), (OSS, API_OSS)]);
    asks(cx, &o, WORK, 1, COMMAND);
    finishes(cx, &o, OSS);
    let (work, oss) = (banner_about(cx, WORK), banner_about(cx, OSS));
    assert_eq!(buttons_of(cx, &work), ["allow", "deny", "open"]);
    // The person comes back to the window: what was said while they were away is taken back from the center, the names of both banners.
    comes_back(cx, &o);
    let taken: Vec<String> = cx.dismissed_system_notifications().iter().map(|tag| tag.to_string()).collect();
    assert!(taken.contains(&work) && taken.contains(&oss), "both banners were taken away: {taken:?}");
    assert!(banners_about(cx, WORK).is_empty() && banners_about(cx, OSS).is_empty(), "and the center holds none");
    goes_away(cx, &o);
    // The Thread still asks, and a button of the banner that was taken back, pressed from a list that still had it, answers nothing.
    pressed(cx, &o, &work, Some("allow"));
    pressed(cx, &o, &work, Some("deny"));
    assert!(answered().is_empty(), "a banner that the person came back over has no yes and no left");
    // Its body is still a way to its own Thread.
    assert_eq!(opens(cx, &o, &oss), Some(OSS), "the body of the finish comes to its Thread");
    assert_eq!(opens(cx, &o, &work), Some(WORK), "and so does the body of the ask");
    // The person answers it at the keyboard; the agent asks the same words once more, as the next ask: a later request, with a banner of its own.
    goes_away(cx, &o);
    answered_at_the_keyboard(cx, &o, WORK, 1);
    asks(cx, &o, WORK, 2, COMMAND);
    let later = banner_about(cx, WORK);
    assert_ne!(later, work, "the banner of the later ask has a name of its own");
    pressed(cx, &o, &work, Some("allow"));
    assert!(answered().is_empty(), "the old banner's yes is not for the ask that came after it");
    pressed(cx, &o, &later, Some("allow"));
    assert_eq!(answered(), vec![(thread_of(&o, WORK), 2, Some(0))], "the banner of the later ask answers it, in its own Thread");
}

#[gpui_kit::test]
fn a_banner_whose_ask_was_answered_at_the_keyboard_is_taken_away_and_its_buttons_are_dead(cx: &mut TestAppContext) {
    let o = opened(cx, "keyboard", false);
    threads(cx, &o, &[(WORK, API_WORK), (OSS, API_OSS)]);
    asks(cx, &o, WORK, 1, COMMAND);
    asks(cx, &o, OSS, 1, COMMAND);
    let (work, oss) = (banner_about(cx, WORK), banner_about(cx, OSS));
    // The ask of work/api is answered where the person is, while the banner of oss/api waits.
    answered_at_the_keyboard(cx, &o, WORK, 1);
    assert!(banners_about(cx, WORK).is_empty(), "the banner of an ask that is answered goes at once");
    assert_eq!(banners_about(cx, OSS), vec![oss.clone()], "the other one stays");
    put_away(cx, &o);
    pressed(cx, &o, &work, Some("allow"));
    assert!(answered().is_empty(), "the yes of a banner that is gone is nobody's");
    // The next ask of the Thread is a banner of its own, and the old name never answers it.
    asks(cx, &o, WORK, 2, COMMAND);
    let later = banner_about(cx, WORK);
    assert_ne!(later, work);
    pressed(cx, &o, &work, Some("allow"));
    assert!(answered().is_empty(), "nor does it answer the ask that came after it");
    pressed(cx, &o, &oss, Some("deny"));
    assert_eq!(answered(), vec![(thread_of(&o, OSS), 1, Some(2))], "the banner that waited still answers its own Thread");
}

// ---- after the Thread was closed, or its number was given to another ---------------------------------------------------------------------

#[gpui_kit::test]
fn a_banner_of_a_thread_that_was_closed_opens_no_thread_of_the_project_called_alike_and_answers_nothing(cx: &mut TestAppContext) {
    let o = opened(cx, "closed", false);
    threads(cx, &o, &[(SPARE, API_OSS), (WORK, API_WORK), (OSS, API_OSS)]);
    asks(cx, &o, WORK, 1, COMMAND);
    asks(cx, &o, OSS, 1, COMMAND);
    let (work, oss) = (banner_about(cx, WORK), banner_about(cx, OSS));
    closes(cx, &o, WORK);
    sync(cx, &o);
    assert!(banners_about(cx, WORK).is_empty(), "the banner went with its pane");
    assert_eq!(banners_about(cx, OSS), vec![oss.clone()], "and the other one stays");
    // A press that the system still reports on the banner that went (a list of banners that was open): it comes to no other Thread, and says that the tab is gone.
    front_is(cx, &o, SPARE);
    put_away(cx, &o);
    pressed(cx, &o, &work, Some("allow"));
    pressed(cx, &o, &work, Some("deny"));
    assert!(answered().is_empty(), "a banner of a Thread that was closed answers nothing");
    pressed(cx, &o, &work, None);
    assert_eq!(front(cx, &o), Some(SPARE), "the Thread of the project that is called alike is not opened for it");
    assert!(quiet_line(cx, &o).is_some(), "the window says that the tab is gone");
    // The banner of the Thread that is still there is as it was.
    pressed(cx, &o, &oss, Some("deny"));
    assert_eq!(answered(), vec![(thread_of(&o, OSS), 1, Some(2))]);
}

#[gpui_kit::test]
fn a_banner_of_a_thread_that_was_closed_comes_to_another_tab_of_its_own_project_and_not_to_the_one_called_alike(cx: &mut TestAppContext) {
    let o = opened(cx, "home", false);
    threads(cx, &o, &[(HOME, API_WORK), (WORK, API_WORK), (OSS, API_OSS)]);
    finishes(cx, &o, WORK);
    let work = banner_about(cx, WORK);
    closes(cx, &o, WORK);
    front_is(cx, &o, OSS);
    put_away(cx, &o);
    pressed(cx, &o, &work, None);
    assert_eq!(front(cx, &o), Some(HOME), "the tab of the project is shown, and not the one of the project that is called alike");
    assert!(quiet_line(cx, &o).is_some(), "and the window says that the tab of the Thread is gone");
}

#[gpui_kit::test]
fn a_banner_of_a_pane_number_that_another_thread_has_now_opens_nothing_of_it_and_answers_nothing(cx: &mut TestAppContext) {
    let o = opened(cx, "reused", false);
    threads(cx, &o, &[(SPARE, API_OSS), (WORK, API_WORK)]);
    asks(cx, &o, WORK, 1, COMMAND);
    let work = banner_about(cx, WORK);
    closes(cx, &o, WORK);
    sync(cx, &o);
    // The number is given to a Thread of the other project, which asks the same words as the ask of the same number.
    let again = format!("{}-again", thread_of(&o, WORK));
    thread_in(cx, &o, WORK, API_OSS, &again);
    asks(cx, &o, WORK, 1, COMMAND);
    let new = banner_about(cx, WORK);
    assert_ne!(new, work, "the Thread that has the number now has a banner of its own");
    front_is(cx, &o, SPARE);
    put_away(cx, &o);
    pressed(cx, &o, &work, Some("allow"));
    assert!(answered().is_empty(), "the yes of a banner that was for another Thread is not for the Thread that has the number now");
    pressed(cx, &o, &work, None);
    assert_eq!(front(cx, &o), Some(SPARE), "and its body does not open the Thread that has the number now: it was for a Thread of another project");
    assert!(quiet_line(cx, &o).is_some(), "the window says that the tab is gone");
    // The banner of the Thread that has the number now answers that Thread.
    pressed(cx, &o, &new, Some("allow"));
    assert_eq!(answered(), vec![(again, 1, Some(0))]);
}

// ---- a banner that an earlier run left behind ------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_banner_that_an_earlier_run_left_in_the_center_answers_nothing_of_this_run_and_has_a_name_of_its_own(cx: &mut TestAppContext) {
    let o = opened(cx, "earlier", false);
    threads(cx, &o, &[(WORK, API_WORK), (OSS, API_OSS)]);
    asks(cx, &o, WORK, 1, COMMAND);
    let before = banner_about(cx, WORK);
    // The app is started again over the same Threads: the notifier and the queue are new, and the center still holds what the earlier run told. The ask still waits, and is told again.
    std::thread::sleep(Duration::from_millis(5));
    begins_a_run(cx, &o);
    sync(cx, &o);
    let names = banners_about(cx, WORK);
    assert_eq!(names.len(), 2, "the center holds the earlier run's banner and this run's: {names:?}");
    let now = names.iter().find(|name| **name != before).expect("a banner of this run").clone();
    put_away(cx, &o);
    pressed(cx, &o, &before, Some("allow"));
    pressed(cx, &o, &before, Some("deny"));
    assert!(answered().is_empty(), "the buttons of the earlier run's banner are nobody's, though the ask that it was told for still waits");
    pressed(cx, &o, &now, Some("allow"));
    assert_eq!(answered(), vec![(thread_of(&o, WORK), 1, Some(0))], "this run's banner answers it");
}

// ---- what is private ------------------------------------------------------------------------------------------------------------------------

/// Two projects called `api`, the folder above the first being an address, and a Thread in each that asks something to run: the first with the address in what it asks.
fn private_scene(cx: &mut TestAppContext, name: &'static str, hide: bool) -> Opened {
    let o = opened(cx, name, hide);
    threads(cx, &o, &[(SPARE, API_OSS), (WORK, API_ADDRESS), (OSS, API_OSS)]);
    asks(cx, &o, WORK, 1, ADDRESS_COMMAND);
    asks(cx, &o, OSS, 1, COMMAND);
    o
}

#[gpui_kit::test]
fn with_what_is_private_hidden_no_banner_says_an_address_and_the_one_that_would_have_is_not_answerable(cx: &mut TestAppContext) {
    let o = private_scene(cx, "hidden", true);
    let (work, oss) = (banner_about(cx, WORK), banner_about(cx, OSS));
    for banner in cx.delivered_system_notifications() {
        let mut texts = vec![banner.tag.to_string(), banner.title.to_string(), banner.body.to_string()];
        texts.extend(banner.actions.iter().flat_map(|action| [action.id.to_string(), action.label.to_string()]));
        for text in texts {
            assert_eq!(crate::privacy::hide_emails(&text).as_ref(), text.as_str(), "a banner of the system says an address: {text:?}");
        }
    }
    assert_eq!(buttons_of(cx, &work), ["open"], "a yes is not offered for a line that the banner cannot say whole");
    assert_eq!(buttons_of(cx, &oss), ["allow", "deny", "open"], "and the banner that says what it asks whole is answerable as it was");
    // What the buttons of the first banner say, though they were not offered, is nobody's; the other answers its own Thread.
    put_away(cx, &o);
    pressed(cx, &o, &work, Some("allow"));
    pressed(cx, &o, &work, Some("deny"));
    assert!(answered().is_empty(), "no yes or no was said for what the banner hid");
    pressed(cx, &o, &oss, Some("allow"));
    assert_eq!(answered(), vec![(thread_of(&o, OSS), 1, Some(0))]);
    // Where a banner opens is the same as it is when nothing is hidden.
    assert_eq!(opens(cx, &o, &work), Some(WORK));
    assert_eq!(opens(cx, &o, &oss), Some(OSS));
}

#[gpui_kit::test]
fn with_nothing_hidden_the_same_banner_says_the_address_and_its_yes_answers_its_own_thread(cx: &mut TestAppContext) {
    let o = private_scene(cx, "shown", false);
    let work = banner_about(cx, WORK);
    let banner = in_the_center(cx, &work).expect("the banner is in the center");
    assert!(banner.body.contains("me@work.com"), "what the test hides is in the banner when nothing is hidden: {:?}", banner.body);
    assert_eq!(buttons_of(cx, &work), ["allow", "deny", "open"]);
    put_away(cx, &o);
    pressed(cx, &o, &work, Some("allow"));
    assert_eq!(answered(), vec![(thread_of(&o, WORK), 1, Some(0))]);
}
