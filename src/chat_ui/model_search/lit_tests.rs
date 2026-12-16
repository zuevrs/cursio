//! Which row the keyboard light is on, kept through what makes the list again (`presses_to`): a word typed, the agent's models read anew, a model starred, the cut of a long list. The light is
//! on a row by its value, and a row that is not in the list is no place and no other row's place. Logic only: the plan is plain data, and the menu that walks the presses is not here.
use super::route_tests::{catalogue, control, row};
use super::*;
use chat_options::{ModelControl, ModelRow};

/// The presses that light the row of `value` in the list that `query` leaves of `control`.
fn at(control: &ModelControl, query: &str, value: &str) -> Option<usize> {
    presses_to(&plan(control, query), &|row| row.value == value)
}

/// The presses that light a row that has `before` rows that can be chosen before it.
fn walk(before: usize) -> Option<usize> {
    Some(before + PRESSES_BESIDES_ROWS)
}

#[test]
fn the_light_is_found_by_the_value_wherever_the_agent_has_put_the_row() {
    let lit = "openai/gpt-5.2";
    let rows = catalogue();
    assert_eq!(at(&control(rows.clone()), "", lit), walk(2), "two rows before it; the labels of the groups are no stops");
    let mut reversed = rows.clone();
    reversed.reverse();
    assert_eq!(at(&control(reversed), "", lit), walk(1));
    let mut rotated = rows.clone();
    rotated.rotate_left(2);
    assert_eq!(at(&control(rotated), "", lit), walk(0), "the first row of the list: the light is where the row is");
    let mut by_name = rows;
    by_name.sort_by(|a, b| a.title.cmp(&b.title));
    assert_eq!(at(&control(by_name), "", lit), walk(3), "the last of them");
}

#[test]
fn two_routes_of_one_name_are_two_rows_and_the_light_stays_on_its_own() {
    // The two rows that an agent's recorded list has under one name.
    let one = row("provider-a/model-e", "model-f", "");
    let other = row("provider-a/model-g", "model-f", "");
    let both = control(vec![one.clone(), other.clone()]);
    let swapped = control(vec![other.clone(), one.clone()]);
    assert_eq!(plan(&both, "model-f").len(), 2, "a name is not a row: neither is folded into the other");
    assert_eq!(at(&both, "model-f", &one.value), walk(0));
    assert_eq!(at(&both, "model-f", &other.value), walk(1));
    assert_eq!(at(&swapped, "model-f", &one.value), walk(1), "the list is turned over, and each light with its row");
    assert_eq!(at(&swapped, "model-f", &other.value), walk(0));
    // The word is the route of one of them: the light of the other is on no row, and not on the one of the same name.
    assert_eq!(at(&both, "model-e", &one.value), walk(0));
    assert_eq!(at(&both, "model-e", &other.value), None);
    assert_eq!(at(&both, "provider-a/model-g", &one.value), None);
    assert_eq!(at(&both, "provider-a/model-g", &other.value), walk(0));
    // The agent has no more than one of them, and the light that was on the other is on nothing.
    assert_eq!(at(&control(vec![one]), "", &other.value), None);
}

#[test]
fn a_light_on_a_row_that_a_word_leaves_out_is_on_nothing_and_comes_back_with_the_row() {
    let c = control(catalogue());
    let lit = "openai/gpt-5.2";
    assert_eq!(at(&c, "", lit), walk(2));
    assert_eq!(at(&c, "g", lit), walk(0), "the rows that stay are the first, and a label is no stop");
    assert_eq!(at(&c, "openai/gpt", lit), walk(0), "a word of pieces");
    assert_eq!(at(&c, "sonnet", lit), None, "the word is of other rows: their first is not the lit row");
    assert_eq!(plan(&c, "zzz"), [Line::Nothing], "no model has it");
    assert_eq!(at(&c, "zzz", lit), None);
    assert_eq!(at(&c, "", lit), walk(2), "the word is deleted, and the light is where the row is again");
}

/// `count` models in one group, `m000`, `m001` …
fn long(count: usize) -> Vec<ModelRow> {
    (0..count).map(|at| row(&format!("g/m{at:03}"), &format!("Model {at:03}"), "Group")).collect()
}

#[test]
fn a_row_that_the_cut_of_a_long_list_leaves_out_is_a_place_only_where_it_is_kept() {
    let c = control(long(MOST_DRAWN * 2));
    let far = format!("g/m{:03}", MOST_DRAWN + 30);
    let near = "g/m010";
    let keep_far = |row: &ModelRow| row.value == far;
    let (kept, left) = capped(plan(&c, ""), &keep_far);
    assert_eq!(left, MOST_DRAWN - 1, "the row that is kept is not one of those that are left out");
    assert_eq!(presses_to(&kept, &keep_far), walk(MOST_DRAWN), "the first rows that the list draws, and then the row that stays");
    assert_eq!(presses_to(&kept, &|row| row.value == near), walk(10), "a row that is drawn anyway");
    let (plain, _) = capped(plan(&c, ""), &|_| false);
    assert_eq!(presses_to(&plain, &keep_far), None, "left out: a light on it would be a light on nothing");
    assert_eq!(presses_to(&plain, &|row| row.value == near), walk(10));
    // A word that leaves few rows is not cut, and finds the far row at its own place.
    let (whole, left_out) = capped(plan(&c, &format!("m{:03}", MOST_DRAWN + 30)), &|_| false);
    assert_eq!((left_out, presses_to(&whole, &keep_far)), (0, walk(0)));
}

/// `control` with Fast mode, which stands under the list and is no row of it.
fn with_fast(control: ModelControl) -> ModelControl {
    let fast = chat_options::OtherControl {
        id: "fast-mode".into(),
        name: "Fast mode".into(),
        kind: chat_options::OtherKind::Switch { on: false, on_value: "true".into(), off_value: "false".into() },
        note: None,
        rows: Vec::new(),
        chip: None,
        marked: false,
    };
    ModelControl { fast: Some(fast), ..control }
}

#[test]
fn fast_mode_is_no_stop_on_the_way_down_of_the_list_whether_a_word_is_typed_or_none() {
    // MENDED to the new fact: Fast mode was the first stop of the list while it was whole; it is a button of the fixed row under the list now, and the walk of the list is the models'.
    let c = with_fast(control(vec![row("a", "Alpha", ""), row("b", "Beta", "")]));
    assert_eq!(at(&c, "", "a"), walk(0), "the first model is the first stop");
    assert_eq!(at(&c, "", "b"), walk(1));
    assert_eq!(at(&c, "beta", "b"), walk(0), "a word narrows the list to the rows that match");
}

#[test]
fn the_model_in_use_is_one_light_among_others_and_its_walk_is_for_a_long_list_only() {
    let list = |current: usize| {
        let mut rows = long(60);
        rows[current].current = true;
        control(rows)
    };
    let near = list(FIRST_SCREEN - 1);
    let far = list(FIRST_SCREEN);
    let in_use = |row: &ModelRow| row.current;
    assert_eq!(presses_to(&plan(&near, ""), &in_use), walk(FIRST_SCREEN - 1), "its place is known wherever it is");
    assert_eq!(presses_to_in_use(&plan(&near, "")), None, "and among the first rows the list opens at its top");
    assert_eq!(presses_to(&plan(&far, ""), &in_use), walk(FIRST_SCREEN));
    assert_eq!(presses_to_in_use(&plan(&far, "")), walk(FIRST_SCREEN), "past them it is a walk");
    assert_eq!(presses_to_in_use(&plan(&control(long(60)), "")), None, "no model is in use");
}
