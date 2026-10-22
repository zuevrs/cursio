//! The empty room in GPUI's test context: a conversation that is up and has nothing in it, over a real pane and a session of this
//! process. No agent runs: what the program of the pane would tell is told by hand. What is drawn where, and what a click on a chip does.

use super::*;
use super::ended::Why;
use crate::chat::{Choose, Command, Event, Setting};
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, InputEvent as _, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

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

pub(super) fn said(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A box of a size, at the top left of the window, that the room is in: as wide and as high as the pane that has it.
pub(super) struct Frame {
    pub(super) states: Entity<States>,
    pub(super) width: f32,
    pub(super) height: f32,
}

impl Render for Frame {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Where the field is, a conversation whose program ended has its band (nothing, otherwise): the conversation draws it so.
        let band = self.states.update(cx, |states, cx| states.band(false, 75.0, cx));
        div()
            .size_full()
            .child(div().relative().w(gpui_kit::px(self.width)).h(gpui_kit::px(self.height)).child(self.states.clone()))
            .children(band.map(|band| div().w(gpui_kit::px(self.width)).child(band)))
    }
}

/// A window with the room in it, and what it is over.
pub(super) struct Room {
    _guard: WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) terminal: Entity<Terminal>,
    pub(super) states: Entity<States>,
    pub(super) frame: Entity<Frame>,
}

/// The room of a conversation that is up in `cwd` and has told `told`. The session is one of this process; when `up` is false it is let
/// go of at once, so that it is down as a far computer's is when its link drops.
pub(super) fn room(cx: &mut TestAppContext, up: bool, cwd: &str, told: Vec<Event>) -> Room {
    let mut events = vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: cwd.into(), ready: true, session: Some("s1".into()) }];
    events.extend(told);
    room_of(cx, up, events)
}

/// The same for a pane that is told exactly `events`: none, for a pane whose program never said a word.
pub(super) fn room_of(cx: &mut TestAppContext, up: bool, events: Vec<Event>) -> Room {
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
    pub(super) fn hears(&self, cx: &mut TestAppContext, events: Vec<Event>) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, cx| {
                terminal.hears(&events, cx);
                cx.notify();
            })
        });
    }

    /// The pane is made this wide and this high.
    pub(super) fn resize(&self, cx: &mut TestAppContext, width: f32, height: f32) {
        cx.update(|cx| {
            self.frame.update(cx, |frame, cx| {
                (frame.width, frame.height) = (width, height);
                cx.notify();
            })
        });
    }
}

/// A frame is drawn twice, and the controls it drew are read: where each is, as its left and top edge, its width and its height.
pub(super) fn spots(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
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

pub(super) fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str) {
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
fn an_empty_conversation_draws_three_starters_for_under_its_field_and_no_pills_and_covers_the_greeting(cx: &mut TestAppContext) {
    let dir = repository("feature/room");
    let room = room(cx, true, dir.to_str().unwrap(), vec![model("Sonnet 5.5")]);
    let seen = spots(cx, room.handle);
    let names: Vec<_> = seen.keys().map(String::as_str).collect();
    // Mended with the new room (build10_new_thread): the room is the field in the middle of the pane and the block that holds it is named
    // by the Thread (`chat_ui::newroom`, `window_tests/new_room.rs`); what is drawn here is only what hangs under that field, the starters.
    assert!(!names.contains(&"chat-state-room"), "the starters are no room of their own in {names:?}");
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
fn the_starters_are_inside_the_window_and_do_not_touch_at_any_width(cx: &mut TestAppContext) {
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
        // Mended with the new room (build10_new_thread): they are chips under the field, one hit tall (24 pt) and no taller.
        assert!(chips.iter().all(|[_, _, _, h]| *h <= 28.0), "{chips:?}");
    }
}

#[gpui_kit::test]
fn an_agent_that_told_its_commands_has_no_starters_for_the_slash_says_the_same_and_the_room_is_the_threads_own(cx: &mut TestAppContext) {
    let told = vec![Event::Commands {
        items: vec![
            Command { name: "compact".into(), about: "Free up room".into(), hint: None },
            Command { name: "review".into(), about: "Review the changes".into(), hint: None },
        ],
    }];
    let room = room(cx, true, "/w", told);
    let seen = spots(cx, room.handle);
    // Mended with the new room (build10_new_thread): nothing hangs under the field of such a Thread, and the row and the field are the
    // Thread's own (`window_tests/new_room.rs` holds that the block is there); this window has only what the states draw, which is nothing.
    assert!(seen.keys().all(|name| !name.starts_with("chat-state-")), "{seen:?}");
    cx.update(|cx| assert!(room.states.read(cx).covers(cx), "it is still the empty room, which covers the greeting"));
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
    let room = room(cx, true, "/w", vec![asked_for("old-1")]);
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
    let room = room(cx, true, "/w", failed);
    let seen = spots(cx, room.handle);
    // The way to the agent's own screen is the one that a known agent has (an unknown one is offered a new conversation).
    for name in ["chat-state-failed", "chat-state-card", "chat-state-terminal"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    assert!(!seen.contains_key("chat-state-skeleton") && !seen.contains_key("chat-state-loading"), "{seen:?}");
    drop(room);

    // The wait that ends in a failure: the skeleton stands while it waits and the frame of the failure has the card without it.
    let room = self::room(cx, true, "/w", vec![asked_for("old-2")]);
    assert!(spots(cx, room.handle).contains_key("chat-state-skeleton"));
    room.hears(cx, vec![Event::Note { text: "the agent ended (exit code 1)".into(), bad: true }, Event::Over]);
    let after = spots(cx, room.handle);
    assert!(after.contains_key("chat-state-card") && after.contains_key("chat-state-terminal"), "{after:?}");
    assert!(!after.contains_key("chat-state-skeleton"), "{after:?}");
}

/// What the program tells when the session that was asked for is held in a file that is locked: the reason as the engine words it, and a
/// line of what it printed with it. It stays up, and says it is over.
fn locked() -> Vec<Event> {
    vec![
        asked_for("old-1"),
        Event::Note { text: "no session: Internal error (Error: the session file is locked)".into(), bad: true },
        Event::Note { text: "at open (adapter.js:12:3)".into(), bad: false },
        Event::Over,
    ]
}

#[gpui_kit::test]
fn a_thread_that_did_not_open_is_one_card_with_the_reason_and_two_buttons_and_no_band_over_the_field(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", locked());
    let seen = spots(cx, room.handle);
    for name in ["chat-state-failed", "chat-state-card", "chat-state-reason", "chat-state-retry", "chat-state-terminal", "chat-state-details"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    // One thing for the person: the band that says a Thread ended is not drawn over the field as well.
    assert!(ENDED.iter().all(|name| !seen.contains_key(*name)), "{seen:?}");
    // The reason is in the card above the two buttons, which stand side by side, Try again first.
    let card = seen["chat-state-card"];
    for name in ["chat-state-reason", "chat-state-retry", "chat-state-terminal", "chat-state-details"] {
        let [x, y, w, h] = seen[name];
        assert!(x >= card[0] - 0.5 && y >= card[1] - 0.5 && x + w <= card[0] + card[2] + 0.5 && y + h <= card[1] + card[3] + 0.5, "{name} {:?} in {card:?}", seen[name]);
    }
    assert!(seen["chat-state-reason"][1] < seen["chat-state-retry"][1], "{seen:?}");
    assert!((seen["chat-state-retry"][1] - seen["chat-state-terminal"][1]).abs() < 1.0, "the two buttons are in a row: {seen:?}");
    assert!(seen["chat-state-retry"][0] < seen["chat-state-terminal"][0], "{seen:?}");
    cx.update(|cx| {
        let states = room.states.read(cx);
        assert_eq!(states.line(cx), "failed: This Thread did not open: The session file is locked [2 lines]");
        assert!(states.covers(cx) && states.hides_the_list(cx));
    });
    // What the program said and printed is behind Details, and not shown before it is pressed.
    assert!(!seen.contains_key("chat-state-detail-lines"), "{seen:?}");
    click(cx, room.handle, "chat-state-details");
    let open = spots(cx, room.handle);
    assert!(open.contains_key("chat-state-detail-lines"), "{open:?}");
}

/// What the program said and printed is behind Details as ONE text that a drag selects, since it is what a person copies to look the
/// failure up or to send it on: it was a column of lines that no drag could take, and nothing but a screenshot could carry it away.
#[gpui_kit::test]
fn what_the_program_printed_behind_details_is_one_text_that_a_drag_selects(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", locked());
    click(cx, room.handle, "chat-state-details");
    let [x, y, w, h] = spots(cx, room.handle)["chat-state-detail-lines"];
    cx.update_window(room.handle, |_, window, cx| {
        // From inside the first line to inside the last: the box has 8 points of room round its words.
        window.drag(gpui_kit::point(gpui_kit::px(x + 9.0), gpui_kit::px(y + 9.0)), gpui_kit::point(gpui_kit::px(x + w - 9.0), gpui_kit::px(y + h - 9.0)), cx);
        assert!(gpui_kit::base::TextSelection::has_selection(window, cx), "a drag along the lines selects them");
        let taken = gpui_kit::base::TextSelection::selected_text(window, cx);
        assert!(taken.contains("session file is locked") && taken.contains("adapter.js:12:3"), "both lines are taken, as they were said: {taken:?}");
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn try_again_asks_for_the_same_session_again_and_open_in_terminal_for_the_agents_own_screen(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", locked());
    let asked: Rc<RefCell<Vec<Way>>> = Rc::default();
    cx.update(|cx| {
        let asked = asked.clone();
        cx.subscribe(&room.states, move |_, way: &Way, _| asked.borrow_mut().push(way.clone())).detach();
    });
    click(cx, room.handle, "chat-state-retry");
    click(cx, room.handle, "chat-state-terminal");
    assert_eq!(*asked.borrow(), vec![Way::Resume(Some("old-1".to_string())), Way::Terminal]);
}

#[gpui_kit::test]
fn a_program_that_is_not_known_has_no_screen_of_its_own_and_is_offered_try_again_only(cx: &mut TestAppContext) {
    let events = vec![
        Event::Reset,
        Event::Hello { who: "Acme".into(), cwd: "/w".into(), ready: false, session: Some("old-1".into()) },
        Event::Note { text: "no session: nope".into(), bad: true },
        Event::Over,
    ];
    let room = room_of(cx, true, events);
    let seen = spots(cx, room.handle);
    for name in ["chat-state-card", "chat-state-retry"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    assert!(!seen.contains_key("chat-state-terminal") && !seen.contains_key("chat-state-new"), "{seen:?}");
}

#[gpui_kit::test]
fn a_try_again_that_is_refused_says_why_under_the_buttons_and_the_program_that_said_it_did_not_open_is_not_a_reason_to_refuse(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", locked());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            // The program that said it did not open stays in front of the pane: a press replaces it, and nothing of the person's is in it.
            assert_eq!(terminal.process.as_deref(), Some("cursio"));
            assert_eq!(terminal.resume_refusal(), None, "its own program is not something else that is running");
            terminal.reconnecting = true;
            assert_eq!(terminal.resume_refusal(), Some(NOT_RESUMED_RECONNECTING));
            terminal.note(NOT_RESUMED_RECONNECTING, cx);
            terminal.note(NOT_RESUMED_RECONNECTING, cx);
            terminal.reconnecting = false;
        })
    });
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-refusal"), "{seen:?}");
    assert!(seen["chat-state-refusal"][1] > seen["chat-state-retry"][1], "the answer to a press is under the buttons: {seen:?}");
    assert!(ENDED.iter().all(|name| !seen.contains_key(*name)), "{seen:?}");
    cx.update(|cx| {
        // The reason above is still the program's, and the note of the window is not one of the lines behind Details.
        assert_eq!(room.states.read(cx).line(cx), "failed: This Thread did not open: The session file is locked [2 lines]");
        let log = room.terminal.read(cx).chat().unwrap();
        let said: Vec<_> = log.items.iter().filter(|item| matches!(item, Item::Note { text, bad: true } if text == NOT_RESUMED_RECONNECTING)).collect();
        assert_eq!(said.len(), 1, "one line, said once: {said:?}");
    });
}

// ---- a conversation whose program ended -----------------------------------------------------------------------------------------

/// What a pane is told when the agent behind it crashes: the engine says it, with the exit code, and what the program printed with it.
fn crash(code: i32) -> Vec<Event> {
    vec![
        said("hello"),
        Event::Note { text: format!("the agent ended (exit code {code})"), bad: true },
        Event::Note { text: "boom: out of memory".into(), bad: false },
        Event::Over,
    ]
}

const ENDED: [&str; 4] = ["chat-ended", "chat-ended-line", "chat-ended-resume", "chat-ended-terminal"];

#[gpui_kit::test]
fn a_thread_that_ended_has_a_band_with_one_line_and_two_buttons_in_the_place_of_the_field_and_keeps_what_was_said(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", crash(3));
    let seen = spots(cx, room.handle);
    for name in ENDED {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    assert!(!seen.contains_key("chat-ended-install"), "a program that ran is not one to install: {seen:?}");
    // The buttons are inside the band, which is as wide as the pane.
    let band = seen["chat-ended"];
    for name in ["chat-ended-resume", "chat-ended-terminal", "chat-ended-line"] {
        let [x, y, w, h] = seen[name];
        assert!(x >= band[0] - 0.5 && y >= band[1] - 0.5 && x + w <= band[0] + band[2] + 0.5 && y + h <= band[1] + band[3] + 0.5, "{name} {:?} in {band:?}", seen[name]);
    }
    cx.update(|cx| {
        let states = room.states.read(cx);
        assert_eq!(states.line(cx), "ended: Claude Code stopped (exit code 3)");
        assert!(!states.covers(cx) && !states.hides_the_list(cx), "the list of what was said is still the room's");
        let log = room.terminal.read(cx).chat().expect("the conversation stays");
        assert!(log.items.iter().any(|item| matches!(item, Item::User { text, .. } if text == "hello")), "{:?}", log.items);
        assert!(log.over);
    });
}

#[gpui_kit::test]
fn a_thread_whose_agent_crashed_keeps_its_transcript_when_the_shell_comes_back_and_says_how_it_ended(cx: &mut TestAppContext) {
    // The engine told it was over; the program of the pane is gone and the shell is in front. That used to throw the conversation away.
    let room = room(cx, true, "/w", crash(3));
    let before = cx.update(|cx| room.terminal.read(cx).chat().unwrap().items.clone());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.process_is("cursio", cx);
            terminal.process_is("zsh", cx);
        })
    });
    cx.update(|cx| {
        let terminal = room.terminal.read(cx);
        let log = terminal.chat().expect("the conversation is not thrown away with its program");
        assert_eq!(log.items, before, "what was said stays, row for row");
        assert_eq!(terminal.ended(), Some(Ended { code: Some(3), why: Why::Stopped }), "the agent's own code, as the engine said it");
    });
    // A program that never told it was over (it was killed) is told so by the pane, and its code is the shell's.
    drop(room);
    let killed = self::room(cx, true, "/w", vec![said("hello")]);
    cx.update(|cx| {
        killed.terminal.update(cx, |terminal, cx| {
            terminal.process_is("cursio", cx);
            terminal.process_is("zsh", cx);
            terminal.command_over(Some(137), cx);
        })
    });
    cx.update(|cx| {
        let terminal = killed.terminal.read(cx);
        assert_eq!(terminal.ended(), Some(Ended { code: Some(137), why: Why::Stopped }));
        assert!(terminal.chat().is_some_and(|log| log.over && log.items.len() == 1), "the transcript is whole and read-only");
    });
    let seen = spots(cx, killed.handle);
    assert!(ENDED.iter().all(|name| seen.contains_key(*name)), "{seen:?}");
}

#[gpui_kit::test]
fn a_press_of_resume_thread_asks_for_the_session_it_was_in_and_the_other_button_for_the_agents_own_screen(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", crash(3));
    let asked: Rc<RefCell<Vec<Way>>> = Rc::default();
    cx.update(|cx| {
        let asked = asked.clone();
        cx.subscribe(&room.states, move |_, way: &Way, _| asked.borrow_mut().push(way.clone())).detach();
    });
    click(cx, room.handle, "chat-ended-resume");
    click(cx, room.handle, "chat-ended-terminal");
    assert_eq!(*asked.borrow(), vec![Way::Resume(Some("s1".to_string())), Way::Terminal]);
}

#[gpui_kit::test]
fn a_pane_whose_shell_is_at_its_prompt_may_be_ended_for_a_resume_and_one_that_is_busy_or_out_of_reach_is_not_touched_and_says_so_in_one_line(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", crash(3));
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.process_is("cursio", cx);
            terminal.process_is("zsh", cx);
            assert_eq!(terminal.resume_refusal(), None, "the shell is at its prompt: nothing is lost with it");
            // Something else came up in the shell of the pane, after the agent: it is the person's, and a resume does not end it.
            terminal.process_is("sleep", cx);
            assert_eq!(terminal.resume_refusal(), Some(NOT_RESUMED_BUSY));
            terminal.note(NOT_RESUMED_BUSY, cx);
            terminal.note(NOT_RESUMED_BUSY, cx);
        })
    });
    cx.update(|cx| {
        let terminal = room.terminal.read(cx);
        assert!(terminal.ended().is_some(), "the thread did not start over");
        let said: Vec<_> = terminal.chat().unwrap().items.iter().filter(|item| matches!(item, Item::Note { text, bad: true } if text == NOT_RESUMED_BUSY)).collect();
        assert_eq!(said.len(), 1, "one line, said once: {said:?}");
        assert!(!NOT_RESUMED_BUSY.contains('\n'));
    });
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-ended-resume"), "the band stays: {seen:?}");
    drop(room);

    // A pane that cannot be reached for the moment is no better: it says so, and keeps what it had.
    let down = self::room(cx, true, "/w", crash(3));
    cx.update(|cx| {
        down.terminal.update(cx, |terminal, cx| {
            terminal.process_is("zsh", cx);
            terminal.reconnecting = true;
            assert_eq!(terminal.resume_refusal(), Some(NOT_RESUMED_RECONNECTING));
            terminal.reconnecting = false;
            terminal.lost = true;
            assert_eq!(terminal.resume_refusal(), Some(NOT_RESUMED_RECONNECTING));
            assert!(terminal.ended().is_some());
        })
    });
}

#[gpui_kit::test]
fn a_program_that_was_never_there_leaves_a_thread_that_says_it_is_not_installed_and_shows_how_to_install_it(cx: &mut TestAppContext) {
    // The pane was started to run a Thread; its program does not exist, so it said nothing at all and the shell says 127.
    let room = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.started_as("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /nonexistent/claude-agent-acp");
            assert!(terminal.chat().is_none());
            terminal.command_over(Some(127), cx);
        })
    });
    cx.update(|cx| {
        let terminal = room.terminal.read(cx);
        assert_eq!(terminal.ended(), Some(Ended { code: Some(127), why: Why::NotInstalled }));
        assert_eq!(terminal.chat().map(|log| log.who.as_str()), Some("Claude Code"), "the thread is with the agent that the command names");
        assert_eq!(room.states.read(cx).line(cx), "ended: Claude Code is not installed");
    });
    let seen = spots(cx, room.handle);
    for name in ["chat-state-card", "chat-state-reason", "chat-state-retry", "chat-ended-install"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    assert!(
        !seen.contains_key("chat-ended")
            && !seen.contains_key("chat-state-terminal")
            && !seen.contains_key("chat-ended-terminal")
            && !seen.contains_key("chat-ended-install-line"),
        "{seen:?}"
    );
    // The install line is shown by the button, and only shown: the window is asked for nothing, so nothing is run.
    let asked: Rc<RefCell<Vec<Way>>> = Rc::default();
    cx.update(|cx| {
        let asked = asked.clone();
        cx.subscribe(&room.states, move |_, way: &Way, _| asked.borrow_mut().push(way.clone())).detach();
    });
    click(cx, room.handle, "chat-ended-install");
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-ended-install-line"), "{seen:?}");
    assert!(asked.borrow().is_empty(), "Cursio never runs it: {:?}", asked.borrow());
    drop(room);

    // A pane that was no Thread is not given one, and neither is one that was started as a Thread whose program ran.
    let plain = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        plain.terminal.update(cx, |terminal, cx| {
            terminal.command_over(Some(1), cx);
            assert!(terminal.chat().is_none() && terminal.ended().is_none());
            terminal.started_as("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /bin/sh");
            terminal.command_over(Some(1), cx);
            assert_eq!(terminal.ended(), Some(Ended { code: Some(1), why: Why::Stopped }), "it ran: it stopped");
        })
    });
}

#[gpui_kit::test]
fn a_held_session_offers_try_again_and_continue_in_a_copy_while_waiting_and_when_failed_and_names_a_holder_tab_when_known(cx: &mut TestAppContext) {
    // 1. Waiting for a held session (another program outside this window): Try again and Continue in a copy are on the waiting card.
    let waiting_events = vec![
        asked_for("old-1"),
        Event::Note {
            text: "waiting for the program that has this session open to let go of it (it can take a minute)\u{2026}".into(),
            bad: false,
        },
    ];
    let room = room(cx, true, "/w", waiting_events);
    cx.update(|cx| {
        assert_eq!(
            room.states.read(cx).line(cx),
            "loading: Another program has this conversation open. Claude Code lets only one write to it."
        );
        assert_eq!(
            room.terminal.read(cx).resume_refusal(),
            None,
            "a Thread waiting on a held session can be replaced by Try again or Continue in a copy"
        );
    });
    for width in [900.0, 320.0] {
        room.resize(cx, width, 640.0);
        let seen = spots(cx, room.handle);
        let card = seen["chat-state-loading"];
        let retry = seen["chat-state-retry"];
        let fork = seen["chat-state-fork"];
        assert!(!seen.contains_key("chat-state-holder-tab"), "{seen:?}");
        for (name, b) in [("chat-state-retry", retry), ("chat-state-fork", fork)] {
            assert!(
                b[0] >= card[0] - 0.5 && b[1] >= card[1] - 0.5 && b[0] + b[2] <= card[0] + card[2] + 0.5 && b[1] + b[3] <= card[1] + card[3] + 0.5,
                "{name} {b:?} outside {card:?} at {width}"
            );
            assert!(b[3] >= 23.5, "{name} hit height {} at {width}", b[3]);
        }
        assert!(!overlap(retry, fork), "buttons overlap at {width}: {retry:?} vs {fork:?}");
    }
    room.resize(cx, 900.0, 700.0);
    let asked: Rc<RefCell<Vec<Way>>> = Rc::default();
    let opened_holders: Rc<RefCell<Vec<u32>>> = Rc::default();
    cx.update(|cx| {
        let asked = asked.clone();
        cx.subscribe(&room.states, move |_, way: &Way, _| asked.borrow_mut().push(way.clone())).detach();
    });
    click(cx, room.handle, "chat-state-retry");
    click(cx, room.handle, "chat-state-fork");
    assert_eq!(
        *asked.borrow(),
        vec![Way::Resume(Some("old-1".to_string())), Way::Fork(Some("old-1".to_string()))]
    );

    // 2. When another tab in this window holds `old-1`, the sentence names that tab and clicking it reveals that pane.
    cx.update(|cx| {
        let opened = opened_holders.clone();
        room.states.update(cx, |states, cx| {
            states.set_holder_source(
                Rc::new(|_, session| (session == "old-1").then(|| Holder { pane: 7, tab: "Tab 2".into() })),
                Rc::new(move |pane, _, _| opened.borrow_mut().push(pane)),
            );
            cx.notify();
        });
        assert_eq!(
            room.states.read(cx).line(cx),
            "loading: This conversation is open in Tab 2. Claude Code lets only one write to it."
        );
    });
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-holder-tab"), "{seen:?}");
    assert!(seen["chat-state-holder-tab"][3] >= 23.5, "{:?}", seen["chat-state-holder-tab"]);
    click(cx, room.handle, "chat-state-holder-tab");
    assert_eq!(*opened_holders.borrow(), vec![7]);

    // 3. When the held session gives up and enters Failed, the card keeps the held-session sentence and offers Try again, Continue in a copy, and Open in Terminal.
    asked.borrow_mut().clear();
    opened_holders.borrow_mut().clear();
    room.hears(
        cx,
        vec![
            Event::Note {
                text: "no session: Invalid request: This Codex session is in use by another Codex client. (thread old-1 already has an active writer)".into(),
                bad: true,
            },
            Event::Over,
        ],
    );
    cx.update(|cx| {
        assert_eq!(
            room.states.read(cx).line(cx),
            "failed: This Thread did not open: This conversation is open in Tab 2. Claude Code lets only one write to it. [1 lines]"
        );
    });
    for width in [900.0, 320.0] {
        room.resize(cx, width, 640.0);
        let seen = spots(cx, room.handle);
        let card = seen["chat-state-card"];
        for name in ["chat-state-retry", "chat-state-fork", "chat-state-terminal", "chat-state-holder-tab"] {
            let b = *seen.get(name).unwrap_or_else(|| panic!("{name} missing at {width}: {seen:?}"));
            assert!(
                b[0] >= card[0] - 0.5 && b[1] >= card[1] - 0.5 && b[0] + b[2] <= card[0] + card[2] + 0.5 && b[1] + b[3] <= card[1] + card[3] + 0.5,
                "{name} {b:?} outside {card:?} at {width}"
            );
            assert!(b[3] >= 23.5, "{name} hit height {} at {width}", b[3]);
        }
        assert!(!overlap(seen["chat-state-retry"], seen["chat-state-fork"]), "retry/fork overlap at {width}");
        assert!(!overlap(seen["chat-state-fork"], seen["chat-state-terminal"]), "fork/terminal overlap at {width}");
    }
    room.resize(cx, 900.0, 700.0);
    click(cx, room.handle, "chat-state-fork");
    click(cx, room.handle, "chat-state-holder-tab");
    assert_eq!(*asked.borrow(), vec![Way::Fork(Some("old-1".to_string()))]);
    assert_eq!(*opened_holders.borrow(), vec![7]);
}

