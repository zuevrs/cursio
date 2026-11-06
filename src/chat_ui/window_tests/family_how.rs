//! The second line of a helper's row in the family card over the field (`t5` of `build98_g2_threads_small_hands`): the model and the level it
//! runs on, in the agent's own words, quiet under its name, where the Thread of the pane knows them, and nothing where it does not. No agent
//! runs: the window is told the bar by hand, as the workspace tells it at every drawing.

use super::*;
use crate::design::card as anatomy;
use crate::family::{Bar, Kin};
use crate::rail::Look;
use std::collections::BTreeMap;
use std::rc::Rc;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

fn kin(pane: u32, name: &str, how: Option<&str>) -> Kin {
    Kin { pane, name: name.into(), look: Look::Working, said: Some("Writing the settings page".into()), offers: None, how: how.map(str::to_string), mark: None, held: None }
}

/// The window, with the pane `width` wide and told this bar, drawn three times so that what is laid out has settled.
fn drawn(cx: &mut TestAppContext, bar: Bar, width: f32) -> Boxes {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(700.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        view.update(cx, |view, cx| {
            view.set_family_source(Rc::new(move |_| bar.clone()));
            cx.notify();
        });
        // The card is the one that the chip `Agents` of the row over the field opens (build125).
        frames_with_card(window, cx, &view, "chat-foot-chip-agents")
    })
    .unwrap()
}

fn bottom(b: (f32, f32, f32, f32)) -> f32 {
    b.1 + b.3
}

fn right(b: (f32, f32, f32, f32)) -> f32 {
    b.0 + b.2
}

#[gpui_kit::test]
fn a_helper_whose_thread_says_its_model_has_it_under_its_name_and_one_that_does_not_has_nothing(cx: &mut TestAppContext) {
    let bar = Bar::new(vec![kin(4, "builder", Some("Sonnet 5.5 \u{b7} high")), kin(6, "scout", None)], None);
    let boxes = drawn(cx, bar, 900.0);
    let (with, without) = (boxes["chat-family-row-4"], boxes["chat-family-row-6"]);
    let how = *boxes.get("chat-family-how-4").unwrap_or_else(|| panic!("the line is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
    assert!(!boxes.contains_key("chat-family-how-6"), "nothing is made up for the helper whose Thread does not say: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(how.1 >= with.1 + anatomy::ROW - 0.5, "it stands under the row's own line, not in it: {how:?} in {with:?}");
    assert!(bottom(how) <= bottom(with) + 0.5 && how.3 <= anatomy::SUB_LINE + 0.5, "it is one quiet line of the card's small size: {how:?} in {with:?}");
    assert!(how.0 > with.0, "and is drawn in from the row's edge, under the name and not under the dot: {how:?} in {with:?}");
    assert!(
        (with.3 - without.3 - (anatomy::SUB_LINE + anatomy::ROW_GAP)).abs() <= 0.5,
        "the row that has it is taller by the line and the gap of the card, and the other is as it was: {with:?} and {without:?}"
    );
    assert!(without.3 >= anatomy::ROW - 0.5 && without.3 <= anatomy::ROW + 0.5, "a row that has no second line is one line high: {without:?}");
}

#[gpui_kit::test]
fn the_second_line_of_a_helper_is_cut_at_the_edge_of_the_row_whatever_it_is_made_of(cx: &mut TestAppContext) {
    // A family of emoji, a flag, a letter with its accents and right-to-left words, in a name of a model that is far too long for the pane.
    let words = format!("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{1F1F7}\u{1F1FA} cafe\u{301} \u{5E9}\u{5DC}\u{5D5}\u{5DD} {} \u{b7} high", "a-model-name-that-goes-on ".repeat(12));
    let bar = Bar::new(vec![kin(4, "builder", Some(&words))], None);
    let boxes = drawn(cx, bar, 560.0);
    let (row, how) = (boxes["chat-family-row-4"], boxes["chat-family-how-4"]);
    assert!(right(how) <= right(row) + 0.5, "the line stops at the row's edge: {how:?} in {row:?}");
    assert!(how.3 <= anatomy::SUB_LINE + 0.5, "and stays one line: {how:?}");
}

#[gpui_kit::test]
fn a_helper_that_asks_keeps_its_question_under_the_line_that_says_what_it_runs_on(cx: &mut TestAppContext) {
    let mut asking = kin(4, "reviewer", Some("GPT-5.5 \u{b7} medium"));
    asking.look = Look::Waiting;
    asking.said = Some("Run the tests before I merge?".into());
    let boxes = drawn(cx, Bar::new(vec![asking], None), 900.0);
    let (row, how) = (boxes["chat-family-row-4"], boxes["chat-family-how-4"]);
    assert!(how.1 >= row.1 + anatomy::ROW - 0.5 && bottom(how) <= bottom(row) + 0.5, "{how:?} in {row:?}");
}
