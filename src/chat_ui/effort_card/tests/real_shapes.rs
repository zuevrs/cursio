//! The effort words of the real answers (2026-10-29, and 2026-11-10 for Claude and Codex, whose cards were moved) read through the stops of the card
//! (fix130, g6, the part of the table of `vendors::real_shapes_tests` that only the window's own code can see: `stops` is private to this folder).
//!
//! The four files are the ones that the table of the cards is tied to (`src/vendors/fixtures/`, ids and names only, read from `claude-agent-acp 0.102.0`,
//! `codex-acp 2.6.0`, `omp 18.13.3` and `dsh 0.1.5-rc.2` with no prompt). pi has no row here: its file (2026-12-08, signed in) holds the one level `off`, the only
//! one that the model in force takes, so there is no stop to put a word on. `real_levels.txt` and the fixtures of `stops.rs` are older captures; they are not touched here, and what they say beside
//! these files is in the report of the pack.

use crate::chat_options;
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::effort_card::stops::{Stops, takes_a_card};
use crate::vendors::VendorId;
use serde_json::Value;

/// One agent: what the Thread calls it, its file, and what its levels must be when they are read by the stops.
struct Level {
    who: &'static str,
    vendor: VendorId,
    text: &'static str,
    /// The id of the option that holds the levels.
    option: &'static str,
    /// The value that is on.
    current: &'static str,
    /// The values that are the agent's own choice (`Default`, `Auto`), which stand at the stop that the card calls `Recommended`.
    own: &'static [&'static str],
    /// The value of the top stop, the one that the show plays at.
    top: &'static str,
}

const LEVELS: [Level; 4] = [
    Level { who: "Claude", vendor: VendorId::Claude, text: include_str!("../../../../core/src/vendors/fixtures/claude.json"), option: "effort", current: "default", own: &["default"], top: "max" },
    Level { who: "Codex", vendor: VendorId::Codex, text: include_str!("../../../../core/src/vendors/fixtures/codex.json"), option: "reasoning_effort", current: "ultra", own: &[], top: "ultra" },
    Level { who: "omp", vendor: VendorId::Omp, text: include_str!("../../../../core/src/vendors/fixtures/omp.json"), option: "thinking", current: "high", own: &["auto"], top: "high" },
    Level { who: "dsh", vendor: VendorId::Dsh, text: include_str!("../../../../core/src/vendors/fixtures/dsh.json"), option: "reasoning_effort", current: "high", own: &[], top: "max" },
];

fn file_of(level: &Level) -> Value {
    serde_json::from_str(level.text).unwrap_or_else(|error| panic!("{}: {error}", level.who))
}

/// The values of the option that holds the levels, in the agent's own order.
fn said_values(file: &Value, option: &str) -> Vec<String> {
    let found = file["configOptions"].as_array().into_iter().flatten().find(|item| item["id"] == option).unwrap_or_else(|| panic!("no option `{option}`"));
    found["options"].as_array().into_iter().flatten().filter_map(|row| row["value"].as_str()).map(str::to_string).collect()
}

#[test]
fn every_level_that_a_real_agent_says_gets_its_own_stop_in_its_own_order() {
    for level in &LEVELS {
        let file = file_of(level);
        let said = said_values(&file, level.option);
        let control = chat_options::footer(level.who, &fixtures::learned(&file)).model.unwrap_or_else(|| panic!("{}: a model control", level.who));
        let values: Vec<&str> = control.levels.iter().map(|row| row.value.as_str()).collect();
        assert_eq!(values, said, "{}: the rows of the levels are the agent's values, none made up and none left out", level.who);
        assert!(takes_a_card(&control), "{}: the levels have an order that the stops know, so the card is drawn and not a list of rows", level.who);
        let stops = Stops::of(&control).unwrap_or_else(|| panic!("{}: stops", level.who));
        let stopped: Vec<&str> = stops.stops.iter().map(|stop| stop.value.as_str()).collect();
        assert_eq!(stopped, said, "{}: a stop for each level, in the agent's order", level.who);
        assert_eq!(stops.id, level.option, "{}: the stops ask the agent by the option that holds them", level.who);
        assert_eq!(stops.stops[stops.current].value, level.current, "{}: the handle stands where the agent is", level.who);
        assert_eq!(stops.stops[stops.top()].value, level.top, "{}: the top stop is the agent's last level", level.who);
        let own: Vec<&str> = stops.stops.iter().filter(|stop| stop.own).map(|stop| stop.value.as_str()).collect();
        assert_eq!(own, level.own, "{}: the stops that are the agent's own choice", level.who);
        assert_eq!(stops.default.is_some(), !level.own.is_empty(), "{}: `Recommended` stands only where the agent has a choice of its own", level.who);
    }
}

#[test]
fn only_claudes_card_renames_its_top_stop_and_the_adapter_of_today_calls_that_stop_max() {
    let named: Vec<&str> = VendorId::ALL.iter().filter(|vendor| vendor.spec().effort_look.word.is_some()).map(|vendor| vendor.spec().key).collect();
    assert_eq!(named, ["claude"], "the cards that give their top stop a word of their own");
    assert_eq!(VendorId::Claude.spec().effort_look.word, Some("Ultrathink"));
    // The word of the card is drawn in place of the level's own name at the top stop (`card.rs`); the adapter's own name for that stop is `Max`, and
    // the switch `ultracode` that it also offers is a different thing (a boolean of the model, a row of the menu). This pins what is TRUE: the owner
    // is told (report of fix130, `Listed for the owner`), the card is not changed here.
    let claude = LEVELS.iter().find(|level| level.vendor == VendorId::Claude).expect("Claude's file");
    let control = chat_options::footer(claude.who, &fixtures::learned(&file_of(claude))).model.expect("a model control");
    let stops = Stops::of(&control).expect("stops");
    assert_eq!(stops.stops[stops.top()].label, "Max");
    assert!(!VendorId::Claude.spec().effort_look.word.is_some_and(|word| word.eq_ignore_ascii_case(&stops.stops[stops.top()].label)));
}
