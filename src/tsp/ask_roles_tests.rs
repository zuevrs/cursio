//! b299: omp 18.13.0 builds its Ask dialog as a `col` of role `omp.editor.ask` in the composer's place, not as the `overlay` of role
//! `omp.overlay.ask` that 18.6 put in the layer. The card is keyed to both, and what is not a dialog (the one row that is left
//! when it is hidden) is drawn as any column.

use super::omp_fixtures::*;
use super::*;

fn labels(ask: &Ask) -> Vec<(&str, bool)> {
    ask.tabs.iter().map(|tab| (tab.label.as_str(), tab.active)).collect()
}

#[test]
fn the_ask_that_omp_18_13_describes_in_the_composers_place_is_the_card_and_the_keys_that_answer_it() {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    assert_eq!(tsp.ask(), None);
    add_to(&mut tsp, "dock", ask_in_dock("0", "option:0"), 2);
    let ask = tsp.ask().expect("a dialog is open in the dock");
    assert_eq!(ask.question, "How should the work be done?");
    assert_eq!(labels(&ask), [("Mode", true), ("Parts", false), ("Review", false)]);
    assert_eq!(ask.options.len(), 4);
    assert_eq!((ask.options[0].label.as_str(), ask.options[0].mark.as_deref()), ("Review", Some("Recommended")));
    assert_eq!(ask.options[1].detail.as_deref(), Some("Cut a release"));
    assert!(ask.options[3].other && !ask.multi);
    assert_eq!(ask.cursor, Some(0));
    // Hide has keys that the card cannot press (they are the program's own binding), so it is read and never drawn as a button.
    assert_eq!(
        ask.actions.iter().map(|a| (a.label.as_str(), a.act.as_str(), a.keys.as_deref())).collect::<Vec<_>>(),
        [("Hide", "hide", Some("ctrl+h")), ("Note", "note", Some("n")), ("Skip", "cancel", Some("esc")), ("Next", "submit", Some("enter"))]
    );
    assert_eq!(ask.pick(2), [Press::Down, Press::Down, Press::Enter]);
    assert_eq!(ask.act("cancel"), [Press::Escape]);
    assert_eq!(ask.act("hide"), Vec::<Press>::new());
    assert_eq!(ask.tab(2), [Press::Text("\t".into()), Press::Text("\t".into())]);
    // The program moves its cursor with a `set` on the list, and the model follows.
    feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 3, "ops": [["set", "ask/q0", { "selected": "option:2" }]] }));
    assert_eq!(tsp.ask().unwrap().cursor, Some(2));
    // The dialog that is answered is gone from the dock, and from the model.
    feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 4, "ops": [["del", "ask"]] }));
    assert_eq!(tsp.ask(), None);
}

#[test]
fn the_old_overlay_of_omp_18_6_is_still_the_card() {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    let overlay = json!({ "id": "ov-ask", "k": "overlay", "p": { "role": ASK_ROLE, "anchor": "bottom", "modal": true }, "c": [
        { "id": "ov-ask.question", "k": "md", "p": { "role": "omp.ask.question", "text": "Old shape?" } }] });
    add_to(&mut tsp, "layer", overlay, 2);
    assert_eq!(tsp.ask().map(|ask| ask.question), Some("Old shape?".to_string()));
}

#[test]
fn a_question_of_boxes_in_the_dock_ticks_with_space_and_its_other_row_asks_for_words() {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    add_to(&mut tsp, "dock", ask_boxes_in_dock(), 2);
    let ask = tsp.ask().expect("a dialog is open");
    assert!(ask.multi, "a row of role omp.ask.check makes the question one of boxes");
    assert_eq!((ask.cursor, ask.options.len()), (Some(1), 3));
    assert!(ask.options[1].checked && !ask.options[0].checked);
    assert!(ask.options[2].other, "omp.ask.other.check is the row for the person's own words");
    assert_eq!(ask.pick(0), [Press::Up, Press::Text(" ".into())]);
    assert_eq!(ask.pick(2), [Press::Down, Press::Enter]);
}

#[test]
fn the_review_page_in_the_dock_lists_what_is_unanswered_and_each_answer() {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    add_to(&mut tsp, "dock", ask_review_in_dock(), 2);
    let ask = tsp.ask().expect("a dialog is open");
    assert_eq!(labels(&ask), [("\u{2713} Mode", false), ("Parts", false), ("Review", true)]);
    assert_eq!(ask.warning.as_deref(), Some("1 unanswered \u{b7} Submit still sends the rest"));
    assert_eq!(ask.review, [("Mode".to_string(), "Review".to_string()), ("Parts".to_string(), "Unanswered".to_string())]);
    assert!(ask.options.is_empty() && ask.question.is_empty());
    assert_eq!(ask.actions.iter().map(|a| a.act.as_str()).collect::<Vec<_>>(), ["cancel", "submit"]);
    let menu = ask.menu().expect("the review page is a card of Submit and Skip");
    assert_eq!(menu.kind, crate::menu::Kind::Confirm);
}

#[test]
fn the_text_painter_leaves_the_ask_to_the_window_in_either_shape_and_draws_the_hidden_one_as_a_row() {
    for (region, node) in [("dock", ask_in_dock("0", "option:0")), ("layer", {
        json!({ "id": "ov-ask", "k": "overlay", "p": { "role": ASK_ROLE }, "c": [
            { "id": "ov-ask.q", "k": "md", "p": { "role": "omp.ask.question", "text": "How should the work be done?" } }] })
    })] {
        let mut tsp = Tsp::new(SIZE, true);
        open_regions(&mut tsp);
        add_to(&mut tsp, region, node, 2);
        let out = String::from_utf8(tsp.paint()).unwrap();
        assert!(!out.contains("How should the work be done?") && !out.contains("Recommended"), "{region}: {out:?}");
    }
    // Hidden: the dialog is no card, and the one row that omp keeps shows as the text it is.
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    add_to(&mut tsp, "dock", ask_hidden_in_dock(), 2);
    assert_eq!(tsp.ask(), None);
    let out = String::from_utf8(tsp.paint()).unwrap();
    assert!(out.contains("Question") && out.contains("How should the work be done?") && out.contains("Show"), "{out:?}");
}

#[test]
fn the_dock_is_searched_for_the_dialog_and_the_transcript_is_not() {
    // A transcript line that names the role is the program's words and no dialog.
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    add_to(&mut tsp, "main", ask_in_dock("0", "option:0"), 2);
    assert_eq!(tsp.ask(), None);
}
