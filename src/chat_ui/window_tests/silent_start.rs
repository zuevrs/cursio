//! The line under `Starting` for an agent that never answers (`cards::Starting`): once it has said nothing for a while ONE more quiet line stands
//! under the first, in the words of the agent's card (an old pi's, OpenCode's) or the ones that are true of every agent; before the wait there
//! is none, and it goes with the agent's first word. The wait is the clock of `widgets::advance_clock`, as in the other tests of what waits;
//! no agent runs (what the program says is told by hand).

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::menus_and_slash::slash_window;
use super::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// What an old pi's card says, and OpenCode's: the facts that the live checks of 2026-10-22 found, as the person reads them.
const PI_WORDS: &str = "This pi may be too old to start. Replace it: npm uninstall -g @mariozechner/pi-coding-agent, then npm install -g @earendil-works/pi-coding-agent.";
const OPENCODE_WORDS: &str = "OpenCode says nothing until a provider is set up. Set one up in its Terminal.";
/// What every other agent's line says: with the way to its Terminal where it has one, and without it where it has none.
const WITH_A_DOOR: &str = "It has not answered yet. Its Terminal may show why.";
const WITHOUT_ONE: &str = "It has not answered yet.";

/// Whether the run takes pictures that are the same every time: then nothing is drawn because time went by, and the line never comes.
fn steady() -> bool {
    widgets::deterministic_clock()
}

/// The window at 900 by 700, drawn until it settles, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App) -> Boxes {
    window.resize(gpui_kit::size(px(900.0), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// The window after the line of the start has come: it comes 300 ms after the first frame (`live_line::COME_AFTER`, build81 b3), so this draws a
/// first frame, lets 300 ms of the motion clock go by and returns the frame in which the line is there. The wait for the silent line is counted
/// from that frame, since the line is only built then.
fn drawn_with_the_line(window: &mut Window, cx: &mut App) -> Boxes {
    let first = drawn(window, cx);
    assert!(steady() || !first.contains_key("chat-starting"), "the first frame of a start has no line yet: {:?}", first.keys().collect::<Vec<_>>());
    widgets::advance_clock(Duration::from_millis(300));
    drawn(window, cx)
}

/// A window over the Thread of `who`, asked for and not up: a `Reset`, and a `Hello` that is not ready.
fn starting(cx: &mut TestAppContext, who: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    slash_window(cx, vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None }])
}

/// The box of what is drawn under `name`.
fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", boxes.keys().collect::<Vec<_>>()))
}

fn bottom(one: (f32, f32, f32, f32)) -> f32 {
    one.1 + one.3
}

#[gpui_kit::test]
fn an_agent_that_has_said_nothing_for_a_while_gets_one_more_line_in_the_words_of_its_card(cx: &mut TestAppContext) {
    // The words of the card are the card's own: a quirk of the agent, which no `if` on its name stands in for. No other card knows why
    // its agent would be silent.
    for &vendor in crate::vendors::all() {
        let spec = vendor.spec();
        let note = spec.acp_quirks.silent_start_note();
        // Mended to the new fact (fix164, A3): pi's words are no longer the quirk of its card, which said them for every pi; they are a row of its
        // `known_bad`, with the window of versions that they hold for, and are drawn only for a pi that is in it (the last test of this file).
        match spec.display_name {
            "OpenCode" => assert_eq!(note, Some(OPENCODE_WORDS)),
            other => assert_eq!(note, None, "{other}: it is not known why this agent would be silent"),
        }
    }
    // Which agent says what: the card's words for pi and OpenCode, the general ones for the rest (the Terminal named where the agent has one).
    let _dsh = crate::vendors::dsh::TestHome::new("silent-start");
    for (who, words) in [
        ("pi", WITH_A_DOOR),
        ("OpenCode", OPENCODE_WORDS),
        ("Claude Code", WITH_A_DOOR),
        ("Codex", WITH_A_DOOR),
        ("Cursor Agent", WITH_A_DOOR),
        ("omp", WITH_A_DOOR),
        ("Grok", WITHOUT_ONE),
        ("dsh", WITHOUT_ONE),
        ("A program of its own", WITHOUT_ONE),
    ] {
        let (_guard, handle, _terminal, view) = starting(cx, who);
        // Its words are known from the start of the wait, and are the ones that are drawn at the end of it.
        assert_eq!(cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(), Some(words), "{who}");
        cx.update_window(handle, |_, window, cx| {
            let first = drawn_with_the_line(window, cx);
            let (field, line) = (at(&first, "chat-field"), at(&first, "chat-starting"));
            assert!(!first.contains_key("chat-starting-silent"), "{who}: nothing more is said at first: {:?}", first.keys().collect::<Vec<_>>());
            widgets::advance_clock(Duration::from_secs(19));
            assert!(!drawn(window, cx).contains_key("chat-starting-silent"), "{who}: nor before the wait is over");
            widgets::advance_clock(Duration::from_secs(2));
            let after = drawn(window, cx);
            if steady() {
                assert!(!after.contains_key("chat-starting-silent"), "{who}: a picture that is the same every time never gets it");
                return;
            }
            let silent = at(&after, "chat-starting-silent");
            // Under the first line and never in its place: the spinner and `Starting` stay, and the field did not move for it.
            assert_eq!(at(&after, "chat-starting"), line, "{who}: the first line is where it was");
            assert_eq!(at(&after, "chat-field"), field, "{who}: the field did not move");
            assert!(silent.1 >= bottom(line) - 0.5, "{who}: the line stands under the first: {silent:?} {line:?}");
            assert!(silent.3 > 0.0 && silent.2 > 0.0 && silent.0 >= line.0, "{who}: and has its room, in the column of the first: {silent:?} {line:?}");
        })
        .unwrap();
    }
}

#[test]
fn the_wait_is_twenty_seconds_unless_a_script_shortens_it() {
    use crate::chat_ui::cards::silent_after_of;
    assert_eq!(silent_after_of(None), Duration::from_secs(20));
    assert_eq!(silent_after_of(Some("1500")), Duration::from_millis(1500));
    assert_eq!(silent_after_of(Some(" 800 ")), Duration::from_millis(800));
    for odd in ["", "soon", "-5", "1.5"] {
        assert_eq!(silent_after_of(Some(odd)), Duration::from_secs(20), "{odd:?}: not a number of milliseconds, so the wait there is");
    }
}

#[gpui_kit::test]
fn the_line_goes_with_the_agents_first_word(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = starting(cx, "pi");
    cx.update_window(handle, |_, window, cx| {
        drawn_with_the_line(window, cx);
        widgets::advance_clock(Duration::from_secs(21));
        let waiting = drawn(window, cx);
        assert_eq!(waiting.contains_key("chat-starting-silent"), !steady(), "{:?}", waiting.keys().collect::<Vec<_>>());
        assert!(waiting.contains_key("chat-starting"), "the line of the start stays while the agent is silent");
        // The agent is up: neither line is there, and what was said about its silence is not told any more.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Hello { who: "pi".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }], cx));
        let up = drawn(window, cx);
        assert!(!up.contains_key("chat-starting") && !up.contains_key("chat-starting-silent"), "{:?}", up.keys().collect::<Vec<_>>());
        assert_eq!(view.read(cx).silent_describe(cx), None, "nothing is said about the silence of an agent that is up");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_wait_counts_from_the_start_and_begins_again_for_a_start_that_follows(cx: &mut TestAppContext) {
    if steady() {
        return;
    }
    let (_guard, handle, terminal, _view) = starting(cx, "pi");
    cx.update_window(handle, |_, window, cx| {
        drawn_with_the_line(window, cx);
        widgets::advance_clock(Duration::from_secs(21));
        assert!(drawn(window, cx).contains_key("chat-starting-silent"));
        // The agent comes up and its Thread is begun again: a new start is a new wait, with no line at its first frame (and, since build81 b3, none
        // for the 300 ms that every start waits before its line comes).
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Hello { who: "pi".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }], cx));
        assert!(!drawn(window, cx).contains_key("chat-starting-silent"));
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, Event::Hello { who: "pi".into(), cwd: "/w".into(), ready: false, session: None }], cx));
        let again = drawn_with_the_line(window, cx);
        assert!(again.contains_key("chat-starting") && !again.contains_key("chat-starting-silent"), "{:?}", again.keys().collect::<Vec<_>>());
        widgets::advance_clock(Duration::from_secs(21));
        assert!(drawn(window, cx).contains_key("chat-starting-silent"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn dsh_names_its_terminal_once_it_has_one(cx: &mut TestAppContext) {
    let home = crate::vendors::dsh::TestHome::new("silent-start-screen");
    let (_guard, _handle, _terminal, view) = starting(cx, "dsh");
    assert_eq!(cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(), Some(WITHOUT_ONE), "dsh with no profile for its screen has no Terminal to name");
    home.make_the_screen();
    assert_eq!(cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(), Some(WITH_A_DOOR), "and with the profile it has");
}

/// Motion is off for `body` (the system asked for less) and on again after it, also when it fails. The flag is the process's, so a test takes
/// its window first (the lock that the window tests share) and only then turns motion off.
fn without_motion(cx: &mut TestAppContext, body: impl FnOnce(&mut TestAppContext)) {
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(cx)));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

#[gpui_kit::test]
fn the_window_is_asked_for_a_frame_at_the_end_of_the_wait(cx: &mut TestAppContext) {
    // Where motion is off nothing else draws at the end of the wait: the line looks for itself, once, a little after it. The test says so by
    // turning motion off (mended by build67 s7). Where motion is on, the spinner asks for its frames by a timer, 24 a second, and a timer tells
    // the view as the clock goes by; a window with a spinner was "left alone" in a test only because a test has no display to ask for the
    // frames that the spinner used to ask for at every refresh.
    if steady() {
        return;
    }
    let (_guard, handle, _terminal, view) = starting(cx, "pi");
    without_motion(cx, |cx| {
        let looks = Rc::new(Cell::new(0usize));
        let seen = looks.clone();
        let _watch = cx.update(|cx| cx.observe(&view, move |_, _| seen.set(seen.get() + 1)));
        cx.update_window(handle, |_, window, cx| {
            // Mended by build81 b3: the line of the start is built 300 ms after the first frame, and the look at the end of the wait is asked for
            // by the line, so the frame in which the line comes is drawn first.
            drawn_with_the_line(window, cx);
        })
        .unwrap();
        cx.run_until_parked();
        // The window was made, and drawn, while motion was still on: the spinner's one timer (a 24th of a second) is out and tells the view
        // once, and the line is drawn again as it is where motion is off (a dot, which asks for nothing). Let that happen before the count.
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        let before = looks.get();
        cx.executor().advance_clock(Duration::from_secs(19));
        cx.run_until_parked();
        assert_eq!(looks.get(), before, "the window is left alone while the wait goes on");
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        assert_eq!(looks.get(), before + 1, "and is asked for one frame when the wait is over");
    });
}

#[gpui_kit::test]
fn a_pi_whose_version_is_in_the_window_of_its_card_gets_the_words_of_the_row_and_one_that_is_not_gets_the_general_ones(cx: &mut TestAppContext) {
    // The program is a stand-in in a folder of the test's own: `catalogue::known_bad_in` reads nothing else in a test, so no real pi is ever started.
    use crate::testkit::{scratch::Scratch, stage};
    let scratch = Scratch::new("silent-known-bad");
    let dir = scratch.create().to_path_buf();
    crate::catalogue::search_in_tests(Some(vec![dir.clone()]));
    for (says, words) in [("0.73.1", PI_WORDS), ("pi 0.9.2", PI_WORDS), ("1.3.0", WITH_A_DOOR), ("pi 2.0.0", WITH_A_DOOR), ("nonsense", WITH_A_DOOR), ("", WITH_A_DOOR)] {
        stage::executable(&dir.join("pi"), format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo '{says}'; exit 0; fi\nexit 1\n"));
        let (_guard, handle, _terminal, view) = starting(cx, "pi");
        cx.update_window(handle, |_, window, cx| {
            drawn(window, cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(), Some(words), "a pi that says {says:?}");
    }
    // An agent whose card has no row is not asked at all: a Claude Code that is on the path says nothing about versions.
    stage::executable(&dir.join("claude"), "#!/bin/sh\necho '0.0.1'\n");
    let (_guard, handle, _terminal, view) = starting(cx, "Claude Code");
    cx.update_window(handle, |_, window, cx| {
        drawn(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(), Some(WITH_A_DOOR));
    crate::catalogue::search_in_tests(None);
}
