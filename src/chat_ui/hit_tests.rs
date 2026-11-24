//! The hit areas of a Thread (T12 of the audit of 2026-10-18): every control that the window names for the scripts is at least
//! `controls::HIT` points wide and high, in the box that the pointer finds it in, or stands on the list of what is not pressed with the
//! pointer, with the reason. A thumb or a trackpad finds 24 points, and no less; what is drawn may be smaller than that. The one place that stands
//! at 20 is the line under the field, whose chips are as high as it is (`controls::under_hit` excuses exactly that). No agent runs: the program of the pane is told by hand.

use super::window_tests::{chat_window, frames_with_card};
use super::*;
use crate::chat::Event;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

/// The boxes of a Thread that are named for the scripts and are not a control to press, or are pressed by the box round them: each
/// with the reason. A name that ends in `*` stands for all that begin so.
pub(super) const NOT_PRESSED: &[(&str, &str)] = &[
    ("chat-footer-*", "the mark of a row's foot: it has no height, only a place"),
    ("chat-where-*", "the computer, the folder and the branch inside the chain (chat-where, 20 high), which takes the press, and the line over the field that says the folder is on another branch: words to read"),
    ("chat-input", "the line of text inside the field, a box as wide as the room the controls leave it and one line high: the card round it (chat-field, 40 high as one row, 72 and more stacked) takes the press and gives the keyboard to it"),
    ("chat-model-name", "the words inside the chip of the model (chat-model-picker, 24 high), which takes the press"),
    ("chat-said-*", "the words of an answer: text to read and to select, not a control"),
    ("chat-note-*", "a line of the window's own words: text to read"),
    ("chat-ended-line", "the line that says the session ended: text to read"),
    ("msg-time-*", "the time of a message, as words"),
    ("history-tick-*", "a tick of 6 to 19 x 2 inside the strip's frame (history-rail, 28 wide): the frame takes the press and goes to the nearest of them"),
    ("history-rail-active", "the tick that is read, the same box as one of the ticks above"),
    // Mended with the Stop that lost its word: it is the round button of Send (24 across) with a square in it, and the pill's two words are gone.
    ("chat-stop-mark", "the square inside the Stop button (chat-stop, 24 across), which takes the press"),
    ("chat-stopping-mark", "the square inside the Stop button while it is Stopping: the button takes a press and ignores it"),
    // Mended with the circles of the field's row (his A964e; since his A1028 the discs of Send, Stop and the microphone are the `+`'s, and since the composer's new numbers they are the 24 of their click box, which they fill): the disc that is seen is the box that is clicked, and it takes the press.
    ("chat-send-circle", "the disc of the Send button that is seen, in its click box (chat-send, 24 across), which takes the press"),
    ("chat-stop-circle", "the disc of the Stop button that is seen, in its click box (chat-stop, 24 across), which takes the press"),
    ("chat-voice-circle", "the disc of the microphone that stands in Send's place while nothing is written, in its click box (chat-voice, 24 across), which takes the press"),
    ("chat-edge-time", "the time inside the working pill (chat-edge): text to read"),
    ("chat-retry-line", "the sentence inside the working pill (chat-edge) while omp waits to ask the provider again: text to read, with a tooltip"),
    ("chat-live-*", "the quiet line under the last row of a Thread at work, its verb and its words: text to read, nothing in it is pressed"),
    ("chat-error-after-*", "how long the turn ran, in quiet words after the sentence of its failure (`after 3m 12s`, b2035): text to read, the line round it has the buttons"),
    ("chat-error-says-*", "the sentence of a failure on the line of its turn, where the card over the field does not say it (b3988): text to read"),
    ("work-still-*", "a mark that tells work, as one dot that stands still (`work_motion::dots`: the pill's, a tab's, a head's), 12 across: a picture to look at, and what it stands in takes the press"),
    ("work-turning-*", "a mark that tells work, as the grid of dots that turns (`work_motion::dots`), the box of the dot that stands still: a picture to look at"),
    ("chat-head-*", "the mark and name of the agent over its turn (`chat-head-ROW-AGENT`, 20 high): words to read, so that a script can tell who said a turn"),
    // Added with the lines that wait being taken by hand (build316 item 7, b2065): the sign is a drawing, the whole line (`queue-line-N`) is what the hand takes.
    ("chat-queue-grip-*", "the sign at the head of a line that waits (the arrow, and the grip in its place while the pointer is on the line), 16 across: a picture of what the line is, and the whole line takes the drag"),
    // Added with the axes of the one row (his A1037g): the first chip of the strip names its dot and its words, so that a test reads where they stand over the `+` and the words of the field.
    ("chat-foot-first-*", "the dot and the words inside the first chip of the strip over the field (chat-foot-chip-*, 24 high), which takes the press"),
];

/// A press and a let-go at a point of the window.
fn click_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

/// The window is drawn again, so that what it knows is where things are now, and the controls under 24 points are written down under the
/// name of the state; `wanted` are the names (or the beginnings of names) that this state must have drawn, so that a state that was
/// not reached is not taken for one that passed.
fn look(window: &mut Window, cx: &mut App, state: &str, wanted: &[&str], misses: &mut String) {
    window.render_frame(cx);
    crate::probe::forget();
    window.render_frame(cx);
    let all = crate::probe::all();
    for name in wanted {
        assert!(all.lines().any(|line| line.starts_with(name)), "{state}: {name} is not drawn in:\n{all}");
    }
    for line in crate::controls::under_hit(NOT_PRESSED) {
        misses.push_str(&format!("{state}: {line}\n"));
    }
}

#[gpui_kit::test]
fn every_named_control_of_a_thread_is_24_points_each_way_to_hit_or_is_not_one_to_press(cx: &mut TestAppContext) {
    let long = format!("it failed: Connection reset by peer [request_id: req_019abcdef01] {}", "detail ".repeat(40));
    let said = vec![
        Event::User { text: "show me the code".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Here it is:\n\n```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n".into(), fresh: true },
        Event::Done { how: chat::How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "deploy to staging".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Done { how: chat::How::Failed, words: long, secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let mut misses = String::new();

        // A turn that failed with a request id, and an answer with a block of code over it: the card of the failure has its "more" (b3988: the line of the turn does not say it
        // while the card stands) and its buttons; the block has its copy.
        look(window, cx, "a failed turn", &["chat-retry", "chat-error-copy-request-id", "chat-error-card-more-", "chat-code-copy-"], &mut misses);

        // A turn that was stopped offers to say it again.
        let stopped = [
            Event::User { text: "stop me".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Done { how: chat::How::Stopped, words: "cancelled".into(), secs: 1 },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&stopped, cx));
        view.update(cx, |view, cx| view.sync(cx));
        look(window, cx, "a stopped turn", &["chat-retry"], &mut misses);

        // A turn that runs while two messages wait: each waiting message is a line over the field with its two buttons.
        let running = [
            Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Working { doing: Some("Inspecting".into()), secs: 3 },
            Event::User { text: "First queued".into(), queued: true, files: Vec::new() },
            Event::User { text: "Second queued".into(), queued: true, files: Vec::new() },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&running, cx));
        view.update(cx, |view, cx| view.sync(cx));
        // The lines that wait are the card of the chip `Queue` over the field (build125): the chip is a control to press, and its card is opened first.
        look(window, cx, "the chip of the messages that wait", &["chat-foot-chip-queue"], &mut misses);
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        look(window, cx, "messages that wait", &["queue-send-now-0", "queue-more-0", "queue-more-1"], &mut misses);

        // The three-dot button opens the list of what can be done with the message: its rows are the rows of a menu.
        window.render_frame(cx);
        let (x, y) = crate::probe::centre("queue-more-0").expect("the three dots of the first message are drawn");
        click_at(window, cx, x, y);
        window.render_frame(cx);
        look(window, cx, "the list of a waiting message", &["queue-edit-0", "queue-down-0", "queue-remove-0"], &mut misses);

        // A press on Stop: the same button with its square under the name of Stopping, which is no more a thing to press than the first.
        view.update(cx, |view, cx| view.press_stop(cx));
        look(window, cx, "a stop that is on its way", &["chat-stopping-mark"], &mut misses);

        assert!(
            misses.is_empty(),
            "controls of a Thread that are under {} points a side, in the box that the pointer finds them in (`controls::hit_box` pads one, a row of a menu is `MENU_ROW` high):\n{misses}",
            crate::controls::HIT
        );
    })
    .unwrap();
}
