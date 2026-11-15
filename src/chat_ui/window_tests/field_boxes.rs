//! The card of the field at rest is ONE ROW, as Cursor's (`field`, `slots`): with nothing written in it, or one line, the `+` stands at its left, the text between,
//! and the model's chip, the ring, the mic and the send at the right, all in 44 points; with two lines, a file in it, or a pane that cannot give the text its 160
//! points, it is the stacked card of before. Read by the boxes that the window names, at the widths of the task (700, 410 and 300 points) and in a scan of
//! widths between them: what a person sees is these boxes, and the golden pictures show the same.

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

/// What a card that is the one row has to be, box by box: the card is 44 high, the `+` stands at its left (`field::SIDE` in from the card's edge, where the words of
/// every row begin) and then the text, and the model's chip, the mic and the send at the right in that order, each a gap from the next (never over another), the
/// text has its 160 points or more, and everything is in the middle of the row and 8 points in from the card's edges, the `+` 12 (`assert_the_bar` reads the
/// middle, the edges and the gaps of every control of the bar).
fn assert_the_row(boxes: &Boxes, when: &str) {
    let field = boxes["chat-field"];
    assert!((field.3 - field::ONE_ROW).abs() <= 0.5, "the card is the row of {} {when}, not {} high", field::ONE_ROW, field.3);
    let bar = assert_the_bar(boxes, when);
    let at = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn {when}: {bar:?}"));
    let (plus, input, model, voice) = (at("chat-attach"), at("chat-input"), at("chat-setting-model"), at("chat-voice"));
    let send = boxes.get("chat-send").or_else(|| boxes.get("chat-stop")).copied().unwrap_or_else(|| panic!("the send or the stop is drawn {when}: {bar:?}"));
    assert!(plus.0 + plus.2 <= input.0 + 0.5 && input.0 + input.2 <= model.0 + 0.5 && model.0 + model.2 <= voice.0 + 0.5 && voice.0 + voice.2 <= send.0 + 0.5, "in the order +, text, model, mic, send {when}: {plus:?} {input:?} {model:?} {voice:?} {send:?}");
    assert!(input.2 >= field::TEXT_LEAST - 0.5, "the text has {} points {when}, and the least is {}", input.2, field::TEXT_LEAST);
    assert!((plus.3 - field::CONTROLS).abs() <= 0.5 && (send.2 - field::CONTROLS).abs() <= 0.5 && (send.3 - field::CONTROLS).abs() <= 0.5, "the + and the send are {} by {} points {when}: {plus:?} {send:?}", field::CONTROLS, field::CONTROLS);
    // The line of the text is centred in the 44: the text's box is the line, a whole 24, and its middle is the card's.
    assert!((input.3 - field::LINE).abs() <= 0.5 && (input.1 + input.3 / 2.0 - (field.1 + field.3 / 2.0)).abs() <= 1.0, "the line of the text is {} high and in the middle of the card {when}: {input:?} {field:?}", input.3);
}

/// What the stacked card has to be: a line of text over the row of controls, 80 points, and the bar in the one row at its foot.
fn assert_the_stack(boxes: &Boxes, rows: usize, when: &str) {
    let field = boxes["chat-field"];
    let want = field::height(rows, 1, field::LINE);
    assert!((field.3 - want).abs() <= 0.5, "the card is the stacked one of {rows} rows, {want} high, {when}, not {} high", field.3);
    assert_the_bar(boxes, when);
}

#[gpui_kit::test]
fn at_rest_the_card_is_one_row_of_44_where_the_text_keeps_its_160_and_the_stacked_card_where_it_does_not(cx: &mut TestAppContext) {
    // (width of the pane, name of the model's chip, whether the card is the row). The row needs the text to have 160 points between the `+` and the chips: a
    // chip as long as an agent's usually is has them from a pane of 460 on, a short one from a pane of 410, and nothing has them in 300.
    for (width, model, row) in [(700.0f32, LONG, true), (520.0, LONG, true), (410.0, SHORT, true), (410.0, LONG, false), (300.0, SHORT, false), (300.0, LONG, false)] {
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
fn the_row_comes_at_one_width_and_a_wider_pane_keeps_it(cx: &mut TestAppContext) {
    // From a pane of 300 to one of 900 in steps of 10, with the long chip and with the short one: the card is the stacked one up to a width and the row from
    // it on, and no wider pane is stacked again (a card that flickered between the shapes while a window was being dragged would be worse than either).
    // The boundary is what the owner asked for ("from about 440"): a chip as long as an agent's gives the row from 460 points (the test's text is wider than a
    // real one, so a real window has it a little earlier), and the stand-ins' short one from 410.
    for (model, comes) in [(LONG, 450..=470), (SHORT, 400..=410)] {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_thread_with(model, Vec::new(), false));
        let mut shapes = Vec::new();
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
            }
        })
        .unwrap();
        let first = shapes.iter().find(|(_, row)| *row).map(|(width, _)| *width).expect("the row comes in a pane of 900");
        println!("the row comes at {first} points with the model's chip `{model}`");
        assert!(shapes.iter().all(|(width, row)| *row == (*width >= first)), "with `{model}` the card is stacked under {first} points and the row from there: {shapes:?}");
        assert!(comes.contains(&first), "the row comes at {first} points with `{model}`, and should come in {comes:?}: {shapes:?}");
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
            // A line that is longer than the room that the text has (183 points at 410 with the short chip) is two lines, so the card is the stacked one: the
            // row never has a word clipped in it.
            if width < 500.0 {
                let long = drawn_with(&view, "one line of what a person asks of an agent", window, cx);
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
            for name in ["chat-field", "chat-attach", "chat-input", "chat-setting-model", "chat-voice", "chat-send"] {
                assert!(super::composer_and_bar::same_box(at_rest[name], cleared[name]), "{name} is where it was at rest, at {width} points: {:?} then {:?}", at_rest[name], cleared[name]);
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_chip_that_differs_and_the_ring_stand_beside_the_model_chip_at_the_right_of_the_row_and_the_stop_takes_the_place_of_the_send(cx: &mut TestAppContext) {
    // The mode of the agent is not the usual one and the context is 80 per cent full: the chip of the mode and the ring stand beside the model's chip, at the
    // right of the text, in the row (they are what `calm::plan` says the bar has when it differs; nothing is behind a `...`).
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
            let (input, mode, ring) = (boxes["chat-input"], boxes.get("chat-setting-mode").copied(), boxes.get("chat-usage").copied());
            let (mode, ring) = (mode.unwrap_or_else(|| panic!("the mode's chip is in the row {when}")), ring.unwrap_or_else(|| panic!("the ring is in the row {when}")));
            assert!(mode.0 >= input.0 + input.2 && ring.0 >= input.0 + input.2, "the chip of the mode and the ring are at the right of the text {when}: {mode:?} {ring:?} {input:?}");
            assert_eq!(boxes.contains_key("chat-stop"), working, "the stop takes the send's place while the agent works, and only then {when}");
            assert_eq!(boxes.contains_key("chat-send"), !working, "the send is there when it does not {when}");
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
    // words of every row begin, and the words of the field begin after it; the chips, the mic and the send stay at the right. Seen at 360, 640 and 900 points: a pane
    // of 360 is the stacked card (80 high where the row is 44), and the stacked card is not touched, so there the test holds it to what it was: the `+` is the
    // first of the bar under the text, 8 in.
    for (width, model) in [(360.0f32, None), (640.0, None), (640.0, Some(LONG)), (900.0, None), (900.0, Some(LONG))] {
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
                assert!(width < 400.0, "the card is the row from a pane of 400 points on, and it is not {when}: {field:?}");
                assert!(
                    (plus.0 - (field.0 + field::SIDE_CONTROLS)).abs() <= 0.5 && plus.1 >= input.1 + input.3 - 0.5,
                    "the `+` of the stacked card is the first of the bar under the text, 8 in from the card's edge {when}: {plus:?} {input:?} {field:?}"
                );
                return;
            }
            assert!(plus.0 < input.0, "the `+` is left of the text {when}: {plus:?} {input:?}");
            assert!(plus.0 + plus.2 <= input.0 + 0.5, "the text begins after the `+` {when}: {plus:?} {input:?}");
            assert!((plus.0 - (field.0 + field::SIDE)).abs() <= 0.5, "the `+` stands {} in from the card's edge {when}: {plus:?} {field:?}", field::SIDE);
            let send = boxes.get("chat-send").or_else(|| boxes.get("chat-stop")).copied().unwrap_or_else(|| panic!("the send is drawn {when}"));
            let mut right = vec![("chat-voice", boxes["chat-voice"]), ("the send", send)];
            if model.is_some() {
                right.push(("chat-setting-model", boxes["chat-setting-model"]));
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
