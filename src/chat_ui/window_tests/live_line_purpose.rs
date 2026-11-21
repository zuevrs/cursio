//! The live line says what a command is FOR, in the agent's words, while a long command runs (b2311), the words that Cursor's line has for the same moment (his A965b). Where the row
//! of the command is in sight it says those words itself (`Ran <purpose>`, his A1038a, pinned in `command_card`) and the line is quiet there (`Facts::carried`), so it is only where no
//! row of the command is in sight that the line speaks them; the last test below says that the row takes the place of the command line and adds nothing else. The data of the words is
//! in `tests/live_line_described.rs`.

use super::follow_and_line::began;
use super::thought_line::{Drawn, at_rest, ended, message, tell};
use super::*;
use crate::chat::Event;
use crate::widgets;
use std::time::Duration;

const LONG: &str = "find . -name '*.rs' -not -path './target/*' | xargs wc -l | tail -1";

/// The boxes of a frame drawn `ms` of the clock after the last, with nothing left in them from an earlier frame.
fn at(window: &mut Window, cx: &mut App, ms: u64) -> Drawn {
    widgets::advance_clock(Duration::from_millis(ms));
    frames_of(window, cx)
}

/// The name that says what the line says, if there is a line.
fn says(boxes: &Drawn) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-says-"))
}

/// The names that begin with `prefix`, for a failure to say what stood.
fn named(boxes: &Drawn, prefix: &str) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

/// A second and a half of frames, so that the words that a change waits for (`HOLD`) are taken and the old verb has gone out. MENDED to the new fact of b2491 (his A987a, Cursor's
/// `minHoldMs`): the words that stand stay 1200 ms, then the next roll in over 300, where it was a second of frames for a hold of 300.
fn settled(window: &mut Window, cx: &mut App) -> Drawn {
    let mut last = frames_of(window, cx);
    for _ in 0..15 {
        last = at(window, cx, 100);
    }
    last
}

fn purpose(id: &str, words: &str) -> Event {
    Event::Assigned { id: id.into(), text: words.into() }
}

/// A turn whose agent read a file and now runs `command`, with what it said it is for where `words` has it. Two calls make a run of their own, which the Thread shows as one shut line:
/// no row of the command is in sight, so this is where the line speaks of it.
fn a_run_that_ends_in(command: &str, words: Option<&str>) -> Vec<Event> {
    let mut told = vec![message("count the lines"), Event::Started, began("a", "Read src/a.rs", "read"), ended("a", "Read src/a.rs"), began("b", command, "execute")];
    told.extend(words.map(|words| purpose("b", words)));
    told
}

#[gpui_kit::test]
fn a_long_command_that_has_no_row_in_sight_is_said_by_the_agents_words_and_not_by_its_command_line(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = grouped_window(cx, true, a_run_that_ends_in(LONG, Some("Count the lines of the Rust files")));
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let shut = at(window, cx, 0);
        assert!(shut.contains_key("chat-fold-1"), "the two calls are one shut line: {:?}", named(&shut, "chat-"));
        assert_eq!(says(&shut), Some("running-count-the-lines-of-the-rust-files"), "{:?}", named(&shut, "chat-live"));
        assert!(!shut.contains_key("chat-edge"), "the line says it and the pill does not (A933a)");
        // The command ends: no call is at work for the line to say the words of (the call keeps them for its row), and the line says what the turn knows between its calls.
        tell(window, cx, &terminal, &view, vec![ended("b", LONG)]);
        let gap = settled(window, cx);
        assert_eq!(says(&gap), Some("planning-next-moves"), "{:?}", named(&gap, "chat-live"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_long_command_that_the_agent_said_nothing_of_is_said_by_its_command_line_as_it_always_was(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = grouped_window(cx, true, a_run_that_ends_in(LONG, None));
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let shut = at(window, cx, 0);
        let line = says(&shut).unwrap_or_else(|| panic!("the line speaks: {:?}", named(&shut, "chat-")));
        assert!(line.starts_with("running-find-"), "the command line: {line}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_short_command_that_says_what_it_does_is_said_by_its_command_line_whatever_the_agent_said_it_is_for(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = grouped_window(cx, true, a_run_that_ends_in("cargo build", Some("Build the binary the e2e run needs")));
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let shut = at(window, cx, 0);
        assert_eq!(says(&shut), Some("running-cargo-build"), "{:?}", named(&shut, "chat-live"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_of_a_command_that_is_told_what_it_is_for_says_those_words_in_the_place_of_its_command_line_and_adds_nothing_else(cx: &mut TestAppContext) {
    // MENDED to his A1038a: the row said the command line and nothing of the words, and was drawn as it was with them; it says the agent's words in the place of the command line now,
    // so its words differ in width, and it opens to the card that holds the command, so it has the chevron that a row with a card has: those are the two things that differ. His word of
    // 2026-11-17 (A948c) stands: the row of a command has no dim line of what it is for, no seconds with a Stop and no end line of a program left running, and it is one line high as it was.
    let told = vec![message("count the lines"), Event::Started, began("b1", LONG, "execute")];
    let (_guard, handle, terminal, _view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        let before: Vec<(f32, Drawn)> = [300.0, 700.0].into_iter().map(|width| (width, drawn_at(window, cx, width).into_iter().collect())).collect();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[purpose("b1", "Count the lines of the Rust files")], cx);
            cx.notify();
        });
        let kept = terminal.read(cx).chat().and_then(|log| log.items.iter().find_map(|item| match item {
            crate::chat::Item::Tool(tool) if tool.id == "b1" => tool.purpose.clone(),
            _ => None,
        }));
        assert_eq!(kept.as_deref(), Some("Count the lines of the Rust files"), "the window was told");
        for (width, without) in before {
            let with: Drawn = drawn_at(window, cx, width).into_iter().collect();
            assert!(with.contains_key("chat-line-chevron-1") && !without.contains_key("chat-line-chevron-1"), "at {width}: the row opens to its card once it has the words: {:?}", named(&with, "chat-line"));
            let others: Vec<_> = with.keys().filter(|name| name.as_str() != "chat-line-chevron-1").collect();
            assert_eq!(others, without.keys().collect::<Vec<_>>(), "at {width}: nothing else is drawn with the words");
            for (name, put) in &with {
                let Some(was) = without.get(name) else { continue };
                assert!((put.1 - was.1).abs() < 0.5 && (put.3 - was.3).abs() < 0.5, "at {width}: {name} stands at the height where it stood, for the row is as many lines as it was: {put:?} and {was:?}");
            }
            for extra in ["chat-command-", "chat-stop-command", "chat-run-ended", "chat-live"] {
                assert!(named(&with, extra).is_empty(), "at {width}: nothing named {extra}* is drawn: {:?}", named(&with, "chat-"));
            }
            assert!(with.keys().any(|name| name.starts_with("chat-tool-")), "at {width}: the row of the command is drawn: {:?}", named(&with, "chat-"));
        }
    })
    .unwrap();
}