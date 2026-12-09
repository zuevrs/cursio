//! What the Thread shows while an agent is slow to say it is ready (`fix204` t3, b865): one table of the states a start passes against the seconds
//! that go by, read from what the window draws with the clock of `widgets::advance_clock` (nothing here waits, and no agent runs).
//!
//! ```text
//!                        1 s          8 s          19 s         21 s                   60 s / 3 min
//! installing (npx, 1st)  nothing      its line     its line     its line               its line (the seconds go on), and NO silent line
//! started, `initialize`  nothing      Starting X   Starting X   Starting X + silent    the same
//!   or `session/new`     (to the window the two are one row: the Thread is not ready)
//! ready                  nothing of either line, at any time (build240, his A709, and fix478, his A998d: the first six seconds of a start are quiet for the first two rows too:
//!                        `live_line::START_AFTER`, and the seconds of the table are counted from the start)
//! failed (Over)          nothing of either line, at any time (the band of the end says it)
//! ```
//!
//! The table is of a card that keeps the six quiet seconds; a card that names a long first start (dsh, Hermes Agent: `cards::LONG_COUNT_FROM`) has its line and its count from the first second, and its own test below.
//!
//! The row that was wrong: while the agent's adapter was being put on this computer for the first time, the second line (`It has not answered yet. Its
//! Terminal may show why.`) came 20 s into the install, under a first line that said, with the seconds, what Cursio itself was doing: a slow start read as
//! a silent agent, and the install's own seconds counted against the agent. The silent wait now begins when the install is over and the agent is started.
//! What the engine does at 30 s and at 2 min is pinned by `acp::tests::turns::an_agent_that_never_answers_is_not_waited_for_for_ever` and
//! `acp::tests::sessions::an_agent_that_never_opens_the_session_is_given_up_on_and_one_that_goes_on_saying_things_is_not`; what a launcher is given
//! to answer in is `catalogue_launcher_tests`.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::cards::LONG_COUNT_FROM;
use crate::chat_ui::live_line::START_AFTER;
use std::time::Duration;

/// Whether the run takes pictures that are the same every time: then nothing is drawn because time went by, and the second line never comes.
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

/// The window after the line of the start has come (`live_line::START_AFTER` after the start began: six seconds, fix478; two, build240; it was 300 ms).
fn drawn_with_the_line(window: &mut Window, cx: &mut App) -> Boxes {
    drawn(window, cx);
    widgets::advance_clock(START_AFTER);
    drawn(window, cx)
}

/// What the table says each state shows, at each of its times (in seconds): the first line, and the silent line under it.
const TIMES: [u64; 6] = [1, 8, 19, 21, 60, 180];

fn tell(cx: &mut App, terminal: &Entity<Terminal>, event: Event) {
    terminal.update(cx, |terminal, cx| terminal.hears(&[event], cx));
}

#[gpui_kit::test]
fn a_start_that_is_started_shows_nothing_for_six_seconds_then_its_line_and_the_silent_line_after_twenty(cx: &mut TestAppContext) {
    // Mended by build240 (his A709): the table's seconds are counted from the start, and the line comes at `START_AFTER` (it was there from the first
    // second; the silent line is of the start's age too, so it comes at 20 s and not 20 s after the line).
    let (_guard, handle, _terminal, view) =
        slash_window(cx, vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None }]);
    cx.update_window(handle, |_, window, cx| {
        drawn(window, cx);
        let mut gone = 0;
        for secs in TIMES {
            widgets::advance_clock(Duration::from_secs(secs - gone));
            gone = secs;
            let boxes = drawn(window, cx);
            let line = boxes.contains_key("chat-starting");
            assert_eq!(line, steady() || secs >= START_AFTER.as_secs(), "{secs} s: nothing for the first six seconds and the line of the start after: {:?}", boxes.keys().collect::<Vec<_>>());
            assert_eq!(view.read(cx).starting_describe(cx).as_deref(), Some("Starting Claude Code\u{2026}"), "{secs} s");
            let silent = boxes.contains_key("chat-starting-silent");
            assert_eq!(silent, !steady() && secs >= 21, "{secs} s: the silent line is under it from 20 s on, and in no picture that is the same every time");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_first_time_install_shows_its_own_line_with_the_seconds_and_never_the_silent_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![Event::Reset, Event::Preparing { who: "Claude Code".into(), secs: 0 }]);
    cx.update_window(handle, |_, window, cx| {
        drawn_with_the_line(window, cx);
        let mut gone = 0;
        for secs in TIMES {
            widgets::advance_clock(Duration::from_secs(secs - gone));
            gone = secs;
            tell(cx, &terminal, Event::Preparing { who: "Claude Code".into(), secs: secs as u32 });
            let boxes = drawn(window, cx);
            assert!(boxes.contains_key("chat-starting"), "{secs} s: the install's line is there: {:?}", boxes.keys().collect::<Vec<_>>());
            assert_eq!(
                view.read(cx).starting_describe(cx).as_deref(),
                Some(crate::adapters::preparing_line("Claude Code", secs as u32).as_str()),
                "{secs} s: it says the install, with the seconds that went by"
            );
            assert!(!boxes.contains_key("chat-starting-silent"), "{secs} s: the agent has not been started, so it is not silent: {:?}", boxes.keys().collect::<Vec<_>>());
        }
        // The install is over and the agent is started: its own wait begins there, and it is not over at once for the 3 minutes that went by.
        tell(cx, &terminal, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None });
        let started = drawn(window, cx);
        assert!(started.contains_key("chat-starting"), "{:?}", started.keys().collect::<Vec<_>>());
        assert!(!started.contains_key("chat-starting-silent"), "the wait for the agent's word begins when it is started, not when the install began");
        widgets::advance_clock(Duration::from_secs(19));
        assert!(!drawn(window, cx).contains_key("chat-starting-silent"), "19 s after the start: not yet");
        widgets::advance_clock(Duration::from_secs(2));
        assert_eq!(drawn(window, cx).contains_key("chat-starting-silent"), !steady(), "21 s after the start: the silent line, as for any start");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_agent_that_says_it_is_getting_itself_ready_is_told_why_under_its_line_where_its_card_knows_and_an_adapter_that_is_installed_is_not(cx: &mut TestAppContext) {
    // Hermes Agent says on its error output that it is syncing the dependencies of a data root that has none, which took minutes: its card knows why its start is long (`slow_start_reason`), so that is said under the
    // count. The first install of an adapter that Cursio makes has no card of that kind and has its line alone, as the table above says.
    for (who, reason) in [("Hermes Agent", true), ("Claude Code", false)] {
        let (_guard, handle, terminal, _view) = slash_window(cx, vec![Event::Reset, Event::Preparing { who: who.into(), secs: 0 }]);
        cx.update_window(handle, |_, window, cx| {
            drawn_with_the_line(window, cx);
            widgets::advance_clock(Duration::from_secs(30));
            tell(cx, &terminal, Event::Preparing { who: who.into(), secs: 30 });
            let boxes = drawn(window, cx);
            assert!(boxes.contains_key("chat-starting"), "{who}: the line of the wait is there: {:?}", boxes.keys().collect::<Vec<_>>());
            assert_eq!(boxes.contains_key("chat-starting-silent"), reason && !steady(), "{who}: the reason stands under it where the card has one: {:?}", boxes.keys().collect::<Vec<_>>());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_last_line_an_agent_printed_stands_under_the_line_of_its_first_time_install_as_under_the_count_of_any_start(cx: &mut TestAppContext) {
    // Hermes Agent syncs its dependencies for minutes and prints while it does (b5660): the line says it is getting itself ready, and what it printed last is the one sign that it goes on. Before this the
    // line was dropped in this state and kept for every other, so the person who most needed it did not have it. A start that is told nothing of what was printed has no such line.
    for who in ["Hermes Agent", "Claude Code"] {
        let (_guard, handle, terminal, _view) = slash_window(cx, vec![Event::Reset, Event::Preparing { who: who.into(), secs: 0 }]);
        cx.update_window(handle, |_, window, cx| {
            drawn_with_the_line(window, cx);
            widgets::advance_clock(Duration::from_secs(30));
            tell(cx, &terminal, Event::Preparing { who: who.into(), secs: 30 });
            let quiet = drawn(window, cx);
            assert!(!quiet.contains_key("chat-starting-printed"), "{who}: nothing was printed, so nothing is said of it: {:?}", quiet.keys().collect::<Vec<_>>());

            tell(cx, &terminal, Event::Printing { line: Some("Resolved 31 packages in 1.2s".into()) });
            let told = drawn(window, cx);
            let (first, printed) = (told["chat-starting"], told.get("chat-starting-printed"));
            assert_eq!(printed.is_some(), !steady(), "{who}: the line that the agent printed stands in the install's state too: {:?}", told.keys().collect::<Vec<_>>());
            if let Some(printed) = printed {
                assert!(printed.1 >= first.1 + first.3 - 0.5, "{who}: it stands under the first line, and under the reason where the card has one: {printed:?} {first:?}");
                if let Some(reason) = told.get("chat-starting-silent") {
                    assert!(printed.1 >= reason.1 + reason.3 - 0.5, "{who}: and under the reason: {printed:?} {reason:?}");
                }
            }

            // A line that came and was taken back (a blank one) is no line.
            tell(cx, &terminal, Event::Printing { line: None });
            assert!(!drawn(window, cx).contains_key("chat-starting-printed"), "{who}: a start that is told no line has none");
        })
        .unwrap();
    }
}

/// Mended to the new fact (b5701): the card of dsh names a long first start, so its line and its count come with the first second and no longer with the sixth (the quiet six seconds are every other card's
/// and `a_start_that_is_started_shows_nothing_for_six_seconds...` keeps them); the pin said `secs >= START_AFTER` for the line and for the card's words under it.
#[gpui_kit::test]
fn a_dsh_start_shows_its_count_and_the_minute_it_takes_from_the_first_second_and_an_answer_that_comes_late_takes_all_of_it_away(cx: &mut TestAppContext) {
    // dsh's first start in a new home answered after 60.7 s on a quiet Mac (2026-12-08). What a person sees: from the first second `Starting dsh... 1s` with the card's own words under it (a first
    // start takes about a minute), the same through the 30 s that every other program is given and through the minute, where the silent words join them, and no
    // sentence that says the start failed: that one is the engine's, after the card's 120 s (`acp::tests::slow_first_start`). The answer that comes after the silent words takes the whole card away with no restart.
    let _home = crate::testkit::vendors::dsh::TestHome::new("start-table-dsh");
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = slash_window(cx, vec![Event::Reset, Event::Hello { who: "dsh".into(), cwd: "/w".into(), ready: false, session: None }]);
    cx.update_window(handle, |_, window, cx| {
        drawn(window, cx);
        let mut gone = 0;
        for secs in [1u64, 8, 29, 31, 59, 61, 90] {
            widgets::advance_clock(Duration::from_secs(secs - gone));
            gone = secs;
            let boxes = drawn(window, cx);
            let line = boxes.contains_key("chat-starting");
            assert_eq!(line, steady() || secs >= LONG_COUNT_FROM.as_secs(), "{secs} s: the line of a long start from its first second: {:?}", boxes.keys().collect::<Vec<_>>());
            let said = view.read(cx).starting_describe(cx).unwrap_or_default();
            assert!(said.starts_with("Starting ") && said.contains("dsh"), "{secs} s: {said:?}");
            if !steady() {
                assert_eq!(boxes.contains_key("chat-starting-silent"), secs >= LONG_COUNT_FROM.as_secs(), "{secs} s: the card's words under the count from its first second, and none before it: {:?}", boxes.keys().collect::<Vec<_>>());
            }
        }
        tell(cx, &terminal, Event::Hello { who: "dsh".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
        let up = drawn(window, cx);
        assert!(!up.contains_key("chat-starting") && !up.contains_key("chat-starting-silent"), "90 s in, the answer came: {:?}", up.keys().collect::<Vec<_>>());
        assert_eq!(view.read(cx).starting_describe(cx), None, "the Thread is up and was not started again");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_agent_that_is_ready_and_a_start_that_failed_show_neither_line_at_any_time(cx: &mut TestAppContext) {
    for ready in [true, false] {
        let (_guard, handle, terminal, view) =
            slash_window(cx, vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None }]);
        cx.update_window(handle, |_, window, cx| {
            drawn_with_the_line(window, cx);
            widgets::advance_clock(Duration::from_secs(25));
            drawn(window, cx);
            if ready {
                tell(cx, &terminal, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
            } else {
                tell(cx, &terminal, Event::Note { text: "the agent said nothing for 2 minutes after it was asked for a session".into(), bad: true });
                tell(cx, &terminal, Event::Over);
            }
            let mut gone = 0;
            for secs in [1u64, 8, 21, 60, 180] {
                widgets::advance_clock(Duration::from_secs(secs - gone));
                gone = secs;
                let boxes = drawn(window, cx);
                assert!(
                    !boxes.contains_key("chat-starting") && !boxes.contains_key("chat-starting-silent"),
                    "ready {ready}, {secs} s: neither line stays once the start is over: {:?}",
                    boxes.keys().collect::<Vec<_>>()
                );
                assert_eq!(view.read(cx).silent_describe(cx), None, "ready {ready}, {secs} s: and nothing is said of its silence");
            }
        })
        .unwrap();
    }
}
