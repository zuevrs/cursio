//! How much the agent works at each stop of a track, over the range that the agent's own list has: the cells of the track (their light and their pace) follow it, and nothing
//! moves at the one stop that turns thinking off.

use crate::chat_options::{self, LevelRow, ModelControl};
use crate::chat_ui::effort_card::stops::Stops;
use crate::testkit::chat_options::fixtures;

fn control(who: &str, said: &serde_json::Value) -> ModelControl {
    chat_options::footer(who, &fixtures::learned(said)).model.expect("the agent has a model control")
}

/// A control of Claude's with these levels (value, label) and the first one lit.
fn with_levels(words: &[(&str, &str)]) -> ModelControl {
    let mut control = control("Claude", &fixtures::claude_code());
    control.levels = words.iter().enumerate().map(|(at, (value, label))| LevelRow { value: (*value).into(), label: (*label).into(), tip: None, current: at == 0 }).collect();
    control
}

fn stops_of(words: &[(&str, &str)]) -> Stops {
    Stops::of(&with_levels(words)).expect("a track")
}

fn strengths(stops: &Stops) -> Vec<f32> {
    (0..stops.len()).map(|at| stops.strength(at)).collect()
}

fn near(got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len(), "{got:?} against {want:?}");
    for (at, (got, want)) in got.iter().zip(want).enumerate() {
        assert!((got - want).abs() < 1e-5, "stop {at}: {got} where {want} was meant, in {got:?}");
    }
}

const THREE: [(&str, &str); 3] = [("low", "Low"), ("medium", "Medium"), ("high", "High")];
const SIX: [(&str, &str); 6] = [("off", "Off"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh")];
const EIGHT: [(&str, &str); 8] =
    [("none", "None"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Extra High"), ("max", "Max"), ("ultra", "Ultra")];
const EIGHT_ON: [(&str, &str); 8] =
    [("default", "Default"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Extra High"), ("max", "Max"), ("ultra", "Ultra")];

#[test]
fn the_strength_of_a_stop_is_its_step_among_the_stops_that_are_on_over_the_range_the_list_really_has() {
    near(&strengths(&stops_of(&THREE)), &[1.0 / 3.0, 2.0 / 3.0, 1.0]);
    near(&strengths(&stops_of(&SIX)), &[0.0, 0.2, 0.4, 0.6, 0.8, 1.0]);
    near(&strengths(&stops_of(&EIGHT)), &[0.0, 1.0 / 7.0, 2.0 / 7.0, 3.0 / 7.0, 4.0 / 7.0, 5.0 / 7.0, 6.0 / 7.0, 1.0]);
    near(&strengths(&stops_of(&EIGHT_ON)), &[0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0]);
}

#[test]
fn the_strength_only_rises_along_a_track_and_ends_at_all_of_it_whatever_the_length() {
    for (what, words) in [("three", &THREE[..]), ("six", &SIX[..]), ("eight", &EIGHT[..]), ("eight on", &EIGHT_ON[..])] {
        let stops = stops_of(words);
        let all = strengths(&stops);
        assert!(all.windows(2).all(|pair| pair[0] < pair[1]), "{what}: {all:?} rises at every stop");
        assert_eq!(*all.last().expect("a stop"), 1.0, "{what}: the top stop is all of it");
        assert!(all.iter().all(|&strength| (0.0..=1.0).contains(&strength)), "{what}: {all:?} stays between nothing and all");
    }
}

#[test]
fn only_the_stop_that_means_off_is_off_and_not_the_first_one_the_default_or_auto() {
    let six = stops_of(&SIX);
    assert_eq!(six.off, Some(0));
    assert_eq!(stops_of(&EIGHT).off, Some(0), "`None` is off as `Off` is");
    // The first Low, the first Minimal, a Default at the start and a track with no off stop at all are all on.
    for (what, words) in [("low", &THREE[..]), ("minimal first", &[("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium")][..]), ("default first", &EIGHT_ON[..])] {
        let stops = stops_of(words);
        assert_eq!(stops.off, None, "{what}: no stop is off");
        assert!(stops.strength(0) > 0.0, "{what}: the first stop is on");
        assert_eq!(stops.presence_at(0.0), 1.0, "{what}: the cells are all there at the first stop");
    }
    // An off stop that is not the first one (an own choice stands before it) is found by what it means, and the stops on either side of it are on.
    let odd = stops_of(&[("default", "Default"), ("off", "Off"), ("low", "Low"), ("high", "High")]);
    assert_eq!(odd.off, Some(1));
    near(&strengths(&odd), &[1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0]);
}

#[test]
fn the_levels_that_the_real_agents_say_are_off_where_they_say_off_and_on_where_they_say_auto_or_default() {
    let at = |who: &str, said: &serde_json::Value| Stops::of(&control(who, said)).unwrap_or_else(|| panic!("{who}: a track"));
    let (pi, omp, claude) = (at("pi", &fixtures::pi()), at("omp", &fixtures::omp_reasoning()), at("Claude", &fixtures::claude_code()));
    assert_eq!((pi.off, omp.off), (Some(0), Some(0)), "pi and omp say Off first");
    assert_eq!(omp.stops[1].label, "Auto");
    assert!(omp.strength(1) > 0.0, "omp's Auto is a level that works, not off");
    assert_eq!(omp.strength(1), 1.0 / (omp.len() - 1) as f32, "and the first step of what is on");
    assert_eq!(claude.off, None, "Claude has no off stop");
    assert_eq!(claude.strength(0), 1.0 / claude.len() as f32, "its Default is the first step");
    for who in [at("Cursor", &fixtures::cursor_select()), at("OpenCode", &fixtures::opencode()), at("dsh", &fixtures::dsh()), at("Codex", &fixtures::codex())] {
        assert_eq!(who.off, None, "no other real list has an off stop");
        assert_eq!(who.presence_at(0.0), 1.0);
    }
}

#[test]
fn a_handle_between_two_stops_has_the_strength_between_theirs_and_one_on_a_stop_has_its_own() {
    let six = stops_of(&SIX);
    for at in 0..six.len() {
        assert!((six.strength_at(six.place(at)) - six.strength(at)).abs() < 1e-5, "on stop {at}");
    }
    let halfway = (six.place(2) + six.place(3)) / 2.0;
    assert!((six.strength_at(halfway) - 0.5).abs() < 1e-5, "halfway between 0.4 and 0.6");
    let mut last = -1.0;
    for step in 0..=200 {
        let strength = six.strength_at(step as f32 / 200.0);
        assert!(strength >= last, "a handle that goes up never lowers the strength: {strength} after {last}");
        last = strength;
    }
    assert_eq!(six.strength_at(-0.5), 0.0, "before the first stop is the first stop");
    assert_eq!(six.strength_at(7.0), 1.0, "past the last stop is the last");
}

#[test]
fn the_cells_come_in_between_the_off_stop_and_the_next_and_are_all_there_from_the_next_stop_on() {
    let six = stops_of(&SIX);
    assert_eq!(six.presence_at(six.place(0)), 0.0, "none at the off stop, exactly");
    assert!((six.presence_at(six.place(1) / 2.0) - 0.5).abs() < 1e-5, "half of the way to the first stop on, half of them");
    for at in 1..six.len() {
        assert_eq!(six.presence_at(six.place(at)), 1.0, "all of them on stop {at}");
    }
    let mut last = 0.0;
    for step in 0..=100 {
        let there = six.presence_at(step as f32 / 100.0);
        assert!(there >= last, "they only come in as the handle leaves the off stop: {there} after {last}");
        last = there;
    }
    let odd = stops_of(&[("default", "Default"), ("off", "Off"), ("low", "Low"), ("high", "High")]);
    assert!(odd.presence_at(odd.place(1)) < 1e-6, "none at an off stop that is not the first");
    assert!(odd.presence_at(odd.place(0)) > 0.99 && odd.presence_at(odd.place(2)) > 0.99, "and all of them at the stops on either side");
}

#[test]
fn a_model_that_says_other_levels_has_its_own_range_and_nothing_of_the_one_before() {
    // omp on a model that reasons has six stops with off at the first; the same agent on a model that does not reason has no levels, and no track.
    let before = Stops::of(&control("omp", &fixtures::omp_reasoning())).expect("a track");
    assert_eq!(before.off, Some(0));
    assert!(Stops::of(&control("omp", &fixtures::omp_non_reasoning())).is_none(), "a model with no levels has no track and so no strength");
    // Claude's own five then three stops: the range is the new list's, the handle's stop is the new list's, and no off stop is left over.
    let five = Stops::of(&control("Claude", &fixtures::claude_code())).expect("five stops");
    let three = Stops::of(&with_levels(&THREE)).expect("three stops");
    assert_eq!((five.len(), three.len()), (5, 3));
    assert_eq!((three.off, three.current), (None, 0));
    near(&strengths(&three), &[1.0 / 3.0, 2.0 / 3.0, 1.0]);
    assert_eq!(three.strength_at(three.place(2)), 1.0, "the top of the new list is all of it, as the top of the old one was");
}
