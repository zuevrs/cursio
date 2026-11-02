//! The notification grid (`config::grid`, build106): every cell has a key and a default that is what Cursio did before the grid, and `fires` is
//! the one question that every path asks. The table of the sixteen cells is written out here whole, so that a change of a default is a change
//! of this file and not of a function that computes it.

use super::grid::{self, STATES, Standing, State, WAYS, Way, fires, fires_in, tone_in};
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

fn fired(config: &Config) -> [[bool; 4]; 4] {
    STATES.map(|state| WAYS.map(|way| fires(state, way, config)))
}

#[test]
fn a_file_that_says_nothing_of_the_grid_is_what_cursio_did_before_it() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("[notifications]\nbell = false\n").unwrap()] {
        assert_eq!(cells(&config.notifications), TODAY);
        assert_eq!(fired(&config), TODAY, "a cell speaks when its master is on, and both are on without a word in the file");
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
fn fires_is_asked_of_sixteen_cells_with_the_defaults_and_with_every_cell_turned_over() {
    // The defaults, from a file that is silent.
    assert_eq!(fired(&Config::default()), TODAY);
    // Every cell turned the other way: the table is the opposite, as long as both masters are on.
    let text: String = STATES
        .into_iter()
        .enumerate()
        .flat_map(|(row, state)| WAYS.into_iter().enumerate().map(move |(column, way)| format!("{} = {}\n", grid::key(state, way), !TODAY[row][column])))
        .collect();
    let turned = Config::parse(&format!("[notifications]\n{text}")).unwrap();
    assert_eq!(fired(&turned), TODAY.map(|row| row.map(|on| !on)));
    // Each cell alone, over the defaults: it is the only one of the sixteen that moves.
    for (row, state) in STATES.into_iter().enumerate() {
        for (column, way) in WAYS.into_iter().enumerate() {
            let alone = Config::parse(&format!("[notifications]\n{} = {}\n", grid::key(state, way), !TODAY[row][column])).unwrap();
            let mut expected = TODAY;
            expected[row][column] = !TODAY[row][column];
            assert_eq!(fired(&alone), expected, "{state:?} {way:?}");
        }
    }
}

#[test]
fn the_banner_cells_need_banners_and_the_badge_cells_need_the_dock_badge_and_the_others_need_nobody() {
    // Everything switched on in the grid, then each old master turned off alone.
    let all: String = STATES.into_iter().flat_map(|state| WAYS.map(move |way| format!("{} = true\n", grid::key(state, way)))).collect();
    let on = Config::parse(&format!("[notifications]\n{all}")).unwrap();
    assert_eq!(fired(&on), [[true; 4]; 4]);
    let no_banners = Config::parse(&format!("[notifications]\nenabled = false\n{all}")).unwrap();
    let wanted: [[bool; 4]; 4] = [[true, false, true, true]; 4];
    assert_eq!(fired(&no_banners), wanted, "Banners off: the banner column is silent and nothing else changes");
    let no_dock = Config::parse(&format!("dock_badge = false\n[notifications]\n{all}")).unwrap();
    assert_eq!(fired(&no_dock), [[true, true, false, true]; 4], "Dock badge off: the badge column is silent and nothing else changes");
    let neither = Config::parse(&format!("dock_badge = false\n[notifications]\nenabled = false\n{all}")).unwrap();
    assert_eq!(fired(&neither), [[true, false, false, true]; 4]);
    // Both masters off, and every cell off: nothing speaks at all.
    let none: String = STATES.into_iter().flat_map(|state| WAYS.map(move |way| format!("{} = false\n", grid::key(state, way)))).collect();
    let quiet = Config::parse(&format!("dock_badge = false\n[notifications]\nenabled = false\n{none}")).unwrap();
    assert_eq!(fired(&quiet), [[false; 4]; 4]);
}

#[test]
fn a_project_that_keeps_its_panes_quiet_silences_its_banners_and_leaves_the_rest_of_the_grid() {
    // `fires_in` is given the notifications as a folder says them: a project may say `enabled` (and four more keys, none of them a cell).
    let general = Config::parse("[notifications]\nneeds_sound = true\n").unwrap();
    let quiet = NotificationConfig { enabled: false, ..general.notifications.clone() };
    assert!(fires_in(State::Needs, Way::Banner, &general.notifications, true));
    assert!(!fires_in(State::Needs, Way::Banner, &quiet, true));
    assert!(fires_in(State::Needs, Way::Sound, &quiet, true), "a tone is the grid's, not the banners'");
    assert!(fires_in(State::Needs, Way::Mark, &quiet, true));
    assert!(!fires_in(State::Needs, Way::Badge, &quiet, false), "the Dock's own master is the person's, not the project's");
}

#[test]
fn an_old_config_file_acts_as_it_did_before_the_grid() {
    // A file written by a Cursio that had no grid: the five keys a person set, the two that came after, and the Dock's own.
    let old = "dock_badge = true\n\n[notifications]\nenabled = true\nbell = false\nprograms = true\nfinished_after = 30\nagent_idle = 5\nbanner_buttons = false\nlimit_reset = true\n";
    let config = Config::parse(old).unwrap();
    let n = &config.notifications;
    assert_eq!((n.enabled, n.bell, n.programs, n.finished_after, n.agent_idle, n.banner_buttons, n.limit_reset), (true, false, true, 30, 5, false, true));
    assert_eq!(fired(&config), TODAY, "every banner as before, the number counts what asks, every mark, no tone");
    // Banners off in an old file silenced the banners of the three states and nothing else, and it still does.
    let off = Config::parse("dock_badge = true\n[notifications]\nenabled = false\n").unwrap();
    assert_eq!(fired(&off), [[true, false, false, false], [true, false, true, false], [true, false, false, false], [true, false, false, false]]);
    // The Dock badge off in an old file took the number away, and it still does.
    let no_dock = Config::parse("dock_badge = false\n").unwrap();
    assert_eq!(fired(&no_dock), [[true, false, false, false], [true, true, false, false], [true, true, false, false], [true, true, false, false]]);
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

#[test]
fn a_tone_has_no_master_but_a_folder_that_keeps_its_panes_quiet_silences_it() {
    let general = Config::parse("[notifications]\nneeds_sound = true\ndone_sound = true\n").unwrap().notifications;
    let quiet = NotificationConfig { enabled: false, ..general.clone() };
    for state in STATES {
        assert_eq!(tone_in(state, &general, &general), general.cell(state, Way::Sound), "{state:?}: the cell, nothing more");
        assert!(!tone_in(state, &quiet, &general), "{state:?}: a folder that keeps its panes quiet has no tone either");
    }
    // The general `enabled = false` is the master of the banners and takes no tone away; nor does a folder that speaks in a quiet house.
    let banners_off = NotificationConfig { enabled: false, ..general.clone() };
    assert!(tone_in(State::Needs, &banners_off, &banners_off));
    assert!(tone_in(State::Done, &general, &banners_off), "a folder that says nothing of it in a house with the banners off");
    // A cell that is off is off for every folder.
    assert!(!tone_in(State::Error, &general, &general));
    assert!(!tone_in(State::Working, &general, &general));
}

#[test]
fn the_number_on_the_dock_adds_up_the_states_whose_badge_cell_is_on_and_nothing_else() {
    let standing = Standing { working: 3, needs: 2, error: 5, done: 7 };
    let today = Config::default();
    assert_eq!(grid::dock_number(standing, &today.notifications, today.dock_badge()), 2, "before the grid it was what asks, and it still is");
    // Each of the sixteen subsets of the four badge cells: the number is the sum of the counts of the states that are on.
    for subset in 0..16u32 {
        let lines: String = STATES
            .into_iter()
            .enumerate()
            .map(|(ix, state)| format!("{} = {}\n", grid::key(state, Way::Badge), subset & (1 << ix) != 0))
            .collect();
        let config = Config::parse(&format!("[notifications]\n{lines}")).unwrap();
        let expected: usize = STATES.into_iter().enumerate().filter(|(ix, _)| subset & (1 << ix) != 0).map(|(_, state)| standing.of(state)).sum();
        assert_eq!(grid::dock_number(standing, &config.notifications, true), expected, "subset {subset:04b}");
        assert_eq!(grid::dock_number(standing, &config.notifications, false), 0, "the Dock's own switch off takes the number away: {subset:04b}");
        assert_eq!(grid::dock_number(Standing::default(), &config.notifications, true), 0, "nothing stands, nothing is counted: {subset:04b}");
    }
}

#[test]
fn the_tabs_are_counted_for_the_dock_only_when_a_cell_other_than_needs_you_asks_for_it() {
    let today = Config::default();
    assert!(!grid::counts_the_tabs(&today.notifications, today.dock_badge()), "the default costs the window nothing");
    for state in [State::Working, State::Error, State::Done] {
        let config = Config::parse(&format!("[notifications]\n{} = true\n", grid::key(state, Way::Badge))).unwrap();
        assert!(grid::counts_the_tabs(&config.notifications, true), "{state:?}");
        assert!(!grid::counts_the_tabs(&config.notifications, false), "{state:?}: with the Dock's own switch off there is nothing to count");
    }
    let needs_only = Config::parse("[notifications]\nneeds_badge = true\nerror_badge = false\n").unwrap();
    assert!(!grid::counts_the_tabs(&needs_only.notifications, true), "what asks is read from the queue, not from the tabs");
}

#[test]
fn standing_counts_and_adds_by_state() {
    let mut standing = Standing::default();
    for state in [State::Needs, State::Needs, State::Done, State::Working, State::Error, State::Error, State::Error] {
        standing.add(state);
    }
    assert_eq!(STATES.map(|state| standing.of(state)), [1, 2, 3, 1]);
    assert_eq!(standing.plus(standing), Standing { working: 2, needs: 4, error: 6, done: 2 });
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
