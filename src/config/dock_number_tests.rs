//! The number on the Dock icon, from its two keys and the grid: the one rule `config::grid::dock_number` (`fix163`, t3). `dock_badge_counts`
//! (build105: `waiting` or `waiting_and_done`, his choice, which stands) is only the default of the Error and the Done Badge cells where the
//! file does not say them; a cell that the file says wins; `dock_badge = false` takes the whole Badge column away. The table here is every way
//! the three can meet, with the answer worked out by a plain count of tabs and not by the function that is checked, then the lit segment of
//! the row of Settings, and the round trips between the row and the grid through the file.

use super::grid::{self, Held, Standing, State, Way, dock_number, fires};
use super::{Config, DockCounts};
use crate::config_edit::{self, Pick};

/// How many asks wait. What asks is the queue's and is counted there, so no tab holds it; the Badge cell of Needs you is on in every file here.
const ASKS: usize = 2;

/// What the tabs of the window hold (a tab counts once, however many of these it holds): three tabs of one state, three of two or more, one
/// that is at work and one that holds nothing.
const TABS: [&[State]; 8] = [
    &[State::Done],
    &[State::Done],
    &[State::Error],
    &[State::Working],
    &[State::Done, State::Error],
    &[State::Done, State::Working],
    &[State::Working, State::Error, State::Done],
    &[],
];

fn held(states: &[State]) -> Held {
    states.iter().fold(Held::NONE, |held, state| held.with(*state))
}

fn standing() -> Standing {
    let mut standing = Standing::asking(ASKS);
    for tab in TABS {
        standing.add_tab(held(tab));
    }
    standing
}

/// The file that says these keys and nothing else of the matter: the choice, the two cells, and the master of the Badge column.
fn file(counts: Option<DockCounts>, error: Option<bool>, done: Option<bool>, badge: bool) -> String {
    let mut text = String::new();
    if let Some(counts) = counts {
        text += &format!("dock_badge_counts = \"{}\"\n", counts.word());
    }
    text += &format!("dock_badge = {badge}\n[notifications]\n");
    for (key, said) in [("error_badge", error), ("done_badge", done)] {
        if let Some(on) = said {
            text += &format!("{key} = {on}\n");
        }
    }
    text
}

/// What the number is, counted by hand: nothing with the master off, else the asks and each tab that holds a state whose cell is on. The
/// choice is what a cell is where the file does not say it. A tab at work is no business of the Dock by default (that cell is off).
fn by_hand(counts: Option<DockCounts>, error: Option<bool>, done: Option<bool>, badge: bool) -> usize {
    if !badge {
        return 0;
    }
    let implied = counts == Some(DockCounts::WaitingAndDone);
    let (error_on, done_on) = (error.unwrap_or(implied), done.unwrap_or(implied));
    let speaks = |state: &State| match state {
        State::Error => error_on,
        State::Done => done_on,
        _ => false,
    };
    ASKS + TABS.iter().filter(|tab| tab.iter().any(speaks)).count()
}

fn number_of(text: &str) -> usize {
    let config = Config::parse(text).expect("a config");
    dock_number(&standing(), &config.notifications, config.dock())
}

#[test]
fn the_number_is_what_the_key_the_two_cells_and_the_switch_make_it_in_every_way_they_can_meet() {
    let mut met = 0;
    for counts in [Some(DockCounts::Waiting), Some(DockCounts::WaitingAndDone), None] {
        for error in [None, Some(true), Some(false)] {
            for done in [None, Some(true), Some(false)] {
                for badge in [true, false] {
                    let text = file(counts, error, done, badge);
                    assert_eq!(number_of(&text), by_hand(counts, error, done, badge), "counts {counts:?}, Error cell {error:?}, Done cell {done:?}, badge {badge}");
                    met += 1;
                }
            }
        }
    }
    assert_eq!(met, 54, "three choices, three says of each of two cells, two says of the master");
}

#[test]
fn the_nine_ways_with_the_badge_on_are_these_numbers_and_with_the_badge_off_there_is_none() {
    // The asks are 2. Six tabs hold a finish or a failure: five hold a finish and three hold a failure, and two of them hold both.
    let waiting = Some(DockCounts::Waiting);
    let both = Some(DockCounts::WaitingAndDone);
    // (choice, what the file says of the Error and the Done cell, the number)
    let table: [(Option<DockCounts>, Option<bool>, usize); 9] = [
        (waiting, None, 2),
        (waiting, Some(true), 2 + 6),
        (waiting, Some(false), 2),
        (both, None, 2 + 6),
        (both, Some(true), 2 + 6),
        (both, Some(false), 2),
        (None, None, 2),
        (None, Some(true), 2 + 6),
        (None, Some(false), 2),
    ];
    for (counts, cells, number) in table {
        assert_eq!(number_of(&file(counts, cells, cells, true)), number, "counts {counts:?}, both cells {cells:?}");
        assert_eq!(number_of(&file(counts, cells, cells, false)), 0, "counts {counts:?}, both cells {cells:?}: the switch is off");
    }
}

#[test]
fn the_choice_is_only_the_default_of_the_two_cells_and_a_cell_the_file_says_wins_either_way() {
    let cells = |text: &str| {
        let config = Config::parse(text).expect("a config");
        [State::Working, State::Needs, State::Error, State::Done].map(|state| fires(state, Way::Badge, &config))
    };
    // Order: Working, Needs, Error, Done.
    assert_eq!(cells(""), [false, true, false, false], "nothing said: only what asks");
    assert_eq!(cells("dock_badge_counts = \"waiting\"\n"), [false, true, false, false]);
    assert_eq!(cells("dock_badge_counts = \"waiting_and_done\"\n"), [false, true, true, true], "the choice turns the two on and no other cell");
    assert_eq!(cells("dock_badge_counts = \"waiting_and_done\"\n[notifications]\ndone_badge = false\n"), [false, true, true, false], "a cell that is said wins");
    assert_eq!(cells("dock_badge_counts = \"waiting\"\n[notifications]\nerror_badge = true\n"), [false, true, true, false], "and wins the other way");
    assert_eq!(cells("[notifications]\nworking_badge = true\nneeds_badge = false\n"), [true, false, false, false], "the other two cells are the grid's alone");
}

#[test]
fn the_row_is_lit_only_while_the_grid_says_what_the_choice_says() {
    for counts in [Some(DockCounts::Waiting), Some(DockCounts::WaitingAndDone), None] {
        for error in [None, Some(true), Some(false)] {
            for done in [None, Some(true), Some(false)] {
                let config = Config::parse(&file(counts, error, done, true)).expect("a config");
                let choice = config.dock_badge_counts();
                let implied = choice.ended_too();
                let agrees = error.unwrap_or(implied) == implied && done.unwrap_or(implied) == implied;
                assert_eq!(config.dock_counts_row(), agrees.then_some(choice), "counts {counts:?}, Error cell {error:?}, Done cell {done:?}");
            }
        }
    }
    // Spot checks, each in words.
    let row = |text: &str| Config::parse(text).expect("a config").dock_counts_row();
    assert_eq!(row(""), Some(DockCounts::Waiting), "a file that says nothing");
    assert_eq!(row("dock_badge_counts = \"waiting_and_done\"\n"), Some(DockCounts::WaitingAndDone));
    assert_eq!(row("[notifications]\ndone_badge = true\n"), None, "the Done cell on alone: the row cannot say that");
    assert_eq!(row("[notifications]\nerror_badge = true\ndone_badge = true\n"), None, "both on, against the choice that is not said: the file says a cell against the row");
    assert_eq!(row("dock_badge_counts = \"waiting\"\n[notifications]\ndone_badge = false\n"), Some(DockCounts::Waiting), "a cell that is said and agrees");
    assert_eq!(row("dock_badge = false\ndock_badge_counts = \"waiting_and_done\"\n"), Some(DockCounts::WaitingAndDone), "the master has no say in what the row shows");
}

const OLD: &str = "# my config\nfont_size = 14 # keep\n\n[notifications]\nbell = false # keep\n\n[terminal]\nscrollback = 5000\n";

fn pressed(text: &str, pick: Pick) -> String {
    config_edit::apply(text, &pick.changes()).expect("it is written")
}

/// Every line of `old` is in `written`, in its order, as it was.
fn keeps_every_line(old: &str, written: &str) {
    let mut rest = written.lines();
    for line in old.lines() {
        assert!(rest.any(|written| written == line), "{line:?} is gone from {written:?}");
    }
}

#[test]
fn a_press_on_the_row_is_read_by_the_grid_and_a_press_on_a_cell_is_read_by_the_row() {
    // The row, on a file that says no cell: one line is added, every other byte stays, no cell is written, and the grid reads both cells on.
    let both = pressed(OLD, Pick::DockBadgeCounts(DockCounts::WaitingAndDone));
    keeps_every_line(OLD, &both);
    assert_eq!(both.lines().count(), OLD.lines().count() + 1, "{both}");
    assert!(both.contains("dock_badge_counts = \"waiting_and_done\""), "{both}");
    assert!(!both.contains("error_badge") && !both.contains("done_badge"), "{both}");
    let config = Config::parse(&both).expect("a config");
    assert_eq!(config.dock_counts_row(), Some(DockCounts::WaitingAndDone));
    assert!(fires(State::Error, Way::Badge, &config) && fires(State::Done, Way::Badge, &config));

    // A cell, in the grid: the Done cell goes off. The Error cell is still on by the choice, so the row has no choice to show.
    let apart = pressed(&both, Pick::NotifyCell(State::Done, Way::Badge, false));
    keeps_every_line(&both, &apart);
    assert!(apart.contains("done_badge = false"), "{apart}");
    let config = Config::parse(&apart).expect("a config");
    assert!(fires(State::Error, Way::Badge, &config) && !fires(State::Done, Way::Badge, &config));
    assert_eq!(config.dock_counts_row(), None, "the Error cell on and the Done cell off is something the row cannot say");

    // The row again: the cell that the file says is moved where it is, once, and the row is lit again.
    let again = pressed(&apart, Pick::DockBadgeCounts(DockCounts::WaitingAndDone));
    assert_eq!(again.matches("done_badge").count(), 1, "moved in place, not written twice: {again}");
    assert!(again.contains("done_badge = true") && !again.contains("error_badge"), "{again}");
    assert_eq!(Config::parse(&again).expect("a config").dock_counts_row(), Some(DockCounts::WaitingAndDone));

    // The other choice turns both off, in place, and still writes no cell that the file did not say.
    let waiting = pressed(&again, Pick::DockBadgeCounts(DockCounts::Waiting));
    assert!(waiting.contains("done_badge = false") && !waiting.contains("error_badge"), "{waiting}");
    let config = Config::parse(&waiting).expect("a config");
    assert_eq!(config.dock_counts_row(), Some(DockCounts::Waiting));
    assert!(!fires(State::Error, Way::Badge, &config) && !fires(State::Done, Way::Badge, &config));
}

#[test]
fn two_cells_ticked_in_the_grid_against_a_choice_that_is_not_said_show_no_choice_until_the_row_is_pressed() {
    let ticked = pressed(&pressed(OLD, Pick::NotifyCell(State::Error, Way::Badge, true)), Pick::NotifyCell(State::Done, Way::Badge, true));
    let config = Config::parse(&ticked).expect("a config");
    assert_eq!(dock_number(&standing(), &config.notifications, config.dock()), ASKS + 6, "the cells are the truth for what the number counts");
    assert_eq!(config.dock_counts_row(), None, "and the row, which the file's choice does not say, shows none lit");
    // A press on the row puts the choice in step with the cells: the number does not move, the row is lit.
    let by_row = pressed(&ticked, Pick::DockBadgeCounts(DockCounts::WaitingAndDone));
    keeps_every_line(&ticked, &by_row);
    let config = Config::parse(&by_row).expect("a config");
    assert_eq!(config.dock_counts_row(), Some(DockCounts::WaitingAndDone));
    assert_eq!(dock_number(&standing(), &config.notifications, config.dock()), ASKS + 6);
    // A press on the other segment turns the two cells off in place and the number is the asks.
    let off = pressed(&by_row, Pick::DockBadgeCounts(DockCounts::Waiting));
    let config = Config::parse(&off).expect("a config");
    assert_eq!(config.dock_counts_row(), Some(DockCounts::Waiting));
    assert_eq!(dock_number(&standing(), &config.notifications, config.dock()), ASKS);
}

#[test]
fn a_tab_is_counted_once_however_many_states_it_holds_and_what_asks_is_not_a_tab() {
    let config = Config::parse(&file(Some(DockCounts::WaitingAndDone), None, None, true)).expect("a config");
    let number = |standing: &Standing| dock_number(standing, &config.notifications, config.dock());
    let mut one = Standing::asking(1);
    one.add_tab(held(&[State::Done, State::Error]));
    assert_eq!(number(&one), 2, "one ask and one tab that holds a finish and a failure");
    let mut two = Standing::asking(2);
    two.add_tab(held(&[State::Done]));
    two.add_tab(held(&[]));
    two.add_tab(held(&[State::Needs]));
    assert_eq!(number(&two), 3, "a tab that holds nothing is nothing, and a tab does not hold what asks: the queue counts that");
    assert_eq!(number(&one.plus(two)), 5, "the tabs of two computers add up");
    assert!(grid::counts_the_tabs(&config.notifications, config.dock()));
}

#[test]
fn a_count_that_is_hostile_does_not_wrap() {
    let config = Config::parse(&file(Some(DockCounts::WaitingAndDone), None, None, true)).expect("a config");
    let huge = Standing { asks: usize::MAX, tabs: [usize::MAX; 8] };
    assert_eq!(dock_number(&huge, &config.notifications, config.dock()), usize::MAX);
    assert_eq!(dock_number(&huge.plus(huge), &config.notifications, config.dock()), usize::MAX);
    let mut few = Standing::asking(usize::MAX);
    few.add_tab(held(&[State::Done]));
    assert_eq!(dock_number(&few, &config.notifications, config.dock()), usize::MAX, "the asks and one tab do not come to nothing");
}
