//! What the words that fill the field cost, in the work of this thread (the clock of a machine under load is no measure): the paste of 64 KiB, of four times as much and of sixteen times as much (the most that ⇧⌘V puts in
//! the field is a megabyte), and then one letter typed at the end of them, each with the frame that comes after it. What is looked at is the RATIO between the least and the most, not seconds: sixteen times the words may
//! cost sixteen times the work and a good deal more for noise, and it must not cost the square of that. The three shapes are the ones that a layout of lines has most trouble with: as many lines as the field takes as
//! words, one line of words that can be broken, and one line with no place at which it can be broken.

use super::*;
use crate::chat_ui::paste_chip::too_big_for_the_field;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// The sizes that are measured: 1x, 4x and 16x.
const SIZES: [usize; 3] = [64 << 10, 256 << 10, 1 << 20];

/// How many times more than the cost at the least size the cost at the most size may be: sixteen times the words are sixteen times the work, and a square of that is two hundred and fifty-six, so that six times
/// the proportion is where noise ends and a growth that is more than the words' own begins. A cost under the floor is a cost of the floor: the clock of a thread is not read to the millisecond.
const MOST_TIMES: u32 = 96;
const FLOOR: Duration = Duration::from_millis(8);

/// One line of the first shape: a megabyte of lines this long are under the ten thousand lines that ⇧⌘V puts in the field (`too_big_for_the_field`), where more lines than that are a file under a chip and no words.
const LINE: &str = "the quick brown fox jumps over the lazy dog, the quick brown fox jumps over the lazy dog, the quick brown fox jumps\n";

/// The three shapes, each `bytes` long.
fn shapes(bytes: usize) -> [(&'static str, String); 3] {
    let lines = LINE.repeat(bytes / LINE.len() + 1);
    let words = "the quick brown fox jumps over the lazy dog ".repeat(bytes / 44 + 1);
    [
        ("many lines", lines[..bytes].to_string()),
        ("one line of words", words[..bytes].to_string()),
        ("one line with no place to break it", "x".repeat(bytes)),
    ]
}

/// What a paste of `text` as words costs, with the frame after it, and what one letter after it costs with its frame.
fn costs(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) -> (Duration, Duration) {
    assert!(!too_big_for_the_field(text), "{} bytes are more than the field takes as words: a file under a chip, and nothing to measure", text.len());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("", window, cx)));
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
    })
    .unwrap();
    let started = thread_cpu_time();
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-shift-v", cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let pasted = thread_cpu_time().saturating_sub(started);
    assert!(cx.update(|cx| view.read(cx).draft(cx)) == text, "the words are all in the field");
    let started = thread_cpu_time();
    cx.update_window(handle, |_, window, cx| {
        window.press("x", cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    (pasted, thread_cpu_time().saturating_sub(started))
}

#[gpui_kit::test]
fn sixteen_times_the_words_cost_the_field_and_its_next_frame_nowhere_near_the_square_of_that(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("composer-hostile-size");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    for shape in 0..3 {
        let mut seen: Vec<(Duration, Duration)> = Vec::new();
        let mut name = "";
        for bytes in SIZES {
            let (this, text) = shapes(bytes).into_iter().nth(shape).expect("a shape");
            name = this;
            let now = costs(cx, handle, &view, &text);
            eprintln!("{name}: {} KiB: a paste and its frame {:?}, one letter and its frame {:?}", bytes >> 10, now.0, now.1);
            seen.push(now);
        }
        let (least, most) = (seen[0], seen[seen.len() - 1]);
        for (what, small, big) in [("a paste", least.0, most.0), ("a letter after it", least.1, most.1)] {
            assert!(
                big <= small.max(FLOOR) * MOST_TIMES,
                "{name}: {what} costs {big:?} at {} KiB and {small:?} at {} KiB: more than {MOST_TIMES} times as much for sixteen times the words",
                SIZES[SIZES.len() - 1] >> 10,
                SIZES[0] >> 10
            );
        }
    }
}
