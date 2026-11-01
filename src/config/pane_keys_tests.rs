//! The keys of the pane pack (`build107_rex_p1a_panes_focus_and_fade`): `autobalance_panes` (t1). Each is as it always was unless the file says, a word that is
//! not one of the choices is told and not guessed at, the choice of Settings writes its key once and leaves the rest of the file as the person wrote it, and the
//! reference has the row. The windows that read them have their own tests.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn row_of(key: &str) -> &'static str {
    let start = format!("| `{key}` |");
    REFERENCE.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("REFERENCE.md has no row for `{key}`"))
}

#[test]
fn autobalance_is_off_unless_the_file_says_true() {
    assert!(!Config::default().autobalance_panes);
    assert!(!Config::parse("").unwrap().autobalance_panes);
    assert!(Config::parse("autobalance_panes = true").unwrap().autobalance_panes);
    assert!(!Config::parse("autobalance_panes = false").unwrap().autobalance_panes);
    assert!(Config::parse("autobalance_panes = \"yes\"").is_err(), "a word is not a yes or a no");
}

#[test]
fn autobalance_is_said_in_the_template_in_a_comment_and_written_by_nothing_else() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# autobalance_panes")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert!(!Config::parse(&line).unwrap().autobalance_panes, "the template's line is the default");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("autobalance_panes")), "nothing is written until the switch is pressed");
}

#[test]
fn the_switch_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        let on = apply(start, &Pick::AutobalancePanes(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().autobalance_panes, "{on}");
        assert_eq!(on.lines().filter(|line| line.starts_with("autobalance_panes = ")).count(), 1, "{on}");
        let off = apply(&on, &Pick::AutobalancePanes(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().autobalance_panes, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("autobalance_panes = ")).count(), 1, "{off}");
    }
}

#[test]
fn the_switch_leaves_the_rest_of_the_file_as_the_person_wrote_it() {
    let start = "# my own note\nfont_size = 14\n\n[notifications]\nenabled = true\n";
    let on = apply(start, &Pick::AutobalancePanes(true).changes()).unwrap();
    for kept in ["# my own note", "font_size = 14", "[notifications]", "enabled = true"] {
        assert!(on.contains(kept), "{kept} is gone from\n{on}");
    }
    assert!(Config::parse(&on).unwrap().autobalance_panes);
}

#[test]
fn the_reference_has_a_row_for_autobalance_that_says_what_opens_and_closes_do_and_what_does_not() {
    let row = row_of("autobalance_panes");
    for word in ["`false`", "opens or closes", "dragged", "Equalize"] {
        assert!(row.contains(word), "the row of autobalance_panes does not say {word}: {row}");
    }
}
