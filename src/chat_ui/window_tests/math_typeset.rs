//! Typeset math in the Thread, in the window: a display formula that is read whole is drawn where the card of its source stood, centred, with the `TeX` button that
//! shows what was written; one that is wider than the column is taken sideways and not cut; a formula in a line stands in the line; a formula that is not read whole,
//! and money, are what they were; and a selection that holds a formula in a line copies the writer's own span. No agent runs: the words are told by hand.

use super::*;
use crate::chat::How;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

fn said(text: &str) -> Vec<Event> {
    vec![
        Event::User { text: "show me".into(), queued: false, files: Vec::new() },
        Event::Said { text: text.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The window is this wide and the Thread is drawn twice, so that what the first frame laid out is read.
fn drawn(window: &mut Window, cx: &mut App, width: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(900.0)));
    window.bounds_changed(cx);
    let _ = frames_of(window, cx);
    frames_of(window, cx)
}

/// The numbers of the cards of display formulas: `chat-math-N`, and not the parts of one (`chat-math-tex-N`, `-formula-N`, `-copy-N`, `-inline-H`).
fn cards(boxes: &Boxes) -> Vec<usize> {
    boxes.keys().filter_map(|name| name.strip_prefix("chat-math-")?.parse().ok()).collect()
}

fn names(boxes: &Boxes, prefix: &str) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

const DISPLAY: &str = "The sum:\n\n$$\\frac{a}{b} + \\sqrt{x}$$\n\nThat is all of it.";

#[gpui_kit::test]
fn a_display_formula_is_typeset_in_the_place_of_the_card_of_its_source_and_centred(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said(DISPLAY));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 860.0);
        let id = *cards(&boxes).first().unwrap_or_else(|| panic!("the formula is a card: {:?}", names(&boxes, "chat-")));
        let card = boxes[&format!("chat-math-{id}")];
        let formula = *boxes.get(&format!("chat-math-formula-{id}")).unwrap_or_else(|| panic!("the formula is drawn in it: {:?}", names(&boxes, "chat-math")));
        let tex = *boxes.get(&format!("chat-math-tex-{id}")).unwrap_or_else(|| panic!("the TeX button is in the card: {:?}", names(&boxes, "chat-math")));
        assert!(names(&boxes, "chat-code-").is_empty(), "no card of source is drawn for it: {:?}", names(&boxes, "chat-code-"));
        assert!(formula.2 > 20.0 && formula.3 > 10.0, "the formula has a size: {formula:?}");
        assert!(formula.0 >= card.0 && formula.0 + formula.2 <= card.0 + card.2, "it is inside the card: {formula:?} in {card:?}");
        let (middle_of_card, middle_of_formula) = (card.0 + card.2 / 2.0, formula.0 + formula.2 / 2.0);
        assert!((middle_of_card - middle_of_formula).abs() < 1.5, "it is centred in the column: the card's middle is {middle_of_card}, the formula's {middle_of_formula}");
        assert!(tex.0 + tex.2 <= card.0 + card.2 && tex.1 >= card.1 && tex.0 > middle_of_card, "the button is in the card's upper right corner: {tex:?} in {card:?}");
        assert!(boxes.contains_key("chat-said-1") || !names(&boxes, "chat-prose-").is_empty(), "the words round it are drawn: {:?}", names(&boxes, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_formula_wider_than_the_column_is_taken_sideways_and_is_not_cut(cx: &mut TestAppContext) {
    let wide = (1..=30).map(|n| format!("x_{{{n}}}")).collect::<Vec<_>>().join(" + ");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said(&format!("A long one:\n\n$${wide}$$\n\nDone.")));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 420.0);
        let id = *cards(&boxes).first().unwrap_or_else(|| panic!("the formula is a card: {:?}", names(&boxes, "chat-")));
        let (card, formula) = (boxes[&format!("chat-math-{id}")], boxes[&format!("chat-math-formula-{id}")]);
        assert!(card.0 + card.2 <= 420.0 + 0.5, "the card stays in the window: {card:?}");
        assert!(formula.2 > card.2, "the formula is wider than the card, so it is not squeezed into it: {formula:?} in {card:?}");
        assert!(boxes.contains_key(&format!("chat-code-fade-{id}-after")), "the soft edge says that it goes on to the right: {:?}", names(&boxes, "chat-code-fade"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_formula_in_a_line_stands_in_the_line_at_the_size_of_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said("The area is $\\pi r^2$ here, and $E = mc^2$ too."));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 860.0);
        let inline = names(&boxes, "chat-math-inline-");
        assert_eq!(inline.len(), 2, "two formulas stand in the line: {:?}", names(&boxes, "chat-"));
        assert!(cards(&boxes).is_empty(), "and none is a card");
        let words = *boxes.get("chat-said-1").unwrap_or_else(|| panic!("the answer is drawn: {:?}", names(&boxes, "chat-")));
        for name in &inline {
            let (x, y, w, h) = boxes[name];
            assert!(w > 8.0 && h > 6.0 && h <= 24.0, "{name} is a word's size, not a card's: {w} by {h}");
            assert!(x >= words.0 && x + w <= words.0 + words.2 && y >= words.1 - 4.0 && y + h <= words.1 + words.3 + 4.0, "{name} is in the answer's box: {:?} in {words:?}", boxes[name]);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_formula_that_is_not_read_whole_and_money_are_what_they_were(cx: &mut TestAppContext) {
    let text = "A command that is not in the subset: $\\foo{x}$ in a line, and\n\n$$\\foo{x} + y$$\n\nand money: it costs $5 and $10 today.";
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said(text));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 860.0);
        assert!(names(&boxes, "chat-math-").is_empty(), "nothing is typeset: {:?}", names(&boxes, "chat-math-"));
        let code: Vec<String> = names(&boxes, "chat-code-").into_iter().filter(|name| name.strip_prefix("chat-code-").is_some_and(|rest| rest.bytes().all(|byte| byte.is_ascii_digit()))).collect();
        assert_eq!(code.len(), 1, "the display formula is the card of its source, as it was: {:?}", names(&boxes, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_tex_button_shows_what_was_written_and_brings_the_formula_back(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said(DISPLAY));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 860.0);
        let id = *cards(&boxes).first().expect("the formula is a card");
        let typeset_height = boxes[&format!("chat-math-{id}")].3;
        click_on(window, cx, &format!("chat-math-tex-{id}"));
        let source = frames_of(window, cx);
        assert!(!source.contains_key(&format!("chat-math-formula-{id}")), "the formula is gone: {:?}", names(&source, "chat-math"));
        assert!(source.contains_key(&format!("chat-math-copy-{id}")) && source.contains_key(&format!("chat-block-lines-{id}")), "the source and the way to copy it are there: {:?}", names(&source, "chat-"));
        assert!(source.contains_key(&format!("chat-math-tex-{id}")), "and the button is still there, to go back");
        assert!(source[&format!("chat-math-{id}")].3 != typeset_height, "the card is another height now");
        click_on(window, cx, &format!("chat-math-tex-{id}"));
        let back = frames_of(window, cx);
        assert!(back.contains_key(&format!("chat-math-formula-{id}")), "the formula is back: {:?}", names(&back, "chat-math"));
        assert!(!back.contains_key(&format!("chat-math-copy-{id}")), "and the head of the source is gone");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_selection_that_holds_a_formula_in_a_line_copies_the_writers_own_span(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said("The area is $\\pi r^2$ here."));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 860.0);
        assert_eq!(names(&boxes, "chat-math-inline-").len(), 1, "the formula stands in the line: {:?}", names(&boxes, "chat-"));
        let (x, y, w, h) = boxes["chat-said-1"];
        let line = y + h / 2.0;
        window.drag(gpui_kit::point(px(x + 2.0), px(line)), gpui_kit::point(px(x + w - 2.0), px(line)), cx);
        let _ = frames_of(window, cx);
        let held = gpui_kit::base::TextSelection::selected_text(window, cx);
        assert!(held.contains("$\\pi r^2$"), "what is selected has the formula as it was written: {held:?}");
        assert!(held.contains("The area is") && held.contains("here"), "and the words round it: {held:?}");
    })
    .unwrap();
}
