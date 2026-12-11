//! The line under `Starting` for an agent that never answers (`cards::Starting`): once it has said nothing for a while ONE more quiet line stands
//! under the first, in the words of the agent's card (an old pi's, OpenCode's) or the ones that are true of every agent; before the wait there
//! is none, and it goes with the agent's first word. The wait is what the agent's card calls a typical start (omp 45 s, the others 20 s: fix209) and
//! is counted on the clock of `widgets::advance_clock`, as in the other tests of what waits; no agent runs (what the program says is told by hand).

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::live_line::START_AFTER;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// What an old pi's card says, and OpenCode's: the facts that the live checks of 2026-10-22 found, as the person reads them.
#[cfg(unix)]
const PI_WORDS: &str = "This pi may be too old to start. Replace it: npm uninstall -g @mariozechner/pi-coding-agent, then npm install -g @earendil-works/pi-coding-agent.";
// Mended to the new fact (b4751): the note names the command that sets a provider up, which is the card's own line to sign in with (`opencode auth login`), where it said only `in its Terminal`.
const OPENCODE_WORDS: &str = "OpenCode says nothing until a provider is set up. Set one up in its Terminal with opencode auth login.";
/// What every other agent's line says: with the way to its Terminal where it has one, and without it where it has none.
const WITH_A_DOOR: &str = "It has not answered yet. Its Terminal may show why.";
const WITHOUT_ONE: &str = "It has not answered yet.";

/// Whether the run takes pictures that are the same every time: then nothing is drawn because time went by, and the line never comes.
pub(super) fn steady() -> bool {
    widgets::deterministic_clock()
}

/// The window at 900 by 700, drawn until it settles, and the boxes of what is named in it.
pub(super) fn drawn(window: &mut Window, cx: &mut App) -> Boxes {
    window.resize(gpui_kit::size(px(900.0), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// The window after the line of the start has come: it comes `live_line::START_AFTER` after the start began (fix478, his A998d: six seconds; build240, his A709: two; it came 300
/// ms after the first frame, build81 b3), so this draws a first frame, lets that time of the motion clock go by and returns the frame in which the
/// line is there. The count and the wait for the silent line are of the start (`Starting::already`), and the start began at the first frame here.
pub(super) fn drawn_with_the_line(window: &mut Window, cx: &mut App) -> Boxes {
    let first = drawn(window, cx);
    assert!(steady() || !first.contains_key("chat-starting"), "the first frame of a start has no line yet: {:?}", first.keys().collect::<Vec<_>>());
    widgets::advance_clock(START_AFTER);
    drawn(window, cx)
}

/// A window over the Thread of `who`, asked for and not up: a `Reset`, and a `Hello` that is not ready.
pub(super) fn starting(cx: &mut TestAppContext, who: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    slash_window(cx, vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None }])
}

/// The box of what is drawn under `name`.
pub(super) fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", boxes.keys().collect::<Vec<_>>()))
}

pub(super) fn bottom(one: (f32, f32, f32, f32)) -> f32 {
    one.1 + one.3
}

#[gpui_kit::test]
fn an_agent_that_has_said_nothing_for_a_while_gets_one_more_line_in_the_words_of_its_card(cx: &mut TestAppContext) {
    // The words of the card are the card's own: a quirk of the agent, which no `if` on its name stands in for. No other card knows why
    // its agent would be silent.
    for &vendor in crate::testkit::vendors::all() {
        let spec = vendor.spec();
        let note = spec.acp_quirks.silent_start_note();
        // Mended to the new fact (fix164, A3): pi's words are no longer the quirk of its card, which said them for every pi; they are a row of its
        // `known_bad`, with the window of versions that they hold for, and are drawn only for a pi that is in it (the last test of this file).
        match spec.display_name {
            "OpenCode" => {
                assert_eq!(note, Some(OPENCODE_WORDS));
                assert!(OPENCODE_WORDS.contains(spec.sign_in), "the words name the command that the card signs in with: {}", spec.sign_in);
            }
            other => assert_eq!(note, None, "{other}: it is not known why this agent would be silent"),
        }
    }
    // Which agent says what: the card's words for pi and OpenCode, the general ones for the rest (the Terminal named where the agent has one).
    let _dsh = crate::testkit::vendors::dsh::TestHome::new("silent-start");
    // The wait is counted from the start on the motion clock (`start_age`), and this test says how far that goes: pinned, only `advance_clock` moves it. On the clock of the
    // wall a window that took a second to draw in a loaded gate was a second into the wait that the test thought it was not yet in (b1501).
    let _clock = widgets::step_clock_in_test();
    // Mended to the new fact (fix209, item 3): the wait is what the card calls a typical start, so omp's line comes at 45 s and not at 20 like the others'.
    for (who, words, wait) in [
        ("pi", WITH_A_DOOR, 20),
        ("OpenCode", OPENCODE_WORDS, 20),
        ("Claude Code", WITH_A_DOOR, 20),
        ("Codex", WITH_A_DOOR, 20),
        ("Cursor Agent", WITH_A_DOOR, 20),
        ("omp", WITH_A_DOOR, 45),
        ("Grok", WITH_A_DOOR, 20),
        ("dsh", WITHOUT_ONE, 60),
        ("A program of its own", WITHOUT_ONE, 20),
    ] {
        let (_guard, handle, _terminal, view) = starting(cx, who);
        // Its words are known from the start of the wait, and are the ones that are drawn at the end of it.
        assert_eq!(cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(), Some(words), "{who}");
        // Mended to the new fact (b5659): dsh's card names a long first start now, as Hermes Agent's does, so the line under its count says so from the first second of the count (b5701; `chat_ui::cards::long_start_tests` holds those words and the
        // frames of that line) and the slot that the silent line has is taken by it at first. The words of its silence are read above, and are drawn after the minute that its card says.
        if crate::vendors::acp_vendor(&[], who, false).is_some_and(|card| card.initialize_within_secs.is_some()) {
            continue;
        }
        cx.update_window(handle, |_, window, cx| {
            let first = drawn_with_the_line(window, cx);
            let (field, line) = (at(&first, "chat-field"), at(&first, "chat-starting"));
            assert!(!first.contains_key("chat-starting-silent"), "{who}: nothing more is said at first: {:?}", first.keys().collect::<Vec<_>>());
            // Mended by build240: the wait is counted from the start, which began `START_AFTER` before the line came (it was counted from the line).
            widgets::advance_clock(Duration::from_secs(wait - 1) - START_AFTER);
            assert!(!drawn(window, cx).contains_key("chat-starting-silent"), "{who}: nor before the wait of {wait} s is over");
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
fn the_wait_is_what_the_agents_card_says_unless_a_script_shortens_it() {
    use crate::chat_ui::cards::silent_after_of;
    // Mended to the new fact (fix209, item 3): the wait of the cards is 20 s, and omp's own card says 45; a script's number still wins over both.
    let (twenty, forty_five) = (Duration::from_secs(20), Duration::from_secs(45));
    assert_eq!(silent_after_of(None, twenty), twenty);
    assert_eq!(silent_after_of(None, forty_five), forty_five);
    assert_eq!(silent_after_of(Some("1500"), forty_five), Duration::from_millis(1500));
    assert_eq!(silent_after_of(Some(" 800 "), twenty), Duration::from_millis(800));
    for odd in ["", "soon", "-5", "1.5"] {
        assert_eq!(silent_after_of(Some(odd), forty_five), forty_five, "{odd:?}: not a number of milliseconds, so the wait of the card is");
    }
    // What the cards say: omp 45 s, and Hermes Agent 45 s too (mended to the new fact: its `initialize` took 5 to 12 s and a session 5 to 13 s where it was timed, so a start of 25 s is a
    // normal one and the default of 20 s would tell it as silent), all the others the default of 20 s. Mended to the new fact (b5659): dsh's first start in a new home answered `initialize` after 60.7 s
    // (the second after 2.1 s), so its card says 60 and its silence is told after the minute that a first start takes.
    for &vendor in crate::testkit::vendors::all() {
        let spec = vendor.spec();
        let want = match spec.display_name {
            "omp" | "Hermes Agent" => 45,
            "dsh" => 60,
            _ => 20,
        };
        assert_eq!(spec.typical_start_secs, want, "{}: the seconds that its start may take before its silence is told", spec.display_name);
    }
    assert_eq!(crate::vendors::DEFAULT_TYPICAL_START_SECS, 20);
}

#[gpui_kit::test]
fn the_line_goes_with_the_agents_first_word(cx: &mut TestAppContext) {
    // The first frame of a start has no line, and the wait is over after a time that the test states: on the motion clock, which only this test moves (b1501).
    let _clock = widgets::step_clock_in_test();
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
    // The motion clock is pinned before the start begins, so that the wait is the time the test states and not a loaded gate's second more (b1501).
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, _view) = starting(cx, "pi");
    cx.update_window(handle, |_, window, cx| {
        drawn_with_the_line(window, cx);
        widgets::advance_clock(Duration::from_secs(21));
        assert!(drawn(window, cx).contains_key("chat-starting-silent"));
        // The agent comes up and its Thread is begun again: a new start is a new wait, with no line at its first frame (and, since build240, none
        // for the two seconds that every start waits before its line comes).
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
    let home = crate::testkit::vendors::dsh::TestHome::new("silent-start-screen");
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

/// The window over the start of `who` with motion off and a count of the frames that the view is told to draw, drawn until the line is there and
/// the one timer of the spinner (a 24th of a second, from the moment when the window was made with motion still on) is out. `body` gets the count
/// and `step`, which lets a time go by as it does in a run: the executor's clock (the timers) and the motion clock (the line's own) move together
/// and the window is drawn as it is when it has been told.
fn watched_start(cx: &mut TestAppContext, events: Vec<Event>, body: impl FnOnce(&mut TestAppContext, &Rc<Cell<usize>>, &mut dyn FnMut(&mut TestAppContext, Duration))) {
    // The count of the start is told on the motion clock from the moment the terminal of the Thread is made, so the clock is pinned before it is (b1501): `step` is the
    // only thing that moves it. On the clock of the wall a window that takes a second to draw in a loaded gate was a second more into the start than the test had stepped,
    // and the count, and the frames that it asks for, came a second early.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, events);
    // Mended to the new fact (b3406, `widgets::quiet`): the spinner of a window that asked for less motion is a pulse that asks for its frames by a timer of its own, twelve a second,
    // and each of them is a look of the view, so the count below was of the pulse and no longer of the frames that the line asks for. The window is drawn as a picture that is kept still
    // (`widgets::still`), where the mark is plain and asks for nothing, and what is counted is the line's own again (`widgets::quiet_tests` pins the pulse's own rate).
    widgets::still(|| without_motion(cx, |cx| {
        let looks = Rc::new(Cell::new(0usize));
        let seen = looks.clone();
        let _watch = cx.update(|cx| cx.observe(&view, move |_, _| seen.set(seen.get() + 1)));
        cx.update_window(handle, |_, window, cx| {
            // Mended by build81 b3 and again by build240 and fix478: the line of the start is built six seconds after the start began, and the look is asked for by
            // the line, so the frame in which the line comes is drawn first.
            drawn_with_the_line(window, cx);
        })
        .unwrap();
        cx.run_until_parked();
        // The window was made, and drawn, while motion was still on: the spinner's one timer is out and tells the view once, and the line is drawn
        // again as it is where motion is off (a dot, which asks for nothing). Let that happen before the count.
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        let mut step = |cx: &mut TestAppContext, by: Duration| {
            cx.executor().advance_clock(by);
            cx.run_until_parked();
            widgets::advance_clock(by);
            cx.update_window(handle, |_, window, cx| {
                for _ in 0..2 {
                    window.render_frame(cx);
                }
            })
            .unwrap();
        };
        body(cx, &looks, &mut step);
    }));
}

#[gpui_kit::test]
fn the_window_is_asked_for_a_frame_when_the_count_of_a_start_changes_and_not_between(cx: &mut TestAppContext) {
    // Where motion is off nothing else draws while a start goes on, so the line looks for itself at the moments when it is different: when its count
    // begins (6 s), at each second after it, and at the end of the wait. Mended to the new fact (fix209, item 3): before the count the window was
    // "left alone" for the whole wait, and a line that says `Starting omp... 14s` has to be drawn again for each second that it says.
    if steady() {
        return;
    }
    watched_start(cx, vec![Event::Reset, Event::Hello { who: "pi".into(), cwd: "/w".into(), ready: false, session: None }], |cx, looks, step| {
        let before = looks.get();
        // Mended by build240 and again by fix478 (his A998d): the count is of the start and the line comes at `START_AFTER`, six seconds into it, where the count
        // begins too, so the line is drawn with its `6s` from its first frame (`watched_start` leaves the clock there) and the first change of the count is the `7s`.
        // Mended to the new fact (the beat of `time_keeping`, which counts a start from its fifth second for the wait's own second line): the line looks for itself at each second of its count, and the
        // beat looks too, a little before it (it began when the start was five seconds old, the line's count begins at six), so each second is two looks and none between.
        step(cx, Duration::from_millis(800));
        assert_eq!(looks.get(), before, "the window is left alone until the count changes");
        step(cx, Duration::from_millis(300));
        assert_eq!(looks.get(), before + 2, "and is asked for two looks when it does, 7 s into the start: the beat's and the line's");
        for second in 8..=19 {
            step(cx, Duration::from_secs(1));
            assert_eq!(looks.get(), before + 2 + 2 * (second - 7), "two looks for the count of each second, as it is {second} s into the start");
        }
        step(cx, Duration::from_secs(1));
        assert_eq!(looks.get(), before + 2 + 2 * 13, "and the end of the wait asks for no look of its own: the count's are the two");
    });
}

#[gpui_kit::test]
fn while_the_adapter_is_put_on_this_computer_the_window_asks_for_no_frame_of_its_own(cx: &mut TestAppContext) {
    // The first install of an adapter has its own count, told by the server (`Event::Preparing`, a frame for each of its events), so the card counts nothing of
    // its own. Mended to the new fact (r191, the merge of fix209 item 3 and b865): fix209 wrote this test while the card still looked once, a little after the wait,
    // also during the install; b865 made the install not silent at all (its time is not counted against the agent and its wait for a word begins when the install
    // is over), so the window is left alone for the whole of it and the end of the wait asks for nothing.
    if steady() {
        return;
    }
    let events = vec![
        Event::Reset,
        Event::Hello { who: "pi".into(), cwd: "/w".into(), ready: false, session: None },
        Event::Preparing { who: "pi".into(), secs: 0 },
    ];
    watched_start(cx, events, |cx, looks, step| {
        let before = looks.get();
        step(cx, Duration::from_secs(19));
        assert_eq!(looks.get(), before, "the window is left alone while the wait goes on");
        step(cx, Duration::from_secs(2));
        assert_eq!(looks.get(), before, "and when the wait is over: the install is not silent (b865), the count is the server's");
        step(cx, Duration::from_secs(30));
        assert_eq!(looks.get(), before, "and for no more");
    });
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pi_whose_version_is_in_the_window_of_its_card_gets_the_words_of_the_row_and_one_that_is_not_gets_the_general_ones(cx: &mut TestAppContext) {
    // The program is a stand-in in a folder of the test's own: `catalogue::known_bad_in` reads nothing else in a test, so no real pi is ever started.
    use crate::testkit::{scratch::Scratch, stage};
    let scratch = Scratch::new("silent-known-bad");
    let dir = scratch.create().to_path_buf();
    crate::testkit::catalogue::search_in_tests(Some(vec![dir.clone()]));
    for (says, words) in [("0.73.1", PI_WORDS), ("pi 0.9.2", PI_WORDS), ("1.3.0", WITH_A_DOOR), ("pi 2.0.0", WITH_A_DOOR), ("nonsense", WITH_A_DOOR), ("", WITH_A_DOOR)] {
        let pi = stage::executable(&dir.join("pi"), format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo '{says}'; exit 0; fi\nexit 1\n"));
        // The window reads the version with the patience of a list (`VERSION_WITHIN`), and the system looks at a program that was never run the first time it is: that look
        // is paid here, in the time of the test, and not in the patience of the read (`stage::first_run`).
        stage::first_run(&pi);
        let (_guard, handle, _terminal, view) = starting(cx, "pi");
        cx.update_window(handle, |_, window, cx| {
            drawn(window, cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(), Some(words), "a pi that says {says:?}");
    }
    // An agent whose card has no row is not asked at all: a Claude Code that is on the path says nothing about versions.
    stage::first_run(&stage::executable(&dir.join("claude"), "#!/bin/sh\necho '0.0.1'\n"));
    let (_guard, handle, _terminal, view) = starting(cx, "Claude Code");
    cx.update_window(handle, |_, window, cx| {
        drawn(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(), Some(WITH_A_DOOR));
    crate::testkit::catalogue::search_in_tests(None);
}
