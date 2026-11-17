//! The card of the field at rest is ONE ROW, as Cursor's (`field`, `slots`): with nothing written in it, or one line, the `+` stands at its left, the text between, then the
//! model's chip, the mic and the send at the right, all in 44 points (the owner's A910, way C: the model is in the row; the access, the where chain and the ring are the ONE foot
//! line of 24 points under the card, with no model in it); with two lines, a file in it or a line that the row has no room for, it is the stacked card (the words over, and the bottom row
//! `+`, the model, the mic and the send). The row is the row at every width from 300 points up: where the text would have less than its 160 the chip of the model says less (its mark and
//! its level, then its mark alone), and it is never the stacked card for one line, nor the model's chip under the card. Read by the boxes that the window names, at the widths of the task
//! (900, 640, 420 and 300 points) and in a scan of the widths between them: what a person sees is these boxes, and the golden pictures show the same.

use super::composer_and_bar::{assert_the_bar, boxes_drawn, drawn_with, setting};
use super::field_glide::settle;
use super::*;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// The name of a model chip as long as the name that an agent gives its default choice today (`Sonnet 5.5 Max`), and a short one (`Opus`, as the stand-ins have).
const LONG: &str = "Sonnet 5.5 Max";
const SHORT: &str = "Opus";

/// The Thread of a Claude Code that has answered once, with `model` as the name of the chip that its model has, and `more` settings of the agent besides: it tells
/// nothing of its context, so the ring (which stands at every fill where an agent says its window, and takes a ring's room from the row) is not drawn, and `working`
/// says that a turn is under way, which turns the send into the stop.
fn a_thread_with(model: &str, more: Vec<chat::Setting>, working: bool) -> Vec<Event> {
    let mut items = vec![setting("model", "Model", "model", "sonnet", model)];
    items.extend(more);
    let mut told = vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Settings { items },
    ];
    told.push(if working {
        Event::Working { doing: Some("Editing".into()), secs: 2 }
    } else {
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 }
    });
    told
}

/// The window `width` wide and 700 high, drawn until it settles (the bar is measured one frame after the card), and the boxes of what is named in it.
fn drawn_at(window: &mut Window, cx: &mut App, width: f32) -> Boxes {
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

/// Whether the card in these boxes is the one row.
fn is_the_row(boxes: &Boxes) -> bool {
    boxes["chat-field"].3 <= field::ONE_ROW + 0.5
}

/// How much of the model the chip says in these boxes: 2 for its whole (the name is drawn), 1 for its mark and its level, 0 for its mark alone.
fn said_of_the_model(boxes: &Boxes) -> u8 {
    if boxes.contains_key("chat-model-name") {
        2
    } else if boxes.contains_key("chat-model-level") {
        1
    } else {
        0
    }
}

/// What a card that is the one row has to be, box by box: the card is 44 high, the `+` stands at its left (`field::SIDE` in from the card's edge, where the words of
/// every row begin) and then the text, and the model's chip, the mic and the send at the right in that order, each a gap from the next (never over another), the text has its 160
/// points or more (or the chip says less of the model, down to its mark, and the text has what is left, `field::TEXT_FLOOR` at the least), and everything is in the middle of
/// the row and 8 points in from the card's edges, the `+` 12 (`assert_the_bar` reads the middle, the edges and the gaps of every control of the bar); the model's chip is IN the
/// card, between the text and the mic, and the foot line under the card has none (his A910, way C).
fn assert_the_row(boxes: &Boxes, when: &str) {
    let field = boxes["chat-field"];
    assert!((field.3 - field::ONE_ROW).abs() <= 0.5, "the card is the row of {} {when}, not {} high", field::ONE_ROW, field.3);
    let bar = assert_the_bar(boxes, when);
    let at = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn {when}: {bar:?}"));
    let (plus, input, model) = (at("chat-attach"), at("chat-input"), at("chat-setting-model"));
    // Mended to the new fact (the owner's A959, P2): where nothing is written the voice IS the round button in Send's place and there is no send; where words are written the bare voice
    // stands before the send; while the agent works the Stop is alone in the place, and the bare voice stays away so that the model's chip does not move.
    let (voice, round) = (boxes.get("chat-voice").copied(), boxes.get("chat-send").or_else(|| boxes.get("chat-stop")).copied());
    let send = round.or(voice).unwrap_or_else(|| panic!("the voice, the send or the stop is drawn {when}: {bar:?}"));
    assert!(
        plus.0 + plus.2 <= input.0 + 0.5
            && input.0 + input.2 <= model.0 + 0.5
            && model.0 + model.2 <= voice.unwrap_or(send).0 + 0.5
            && voice.zip(round).is_none_or(|(voice, round)| voice.0 + voice.2 <= round.0 + 0.5),
        "in the order +, text, model, mic (and the send, where words are written) {when}: {plus:?} {input:?} {model:?} {voice:?} {send:?}"
    );
    assert!(model.1 >= field.1 - 0.5 && model.1 + model.3 <= field.1 + field.3 + 0.5, "the model's chip is inside the card {when}: {model:?} {field:?}");
    if let Some(foot) = boxes.get("chat-foot-line") {
        assert!(model.1 + model.3 <= foot.1 + 0.5, "the foot line has no model chip: it is under the one that is in the card {when}: {model:?} {foot:?}");
    }
    assert!(input.2 >= field::TEXT_FLOOR - 0.5, "the text has {} points {when}, and the least is {}", input.2, field::TEXT_FLOOR);
    assert!(input.2 >= field::TEXT_LEAST - 0.5 || said_of_the_model(boxes) == 0, "the text has {} points, under its {}, while the chip still says more than its mark {when}", input.2, field::TEXT_LEAST);
    assert!((plus.3 - field::CONTROLS).abs() <= 0.5 && (send.2 - field::CONTROLS).abs() <= 0.5 && (send.3 - field::CONTROLS).abs() <= 0.5, "the + and the send are {} by {} points {when}: {plus:?} {send:?}", field::CONTROLS, field::CONTROLS);
    // The line of the text is a whole 24 and its LETTERS stand on the axis of the row (the owner's A909c, one axis): the line's box is raised by the x-height's lift (`field::x_lift`, 1.2 points
    // at 15), so that the middle of the letters, which is that much under the middle of the line, is the middle of the `+` and of the card. Mended with build305 item 7: the line's own middle was
    // the card's, which put the letters a point and a quarter under the axis of the controls beside them. The middles are read as laid out, not from the whole points of the boxes.
    let middle = |name: &str| crate::probe::centre(name).map_or_else(|| boxes[name].1 + boxes[name].3 / 2.0, |(_, y)| y);
    let lift = field::x_lift(PROSE);
    assert!(
        (input.3 - field::LINE).abs() <= 0.5 && (middle("chat-input") + lift - middle("chat-attach")).abs() <= 0.3 && (middle("chat-attach") - (field.1 + field.3 / 2.0)).abs() <= 1.0,
        "the line of the text is {} high and its letters are on the axis of the `+`, in the middle of the card {when}: the line's middle {} the `+`'s {} (a lift of {lift}) {input:?} {field:?}",
        input.3,
        middle("chat-input"),
        middle("chat-attach")
    );
}

/// What the stacked card has to be: a line of text over the row of controls, 80 points, and the bar in the one row at its foot.
fn assert_the_stack(boxes: &Boxes, rows: usize, when: &str) {
    let field = boxes["chat-field"];
    let want = field::height(rows, 1, field::LINE);
    assert!((field.3 - want).abs() <= 0.5, "the card is the stacked one of {rows} rows, {want} high, {when}, not {} high", field.3);
    assert_the_bar(boxes, when);
    // The words over, and the bottom row: the `+` at the left, the model at the right beside the mic and the send.
    let (plus, input, model, voice) = (boxes["chat-attach"], boxes["chat-input"], boxes["chat-setting-model"], boxes["chat-voice"]);
    assert!(plus.1 >= input.1 + input.3 - 0.5 && model.1 >= input.1 + input.3 - 0.5, "the `+` and the model are in the bottom row, under the words {when}: {plus:?} {model:?} {input:?}");
    assert!(plus.0 + plus.2 <= model.0 + 0.5 && model.0 + model.2 <= voice.0 + 0.5, "the bottom row is +, model, mic, send {when}: {plus:?} {model:?} {voice:?}");
}

#[gpui_kit::test]
fn at_rest_the_card_is_one_row_of_44_with_the_model_in_it_from_a_pane_of_300_up_and_the_stacked_card_only_where_even_the_mark_leaves_the_words_too_little(cx: &mut TestAppContext) {
    // (width of the pane, name of the model's chip, whether the card is the row). The row needs the words to have `field::TEXT_FLOOR` between the `+` and the model's chip, with
    // the chip as short as its mark (the owner's A910: it says less before the words have less than their 160, and the card is never the stacked one for one line): that is from
    // a pane of 300 points up, for a long chip and a short one; nothing has it in 200 (the stacked card, with the model in its bottom row). Mended to the new fact (the owner's A959,
    // P2): with nothing written the round button in Send's place is the one microphone and the bare one is not in the row, so the row now stands down to about 236 points, and the
    // pane of 240 that was stacked is the row; the stacked card is the pane of 200.
    for (width, model, row) in [(900.0f32, LONG, true), (700.0, LONG, true), (520.0, LONG, true), (410.0, SHORT, true), (410.0, LONG, true), (360.0, LONG, true), (300.0, LONG, true), (300.0, SHORT, true), (240.0, SHORT, true), (240.0, LONG, true), (200.0, SHORT, false), (200.0, LONG, false)] {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_thread_with(model, Vec::new(), false));
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at(window, cx, width);
            let when = format!("at {width} points with the model's chip `{model}`");
            if row {
                assert_the_row(&boxes, &when);
            } else {
                assert_the_stack(&boxes, field::REST_ROWS, &when);
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_row_is_the_row_at_every_width_from_300_and_the_chip_says_less_of_the_model_only_as_the_pane_narrows(cx: &mut TestAppContext) {
    // From a pane of 300 to one of 900 in steps of 10, with the long chip and with the short one: the card is the row at every width (his A910: the same row at every width from
    // 300 to 1200 points, the model in it, never the stacked card for one line), and the chip says less of the model as the pane narrows and never more (a card that flickered
    // between its forms while a window was being dragged would be worse than either). Before A910 the row came at 310 points with the model under the card; now it is the row from 300.
    for (model, comes) in [(LONG, 300..=300), (SHORT, 300..=300)] {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_thread_with(model, Vec::new(), false));
        let mut shapes = Vec::new();
        let mut said = Vec::new();
        cx.update_window(handle, |_, window, cx| {
            for width in (300..=900).step_by(10) {
                let boxes = drawn_at(window, cx, width as f32);
                let row = is_the_row(&boxes);
                let when = format!("at {width} points with the model's chip `{model}`");
                if row {
                    assert_the_row(&boxes, &when);
                } else {
                    assert_the_stack(&boxes, field::REST_ROWS, &when);
                }
                shapes.push((width, row));
                said.push((width, said_of_the_model(&boxes)));
            }
        })
        .unwrap();
        let first = shapes.iter().find(|(_, row)| *row).map(|(width, _)| *width).expect("the row comes in a pane of 900");
        println!("the row comes at {first} points with the model's chip `{model}`; the chip says (2 whole, 1 mark and level, 0 mark): {said:?}");
        assert!(shapes.iter().all(|(width, row)| *row == (*width >= first)), "with `{model}` the card is stacked under {first} points and the row from there: {shapes:?}");
        assert!(comes.contains(&first), "the row comes at {first} points with `{model}`, and should come in {comes:?}: {shapes:?}");
        assert!(said.windows(2).all(|pair| pair[0].1 <= pair[1].1), "a wider pane never says less of the model than a narrower one ({model}): {said:?}");
        assert_eq!(said.last().map(|last| last.1), Some(2), "a pane of 900 says the whole of the model ({model}): {said:?}");
    }
}

#[gpui_kit::test]
fn two_lines_make_the_stacked_card_and_clearing_them_makes_the_row_again(cx: &mut TestAppContext) {
    for (width, model) in [(700.0f32, LONG), (410.0, SHORT)] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, a_thread_with(model, Vec::new(), false));
        cx.update_window(handle, |_, window, cx| {
            let at_rest = drawn_at(window, cx, width);
            assert_the_row(&at_rest, &format!("at rest at {width} points"));
            // One line that the room has is the row still, whatever it says.
            let one = drawn_with(&view, "a short ask", window, cx);
            assert_the_row(&one, &format!("with one line at {width} points"));
            // A line that is longer than the room that the text has (234 points at 410) is two lines, so the card is the stacked one: the
            // row never has a word clipped in it.
            if width < 500.0 {
                let long = drawn_with(&view, "one line of what a person asks of an agent, and then a good deal more of it, so that it cannot be one line in a pane of 410", window, cx);
                assert!(!is_the_row(&long) && long["chat-field"].3 >= field::height(field::REST_ROWS, 1, field::LINE) - 0.5, "a line longer than the row's room is the stacked card at {width} points: {:?}", long["chat-field"]);
                assert_the_bar(&long, &format!("with a line longer than the room at {width} points"));
            }
            // A second line, and the card is the stacked one with two rows of text; a third line and it has three.
            let two = drawn_with(&view, "one\ntwo", window, cx);
            assert_the_stack(&two, 2, &format!("with two lines at {width} points"));
            let three = drawn_with(&view, "one\ntwo\nthree", window, cx);
            assert_the_stack(&three, 3, &format!("with three lines at {width} points"));
            // The text cleared (or sent): the row again, with its 44 and the same boxes as at rest.
            let cleared = drawn_with(&view, "", window, cx);
            assert_the_row(&cleared, &format!("after the text is cleared at {width} points"));
            for name in ["chat-field", "chat-attach", "chat-input", "chat-setting-model", "chat-voice"] {
                assert!(super::composer_and_bar::same_box(at_rest[name], cleared[name]), "{name} is where it was at rest, at {width} points: {:?} then {:?}", at_rest[name], cleared[name]);
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_chip_that_differs_and_the_ring_stand_beside_the_model_chip_at_the_right_of_the_row_and_the_stop_takes_the_place_of_the_send(cx: &mut TestAppContext) {
    // The mode of the agent is not the usual one and the context is 80 per cent full: the chip of the mode and the ring stand in the foot line under the card (A910: the access
    // first and the ring, which ends the line, at the right; they are what `calm::plan` says the bar has when it differs; nothing is behind a `...`), and the card's row keeps the
    // `+`, the text, the model's chip, the mic and the send or the stop.
    // Mended for build224 (A3): this Thread is Claude's, whose own start is `auto`, and the bar does not tell the mode that an agent begins in; the id is one a person picked.
    let more = vec![setting("mode", "Mode", "mode", "balanced", "Auto")];
    for (width, working) in [(860.0f32, false), (700.0, false), (700.0, true)] {
        let mut told = a_thread_with(SHORT, more.clone(), working);
        told.push(Event::Usage { used: 80_000, size: 100_000, cost: None });
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, told);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at(window, cx, width);
            let when = format!("at {width} points{}", if working { " while the agent works" } else { "" });
            assert_the_row(&boxes, &when);
            let (field, model, mode, ring) = (boxes["chat-field"], boxes["chat-setting-model"], boxes.get("chat-setting-mode").copied(), boxes.get("chat-usage").copied());
            let (mode, ring) = (mode.unwrap_or_else(|| panic!("the mode's chip is in the foot line {when}")), ring.unwrap_or_else(|| panic!("the ring is in the foot line {when}")));
            assert!(mode.1 >= field.1 + field.3 && ring.1 >= field.1 + field.3, "the chip of the mode and the ring are in the foot line, under the card {when}: {mode:?} {ring:?} {field:?}");
            assert!(model.1 + model.3 <= field.1 + field.3 + 0.5, "the model's chip is in the card, over the foot line {when}: {model:?} {field:?}");
            assert!(mode.0 + mode.2 <= ring.0 + 0.5, "the access first, and the ring ends the foot line {when}: {mode:?} {ring:?}");
            assert_eq!(boxes.contains_key("chat-stop"), working, "the stop takes the send's place while the agent works, and only then {when}");
            // Mended to the new fact (the owner's A959, P2): with nothing written the round button in Send's place is the microphone, and the Stop takes the place while the agent works (the
            // bare microphone stays away then, so that the model's chip does not move).
            assert_eq!(boxes.contains_key("chat-voice"), !working, "the microphone is in Send's place when nothing works {when}");
            assert!(!boxes.contains_key("chat-send"), "and there is no arrow while nothing is written {when}");
        })
        .unwrap();
    }
}

/// The Thread of an agent that tells no setting: its bar has the `+`, the mic and the send and no chip of a model that was chosen.
fn a_thread_with_nothing_to_choose() -> Vec<Event> {
    vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn the_plus_of_the_row_stands_at_the_left_where_the_words_of_every_row_begin_and_the_words_begin_after_it(cx: &mut TestAppContext) {
    // The owner's A793 («а че это у нас + съехал куда то вправо»): in the one row the `+` is the first thing of the card, `field::SIDE` in from its edge where the
    // words of every row begin, and the words of the field begin after it; the model, the mic and the send stay at the right. Seen at 240, 360, 640 and 900 points: a pane
    // of 240 is the stacked card (80 high where the row is 44), and the stacked card is not touched, so there the test holds it to what it was: the `+` is the
    // first of the bar under the text, 8 in. (A pane of 300 and up is the row, with the model's chip in it: his A910.)
    for (width, model) in [(240.0f32, None), (360.0, None), (640.0, None), (640.0, Some(LONG)), (900.0, None), (900.0, Some(LONG))] {
        let said = match model {
            Some(model) => a_thread_with(model, Vec::new(), false),
            None => a_thread_with_nothing_to_choose(),
        };
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at(window, cx, width);
            let when = format!("at {width} points{}", model.map_or(String::new(), |model| format!(" with the model's chip `{model}`")));
            let (field, plus, input) = (boxes["chat-field"], boxes["chat-attach"], boxes["chat-input"]);
            if !is_the_row(&boxes) {
                assert!(width < 300.0, "the card is the row from a pane of 300 points on, and it is not {when}: {field:?}");
                assert!(
                    (plus.0 - (field.0 + field::SIDE_CONTROLS)).abs() <= 0.5 && plus.1 >= input.1 + input.3 - 0.5,
                    "the `+` of the stacked card is the first of the bar under the text, 8 in from the card's edge {when}: {plus:?} {input:?} {field:?}"
                );
                return;
            }
            assert!(plus.0 < input.0, "the `+` is left of the text {when}: {plus:?} {input:?}");
            assert!(plus.0 + plus.2 <= input.0 + 0.5, "the text begins after the `+` {when}: {plus:?} {input:?}");
            assert!((plus.0 - (field.0 + field::SIDE)).abs() <= 0.5, "the `+` stands {} in from the card's edge {when}: {plus:?} {field:?}", field::SIDE);
            // (Mended to the new fact, the owner's A959, P2: with nothing written the round button in Send's place is the microphone.)
            let send = boxes.get("chat-send").or_else(|| boxes.get("chat-voice")).or_else(|| boxes.get("chat-stop")).copied().unwrap_or_else(|| panic!("the send is drawn {when}"));
            let right = vec![("chat-voice", boxes["chat-voice"]), ("the send", send)];
            if let Some(model) = boxes.get("chat-setting-model") {
                assert!(model.0 >= input.0 + input.2 - 0.5, "the model's chip stays at the right of the text {when}: {model:?} {input:?}");
            }
            for (name, at) in right {
                assert!(at.0 >= input.0 + input.2 - 0.5, "{name} stays at the right of the text {when}: {at:?} {input:?}");
            }
        })
        .unwrap();
    }
}

/// Where the words of the field begin, from the card's left edge, in a frame that has `text` in the field: the box that is named for the text begins where its
/// padding ends, and the kit leaves `KIT_SIDE` of its own inside that box.
fn words_in(boxes: &Boxes) -> f32 {
    let (field, input) = (boxes["chat-field"], boxes["chat-input"]);
    input.0 + field::KIT_SIDE - field.0
}

/// Where the first thing of the card begins, from its left edge: the `+` in the one row, which stands before the words, and the words in every other look of the
/// field (the stacked card has the `+` in its bar under them).
fn begins_in(boxes: &Boxes) -> f32 {
    match boxes.get("chat-attach").filter(|_| is_the_row(boxes)) {
        Some(plus) => plus.0 - boxes["chat-field"].0,
        None => words_in(boxes),
    }
}

#[gpui_kit::test]
fn the_first_thing_of_the_field_begins_12_in_from_the_edge_in_every_look_of_the_field_at_every_width(cx: &mut TestAppContext) {
    // The words of every row of a Thread begin `TEXT_IN` (12) in from the column's edge, and so does the first thing of the field: the words, where nothing
    // stands before them (the stacked card, a long line, a file in it), and the `+` in the one row, with the words after it (A793: the `+` went to the right of
    // the text in build244 and the owner wanted it back at the left). All the looks of the field: empty, one line, a line too long for the row, three lines, a
    // file in it. (The strip of the history moves the whole column, card included, and the card's left is what this reads from; `thread_edges_lint` holds the
    // card to the column's.)
    assert_eq!(field::SIDE, user_box::TEXT_IN, "the field's first thing stands where the words of a row do");
    for width in [410.0f32, 700.0, 1100.0] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, a_thread_with(SHORT, Vec::new(), false));
        cx.update_window(handle, |_, window, cx| {
            let at_rest = drawn_at(window, cx, width);
            assert!(is_the_row(&at_rest), "the field is the row at rest at {width} points");
            let looks: [(&str, String); 4] = [
                ("at rest", String::new()),
                ("with one line", "a short ask".to_string()),
                ("with a line too long for the room that the row has", "one line of what a person asks of an agent, long enough to be two in a pane of 410".to_string()),
                ("with three lines", "one\ntwo\nthree".to_string()),
            ];
            for (look, text) in looks {
                let boxes = if text.is_empty() { at_rest.clone() } else { drawn_with(&view, &text, window, cx) };
                let in_by = begins_in(&boxes);
                assert!((in_by - field::SIDE).abs() <= 0.5, "the field {look} begins {in_by} in from the card's edge at {width} points, not {}: {:?} {:?}", field::SIDE, boxes["chat-input"], boxes["chat-field"]);
                if is_the_row(&boxes) {
                    let words = words_in(&boxes);
                    assert!(words >= in_by + field::CONTROLS, "the words of the row {look} begin after the `+`, {words} in at {width} points: {:?} {:?}", boxes["chat-attach"], boxes["chat-input"]);
                }
            }
            // A file in the card stands over the text, and the text and the file begin at the same place.
            view.update(cx, |view, _| view.files.push(Attached { path: "/w/notes.txt".into(), size: 12, lines: Some(1), pill: None }));
            let with_file = drawn_with(&view, "", window, cx);
            let in_by = words_in(&with_file);
            assert!((in_by - field::SIDE).abs() <= 0.5, "the words of the field with a file in it begin {in_by} in at {width} points, not {}: {:?} {:?}", field::SIDE, with_file["chat-input"], with_file["chat-field"]);
        })
        .unwrap();
    }
}
