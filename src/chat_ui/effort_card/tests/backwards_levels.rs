//! A list that an agent gives from the most to the least is the same scale (his A1062, 2026-11-22: «хули у нас для грока настройки не как везде? с эффортом»): Grok words its levels
//! `Extra High`, `High`, `Medium`, `Low` on its wire (`acp/tests/grok_dialect.rs`), and its menu kept the row `Effort` with a plain list where every other agent has the track. The track
//! reads such a list from its other end, the least at the left, each word and value as the agent gave it.

use crate::chat_options::{self, LevelRow, ModelControl};
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::effort_card::stops::{Stops, takes_a_card};

/// The model control of a stand-in agent, with these levels (value and label) and the one named `lit` in use.
fn with_levels(words: &[(&str, &str)], lit: &str) -> ModelControl {
    let mut control = chat_options::footer("Claude", &fixtures::learned(&fixtures::claude_code())).model.expect("the agent has a model control");
    control.levels = words.iter().map(|(value, label)| LevelRow { value: (*value).into(), label: (*label).into(), tip: None, current: *value == lit }).collect();
    control
}

const GROK: [(&str, &str); 4] = [("xhigh", "Extra High"), ("high", "High"), ("medium", "Medium"), ("low", "Low")];

#[test]
fn levels_listed_from_the_most_to_the_least_get_the_track_read_from_the_least() {
    let control = with_levels(&GROK, "low");
    assert!(takes_a_card(&control), "Grok's four levels have the track");
    let stops = Stops::of(&control).expect("a track");
    let labels: Vec<&str> = stops.stops.iter().map(|stop| stop.label.as_str()).collect();
    let values: Vec<&str> = stops.stops.iter().map(|stop| stop.value.as_str()).collect();
    assert_eq!(labels, ["Low", "Medium", "High", "Extra High"], "the least at the left, each word as the agent gave it");
    assert_eq!(values, ["low", "medium", "high", "xhigh"], "the values are the agent's: a choice is asked for by them");
    assert_eq!((stops.current, stops.default), (0, None), "the handle stands at the level in use, now the first stop; Grok names no default");
    assert_eq!(stops.id, control.levels_id.clone().expect("an id"), "a level is asked for by the id the agent gave");
    // Wherever the level in use stands in the agent's list, the handle stands on it.
    assert_eq!(Stops::of(&with_levels(&GROK, "xhigh")).expect("a track").current, 3);
    assert_eq!(Stops::of(&with_levels(&GROK, "medium")).expect("a track").current, 1);
}

#[test]
fn a_list_that_goes_neither_way_or_is_two_levels_keeps_its_rows() {
    assert!(!takes_a_card(&with_levels(&[("high", "High"), ("low", "Low"), ("medium", "Medium")], "low")), "high, low, medium has no order either way");
    assert!(!takes_a_card(&with_levels(&[("xhigh", "Extra High"), ("high", "High")], "high")), "two levels are a switch, never a track");
    assert!(!takes_a_card(&with_levels(&[("max", "Max"), ("ultra", "Ultra"), ("high", "High")], "high")), "ultra is over max, so high after them is out of its place");
}
