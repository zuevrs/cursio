//! What the command line says of a pane that floats (`build81`, f4): `cursio ps` has a PLACE column only while a pane floats, and `ps --json`
//! says `floating` for each pane. The pane's own place in a tab is the window's; this is the one word the server keeps (`PaneInfo::floating`).

use super::*;
use crate::wire::pane_info_for_test;

fn pane(id: u32, name: &str, floating: bool) -> PaneInfo {
    PaneInfo { pid: 100 + id, name: Some(name.to_string()), cwd: Some("/tmp/project".into()), floating, ..pane_info_for_test(id) }
}

#[test]
fn the_table_has_a_place_column_only_while_a_pane_floats() {
    let plain = table(&[pane(1, "build", false), pane(2, "logs", false)], None);
    assert!(!plain.contains("PLACE") && !plain.contains("floating"), "{plain}");
    let with = table(&[pane(1, "build", false), pane(2, "logs", true)], None);
    let lines: Vec<&str> = with.lines().collect();
    assert!(lines[0].contains("PLACE"), "{with}");
    let place = lines[0].find("PLACE").unwrap();
    assert!(lines[2][place..].starts_with("floating"), "the floating pane says so under the column: {with}");
    assert!(!lines[1][place..].starts_with("floating"), "the tiled pane says nothing: {with}");
    // The columns that were there stay in their order: a script that cuts the table by the header's words is not moved.
    let order: Vec<usize> = ["PANE", "PLACE", "NAME", "PROGRAM", "STATE", "FOLDER"].iter().map(|word| lines[0].find(word).expect(word)).collect();
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{with}");
}

#[test]
fn ps_json_says_floating_for_each_pane() {
    let said = json(&[pane(1, "build", false), pane(2, "logs", true)]);
    assert_eq!(said[0]["floating"], serde_json::json!(false));
    assert_eq!(said[1]["floating"], serde_json::json!(true));
    assert_eq!(said[1]["pane"], serde_json::json!(2), "and what was there is there");
}
