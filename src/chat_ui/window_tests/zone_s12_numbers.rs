//! The rows of the Thread at the numbers that Cursor's own code sets (the zone of the rows), read from what the window drew: the corner of the box of what a person said, the room
//! under a list, and the line, the box and the pitch of the rows of work (a tool, a thought and the line of a batch). The numbers themselves are `tests/zone_s12_numbers.rs`.

use super::block_pairs::{pair, pairs, said_in, same};
use super::follow_and_line::began;
use super::thought_line::{THIRTY_WORDS, at_rest, ended, message};
use super::thread_dump::{WIDTHS, dump, open};
use super::*;
use crate::chat::How;
use crate::widgets;
use std::time::Duration;

/// What every quad that was painted exactly where `card` is has for its smallest and its largest corner, in points: the fill of the box, and the wash that the pointer brings,
/// which is as big as it is.
fn corners_at(window: &Window, card: (f32, f32, f32, f32)) -> Vec<(f32, f32)> {
    let scale = window.scale_factor();
    let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
    // The box of the dump is in whole points (each edge rounded), so its width can be a point off the quad's own.
    let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
    window
        .painted_quads()
        .into_iter()
        .filter_map(|quad| {
            let bounds = quad.bounds;
            let at = (points(bounds.origin.x), points(bounds.origin.y), points(bounds.size.width), points(bounds.size.height));
            let there = near(at.0, card.0) && near(at.1, card.1) && near(at.2, card.2) && near(at.3, card.3);
            there.then(|| {
                let radii = quad.corner_radii;
                let all = [radii.top_left, radii.top_right, radii.bottom_left, radii.bottom_right].map(points);
                (all.into_iter().fold(f32::MAX, f32::min), all.into_iter().fold(0.0, f32::max))
            })
        })
        .collect()
}

#[gpui_kit::test]
fn the_box_of_what_a_person_said_is_drawn_with_a_corner_of_twelve_on_all_four_corners_at_two_widths(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let said = vec![message("what does it do?"), Event::Started, Event::Said { text: "It reads the file.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 3 }];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    for width in [900.0f32, 480.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(700.0)));
            window.bounds_changed(cx);
            for _ in 0..3 {
                window.render_frame(cx);
                widgets::advance_clock(Duration::from_millis(250));
            }
            let card = frames_of(window, cx).get("msg-box-0").copied().expect("the box of what was said is drawn");
            let corners = corners_at(window, card);
            assert!(!corners.is_empty(), "something is painted where the box is at {width}: {card:?}");
            for (least, most) in corners {
                assert!((least - 12.0).abs() <= 0.1 && (most - 12.0).abs() <= 0.1, "the corner of the box is 12 on all four corners at {width}: {least} to {most}, {card:?}");
            }
        })
        .unwrap();
    }
}

/// A list between two paragraphs, and two paragraphs after it.
const STEPS: &str = "The steps:\n\n- read the loader\n- change the parser\n\nThen run the tests.\n\nAnd tell me what broke.";

#[gpui_kit::test]
fn the_paragraph_after_a_list_of_a_short_answer_stands_eighteen_under_it_at_every_width(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // An answer that is one row of the list: the list under its paragraph, and the one block of the two paragraphs after it.
    let (_guard, handle, _terminal, view) = open(cx, &said_in("zone_list_after", STEPS));
    for width in WIDTHS {
        let drawn = dump(cx, handle, &view, width);
        same(&pairs(&drawn), &[pair("prose", "list", 8.0), pair("list", "prose", 18.0)], &format!("the short answer at {width}"));
    }
}

#[gpui_kit::test]
fn the_paragraph_after_a_list_of_a_long_answer_stands_eighteen_under_it_and_a_paragraph_under_a_paragraph_stays_sixteen(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // The same blocks five times over are an answer cut into a row for each block: the two paragraphs after a list are two rows.
    let text = [STEPS; 5].join("\n\n");
    let (_guard, handle, _terminal, view) = open(cx, &said_in("zone_list_after_cut", &text));
    let mut want = Vec::new();
    for copy in 0..5 {
        if copy > 0 {
            want.push(pair("prose", "prose", 16.0));
        }
        want.extend([pair("prose", "list", 8.0), pair("list", "prose", 18.0), pair("prose", "prose", 16.0)]);
    }
    for width in WIDTHS {
        let drawn = dump(cx, handle, &view, width);
        assert!(drawn.blocks_of(1).len() > code_blocks::SPLIT_BLOCKS, "{width}: the answer is long enough to be cut into rows");
        same(&pairs(&drawn), &want, &format!("the long answer at {width}"));
    }
}

#[gpui_kit::test]
fn the_rows_of_a_tool_stand_on_a_line_of_twenty_four_in_a_box_of_twenty_six_and_are_twenty_eight_apart(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let mut said = vec![message("look at the loader"), Event::Started];
    for n in 1..=3 {
        let title = format!("Read src/file{n}.rs");
        said.extend([began(&format!("r{n}"), &title, "read"), ended(&format!("r{n}"), &title)]);
    }
    said.extend([Event::Said { text: "That is all.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    for width in [900.0f32, 480.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(900.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                view.folds.insert(1, true);
                cx.notify();
            });
            for _ in 0..3 {
                window.render_frame(cx);
            }
            widgets::advance_clock(Duration::from_millis(600));
            for _ in 0..3 {
                window.render_frame(cx);
            }
            let boxes = frames_of(window, cx);
            let at = |name: String| boxes.get(&name).copied().unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", boxes.keys().collect::<Vec<_>>()));
            for ix in 1..=3 {
                let (row, verb) = (at(format!("chat-tool-{ix}")), at(format!("chat-verb-{ix}")));
                assert!((row.3 - 26.0).abs() <= 0.5, "the box that is pressed is 26 high at {width}: {row:?}");
                assert!((verb.3 - 24.0).abs() <= 0.5, "the words stand on a line of 24 at {width}: {verb:?}");
            }
            let (first, second, third) = (at("chat-tool-1".into()), at("chat-tool-2".into()), at("chat-tool-3".into()));
            assert!((second.1 - first.1 - 28.0).abs() <= 1.0 && (third.1 - second.1 - 28.0).abs() <= 1.0, "the rows keep their pitch of 28 at {width}: {first:?} {second:?} {third:?}");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_thought_row_is_set_on_a_line_of_twenty_four_in_the_box_of_a_row(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![message("think about it"), Event::Started, Event::Thought { text: THIRTY_WORDS.into() }]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = at_rest(window, cx);
        let (row, label) = (boxes["chat-thought-1"], boxes["chat-thinking-label-1"]);
        assert!((row.3 - 26.0).abs() <= 0.5, "the thought's box is the box of a row: {row:?}");
        assert!((label.3 - 24.0).abs() <= 0.5, "its words stand on a line of 24: {label:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_of_a_batch_is_set_on_a_line_of_twenty_four_in_the_box_of_a_row(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // Two reads after a thought are the one line of a batch while the turn is at work.
    let mut said = vec![message("read the loader"), Event::Started, Event::Thought { text: THIRTY_WORDS.into() }];
    for n in 1..=2 {
        let title = format!("Read src/file{n}.rs");
        said.extend([began(&format!("c{n}"), &title, "read"), ended(&format!("c{n}"), &title)]);
    }
    let (_guard, handle, _terminal, _view) = grouped_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = at_rest(window, cx);
        let (line, verb) = (boxes["chat-fold-1"], boxes["chat-runverb-1"]);
        assert!((line.3 - 26.0).abs() <= 0.5, "the line of the batch is the box of a row: {line:?}");
        assert!((verb.3 - 24.0).abs() <= 0.5, "its words stand on a line of 24: {verb:?}");
    })
    .unwrap();
}
