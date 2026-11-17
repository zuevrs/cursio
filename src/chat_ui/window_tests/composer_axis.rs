//! The model's chip is IN the card's row, and everything of the row stands on ONE axis (build305; the owner's A909 and, of the three ways drawn for it, his choice of C in A910).
//!
//! At every width from 300 to 1200 points the card at rest is the one row of 44: the `+`, the words, the model's chip (its mark, its name and how much it thinks), the mic and the
//! send. The foot line under the card is one quiet line of 24 with the access and where the Thread works at its left and the ring of the context at its right, and no model. The words
//! keep 160 points, and where they would not the chip says less (its mark and its level, then its mark alone): never the stacked card for one line of words and never the chip under the card. A
//! second line, a newline, a file, a quote or an offer makes the stacked card: the words over, and in its bottom row the `+` at the left and the model, the mic and the send at the right.
//!
//! Read by the boxes that the window names (no pictures: the scripted pictures are drawn by the golden check, elsewhere). His case is the first test: a pane of 640 points, the folder `~`,
//! `deepseek-official` at `Max`, `Supervised`, one line of words, and the card was the stacked 80 in design57 where it is the row of 44 now. The last two say that the axis is one:
//! the centres of the `+`, of the line of the words, of the model's chip, of the mic and of the send are the same line, within a quarter of a point, in the row and in the stacked card.

use super::composer_and_bar::{assert_the_bar, boxes_drawn, drawn_with};
use super::field_glide::settle;
use super::*;
use crate::chat_options::fixtures;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;
/// A control of the row with its box: what the gaps between the controls are read from.
type Named<'a> = (&'a str, (f32, f32, f32, f32));

/// What his shot shows: Claude Code at its usual mode (`Supervised`), in the folder `~`, with `deepseek-official` at `Max`.
pub(super) fn his_thread() -> Vec<Event> {
    let mut said = fixtures::claude_code();
    for option in said["configOptions"].as_array_mut().expect("Claude has options").iter_mut() {
        match option["id"].as_str() {
            Some("model") => {
                option["currentValue"] = "deepseek-official".into();
                option["options"].as_array_mut().expect("a list of models").push(serde_json::json!({"value": "deepseek-official", "name": "deepseek-official"}));
            }
            Some("effort") => option["currentValue"] = "max".into(),
            _ => {}
        }
    }
    vec![
        Event::Hello { who: "Claude Code".into(), cwd: "~".into(), ready: true, session: Some("s1".into()) },
        Event::Settings { items: fixtures::learned(&said) },
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The window `width` wide and 700 high, drawn until it settles (the bar is measured one frame after the card), and the boxes of what is named in it.
pub(super) fn drawn_in(window: &mut Window, cx: &mut App, width: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    settle(window, cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

fn middle(at: (f32, f32, f32, f32)) -> f32 {
    at.1 + at.3 / 2.0
}

/// The middle of the control `name` as it was laid out: `probe::all`, which the boxes are made from, prints whole points, and a quarter of a point cannot be read from that.
fn raw_middle(boxes: &Boxes, name: &str) -> f32 {
    crate::probe::centre(name).map_or_else(|| middle(boxes[name]), |(_, y)| y)
}

/// The window told where the folder stands (a branch of it), as every window does for its Threads (`workspace/forms.rs`): the Thread has the chain that says where it works, in the foot line.
pub(super) fn with_chain(cx: &mut TestAppContext, view: &Entity<ChatView>) {
    view.update(cx, |view, _| view.set_where_source(std::rc::Rc::new(|_: &gpui_kit::App| Some(crate::chat_ui::branch_chip::WhereNow { branch: Some("main".into()), worktree: false }))));
}

/// How the chip of the model is drawn, by what its boxes name: the whole chip has its name and its level, the middle form its level, and the shortest neither.
fn form_of(boxes: &Boxes) -> &'static str {
    match (boxes.contains_key("chat-model-name"), boxes.contains_key("chat-model-level")) {
        (true, _) => "whole",
        (false, true) => "level",
        (false, false) => "mark",
    }
}

#[gpui_kit::test]
fn his_case_one_line_of_words_in_a_pane_of_640_is_the_row_of_44_with_the_model_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    with_chain(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 640.0);
        let boxes = drawn_with(&view, "fix the failing build", window, cx);
        let field = boxes["chat-field"];
        assert!((field.3 - field::ONE_ROW).abs() <= 0.5, "the card is the row of {}, not {} high (design57 made it the stacked {}): {field:?}", field::ONE_ROW, field.3, field::height(field::REST_ROWS, 1, field::LINE));
        let at = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {boxes:?}"));
        let (plus, words, model, voice, send) = (at("chat-attach"), at("chat-input"), at("chat-setting-model"), at("chat-voice"), at("chat-send"));
        assert!(plus.0 + plus.2 <= words.0 + 0.5 && words.0 + words.2 <= model.0 + 0.5 && model.0 + model.2 <= voice.0 + 0.5 && voice.0 + voice.2 <= send.0 + 0.5, "in the order +, words, model, mic, send: {plus:?} {words:?} {model:?} {voice:?} {send:?}");
        assert!(model.1 >= field.1 && model.1 + model.3 <= field.1 + field.3 + 0.5, "the model's chip is in the card, not under it: {model:?} {field:?}");
        assert!(words.2 >= field::TEXT_LEAST - 0.5, "the words have their {} points, {} here: {words:?}", field::TEXT_LEAST, words.2);
        assert_eq!(form_of(&boxes), "whole", "640 points have room for the whole chip: its mark, its name and its level");
        assert!(boxes.contains_key("chat-model-name") && boxes.contains_key("chat-model-level"), "the name and the level are in the chip: {:?}", names_with(&boxes, "chat-model"));
        // The foot line is ONE line of 24 right under the card, with the access and where the Thread works at its left and no model in it.
        let foot = at("chat-foot-line");
        assert!((foot.3 - field::FOOT_ROW).abs() <= 0.5 && (foot.1 - (field.1 + field.3)).abs() <= 0.5, "one line of {} right under the card: {foot:?} {field:?}", field::FOOT_ROW);
        let access = at("chat-setting-mode");
        assert!(access.1 >= foot.1 - 0.5 && access.1 + access.3 <= foot.1 + foot.3 + 0.5, "the access is in the foot line: {access:?} {foot:?}");
        assert!(boxes.contains_key("chat-where-folder"), "where the Thread works is in the foot line: {:?}", names_with(&boxes, "chat-where"));
        assert!(!(model.1 >= foot.1 && model.1 < foot.1 + foot.3), "no model in the foot line: {model:?} {foot:?}");
        assert_the_bar(&boxes, "in his case");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_is_the_row_at_every_width_and_the_chip_says_less_before_the_words_do(cx: &mut TestAppContext) {
    // (pane width, the form of the chip that is expected at least as short as). The row is the same at 300 as at 900: the chip gives its name up before the words go under 160 points, its
    // level before the words go under the floor of the row, and the stacked card is never the answer to one line.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    with_chain(cx, &view);
    let mut forms = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        for width in [1200.0f32, 900.0, 640.0, 520.0, 420.0, 360.0, 300.0] {
            drawn_in(window, cx, width);
            let boxes = drawn_with(&view, "fix it", window, cx);
            let when = format!("at {width} points");
            let field = boxes["chat-field"];
            assert!((field.3 - field::ONE_ROW).abs() <= 0.5, "the card is the row of {} {when}, not {} high", field::ONE_ROW, field.3);
            let bar = assert_the_bar(&boxes, &when);
            let (words, model) = (boxes["chat-input"], boxes["chat-setting-model"]);
            assert!(words.2 >= field::TEXT_FLOOR - 0.5, "the words have {} points {when}, and the floor is {}", words.2, field::TEXT_FLOOR);
            assert!(model.1 >= field.1 && model.1 + model.3 <= field.1 + field.3 + 0.5, "the model's chip is in the card {when}: {model:?} {field:?}: {bar:?}");
            let form = form_of(&boxes);
            if words.2 < field::TEXT_LEAST - 0.5 {
                assert_eq!(form, "mark", "the words have {} points {when}: the chip is down to its mark: {model:?}", words.2);
            }
            forms.push((width, form, words.2));
        }
    })
    .unwrap();
    println!("the chip's form and the words' room by width: {forms:?}");
    let rank = |form: &str| match form {
        "whole" => 2,
        "level" => 1,
        _ => 0,
    };
    assert!(forms.windows(2).all(|pair| rank(pair[0].1) >= rank(pair[1].1)), "a narrower pane never has a fuller chip: {forms:?}");
    assert_eq!(forms.first().map(|f| f.1), Some("whole"), "the widest pane has the whole chip: {forms:?}");
}

#[gpui_kit::test]
fn a_second_line_makes_the_stacked_card_with_the_model_at_the_right_of_its_bottom_row_and_clearing_it_the_row_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 640.0, 420.0, 300.0] {
            drawn_in(window, cx, width);
            let at_rest = drawn_with(&view, "", window, cx);
            assert!((at_rest["chat-field"].3 - field::ONE_ROW).abs() <= 0.5, "the row at rest at {width}");
            let stacked = drawn_with(&view, "first line\nsecond line", window, cx);
            let when = format!("stacked at {width} points");
            let field = stacked["chat-field"];
            assert!(field.3 > field::ONE_ROW + 20.0, "two lines make the stacked card {when}: {field:?}");
            assert_the_bar(&stacked, &when);
            let (plus, words, model, voice, send) = (stacked["chat-attach"], stacked["chat-input"], stacked["chat-setting-model"], stacked["chat-voice"], stacked["chat-send"]);
            assert!(words.1 + words.3 <= plus.1 + 0.5, "the words are over the bottom row {when}: {words:?} {plus:?}");
            assert!(plus.0 + plus.2 <= model.0 + 0.5 && model.0 + model.2 <= voice.0 + 0.5 && voice.0 + voice.2 <= send.0 + 0.5, "the `+` at the left, then the model, the mic and the send at the right {when}: {plus:?} {model:?} {voice:?} {send:?}");
            assert!(model.1 >= field.1 + words.3 - 0.5 && model.1 + model.3 <= field.1 + field.3, "the model is in the card's bottom row {when}: {model:?} {field:?}");
            let foot = stacked["chat-foot-line"];
            assert!((foot.1 - (field.1 + field.3)).abs() <= 0.5 && (foot.3 - field::FOOT_ROW).abs() <= 0.5, "the foot line stays, right under the card {when}: {foot:?} {field:?}");
            // Clearing the words gives the row back.
            let again = drawn_with(&view, "", window, cx);
            assert!((again["chat-field"].3 - field::ONE_ROW).abs() <= 0.5, "the row again {when}: {:?}", again["chat-field"]);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_and_the_stacked_card_have_one_axis_for_the_plus_the_words_the_model_the_mic_and_the_send(cx: &mut TestAppContext) {
    // His measurement of shot02 (1.4375 px per point): the circles of the `+` and the send stood on y 984, the mic 2.8 points high, the label of the model 1.5 high, the words of the
    // access 1 high. The boxes of everything are centred on the circles' axis (a label's box has its x-height lift in it, `field::lifted`): within a quarter of a point.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 640.0, 420.0, 300.0] {
            drawn_in(window, cx, width);
            for (words, shape) in [("", "row"), ("one\ntwo", "stacked")] {
                let boxes = drawn_with(&view, words, window, cx);
                let when = format!("in the {shape} at {width} points");
                let plus = boxes["chat-attach"];
                let axis = raw_middle(&boxes, "chat-attach");
                // (Mended to the new fact, the owner's A959, P2: with nothing written the round button in Send's place is the microphone, so the row has no `chat-send`.)
                let mut names = vec!["chat-setting-model", "chat-voice"];
                if shape == "row" {
                    names.push("chat-words-line");
                } else {
                    names.push("chat-send");
                }
                for name in ["chat-model-name", "chat-model-level"] {
                    if boxes.contains_key(name) {
                        names.push(name);
                    }
                }
                for name in names {
                    let at = boxes[name];
                    assert!((raw_middle(&boxes, name) - axis).abs() <= 0.25, "{name} is {} points off the axis of the `+` {when}: {at:?} against {plus:?}", raw_middle(&boxes, name) - axis);
                }
                let (field, send) = (boxes["chat-field"], boxes.get("chat-send").or_else(|| boxes.get("chat-voice")).copied().expect("the round button ends the row"));
                let inner = (field.0 + field::SIDE_CONTROLS - 0.5, field.0 + field.2 - field::SIDE_CONTROLS + 0.5);
                assert!(plus.0 >= inner.0 && send.0 + send.2 <= inner.1, "nothing is outside the card's inner edge {when}: {plus:?} {send:?} {field:?}");
                let mut row: Vec<Named<'_>> =
                    ["chat-attach", "chat-input", "chat-setting-model", "chat-voice", "chat-send"]
                        .iter()
                        .filter(|name| (shape == "row" || **name != "chat-input") && (shape == "stacked" || **name != "chat-send"))
                        .map(|name| (*name, boxes[*name]))
                        .collect();
                row.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
                for pair in row.windows(2) {
                    let space = pair[1].1.0 - (pair[0].1.0 + pair[0].1.2);
                    assert!(space >= 3.5, "{} and {} are {space} apart {when}: {:?} {:?}", pair[0].0, pair[1].0, pair[0].1, pair[1].1);
                }
            }
        }
    })
    .unwrap();
}
