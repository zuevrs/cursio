//! The models that an agent lists twice, with the usual window and with the long one (`windows_in`): a choice of the model option is read for the marker of the long window once, and
//! not again for each of the choices that it is compared with (b1785). An optimised build takes the call out of the comparison by itself, and a debug build, which is the one that the tests and a
//! person who builds from the source run, did not: a list of N choices asked for the marker of one choice up to N times. The calls are counted, so no clock is in it.

use super::{LONG_WINDOW_LOOKS, windows_in};
use crate::chat::{Choose, Setting};

/// The model option of an agent that lists these ids, the first one chosen.
fn model_with(values: &[&str]) -> Setting {
    Setting {
        id: "model".to_string(),
        name: "Model".to_string(),
        category: "model".to_string(),
        current: values.first().map(|first| first.to_string()).unwrap_or_default(),
        choices: values.iter().map(|value| Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    }
}

/// How many times the marker was looked for in an id while the pairs of `values` were found, and the pairs (the place of the usual id, the place of the long one).
fn looked_for(values: &[&str]) -> (usize, Vec<(usize, usize)>) {
    LONG_WINDOW_LOOKS.with(|looks| looks.set(0));
    let pairs = windows_in(&model_with(values)).iter().map(|windows| (windows.usual, windows.long)).collect();
    (LONG_WINDOW_LOOKS.with(std::cell::Cell::get), pairs)
}

#[test]
fn a_choice_is_read_for_the_marker_of_the_long_window_once_for_each_choice_of_the_list() {
    let values = ["default", "sonnet", "sonnet[1m]", "opus", "opus[1M]", "haiku[1M]", "gpt-5", "o3", "o3-mini", "claude-x", "claude-y", "claude-z"];
    let (looks, pairs) = looked_for(&values);
    assert_eq!(looks, values.len(), "one look for each of the {} ids, and not one for each of the ids that it is compared with", values.len());
    assert_eq!(pairs, [(1, 2), (3, 4)], "sonnet and opus are listed twice, in any case of the marker, and haiku[1M] has no haiku beside it");
}

#[test]
fn the_looks_do_not_grow_with_the_square_of_the_list_and_the_pairs_are_found_where_the_usual_id_comes_last() {
    // A long list of ids with no pair in it is the worst case of the old comparison: every id against every other.
    let many: Vec<String> = (0..60).map(|n| format!("model-{n}")).collect();
    let ids: Vec<&str> = many.iter().map(String::as_str).collect();
    let (looks, pairs) = looked_for(&ids);
    assert_eq!((looks, pairs.len()), (60, 0));
    // The long id before the usual one in the list is a pair as well.
    let (looks, pairs) = looked_for(&["sonnet[1m]", "other", "sonnet"]);
    assert_eq!((looks, pairs), (3, vec![(2, 0)]));
    // And an empty list asks nothing.
    assert_eq!(looked_for(&[]).0, 0);
}
