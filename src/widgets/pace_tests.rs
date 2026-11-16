//! The pace of what never ends (F09): the breathing dot, the word that shimmers, the grid of dots and the ripples of the empty window ask a timer for
//! their next frame at 24 a second (12 for the grid), and on a Mac that runs on its battery, that is in Low Power Mode or that says it is hot they ask
//! for fewer: 24, 12, 6. A test never reads the machine that it runs on (`pace::assume` says what machine it is on), so what it pins does not depend on
//! the laptop it runs on.

use super::pace::{self, Machine};
use super::{Motion, shimmer, shimmer_pace};
use gpui_kit::ThermalState;
use std::path::{Path, PathBuf};

fn on_battery() -> Machine {
    Machine { battery: true, ..Machine::default() }
}

fn low_power() -> Machine {
    Machine { low_power: true, ..Machine::default() }
}

fn hot() -> Machine {
    Machine { hot: true, ..Machine::default() }
}

#[test]
fn on_power_every_loop_keeps_the_whole_of_its_pace() {
    for full in [Motion::PULSE_FPS, Motion::DOT_FPS, shimmer::SHIMMER_FPS] {
        assert_eq!(pace::pace_for(full, Machine::default()), full);
    }
}

#[test]
fn on_the_battery_a_loop_asks_for_half_of_its_frames() {
    assert_eq!(pace::pace_for(Motion::PULSE_FPS, on_battery()), 12.0, "the dot and the shimmer: 24 become 12");
    assert_eq!(pace::pace_for(Motion::DOT_FPS, on_battery()), 6.0, "the grid of dots: 12 become 6");
}

#[test]
fn in_low_power_mode_or_where_the_machine_is_hot_a_loop_asks_for_a_quarter() {
    for machine in [low_power(), hot(), Machine { battery: true, low_power: true, hot: true }] {
        assert_eq!(pace::pace_for(Motion::PULSE_FPS, machine), 6.0, "{machine:?}: 24 become 6, and the battery under it makes no eighth");
        assert_eq!(pace::pace_for(Motion::DOT_FPS, machine), 3.0, "{machine:?}: 12 become 3");
    }
}

#[test]
fn what_saves_all_it_can_still_moves_and_a_loop_that_began_with_less_keeps_its_own() {
    assert_eq!(pace::pace_for(4.0, low_power()), 2.0, "a quarter of 4 is under the least, which is two frames a second");
    assert_eq!(pace::pace_for(1.0, low_power()), 1.0, "a loop of one frame a second is not asked for two");
}

#[test]
fn every_loop_that_never_ends_asks_through_the_pace_of_the_machine_it_is_on() {
    for (machine, pulse, shimmer_fps) in [(Machine::default(), 24.0, 24.0), (on_battery(), 12.0, 12.0), (low_power(), 6.0, 6.0), (hot(), 6.0, 6.0)] {
        let _on = pace::assume(machine);
        assert_eq!(super::pulse().max_fps, Some(pulse), "the breathing dot on {machine:?}");
        assert_eq!(shimmer_pace().max_fps, Some(shimmer_fps), "the shimmer on {machine:?}");
        assert_eq!(Motion::paced(Motion::DOT_FPS), pulse / 2.0, "the grid of dots on {machine:?}");
    }
    assert_eq!(super::pulse().max_fps, Some(24.0), "and a test that has not said what machine it is on is on power");
}

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_loop_asks_for_its_frames_at_a_pace_of_its_own() {
    let mut files = Vec::new();
    rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let mut asks = Vec::new();
    for path in files {
        let name = path.to_string_lossy().to_string();
        if name.ends_with("_tests.rs") || name.ends_with("/tests.rs") || name.contains("/tests/") || name.contains("/window_tests/") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for (ix, line) in text.lines().enumerate() {
            if line.contains(".with_max_fps(") && !line.trim_start().starts_with("//") {
                asks.push((name.clone(), ix + 1, line.contains("Motion::paced(")));
            }
        }
    }
    let own: Vec<_> = asks.iter().filter(|(_, _, through)| !through).collect();
    assert!(own.is_empty(), "a loop that asks a timer for its frames asks through `Motion::paced`, so that a Mac that saves power slows it: {own:?}");
    assert!(asks.len() >= 4, "the four loops are found (the dot, the shimmer, the grid and the ripples): {asks:?}");
}

#[test]
fn the_heat_that_the_platform_tells_is_what_the_next_read_of_the_machine_says() {
    pace::note_thermal(ThermalState::Serious);
    assert!(pace::read_now().hot, "serious is hot enough to slow the loops");
    pace::note_thermal(ThermalState::Fair);
    assert!(!pace::read_now().hot, "fair only asks for less work that can wait, which a loop is not");
    pace::note_thermal(ThermalState::Critical);
    assert!(pace::read_now().hot);
    pace::note_thermal(ThermalState::Nominal);
    assert!(!pace::read_now().hot, "and when the machine cools the loops come back to their pace");
}

#[test]
fn the_system_answers_for_the_power_source_and_for_low_power_mode() {
    // What the answers are depends on the Mac that runs this, so only that they come is looked at: a share is always a part of the pace and never none of it.
    let machine = pace::read_now();
    assert!(pace::share(machine) > 0.0 && pace::share(machine) <= 1.0, "{machine:?}");
}
