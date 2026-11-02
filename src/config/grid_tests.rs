//! The notification grid (`config::grid`, build106): every cell has a key and a default that is what Cursio did before the grid. The table of
//! the sixteen cells is written out here whole, so that a change of a default is a change of this file and not of a function that computes it.

use super::grid::{self, STATES, State, WAYS, Way};
use super::{Config, NotificationConfig};
use crate::config_edit::{self, Pick};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// What each cell is when the file says nothing, row by row (working, needs, error, done) and column by column (mark, banner, badge, sound).
const TODAY: [[bool; 4]; 4] = [
    [true, false, false, false],
    [true, true, true, false],
    [true, true, false, false],
    [true, true, false, false],
];

fn cells(config: &NotificationConfig) -> [[bool; 4]; 4] {
    STATES.map(|state| WAYS.map(|way| config.cell(state, way)))
}

#[test]
fn a_file_that_says_nothing_of_the_grid_is_what_cursio_did_before_it() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("[notifications]\nbell = false\n").unwrap()] {
        assert_eq!(cells(&config.notifications), TODAY);
    }
}

#[test]
fn every_cell_has_a_key_of_its_own_in_notifications_and_no_other_cell_moves_with_it() {
    for (row, state) in STATES.into_iter().enumerate() {
        for (column, way) in WAYS.into_iter().enumerate() {
            let key = grid::key(state, way);
            assert_eq!(key, format!("{}_{}", state.word(), way.word()));
            let flipped = !TODAY[row][column];
            let config = Config::parse(&format!("[notifications]\n{key} = {flipped}\n")).unwrap();
            let mut expected = TODAY;
            expected[row][column] = flipped;
            assert_eq!(cells(&config.notifications), expected, "{key}");
            assert_eq!(config.notifications.bell, NotificationConfig::default().bell, "{key} touches no other key");
        }
    }
    let keys: std::collections::HashSet<&str> = STATES.into_iter().flat_map(|state| WAYS.map(move |way| grid::key(state, way))).collect();
    assert_eq!(keys.len(), 16, "sixteen cells, sixteen keys");
}

#[test]
fn a_cell_that_is_not_a_switch_is_a_mistake_of_the_file_and_the_file_is_not_taken() {
    assert!(Config::parse("[notifications]\ndone_sound = 3\n").is_err());
    assert!(Config::parse("[notifications]\nneeds_banner = \"yes\"\n").is_err());
}

#[test]
fn a_cell_written_from_the_window_changes_that_line_and_leaves_every_other_byte_of_an_old_file() {
    let old = "# my config\nfont_size = 14 # keep\n\n[notifications]\nenabled = true # banners\nbell = false\n\n[terminal]\nscrollback = 5000\n";
    let written = config_edit::apply(old, &Pick::NotifyCell(State::Done, Way::Sound, true).changes()).unwrap();
    assert!(written.contains("done_sound = true"), "{written}");
    // Every line that was there is there, in its order, as it was.
    let mut rest = written.lines();
    for line in old.lines() {
        assert!(rest.any(|written| written == line), "{line:?} is gone from {written:?}");
    }
    // The cell is read back, and it is the only one that moved.
    let config = Config::parse(&written).unwrap();
    let mut expected = TODAY;
    expected[3][3] = true;
    assert_eq!(cells(&config.notifications), expected);
    assert!(!config.notifications.bell && config.notifications.enabled);
    // And back again.
    let back = config_edit::apply(&written, &Pick::NotifyCell(State::Done, Way::Sound, false).changes()).unwrap();
    assert_eq!(cells(&Config::parse(&back).unwrap().notifications), TODAY);
}

#[test]
fn the_cells_are_in_the_template_at_their_defaults_and_in_the_reference_by_name() {
    let sample = sample_with_the_grid_on();
    let config = Config::parse(&sample).unwrap();
    assert_eq!(cells(&config.notifications), TODAY, "the sample says each cell as it stands");
    for (row, state) in STATES.into_iter().enumerate() {
        for (column, way) in WAYS.into_iter().enumerate() {
            let key = grid::key(state, way);
            assert!(super::TEMPLATE.contains(&format!("# {key} = {}\n", TODAY[row][column])), "the sample has no line for {key}");
            assert!(REFERENCE.contains(&format!("`{key}`")), "docs/REFERENCE.md has no word for `{key}`");
        }
    }
    // The master of the badge cells is told in its own row, with the cells.
    let row = REFERENCE.lines().find(|line| line.starts_with("| `dock_badge` |")).expect("a row for dock_badge");
    assert!(row.contains("master") && row.contains("badge"), "{row}");
}

/// The sample file with its `[notifications]` table and the lines of the grid uncommented, as a person would turn it on.
fn sample_with_the_grid_on() -> String {
    let mut text = super::TEMPLATE.replace("# [notifications]", "[notifications]");
    for state in STATES {
        for way in WAYS {
            let key = grid::key(state, way);
            let at = text.find(&format!("# {key} = ")).unwrap_or_else(|| panic!("no line for {key}"));
            text.replace_range(at..at + 2, "");
        }
    }
    text
}
