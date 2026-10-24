//! The reports that a `wait_for` may look at (fix43_e2e_waits_second, b12): a script that has to wait for the scan of its tabs waits for
//! the `facts` report and not for a guess of nine seconds, so the word must be one that `parse_wait` takes.
use super::*;

#[test]
fn a_script_may_wait_for_what_the_tabs_know_about_themselves() {
    assert_eq!(
        parse_wait("facts 30000 Ports: :8080").unwrap(),
        Wait { kind: "facts".into(), limit: Duration::from_millis(30_000), text: "Ports: :8080".into() }
    );
    let why = parse_wait("factz 30000 x").unwrap_err();
    assert!(why.contains("facts"), "the refusal names the words that are taken, `facts` among them: {why}");
}

/// `report_of` had an arm for `facts` that `parse_wait` refused (the word was not in `REPORTS`), so no script could reach it: the two lists, and
/// the paragraph of the doc at the top of the file that names them to the person who writes a script, are one list.
#[test]
fn the_reports_of_a_wait_are_the_arms_of_report_of_and_the_words_of_its_doc() {
    let source = include_str!("../harness.rs");
    let body = source.split("fn report_of(").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("report_of is in the file");
    let mut arms: Vec<&str> = body
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix('"')?.split_once("\" =>").map(|(name, _)| name))
        .collect();
    let mut taken: Vec<&str> = REPORTS.to_vec();
    arms.sort_unstable();
    taken.sort_unstable();
    assert_eq!(arms, taken, "each arm of `report_of` is a word of `REPORTS` and the other way round");

    let doc = source.split("//! wait_for dump").nth(1).and_then(|rest| rest.split("//! bench start").next()).expect("wait_for is in the doc");
    for name in REPORTS {
        assert!(doc.contains(&format!("`{name}`")), "the doc of `wait_for` does not name `{name}`");
    }
}
