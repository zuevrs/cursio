//! An agent whose newest version is of a later MAJOR line than the one that runs, where its card has its own way across (`Major`: OpenCode 1 and a 2 that is out), and an update that was
//! tried and left the version where it was (`Record::stick`). Both are logic of the record and of the pass: no program is run and nothing is asked of a network.

use super::agents::*;
use super::agents_tests::folder;
use super::Record;
use crate::vendors::VendorId;

fn found(key: &str, installed: &str, newest: &str) -> AgentLook {
    AgentLook { key: key.to_string(), installed: installed.to_string(), newest: newest.to_string() }
}

fn jump(vendor: VendorId, installed: &str, newest: &str) -> Option<crate::vendors::update_feed::Major> {
    Newer { vendor, installed: installed.into(), newest: newest.into(), give: crate::update_check::give::Give::Update }.major()
}

#[test]
fn only_a_card_with_its_own_way_across_has_a_jump_and_only_where_the_first_number_is_higher() {
    let across = jump(VendorId::OpenCode, "1.19.6", "2.4.4").expect("OpenCode 1 with a 2 out has a way across");
    assert_eq!(across.line, "opencode upgrade --major");
    assert!(across.words.contains("OpenCode 2"), "the agent's own words are kept: {}", across.words);
    // Two versions of the same line, a build that names no version and a date are not a jump.
    assert_eq!(jump(VendorId::OpenCode, "2.3.0", "2.4.4"), None);
    assert_eq!(jump(VendorId::OpenCode, "1.19.6", "1.20.0"), None);
    assert_eq!(jump(VendorId::OpenCode, "dev", "2.4.4"), None);
    assert_eq!(jump(VendorId::OpenCode, "1.19.6", "2026.12.03-eacade1"), None, "a build named by its day has no line: a new year is not a new major");
    assert_eq!(jump(VendorId::OpenCode, "2026.11.13-bcd1234", "2027.01.02-eacade1"), None);
    // The other cards have no way across of their own: a new major line is an ordinary update for them and its line runs in place as before.
    for vendor in VendorId::ALL {
        if vendor != VendorId::OpenCode {
            assert_eq!(jump(vendor, "1.9.0", "2.0.0"), None, "{}", vendor.spec().key);
        }
    }
}

#[test]
fn a_version_that_an_update_could_not_reach_is_not_offered_again_and_the_next_one_is() {
    let mut record = Record { agents: vec![found("claude", "2.1.2", "2.1.9"), found("codex", "0.9.0", "0.10.0")], ..Record::default() };
    let keys = |record: &Record| newer(record).iter().map(|row| row.vendor.spec().key).collect::<Vec<_>>();
    assert_eq!(keys(&record), ["claude", "codex"]);
    record.stick("claude", "2.1.9");
    assert!(record.is_stuck("claude", "2.1.9"));
    assert!(!record.is_stuck("claude", "2.2.0"), "a version after it is another one");
    assert!(!record.is_stuck("codex", "2.1.9"), "what one agent could not reach says nothing of another");
    assert_eq!(keys(&record), ["codex"], "the row is not made again for the version that could not be taken");
    // The next newest version brings the row back, and a later stick of the same agent replaces the one before it.
    record.agents[0].newest = "2.2.0".into();
    assert_eq!(keys(&record), ["claude", "codex"]);
    record.stick("claude", "2.2.0");
    assert_eq!(record.agents_stuck, ["claude 2.2.0"]);
    assert_eq!(keys(&record), ["codex"]);
}

#[test]
fn the_versions_that_could_not_be_reached_are_kept_in_the_file_and_a_file_that_someone_filled_is_cut_down() {
    let dir = folder("stuck");
    let path = dir.join("update.json");
    let mut record = Record::default();
    record.stick("opencode", "2.4.4");
    record.save(&path);
    assert_eq!(Record::load(&path).agents_stuck, ["opencode 2.4.4"]);
    Record { agents_stuck: (0..500).map(|at| format!("claude 1.0.{at}")).collect(), ..Record::default() }.save(&path);
    assert!(Record::load(&path).agents_stuck.len() <= VendorId::ALL.len(), "a file that someone filled does not grow what is held");
    // A file of an older build has none.
    std::fs::write(&path, r#"{"answered":5,"newest":"0.1.0","failed":[],"shown":"0.1.0"}"#).unwrap();
    assert!(Record::load(&path).agents_stuck.is_empty());
}
