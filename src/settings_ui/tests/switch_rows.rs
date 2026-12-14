//! The row that each switch is drawn on (`rows_of_switches.tsv`, read by `rows::its_rows`), and what that makes of the doors of the palette: a switch has its command (`Enable` and `Disable`, or the one written by hand),
//! its row has no second line that only opens the page at it, and so exactly one door leads to each switch. Nothing here is read from the words that a switch's name and its row's
//! title share: the table says which row it is, and the windows that draw the pages say that the table is right (`window_tests/setting_doors.rs`).

use crate::config::Config;
use crate::settings_ui::{rows, switches};

#[test]
fn every_switch_is_drawn_on_one_row_of_its_own_page_and_no_row_has_two_switches() {
    let (mut lacking, mut twice) = (Vec::new(), Vec::new());
    let mut taken: Vec<(rows::Door, &str)> = Vec::new();
    for switch in switches::SWITCHES {
        let Some(door) = rows::row_of(switch) else {
            lacking.push(switch.id);
            continue;
        };
        assert_eq!(door.page, switch.page, "{}: the row of a switch is on the switch's own page", switch.id);
        // Mended to the NEW fact: the two keys of Secure Keyboard Entry are one choice on one row now, and each keeps its command (`rows::TWO_SWITCHES`); no other row has two switches.
        if let Some((_, other)) = taken.iter().find(|(known, _)| *known == *door).filter(|_| !rows::TWO_SWITCHES.contains(&(door.page, door.title))) {
            twice.push(format!("{} and {other}: {} on {}", switch.id, door.title, door.page.name()));
        }
        taken.push((*door, switch.id));
    }
    assert!(lacking.is_empty(), "a switch with no row in `rows_of_switches.tsv` that the table of doors has (add the line, with the title of the row that its page draws it on): {lacking:?}");
    assert!(twice.is_empty(), "two switches on one row: {twice:?}");
    for (page, title) in rows::HAS_ITS_OWN {
        assert!(!taken.iter().any(|(door, _)| door.page == page && door.title == title), "{title}: a row with a command of its own is not also a switch's");
    }
}

#[test]
fn the_table_of_rows_names_no_switch_that_the_table_of_switches_does_not_have_and_none_twice() {
    let mut seen: Vec<&str> = Vec::new();
    for (id, title) in rows::its_rows() {
        assert!(switches::SWITCHES.iter().any(|switch| switch.id == *id), "{id} ({title}): there is no such switch");
        assert!(!seen.contains(id), "{id} has two lines");
        seen.push(id);
    }
    assert_eq!(seen.len(), switches::SWITCHES.len(), "a line for each switch");
}

#[test]
fn exactly_one_door_leads_to_each_switch() {
    let commands = switches::facts_as(false, &Config::default());
    let listed = rows::listed();
    for switch in switches::SWITCHES {
        // The command is the palette's own, or the one written by hand that stands for the switch.
        let command = commands.iter().filter(|fact| fact.id == switch.id).count() + usize::from(matches!(switch.hand, switches::Hand::Own(_)));
        let row = rows::row_of(switch).unwrap_or_else(|| panic!("{}: no row", switch.id));
        let lines = listed.iter().filter(|door| ***door == *row).count();
        // Mended to the NEW fact: the switch of the window's fade is one of several controls of the row `Fade inactive panes`, so that row keeps its own line (`rows::STAYS_LISTED`).
        let own_line = usize::from(rows::STAYS_LISTED.contains(&switch.id));
        assert_eq!((command, lines), (1, own_line), "{}: one command, and no line for its row `{}` that only opens the page at it (but for a row that holds more than the switch)", switch.id, row.title);
    }
}
