//! The empty room in GPUI's test context: a conversation that is up and has nothing in it, over a real pane and a session of this
//! process. No agent runs: what the program of the pane would tell is told by hand. What is drawn where, and what a click on a chip does.

use super::*;
use crate::chat::{Choose, Command, Event, Setting};
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, InputEvent as _, TestAppContext, WindowOptions};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The controls of a window are known to one registry for the whole process: one window at a time reads it.
use crate::probe::{WindowGuard, lock_window};

/// A folder of this run's own where a repository is on `branch`: its HEAD file is all that is read of it.
fn repository(branch: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-room-{}-{}", std::process::id(), branch.replace('/', "-")));
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".git/HEAD"), format!("ref: refs/heads/{branch}\n")).unwrap();
    dir
}

/// The model that an agent says it uses.
fn model(name: &str) -> Event {
    Event::Settings {
        items: vec![Setting {
            id: "model".into(),
            name: "Model".into(),
            category: "model".into(),
            current: "m".into(),
            choices: vec![Choose { value: "m".into(), name: name.into(), note: String::new(), group: String::new() }],
            note: String::new(),
        }],
    }
}

fn said(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A box of a size, at the top left of the window, that the room is in: as wide and as high as the pane that has it.
struct Frame {
    states: Entity<States>,
    width: f32,
    height: f32,
}

impl Render for Frame {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(div().relative().w(gpui_kit::px(self.width)).h(gpui_kit::px(self.height)).child(self.states.clone()))
    }
}

/// A window with the room in it, and what it is over.
struct Room {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    states: Entity<States>,
    frame: Entity<Frame>,
}

/// The room of a conversation that is up in `cwd` and has told `told`. The session is one of this process; when `up` is false it is let
/// go of at once, so that it is down as a far computer's is when its link drops.
fn room(cx: &mut TestAppContext, up: bool, cwd: &str, told: Vec<Event>) -> Room {
    let guard = lock_window();
    let session = Session::connect(false).expect("a server inside the test");
    if !up {
        session.close();
    }
    let info = PaneInfo {
        id: 3,
        pid: 1,
        cols: 80,
        rows: 24,
        scrollback: 100,
        process: "cursio".into(),
        cwd: None,
        title: None,
        exited: None,
        status: None,
        name: None,
        ports: Vec::new(),
        parent: None,
        children: Vec::new(),
        manager: false,
        tab: None,
    };
    let theme = Theme::new(Appearance::Dark);
    let look = Look { theme, dim: gpui_kit::hsla(0.0, 0.0, 0.6, 1.0), red: gpui_kit::hsla(0.0, 0.8, 0.6, 1.0) };
    cx.update(|cx| {
        gpui_kit::init(cx);
        let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
        // The pane is this test's own and what the server could say of it is not wanted: a reader thread that says it while the test goes on
        // wakes GPUI's test scheduler from another thread, which the scheduler refuses (the same as `handoff_door::tests::a_chat`).
        session.unregister(info.id);
        let mut events = vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: cwd.into(), ready: true, session: Some("s1".into()) }];
        events.extend(told);
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        let states = cx.new(|cx| States::new(terminal.clone(), look, "Menlo".into(), true, cx));
        let (handle, frame) = gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
            cx.new(|_| Frame { states: states.clone(), width: 900.0, height: 700.0 })
        })
        .expect("a window");
        Room { _guard: guard, handle, terminal, states, frame }
    })
}

impl Room {
    /// What the program of the pane tells next, and that the pane changed (the pane says so when output has come in).
    fn hears(&self, cx: &mut TestAppContext, events: Vec<Event>) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, cx| {
                terminal.hears(&events, cx);
                cx.notify();
            })
        });
    }

    /// The pane is made this wide and this high.
    fn resize(&self, cx: &mut TestAppContext, width: f32, height: f32) {
        cx.update(|cx| {
            self.frame.update(cx, |frame, cx| {
                (frame.width, frame.height) = (width, height);
                cx.notify();
            })
        });
    }
}

/// A frame is drawn twice, and the controls it drew are read: where each is, as its left and top edge, its width and its height.
fn spots(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    for _ in 0..4 {
        let all = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                crate::probe::all()
            })
            .expect("the window is open");
        let map: BTreeMap<String, [f32; 4]> = all
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                Some((name.to_string(), <[f32; 4]>::try_from(at).ok()?))
            })
            .collect();
        if !map.is_empty() {
            return map;
        }
    }
    BTreeMap::new()
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str) {
    let (x, y) = (0..4)
        .find_map(|_| {
            spots(cx, handle);
            crate::probe::centre(name)
        })
        .unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }
                .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] + 1.0 < b[0] + b[2] && b[0] + 1.0 < a[0] + a[2] && a[1] + 1.0 < b[1] + b[3] && b[1] + 1.0 < a[1] + a[3]
}

const CHIPS: [&str; 3] = ["chat-state-starter-explain", "chat-state-starter-review", "chat-state-starter-tests"];

#[gpui_kit::test]
fn an_empty_conversation_draws_the_room_and_three_starters_and_no_pills_and_covers_the_greeting(cx: &mut TestAppContext) {
    let dir = repository("feature/room");
    let room = room(cx, true, dir.to_str().unwrap(), vec![model("Sonnet 5.5")]);
    let seen = spots(cx, room.handle);
    let names: Vec<_> = seen.keys().map(String::as_str).collect();
    assert!(names.contains(&"chat-state-room"), "the room in {names:?}");
    for name in CHIPS {
        assert!(names.contains(&name), "{name} in {names:?}");
    }
    // The model, the branch and what Cursio's tools give are said where they already are (the head of the pane, the bar of the field): the
    // room does not say them a second time, and the starter that needed the browser is gone.
    let said_twice: Vec<_> = names.iter().filter(|name| name.starts_with("chat-state-pill") || name.ends_with("starter-browser")).collect();
    assert!(said_twice.is_empty(), "{said_twice:?} in {names:?}");
    assert_eq!(names.iter().filter(|name| name.starts_with("chat-state-starter-")).count(), 3, "at most three starters: {names:?}");
    cx.update(|cx| {
        let states = room.states.read(cx);
        assert!(states.covers(cx), "the room is where the greeting was");
        assert!(!states.hides_the_list(cx), "the list of messages is still there (there is none)");
        assert_eq!(states.line(cx), "plain", "what a script reads of a state is as it was");
    });
}

#[gpui_kit::test]
fn the_starters_are_inside_the_room_and_do_not_touch_at_any_width(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", Vec::new());
    for (width, height) in [(900.0, 700.0), (360.0, 640.0), (280.0, 560.0)] {
        room.resize(cx, width, height);
        let seen = spots(cx, room.handle);
        let at = |name: &str| *seen.get(name).unwrap_or_else(|| panic!("{name} is not drawn at {width}: {seen:?}"));
        let chips = CHIPS.map(at);
        for (name, [x, y, w, h]) in CHIPS.iter().zip(chips.iter()) {
            assert!(*x >= 0.0 && *y >= 0.0 && x + w <= width + 1.0 && y + h <= height + 1.0, "{name}: {x} {y} {w} {h} in {width} by {height}: {seen:?}");
        }
        for (n, a) in chips.iter().enumerate() {
            assert!(chips.iter().skip(n + 1).all(|b| !overlap(*a, *b)), "two of {chips:?} touch at {width}");
        }
        // They are quiet: a line of words tall, not the 26 points of the chips that were there.
        assert!(chips.iter().all(|[_, _, _, h]| *h <= 28.0), "{chips:?}");
    }
}

#[gpui_kit::test]
fn an_agent_that_told_its_commands_has_no_starters_for_the_slash_says_the_same_and_a_room_is_left(cx: &mut TestAppContext) {
    let told = vec![Event::Commands {
        items: vec![
            Command { name: "compact".into(), about: "Free up room".into(), hint: None },
            Command { name: "review".into(), about: "Review the changes".into(), hint: None },
        ],
    }];
    let room = room(cx, true, "/w", told);
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-room"), "{seen:?}");
    assert!(seen.keys().all(|name| !name.starts_with("chat-state-starter-")), "{seen:?}");
    cx.update(|cx| assert!(room.states.read(cx).covers(cx), "it is still the room, with the mark, the name and the folder"));
}

#[gpui_kit::test]
fn a_click_on_a_chip_is_sent_once_and_the_room_is_gone_when_the_program_says_it(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", Vec::new());
    click(cx, room.handle, "chat-state-starter-explain");
    cx.update(|cx| {
        let states = room.states.read(cx);
        assert!(states.sent);
        assert_eq!(states.trouble, None);
        assert!(room.terminal.read(cx).chat().unwrap().items.is_empty(), "the program is the one that tells what was said");
    });
    // A second click before the program has answered it is not a second message.
    click(cx, room.handle, "chat-state-starter-review");
    cx.update(|cx| assert!(room.states.read(cx).sent && room.states.read(cx).trouble.is_none()));
    // The program says it: the room is gone, and what is drawn is the conversation's.
    room.hears(cx, vec![said(STARTERS[0].prompt)]);
    let seen = spots(cx, room.handle);
    assert!(seen.keys().all(|name| !name.starts_with("chat-state-")), "{seen:?}");
    cx.update(|cx| {
        let states = room.states.read(cx);
        assert!(!states.covers(cx), "the greeting's place is the list's now");
        assert!(!states.sent, "and the next empty room starts afresh");
    });
}

#[gpui_kit::test]
fn a_chip_that_could_not_be_sent_says_why_under_the_chips_and_leaves_the_room_as_it_was(cx: &mut TestAppContext) {
    let room = room(cx, false, "/w", Vec::new());
    click(cx, room.handle, "chat-state-starter-tests");
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-trouble"), "{seen:?}");
    assert!(CHIPS.iter().all(|name| seen.contains_key(*name)), "the chips stay, to try again: {seen:?}");
    cx.update(|cx| {
        let states = room.states.read(cx);
        assert_eq!((states.sent, states.trouble), (false, Some(NOT_SENT_RECONNECTING)));
        assert!(room.terminal.read(cx).chat().unwrap().items.is_empty(), "no note is made of it: it would end the room");
        assert!(states.covers(cx));
    });
    // Again: it is said again, not stacked.
    click(cx, room.handle, "chat-state-starter-tests");
    cx.update(|cx| assert_eq!(room.states.read(cx).trouble, Some(NOT_SENT_RECONNECTING)));
}

#[gpui_kit::test]
fn a_conversation_that_began_anew_has_the_room_and_the_line_that_says_why_it_is_empty(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, _| terminal.begins_anew());
        room.states.update(cx, |_, cx| cx.notify());
    });
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-anew") && seen.contains_key("chat-state-room"), "{seen:?}");
    assert!(CHIPS.iter().all(|name| seen.contains_key(*name)), "{seen:?}");
    cx.update(|cx| {
        let states = room.states.read(cx);
        assert!(states.covers(cx));
        assert!(states.line(cx).starts_with("new: "), "{}", states.line(cx));
    });
}

#[gpui_kit::test]
fn a_conversation_with_something_said_in_it_has_no_room_and_a_session_that_shows_nothing_keeps_its_own(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", vec![said("hello")]);
    let seen = spots(cx, room.handle);
    assert!(seen.keys().all(|name| !name.starts_with("chat-state-")), "{seen:?}");
    cx.update(|cx| assert!(!room.states.read(cx).covers(cx)));
    drop(room);

    // A session that was gone back to and shows nothing is the card that says so, not a new conversation's room.
    let silent = vec![Event::Resumed { loaded: false, told: 0 }];
    let room = self::room(cx, true, "/w", silent);
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-silent"), "{seen:?}");
    assert!(CHIPS.iter().all(|name| !seen.contains_key(*name)), "{seen:?}");
}

/// What the program tells when a session is asked for and is not up yet.
fn asked_for(session: &str) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some(session.into()) }
}

#[gpui_kit::test]
fn the_skeleton_stands_under_the_wait_for_a_session_inside_the_pane_and_is_gone_in_the_frame_the_list_comes(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", vec![asked_for("old-1")], ChatTools::None);
    let seen = spots(cx, room.handle);
    let (pane, bars) = (seen["chat-state-loading"], *seen.get("chat-state-skeleton").unwrap_or_else(|| panic!("no skeleton: {seen:?}")));
    // As wide as it is made at most, in the middle of the pane, and inside it.
    assert!((bars[2] - SKELETON_WIDTH).abs() < 0.5, "{bars:?}");
    assert!((bars[0] + bars[2] / 2.0 - (pane[0] + pane[2] / 2.0)).abs() < 1.0, "{bars:?} in {pane:?}");
    assert!(bars[1] > pane[1] && bars[1] + bars[3] < pane[1] + pane[3], "{bars:?} in {pane:?}");
    // A pane that is narrower than it keeps all of it inside, with the room's own sides.
    room.resize(cx, 220.0, 520.0);
    let narrow = spots(cx, room.handle);
    let bars = narrow["chat-state-skeleton"];
    assert!(bars[0] >= S5 - 0.5 && bars[0] + bars[2] <= 220.0 - S5 + 0.5, "{bars:?}");
    // The program is up and the list comes: the next frame has no skeleton and no wait, at once, and nothing of it is left.
    room.hears(cx, vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("old-1".into()) }, said("first")]);
    let up = spots(cx, room.handle);
    assert!(up.keys().all(|name| !name.starts_with("chat-state-")), "{up:?}");
}

#[gpui_kit::test]
fn a_failure_to_go_back_keeps_its_words_and_its_way_out_and_has_no_skeleton_before_or_after_the_wait(cx: &mut TestAppContext) {
    // Failed from the first frame: the card and no skeleton.
    let failed = vec![asked_for("old-1"), Event::Note { text: "no session: Internal error (the session is gone)".into(), bad: true }, Event::Over];
    let room = room(cx, true, "/w", failed, ChatTools::None);
    let seen = spots(cx, room.handle);
    // The way to the agent's own screen is the one that a known agent has (an unknown one is offered a new conversation).
    for name in ["chat-state-failed", "chat-state-card", "chat-state-terminal"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    assert!(!seen.contains_key("chat-state-skeleton") && !seen.contains_key("chat-state-loading"), "{seen:?}");
    drop(room);

    // The wait that ends in a failure: the skeleton stands while it waits and the frame of the failure has the card without it.
    let room = self::room(cx, true, "/w", vec![asked_for("old-2")], ChatTools::None);
    assert!(spots(cx, room.handle).contains_key("chat-state-skeleton"));
    room.hears(cx, vec![Event::Note { text: "the agent ended (exit code 1)".into(), bad: true }, Event::Over]);
    let after = spots(cx, room.handle);
    assert!(after.contains_key("chat-state-card") && after.contains_key("chat-state-terminal"), "{after:?}");
    assert!(!after.contains_key("chat-state-skeleton"), "{after:?}");
}
