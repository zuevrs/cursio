//! The stops of a card: which levels of an agent get one, in the agent's own order, and which stop is the agent's own default (`Recommended`).

use crate::chat_options::{self, LevelRow, ModelControl, fixtures};
use crate::chat_ui::effort_card::stops::{LEAST_STOPS, MOST_STOPS, Stops, is_own_choice, takes_a_card};

/// The model control of a stand-in agent's settings, as the menu reads it.
fn control(who: &str, said: &serde_json::Value) -> ModelControl {
    chat_options::footer(who, &fixtures::learned(said)).model.expect("the agent has a model control")
}

fn level(value: &str, label: &str, current: bool) -> LevelRow {
    LevelRow { value: value.into(), label: label.into(), tip: None, current }
}

/// A control of Claude's with these levels and the first one lit.
fn with_levels(words: &[(&str, &str)]) -> ModelControl {
    let mut control = control("Claude", &fixtures::claude_code());
    control.levels = words.iter().enumerate().map(|(at, (value, label))| level(value, label, at == 0)).collect();
    control
}

fn names(stops: &Stops) -> Vec<&str> {
    stops.stops.iter().map(|stop| stop.label.as_str()).collect()
}

#[test]
fn the_real_level_sets_of_the_agents_get_a_card_with_the_agents_own_words_in_the_agents_own_order() {
    let claude = Stops::of(&control("Claude", &fixtures::claude_code())).expect("Claude");
    assert_eq!(names(&claude), ["Default", "Low", "Medium", "High", "Max"]);
    let codex = Stops::of(&control("Codex", &fixtures::codex())).expect("Codex");
    assert_eq!(names(&codex), ["Low", "Medium", "High", "Extra High"]);
    let cursor = Stops::of(&control("Cursor", &fixtures::cursor_select())).expect("Cursor with a select");
    assert_eq!(names(&cursor), ["Low", "Medium", "High"]);
    let opencode = Stops::of(&control("OpenCode", &fixtures::opencode())).expect("OpenCode");
    assert_eq!(names(&opencode), ["Default", "High", "Max"]);
    let pi = Stops::of(&control("pi", &fixtures::pi())).expect("pi");
    assert_eq!(pi.len(), MOST_STOPS, "pi: Off to Xhigh, six stops");
    let omp = Stops::of(&control("omp", &fixtures::omp_reasoning())).expect("omp on a model that reasons");
    assert_eq!(omp.stops[0].label, "Off");
    assert_eq!(omp.stops[1].label, "Auto");
    let dsh = Stops::of(&control("dsh", &fixtures::dsh())).expect("dsh");
    assert_eq!(names(&dsh), ["Provider default", "Low", "Medium", "High"]);
}

#[test]
fn the_default_stop_is_the_agents_own_choice_and_an_agent_that_names_none_has_none() {
    let at = |who: &str, said: &serde_json::Value| Stops::of(&control(who, said)).expect(who).default;
    assert_eq!(at("Claude", &fixtures::claude_code()), Some(0), "Claude's Default is the first stop");
    assert_eq!(at("OpenCode", &fixtures::opencode()), Some(0), "OpenCode's Default");
    assert_eq!(at("dsh", &fixtures::dsh()), Some(0), "dsh's Provider default");
    assert_eq!(at("omp", &fixtures::omp_reasoning()), Some(1), "omp's Auto is the second stop, after Off");
    assert_eq!(at("Codex", &fixtures::codex()), None, "Codex names no default: nothing is called Recommended");
    assert_eq!(at("Cursor", &fixtures::cursor_select()), None, "Cursor names none");
    assert_eq!(at("pi", &fixtures::pi()), None, "pi names none");
}

#[test]
fn the_lit_level_is_the_stop_the_handle_starts_at() {
    for (who, said) in [("Claude", fixtures::claude_code()), ("Codex", fixtures::codex()), ("dsh", fixtures::dsh())] {
        let control = control(who, &said);
        let stops = Stops::of(&control).expect(who);
        let lit = control.levels.iter().position(|level| level.current).expect("a lit level");
        assert_eq!(stops.current, lit, "{who}");
        assert_eq!(stops.id, control.levels_id.clone().expect("an id"), "{who}: the card asks for a level by the id the agent gave");
    }
}

#[test]
fn what_a_track_cannot_say_keeps_the_rows_of_the_list() {
    // Seven levels are more than a finger is wide apart on a menu: the rows say them; six are the most.
    let seven = with_levels(&[("off", "Off"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("max", "Max")]);
    assert!(!takes_a_card(&seven), "seven levels");
    assert!(takes_a_card(&with_levels(&[("off", "Off"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh")])), "six are the most");
    // A name that is on no scale, a level out of its place and two of the same height have no track to stand along.
    let mut turbo = control("Claude", &fixtures::claude_code());
    turbo.levels.insert(2, level("turbo", "turbo", false));
    assert!(!takes_a_card(&turbo), "a word that is on no scale");
    assert!(!takes_a_card(&with_levels(&[("high", "High"), ("low", "Low"), ("medium", "Medium")])), "high before low");
    assert!(!takes_a_card(&with_levels(&[("low", "Low"), ("low2", "low"), ("high", "High")])), "two lows");
    assert!(!takes_a_card(&with_levels(&[("slow", "Slow"), ("fast", "Fast"), ("faster", "Faster")])), "words of no order");
    // One level with a rank and a ring is no scale either, and two levels are a switch or two rows, never a track.
    assert!(!takes_a_card(&with_levels(&[("default", "Default"), ("auto", "Auto"), ("high", "High")])), "a ring, a ring and one rank");
    assert!(!takes_a_card(&with_levels(&[("low", "Low"), ("high", "High")])), "two levels");
    assert!(!takes_a_card(&control("Cursor", &fixtures::cursor_boolean())), "Cursor's On and Off");
    assert!(!takes_a_card(&control("omp", &fixtures::omp_non_reasoning())), "omp's Off and Auto on a model that does not reason");
    assert_eq!((LEAST_STOPS, MOST_STOPS), (3, 6));
}

#[test]
fn no_level_lit_and_no_id_have_no_card() {
    let mut unlit = control("Claude", &fixtures::claude_code());
    unlit.levels.iter_mut().for_each(|level| level.current = false);
    assert!(!takes_a_card(&unlit), "no level in use: no place to put the handle");
    let mut nameless = control("Claude", &fixtures::claude_code());
    nameless.levels_id = None;
    assert!(!takes_a_card(&nameless), "no id to send the choice under");
}

#[test]
fn the_places_of_the_stops_are_even_along_the_track() {
    let stops = Stops::of(&control("Claude", &fixtures::claude_code())).expect("Claude");
    let places: Vec<f32> = (0..stops.len()).map(|index| stops.place(index)).collect();
    assert_eq!(places, [0.0, 0.25, 0.5, 0.75, 1.0]);
    let codex = Stops::of(&control("Codex", &fixtures::codex())).expect("Codex");
    assert_eq!((0..codex.len()).map(|index| codex.place(index)).collect::<Vec<_>>(), [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]);
}

#[test]
fn a_step_goes_one_stop_and_stops_at_the_ends() {
    let stops = Stops::of(&control("Codex", &fixtures::codex())).expect("Codex");
    assert_eq!(stops.step(0, 1), 1);
    assert_eq!(stops.step(1, -1), 0);
    assert_eq!(stops.step(0, -1), 0, "no stop before the first");
    assert_eq!(stops.step(stops.top(), 1), stops.top(), "none after the last");
    assert_eq!(stops.top(), 3);
}

#[test]
fn the_agents_own_choices_are_default_provider_default_and_auto() {
    assert!(is_own_choice(&level("default", "Default", false)));
    assert!(is_own_choice(&level("default", "Provider default", false)));
    assert!(is_own_choice(&level("auto", "Auto", false)));
    assert!(!is_own_choice(&level("low", "Low", false)));
    assert!(!is_own_choice(&level("off", "Off", false)), "Off is the bottom of the scale, not the agent's choice");
}
