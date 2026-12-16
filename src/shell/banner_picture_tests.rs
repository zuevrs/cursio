//! The picture on a banner, from the shell's side (b3508, `asking.rs`): before a banner about a pane is told, the shell says to the notifier whose tile it wears, from the tile that the rail gives the pane. The shell is GPUI's test platform over a
//! session that is closed, in the offscreen shape; the pane is a stand-in whose program told what an agent tells, nothing is started, and no banner of the system is posted (a scripted shell only keeps the record that it would have).

use super::*;
use crate::chat::{AskKind, Detail, Event, Shape};
use crate::chat_ui::ChatView;
use crate::config::{Config, State};
use crate::mark::Status;
use crate::session::Session;
use crate::theme::Appearance;
use crate::vendors::VendorId;
use crate::widgets::Face;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The pane of the Thread, a number that the window's own first pane does not have.
const PANE: u32 = 84;

/// The window's shell over a workspace that starts nothing, and the window away: a banner is told only then.
fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    crate::notify::pretend_active(Some(false));
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// What the program of a Thread tells when it is up. What a Thread has written is kept under its session, its pane and its folder, so these have a folder and a session of their own.
fn told() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/banner-picture/{PANE}"), ready: true, session: Some(format!("banner-picture-test-{PANE}")) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// The agent asks leave to run a command.
fn asks() -> Vec<Event> {
    vec![
        Event::ToolBegan { id: "call-1".into(), title: "cargo".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "cargo".into(),
            details: vec![Detail::Output("$ cargo test --release".into())],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: Shape::default(),
        },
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

/// The queue is put in order, which is when the system is told of what is new.
fn sync(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.sync_asks(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The window says that something happened in a pane, as a Thread or a shell does when it stops.
fn notify(cx: &mut TestAppContext, o: &Opened, pane: u32, kind: notify::Kind) {
    let note = notify::Note { machine: None, pane, kind, title: "title".into(), body: "words".into(), anchor: None };
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |_, cx| cx.emit(WorkspaceEvent::Notify(note))));
    cx.run_until_parked();
}

/// What the last banner was told with: the tile's face and the dot.
fn picture(cx: &mut TestAppContext, o: &Opened) -> Option<(Face, Option<Status>)> {
    o.shell.read_with(cx, |shell, _| shell.notifier.last_picture().map(|(look, dot)| (look.face.clone(), dot)))
}

fn claude() -> Face {
    Face::Logo(VendorId::Claude.spec().logo)
}

#[gpui_kit::test]
fn an_ask_of_a_thread_is_told_with_the_tile_of_its_agent_and_the_dot_of_an_ask(cx: &mut TestAppContext) {
    let o = opened(cx);
    begin(cx, &o, told());
    hear(cx, &o, asks());
    ChatView::forget_told();
    sync(cx, &o);
    assert!(o.shell.read_with(cx, |shell, _| shell.notifier.last().is_some()), "a banner was told for the ask");
    assert_eq!(picture(cx, &o), Some((claude(), Some(Status::Needs))));
}

#[gpui_kit::test]
fn a_failure_of_a_thread_is_told_with_its_tile_and_the_red_dot_and_a_finish_with_the_dot_of_done(cx: &mut TestAppContext) {
    let o = opened(cx);
    begin(cx, &o, told());
    notify(cx, &o, PANE, notify::Kind::Failed);
    assert_eq!(picture(cx, &o), Some((claude(), Some(Status::Failed))));
    notify(cx, &o, PANE, notify::Kind::Told);
    assert_eq!(picture(cx, &o), Some((claude(), None)), "a word from the pane says nothing of how the agent stands, so there is no dot, and the picture is still the agent's");
}

#[gpui_kit::test]
fn a_banner_about_a_shell_has_no_picture_and_neither_has_one_about_a_pane_that_is_gone(cx: &mut TestAppContext) {
    let o = opened(cx);
    let shell_pane = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).front_pane_for_test()).expect("the window's own pane");
    notify(cx, &o, shell_pane, notify::Kind::Bell);
    assert!(o.shell.read_with(cx, |shell, _| shell.notifier.last().is_some()), "the bell was told");
    assert_eq!(picture(cx, &o), None, "the prompt of a shell is no agent's tile");
    notify(cx, &o, 9999, notify::Kind::Failed);
    assert_eq!(picture(cx, &o), None, "a pane that is not there has no tile");
}

#[gpui_kit::test]
fn the_tile_of_a_banner_is_drawn_from_the_face_and_the_colour_of_the_agent_and_in_the_look_of_the_window(cx: &mut TestAppContext) {
    let o = opened(cx);
    begin(cx, &o, told());
    let (look, theme) = o.shell.read_with(cx, |shell, cx| {
        let workspace = shell.local().read(cx);
        (workspace.banner_look(PANE, cx), workspace.theme)
    });
    let look = look.expect("a Thread of an agent has a picture");
    assert_eq!(look.face, claude());
    assert_eq!((look.tint.rgb, look.tint.chosen), (crate::mark::auto_rgb(VendorId::Claude.spec().key), false), "the colour that the agent has when nobody chose one");
    assert_eq!(look.theme, theme, "the picture is in the look of the window");
}
