//! The whole answer in one breath with the end of the turn, written the way a model writes: headings, lists, a quote, a table, a long link, a code block
//! (`chat_newline_gui.sh`, step 1: the reader sends the first message of a Thread and watches an answer that is taller than the pane come in at once).

use super::*;

/// The kinds of block of the stand-in's long answer, as one chunk: the list is cut into a row for each block of it, and the rows below the first screen are still
/// to be measured when the turn is over.
fn markdown_answer() -> String {
    let mut text = String::new();
    text.push_str("# Heading one\n\nA paragraph with **bold**, *italic*, ~~struck~~ and `inline code`, and a [link](https://example.com).\n\n");
    text.push_str("## Heading two\n\n### Heading three\n\n#### Heading four\n\n");
    text.push_str("- first item\n  - nested item\n    - nested twice, with `code` and a longer line of words that has to wrap in a narrow pane\n- second item\n\n");
    text.push_str("1. one\n2. two\n   1. two and one\n   2. two and two\n3. three\n\n");
    text.push_str("- [x] a task that is done\n- [ ] a task that is not\n\n");
    text.push_str("> A quote that is said by someone, and goes on for long enough to wrap in a narrow pane.\n> > A quote inside it.\n\n");
    text.push_str("| name | a much longer heading than the others | third column | fourth column | fifth column |\n|---|---|---|---|---|\n");
    text.push_str("| one | 2 | three three three | 4 | five five five five |\n| uno | dos | tres tres tres tres | cuatro | cinco |\n\n");
    text.push_str("Inline code that is long: `cargo test --locked --release --features offscreen chat_ui::tests::some_test_with_a_long_name_that_does_not_fit`\n\n");
    text.push_str("A long URL: https://example.com/docs/a/very/long/path/that/keeps/going/and/going/and/going/and/going/index.html?query=with&many=parameters\n\n");
    text.push_str("A very long unbroken word: ");
    text.push_str(&"Supercalifragilisticexpialidocious".repeat(4));
    text.push_str("\n\n```rust\nfn main() {\n    println!(\"a line of code that is long enough that it has to scroll along instead of wrapping in a pane this narrow\");\n}\n```\n\n");
    text.push_str("---\n\nThe end.\n");
    text
}

/// One heard step of a turn: what the agent's side says, and how many frames the window draws after it.
type Step = (&'static [&'static str], usize);

fn event_of(word: &str, words: &str, answer: &str) -> Event {
    match word {
        "user" => Event::User { text: words.into(), queued: false, files: Vec::new() },
        "started" => Event::Started,
        "said" => Event::Said { text: answer.into(), fresh: true },
        _ => Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    }
}

/// The message sent from the end of a Thread of `turns` turns and answered with `answer` in the order of `steps`, once the time of reading has gone by: the window, and the
/// item of the message.
fn turn_after(cx: &mut TestAppContext, turns: usize, answer: &str, steps: &[Step]) -> (Seen, usize) {
    let seen = window_at(cx, 1302.0, 746.0, turns);
    let words = "mdfull";
    let message = seen.items(cx);
    cx.update_window(seen.handle, |_, window, cx| {
        seen.view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
            view.empty = false;
            view.send(window, cx);
        });
    })
    .unwrap();
    for (heard, frames) in steps {
        let events: Vec<Event> = heard.iter().map(|word| event_of(word, words, answer)).collect();
        seen.hears(&events, cx);
        seen.frames(cx, *frames);
    }
    cx.run_until_parked();
    seen.moment_passes(1500, cx);
    (seen, message)
}

/// What is wrong with the end of a tall answer that the reader watched come, if anything: the facts of the window when the reader is not at its end.
fn not_at_the_end(seen: &Seen, cx: &mut TestAppContext) -> Option<String> {
    let pill = crate::probe::all().contains("chat-latest");
    let wrong = seen.holds(cx) || !seen.follows(cx) || pill;
    wrong.then(|| format!("holds {}, follows {}, room {:?}, below {:?}, why {:?}, pill {pill}", seen.holds(cx), seen.follows(cx), seen.room(), seen.below(cx), seen.why(cx)))
}

/// The pane of the scripted window of the e2e script: 1302 by 746 points. The stand-in answers at once, so the answer and the end of the turn may be heard before the
/// window has drawn a frame of the page, between its frames, or after them: in every order the reader who watched the turn from the end is left at its end.
#[gpui_kit::test]
fn a_markdown_answer_that_ends_the_turn_in_one_breath_leaves_the_reader_of_a_first_thread_at_its_end(cx: &mut TestAppContext) {
    let orders: [(&str, Vec<Step>); 6] = [
        ("answer and end after one frame", vec![(&["user", "started"], 1), (&["said", "done"], 3)]),
        ("everything before the first frame", vec![(&["user", "started", "said", "done"], 4)]),
        ("answer with the message, the end after one frame", vec![(&["user", "started", "said"], 1), (&["done"], 3)]),
        ("answer and end after three frames", vec![(&["user", "started"], 3), (&["said"], 1), (&["done"], 3)]),
        ("answer after one frame, the end after one more", vec![(&["user", "started"], 1), (&["said"], 1), (&["done"], 3)]),
        ("answer after one frame, the end after four more", vec![(&["user", "started"], 1), (&["said"], 4), (&["done"], 3)]),
    ];
    let mut failures = Vec::new();
    for (wording, steps) in &orders {
        let (seen, _) = turn_after(cx, 0, &markdown_answer(), steps);
        if let Some(facts) = not_at_the_end(&seen, cx) {
            failures.push(format!("{wording}: {facts}"));
        }
    }
    assert!(failures.is_empty(), "the reader is not at the end of the answer: {failures:#?}");
}

/// The same in a Thread that is tall already, where the message is put to stand at the top of the list before the answer is heard: a page that no frame saw at work is the
/// one that held for good, with the end of the answer below the foot and the way back to the latest offered to a reader who was at the end.
#[gpui_kit::test]
fn a_markdown_answer_heard_before_the_first_frame_leaves_the_reader_of_a_long_thread_at_its_end(cx: &mut TestAppContext) {
    let (seen, _) = turn_after(cx, 16, &markdown_answer(), &[(&["user", "started", "said", "done"], 4)]);
    let facts = not_at_the_end(&seen, cx);
    assert!(facts.is_none(), "the reader sent the message from the end and the turn was over before a frame was drawn: {facts:?}");
}

/// An answer that fits under the message, heard whole before the first frame, is what it always was: the message stands at the top and the room that the answer did not use
/// is the page's, so the sent message still goes up as the owner asked.
#[gpui_kit::test]
fn a_short_answer_heard_before_the_first_frame_keeps_the_message_at_the_top(cx: &mut TestAppContext) {
    let (seen, message) = turn_after(cx, 16, "Done: nothing to change.", &[(&["user", "started", "said", "done"], 4)]);
    let line = line_of(&seen, message, cx);
    assert!((line - BLOCK_GAP).abs() <= 1.0, "the message stands a gap under the top of the list: {line}");
    assert!(seen.holds(cx) && !seen.follows(cx), "the page keeps its room under the short answer (holds {}, follows {}, why {:?})", seen.holds(cx), seen.follows(cx), seen.why(cx));
}
