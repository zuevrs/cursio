//! The card that sticks to the top of the Thread is at most two lines high, whatever the message holds (`b562`, `b624`, `fix159` t1 and t1b). Mended to the new fact (it was four lines, and
//! the card was a chip of a size of its own): the card is the box of a message in the flow and shows `PINNED_LINES` of it, with a `more` for the rest. The card cuts the words at its lines
//! before it lays them out (`user_box::pinned`), because gpui's `line_clamp(n)` counts only the lines that a WRAP made inside each line that a `\n` ends
//! (`text_system.rs`, `shape_text`: `wrapped_lines += layout.wrap_boundaries.len()`), never the `\n` lines themselves: a prompt of forty short lines has no
//! wrap at all, so nothing was cut and the card was forty lines, 760 points, over the whole Thread (the pictures `golden_chat_message_rest-*` of 2026-11-01).
//! The test platform draws no picture, so the height is read from the box that the card was laid out in (`chat-sticky-prompt`). Each message that a person
//! can send is tried both ways: the turn is over, and the message was sent while a turn runs (the case of his screenshot, A542).

use super::cursor::STICKY_FOOT;
use super::user_box::{PINNED_LINES, PINNED_OPEN_ROOM};
use super::*;

/// The window of the usual size: shorter than the answer, so that the message is above what is in sight at the end of the Thread.
const WINDOW: (f32, f32) = (860.0, 520.0);

/// How high the card is for a message of `lines` short lines: the lines that it shows (`PINNED_LINES` at the most), the room over them that a message in the flow has, and under them the room of
/// that message, or the foot that holds `more` where there are lines that are not shown.
fn height_of(lines: usize) -> f32 {
    S2 + lines.min(PINNED_LINES) as f32 * PROSE_LINE_DRAWN + if lines > PINNED_LINES { STICKY_FOOT } else { S2 }
}

/// The most that the card can be high: its lines and the room over them and under them (the arrow at the corner is the height of a line, which it lies over).
const MOST: f32 = S2 + PINNED_LINES as f32 * PROSE_LINE_DRAWN + STICKY_FOOT;

/// One turn: the message, and an answer long enough that the message is above what is in sight at the end of the Thread. The turn is over, or it
/// is still working (the agent has begun and has said part of its answer), which is when the card comes up for a person.
fn turn(prompt: &str, files: Vec<String>, running: bool) -> Vec<Event> {
    let mut said = vec![Event::User { text: prompt.into(), queued: false, files }];
    if running {
        said.push(Event::Started);
        said.push(Event::Working { doing: None, secs: 0 });
    }
    said.push(Event::Said { text: format!("Answer\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(24)), fresh: true });
    if !running {
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The box of the card, `(left, top, width, height)`, once the Thread has settled; none when nothing sticks.
fn card_in(cx: &mut TestAppContext, width: f32, said: Vec<Event>) -> Option<(f32, f32, f32, f32)> {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(WINDOW.1)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        frames_of(window, cx).get("chat-sticky-prompt").copied()
    })
    .unwrap()
}

/// The card of `prompt` is there and is at most `PINNED_LINES` lines high, when the turn is over and when it is still working, in a wide window and in a narrow one.
fn the_card_holds_to_its_lines(cx: &mut TestAppContext, what: &str, prompt: &str, files: &[&str]) {
    for width in [WINDOW.0, 410.0] {
        for running in [false, true] {
            let files = files.iter().map(|file| file.to_string()).collect();
            let card = card_in(cx, width, turn(prompt, files, running)).unwrap_or_else(|| panic!("{what}: the prompt sticks over the long answer ({width} wide, working: {running})"));
            assert!(card.3 <= MOST + 0.5, "{what} ({width} wide, working: {running}): the card is at most {MOST} high, got {card:?}");
            assert!(card.3 >= height_of(1) - 1.0, "{what} ({width} wide, working: {running}): and it is not an empty strip, got {card:?}");
        }
    }
}

#[gpui_kit::test]
fn a_prompt_of_forty_short_lines_sticks_as_a_card_of_two_lines(cx: &mut TestAppContext) {
    let card = card_in(cx, WINDOW.0, turn(&a_message_of_lines(40), Vec::new(), false)).expect("the prompt sticks over the long answer");
    assert!(card.3 <= MOST + 0.5, "forty lines that no wrap makes longer are cut at {PINNED_LINES} of {PROSE_LINE_DRAWN} points: the card is at most {MOST} high, got {card:?}");
    assert!(card.3 >= MOST - 1.0, "and it is as high as its two lines, as there is more under them: got {card:?}");
}

#[gpui_kit::test]
fn a_prompt_of_one_two_four_and_five_lines_is_as_high_as_its_lines_up_to_two(cx: &mut TestAppContext) {
    for lines in [1, 2, 4, 5] {
        let card = card_in(cx, WINDOW.0, turn(&a_message_of_lines(lines), Vec::new(), false)).expect("the prompt sticks over the long answer");
        assert!((card.3 - height_of(lines)).abs() <= 1.0, "{lines} lines show {} of them: got {card:?}, wanted {}", lines.min(PINNED_LINES), height_of(lines));
    }
}

// ---- t1b (b624): his screenshot, a big message pinned at the top and the card almost the whole screen: every shape of a big message, both ways ----

#[gpui_kit::test]
fn one_line_of_three_thousand_letters_with_no_space_is_a_card_of_two_lines(cx: &mut TestAppContext) {
    the_card_holds_to_its_lines(cx, "3,000 letters in one word", &"x".repeat(3000), &[]);
}

#[gpui_kit::test]
fn eight_paragraphs_of_prose_are_a_card_of_two_lines(cx: &mut TestAppContext) {
    let paragraph = "This paragraph goes on for a while, as a person writes who explains a thing at some length, and it wraps in a card that is as narrow as this one is.";
    the_card_holds_to_its_lines(cx, "eight paragraphs of prose", &[paragraph; 8].join("\n\n"), &[]);
}

#[gpui_kit::test]
fn a_fenced_block_of_forty_lines_is_a_card_of_two_lines(cx: &mut TestAppContext) {
    let code = (1..=40).map(|at| format!("    let value_{at} = compute({at});")).collect::<Vec<_>>().join("\n");
    the_card_holds_to_its_lines(cx, "a fenced block of forty lines", &format!("Please fix this:\n```rust\nfn main() {{\n{code}\n}}\n```"), &[]);
}

#[gpui_kit::test]
fn words_with_only_newlines_between_them_are_a_card_of_two_lines(cx: &mut TestAppContext) {
    the_card_holds_to_its_lines(cx, "only newlines between words", &"word\n".repeat(200), &[]);
}

#[gpui_kit::test]
fn five_lines_with_a_very_long_second_one_are_a_card_of_two_lines(cx: &mut TestAppContext) {
    let second = "a very long second line that goes on and on and on ".repeat(60);
    the_card_holds_to_its_lines(cx, "five lines, the second very long", &format!("first\n{second}\nthird\nfourth\nfifth"), &[]);
}

#[gpui_kit::test]
fn three_attachments_and_no_words_are_a_card_of_one_line(cx: &mut TestAppContext) {
    the_card_holds_to_its_lines(cx, "three attachments, no words", "", &["/tmp/notes.txt", "/tmp/plan.txt", "/tmp/list.txt"]);
}

// ---- what the card is NOT: the message itself, whole, for Copy, for the arrow and for the field ----

#[gpui_kit::test]
fn the_card_cuts_what_it_shows_and_not_the_message_that_copy_and_the_arrow_take(cx: &mut TestAppContext) {
    let message = a_message_of_lines(40);
    let (_guard, handle, terminal, view) = chat_window(cx, true, turn(&message, Vec::new(), false));
    // What each `RestartFrom` kept: the arrow of the card takes the conversation back to before his message, which is its first item.
    let restarts: std::rc::Rc<std::cell::RefCell<Vec<usize>>> = Default::default();
    let recorded = restarts.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::RestartFrom { keep, .. } = event {
                recorded.borrow_mut().push(*keep);
            }
        })
        .detach();
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(WINDOW.0), px(WINDOW.1)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        assert!(frames_of(window, cx).contains_key("chat-sticky-prompt"), "the prompt sticks over the long answer");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 3, "the card is a view of the list and cuts nothing of it");

        view.update(cx, |view, cx| view.copy_message(0, cx));
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()), Some(message.clone()), "Copy gives the message whole, forty lines, not the two that the card shows");

        click_named(window, cx, "chat-sticky-revert");
        assert_eq!(view.read(cx).draft(cx), message, "the arrow of the card puts his words, all forty lines of them, back in the field");
    })
    .unwrap();
    assert_eq!(restarts.borrow().as_slice(), &[0], "and takes the conversation back to before his message, none of it kept");
}

// ---- `more`: the rest of the words, opened in the card, and a press that is its own ----

/// The box of the card after the Thread has drawn a few frames.
fn card_now(window: &mut Window, cx: &mut App) -> Option<(f32, f32, f32, f32)> {
    for _ in 0..3 {
        window.render_frame(cx);
    }
    frames_of(window, cx).get("chat-sticky-prompt").copied()
}

#[gpui_kit::test]
fn more_opens_the_rest_of_the_words_in_the_card_and_shuts_it_again_and_goes_nowhere(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turn(&a_message_of_lines(12), Vec::new(), false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(WINDOW.0), px(WINDOW.1)));
        window.bounds_changed(cx);
        let shut = card_now(window, cx).expect("the prompt sticks over the long answer");
        assert!(frames_of(window, cx).contains_key("chat-sticky-more"), "twelve lines have a rest that `more` opens");
        click_named(window, cx, "chat-sticky-more");
        // A press on `more` is its own: the card is still there, so the list was not taken to the message (which would have put the message in sight and the card away).
        let open = card_now(window, cx).expect("the card stays where `more` was pressed");
        assert!(open.3 > shut.3 + PROSE_LINE_DRAWN, "open, the card holds more than its two lines: shut {shut:?}, open {open:?}");
        assert!(open.3 <= S2 + PINNED_OPEN_ROOM * PROSE_LINE_DRAWN + STICKY_FOOT + 0.5, "and no more than its open room: {open:?}");
        click_named(window, cx, "chat-sticky-more");
        let again = card_now(window, cx).expect("the card stays when it is shut again");
        assert!((again.3 - shut.3).abs() <= 1.0, "shut again, it is as high as it was: shut {shut:?}, again {again:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_fits_its_two_lines_has_no_more(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turn(&a_message_of_lines(2), Vec::new(), false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(WINDOW.0), px(WINDOW.1)));
        window.bounds_changed(cx);
        assert!(card_now(window, cx).is_some(), "the prompt sticks over the long answer");
        assert!(!frames_of(window, cx).contains_key("chat-sticky-more"), "two lines are whole in the card, and there is no rest to open");
    })
    .unwrap();
}
