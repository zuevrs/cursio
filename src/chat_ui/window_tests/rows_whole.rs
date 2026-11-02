//! Rows come whole (`build120_thread_calm`, t3; his form `thread_calm`, Q4 B, its first half): a row and a block of code come into view whole in the
//! frame they come, with no 100 ms fade of the row and no 8 pt rise of a block of code or a diagram. Only what he said, the end of a turn and what
//! the agent asks come up from a little below over `Tempo::ARRIVE`, as they did. The words of an answer are not touched here (`reveal/` paces them,
//! and the fade of the words is the pack `build123_thread_word_fade`).
//!
//! What a script knows a thing by is drawn with an opacity and a place that the window gives it (`probe::drawn_of`): the place includes where the list
//! has the row, so a rise is read as how far that place changes between the frame in which the thing comes and the frame after its move is over, and a
//! block of code against the row that holds it. The row at the END of a list that follows it goes in by the glide (`glide`, t4) whatever its kind, which is
//! a move of the whole row and not a fade of it: so a row is read here for its fade when it is not the end of the list (two things told in one frame).

use super::thought_line::{a_second, at_rest, message, tell};
use super::*;
use crate::chat::How;
use crate::widgets;

/// How clear the thing that a script knows by `name` was drawn in the last frame, and how far down its place was.
fn coming(name: &str) -> (f32, f32) {
    let (_, _, _, _, opacity, _, down) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} was drawn in this frame: {:?}", boxes_drawn().keys().collect::<Vec<_>>()));
    (opacity, down)
}

#[gpui_kit::test]
fn the_rows_of_the_agent_come_whole_in_the_frame_in_which_they_come(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![message("go"), Event::Started]);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        assert!(widgets::moves(), "motion is wanted in this run: a row that fades would be seen to");
        // Two things come in one frame, so the first of them is not the end of the list (that one is the glide's): it is read for a fade.
        let steps = [
            (vec![Event::Said { text: "I looked at it.".into(), fresh: true }, Event::Said { text: "Then this.".into(), fresh: true }], "chat-said-1", "an answer"),
            (vec![Event::Thought { text: "**Looking**\n\nat the loader.".into() }, Event::Said { text: "And last this.".into(), fresh: true }], "chat-thought-3", "a thought"),
            (vec![Event::Said { text: "One more.".into(), fresh: true }, Event::Said { text: "And the last of all.".into(), fresh: true }], "chat-said-5", "a second answer"),
        ];
        for (events, name, what) in steps {
            tell(window, cx, &terminal, &view, events);
            assert_eq!(coming(name).0, 1.0, "{what} is not faded in the very first frame in which it comes");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_block_of_code_comes_whole_into_an_answer_that_is_being_written(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![message("go"), Event::Started]);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        // The turn is at work and this is its last item: the answer is being written, as when a block used to rise.
        tell(window, cx, &terminal, &view, vec![Event::Said { text: "```rust\nfn main() {}\n```\n".into(), fresh: true }]);
        let names: Vec<String> = boxes_drawn().keys().filter(|name| name.starts_with("chat-code-") && !["copy", "more", "less"].iter().any(|word| name.starts_with(&format!("chat-code-{word}-")))).cloned().collect();
        assert!(!names.is_empty(), "the block is drawn in this frame: {:?}", boxes_drawn().keys().collect::<Vec<_>>());
        // How far under the row that holds it the block stands: the row goes in by the glide, the block has no rise of its own.
        let under_its_row = |name: &str| coming(name).1 - coming("chat-said-1").1;
        let first: Vec<(String, f32, f32)> = names.iter().map(|name| (name.clone(), coming(name).0, under_its_row(name))).collect();
        a_second(window, cx);
        for (name, opacity, under) in first {
            assert_eq!(opacity, 1.0, "{name} is not faded in the frame in which it comes");
            assert!((under - under_its_row(&name)).abs() < 0.5, "{name} comes whole, with no rise of 8 points of its own: it stood {under} under its row, and stands {} after", under_its_row(&name));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_he_said_and_the_end_of_a_turn_still_rise_and_are_in_place_when_the_move_is_over(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![message("go"), Event::Started, Event::Said { text: "Done.".into(), fresh: true }]);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        // The items are his message (0), the answer (1), the end of the turn (2) and then his next message (3).
        for (events, name, what) in [
            (vec![Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], "chat-footer-2", "the end of the turn"),
            (vec![message("and again"), Event::Started], "msg-row-3", "his message"),
        ] {
            tell(window, cx, &terminal, &view, events);
            let (opacity, down) = coming(name);
            a_second(window, cx);
            let (settled, in_place) = coming(name);
            assert!(opacity < 1.0 && down - in_place > 4.0, "{what} comes up from a little below, as it did: {opacity} clear, {} points under its place", down - in_place);
            assert_eq!(settled, 1.0, "{what} is clear when the move is over");
            a_second(window, cx);
            assert_eq!(coming(name), (1.0, in_place), "{what} is in its place when the move is over, and stays");
        }
    })
    .unwrap();
}

#[test]
fn only_the_end_of_a_turn_what_he_said_and_what_the_agent_asks_rise_and_nothing_else_fades() {
    use crate::chat_ui::rows::rises;
    let item = |kind: &str| match kind {
        "user" => Item::User { text: "go".into(), queued: false, files: Vec::new() },
        "said" => Item::Said("words".into()),
        "thought" => Item::Thought("hmm".into()),
        "footer" => Item::Footer { how: How::Fine, words: "done".into(), secs: 1 },
        "note" => Item::Note { text: "a note".into(), bad: false },
        _ => unreachable!("{kind}"),
    };
    for (kind, rise) in [("user", true), ("footer", true), ("said", false), ("thought", false), ("note", false)] {
        assert_eq!(rises(&item(kind)), rise, "{kind}");
    }
}
