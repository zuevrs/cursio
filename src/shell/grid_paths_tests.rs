//! The notification grid at the doors of the window (`build106`, t2). With the window away and an agent in a pane that goes to each of its four
//! states, whether the system is told (Banner), whether a tone is asked for (Sound) and what the Dock icon counts (Badge) is what
//! `config::grid::fires` says for the config that the window has: for the grid as it comes, which is what Cursio did before the grid, and for
//! each of the three ways of a state turned the other way. The table itself is pinned in `config/grid_tests.rs`; here the real paths are asked
//! (`away_status_tests.rs` is the model: a stand-in pane that tells what an agent tells, nothing started, no banner of the system posted, no
//! sound played). The Mark column is not told but drawn, and is pinned in `notify/marks.rs`.

use super::*;
use crate::chat::{AskKind, Detail, Event, How, Shape};
use crate::config::grid::{self, Way, fires};
use crate::config::{Config, State};
use crate::notify::Kind;
use crate::session::Session;
use crate::terminal::TerminalEvent;
use crate::theme::Appearance;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

const COMMAND: &str = "cargo test --release";

/// The window's shell over a workspace that starts nothing, with this config, and the window away (or in front): a banner, a tone and a
/// number are for a window that is away.
fn opened(cx: &mut TestAppContext, away: bool, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    crate::notify::pretend_active(Some(!away));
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

/// What a Thread has written is kept under its session, its pane and its folder, so each pane of these tests has a session of its own.
fn session_of(pane: u32) -> String {
    format!("grid-paths-test-{pane}")
}

/// What the program of a Thread tells when it is up and the person has said something.
fn told(pane: u32) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: format!("/w/grid-paths/{pane}"), ready: true, session: Some(session_of(pane)) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// What the agent tells when it asks leave to run `COMMAND`.
fn asks() -> Vec<Event> {
    let program = COMMAND.split(' ').next().unwrap_or(COMMAND);
    vec![
        Event::ToolBegan { id: "call-1".into(), title: program.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: program.into(),
            details: vec![Detail::Output(format!("$ {COMMAND}"))],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: Shape::default(),
        },
    ]
}

/// The Thread's pane is made in a tab of its own, behind the one in front, and its program tells these.
fn begin(cx: &mut TestAppContext, o: &Opened, pane: u32, events: Vec<Event>) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.thread_for_test(pane, &events, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
}

/// The program of the Thread prints more, as `cursio acp` does into the pane.
fn prints(cx: &mut TestAppContext, o: &Opened, pane: u32, events: Vec<Event>) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(pane).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The server says how the agent of the Thread is, as it does when the agent's hook or its engine reports.
fn says(cx: &mut TestAppContext, o: &Opened, pane: u32, state: AgentState, message: &str) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(pane).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            let was = terminal.status.as_ref().map(|status| status.state);
            terminal.status = Some(PaneStatus {
                state,
                message: Some(message.to_string()),
                serial: 1,
                task: Some("run the tests".to_string()),
                activity: None,
                agent: Some("Claude Code".to_string()),
                subagents: Vec::new(),
                session: Some(session_of(pane)),
                doing: None,
            });
            cx.emit(TerminalEvent::Status { was });
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// What the agent in the pane does to come to a state, while the window is away.
fn reaches(cx: &mut TestAppContext, o: &Opened, pane: u32, state: grid::State) {
    match state {
        grid::State::Working => says(cx, o, pane, AgentState::Working, ""),
        grid::State::Needs => {
            prints(cx, o, pane, asks());
            says(cx, o, pane, AgentState::Waiting, &format!("Permission: {COMMAND}"));
        }
        grid::State::Error => {
            prints(cx, o, pane, vec![Event::Done { how: How::Failed, words: "it failed: out of money".into(), secs: 5 }]);
            says(cx, o, pane, AgentState::Error, "it failed: out of money");
        }
        grid::State::Done => {
            // What ends is what was at work.
            says(cx, o, pane, AgentState::Working, "");
            prints(cx, o, pane, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
            says(cx, o, pane, AgentState::Done, "all the tests pass");
        }
    }
}

/// What the window has done so far: how many times the system was told and what for last, how many tones and for which state, and the
/// number that the Dock icon would carry.
#[derive(Debug, Clone, PartialEq)]
struct Seen {
    told: usize,
    last: Option<Kind>,
    toned: usize,
    toned_for: Option<grid::State>,
    dock: usize,
}

fn seen(cx: &mut TestAppContext, o: &Opened) -> Seen {
    o.shell.read_with(cx, |shell, cx| {
        let (toned, toned_for) = shell.notifier.tones();
        Seen {
            told: shell.notifier.count(),
            last: shell.notifier.last().map(|note| note.kind),
            toned,
            toned_for,
            // Mended to the NEW fact (fix163, t2): the number is `Shell::dock_number` (the one rule), asked as for a window that is away.
            dock: shell.dock_number(false, cx),
        }
    })
}

/// The kind of banner that a state is told as.
fn kind_of(state: grid::State) -> Kind {
    match state {
        grid::State::Working => Kind::Working,
        grid::State::Needs => Kind::Waiting,
        grid::State::Error => Kind::Failed,
        grid::State::Done => Kind::Finished,
    }
}

/// A config that has one cell of the grid the other way round, written as a file would write it.
fn turned(state: grid::State, way: Way) -> Config {
    let now = fires(state, way, &Config::default());
    Config::parse(&format!("[notifications]\n{} = {}\n", grid::key(state, way), !now)).expect("a cell is a switch")
}

/// The window is away, and the agent comes to `state`: the system, the tone and the Dock icon are what the grid says of that state.
fn the_paths_say_what_the_grid_says(cx: &mut TestAppContext, state: grid::State, turned_way: Option<Way>, pane: u32) {
    let config = turned_way.map_or_else(Config::default, |way| turned(state, way));
    let o = opened(cx, true, config.clone());
    let before = seen(cx, &o);
    begin(cx, &o, pane, told(pane));
    reaches(cx, &o, pane, state);
    let after = seen(cx, &o);
    let (banner, tone, badge) = (fires(state, Way::Banner, &config), fires(state, Way::Sound, &config), fires(state, Way::Badge, &config));
    let say = |way: &str| format!("{state:?} {way}, with {:?} turned: {after:?}", turned_way);
    assert_eq!(after.told - before.told, usize::from(banner), "{}", say("banner"));
    if banner {
        assert_eq!(after.last, Some(kind_of(state)), "{}", say("what the banner is told as"));
    }
    assert_eq!(after.toned - before.toned, usize::from(tone), "{}", say("sound"));
    if tone {
        assert_eq!(after.toned_for, Some(state), "{}", say("what the tone is for"));
    }
    assert_eq!(after.dock, usize::from(badge), "{}", say("badge"));
}

/// One test for each state and each way of it turned over, and one for each state as it comes: sixteen windows.
macro_rules! cells {
    ($($name:ident: $state:ident, $turned:expr, $pane:expr;)*) => {
        $(
            #[gpui_kit::test]
            fn $name(cx: &mut TestAppContext) {
                the_paths_say_what_the_grid_says(cx, grid::State::$state, $turned, $pane);
            }
        )*
    };
}

cells! {
    working_as_it_comes: Working, None, 301;
    working_with_the_banner_turned_on: Working, Some(Way::Banner), 302;
    working_with_the_sound_turned_on: Working, Some(Way::Sound), 303;
    working_with_the_badge_turned_on: Working, Some(Way::Badge), 304;
    needs_you_as_it_comes: Needs, None, 305;
    needs_you_with_the_banner_turned_off: Needs, Some(Way::Banner), 306;
    needs_you_with_the_sound_turned_on: Needs, Some(Way::Sound), 307;
    needs_you_with_the_badge_turned_off: Needs, Some(Way::Badge), 308;
    error_as_it_comes: Error, None, 309;
    error_with_the_banner_turned_off: Error, Some(Way::Banner), 310;
    error_with_the_sound_turned_on: Error, Some(Way::Sound), 311;
    error_with_the_badge_turned_on: Error, Some(Way::Badge), 312;
    done_as_it_comes: Done, None, 313;
    done_with_the_banner_turned_off: Done, Some(Way::Banner), 314;
    done_with_the_sound_turned_on: Done, Some(Way::Sound), 315;
    done_with_the_badge_turned_on: Done, Some(Way::Badge), 316;
}

/// Every cell of the three told ways on, and then a window that is in front: a banner, a tone and a number are for a window that is away.
#[gpui_kit::test]
fn a_window_that_is_in_front_is_told_nothing_whatever_the_grid_says(cx: &mut TestAppContext) {
    let keys: String = grid::STATES
        .into_iter()
        .flat_map(|state| [Way::Banner, Way::Badge, Way::Sound].map(|way| format!("{} = true\n", grid::key(state, way))))
        .collect();
    let all_on = Config::parse(&format!("[notifications]\n{keys}")).expect("the cells are switches");
    let o = opened(cx, false, all_on);
    for (pane, state) in (321..).zip(grid::STATES) {
        begin(cx, &o, pane, told(pane));
        reaches(cx, &o, pane, state);
        let after = seen(cx, &o);
        assert_eq!((after.told, after.toned), (0, 0), "{state:?}: a window in front is not told, and plays nothing: {after:?}");
    }
}

/// A file from before the grid that turned the banners off: no state is told as a banner, as it was, and the old Dock switch still ends
/// the number.
#[gpui_kit::test]
fn a_file_from_before_the_grid_that_turned_banners_off_is_as_quiet_as_it_was(cx: &mut TestAppContext) {
    let old = Config::parse("dock_badge = false\n[notifications]\nenabled = false\n").expect("an old file");
    let o = opened(cx, true, old);
    for (pane, state) in (331..).zip(grid::STATES) {
        begin(cx, &o, pane, told(pane));
        reaches(cx, &o, pane, state);
    }
    let after = seen(cx, &o);
    assert_eq!((after.told, after.toned, after.dock), (0, 0, 0), "{after:?}");
}
