//! Every variant of `Pick` that a single value says writes a key that the config reads back (b4922). The test that was here before names 29 of the 316
//! variants, so a `Pick` that writes a key of a wrong name, or of the wrong table, is read by nobody and goes unseen until a person turns its switch and nothing happens. `pick_table` has a row
//! for each variant that one value says and a list of those that have none; a value of every row is written on a file and the config that the file makes must read as something other than it did.

use super::pick_table::{rows, LEFT_OUT};
use super::*;
use std::collections::BTreeSet;

/// A file that holds a few names and one entry of each kind that a pick takes away, for those picks: with nothing in the file they change nothing. The entries are written by the picks that add them, so
/// that the file has them as the window writes them and the config reads them (a folder that is not under the home folder or the root of the disk is left out of the read).
fn holding_names() -> String {
    let adds = [
        Pick::AddAgent { name: "alpha".to_string(), command: "alpha".to_string() },
        Pick::AddMachine { name: "alpha".to_string(), host: "alpha.example".to_string() },
        Pick::AddForward { machine: "alpha".to_string(), local: 3000, remote: 3000, label: None },
        Pick::AddAcpAgent { name: "alpha".to_string(), command: "alpha".to_string(), args: Vec::new(), env: Vec::new() },
        Pick::AddProfile { name: "alpha".to_string(), agent: "alpha".to_string(), model: None, effort: None, mode: None, when_to_use: None },
        Pick::AddSchedule(ScheduleFields { name: "alpha".to_string(), when: "daily 03:00".to_string(), command: Some("true".to_string()), ..Default::default() }),
    ];
    let mut text = "project_roots = [\"~/alpha\", \"~/beta\"]\nagent_programs = [\"alpha\", \"beta\"]\nacp_agents = [\"alpha\", \"beta\"]\n".to_string();
    for pick in adds {
        text = apply(&text, &pick.changes()).expect("an entry is added to the file");
    }
    text
}

/// Whether the config that `pick` makes of the file `start` reads as something other than what that file said.
fn moves(start: &str, pick: &Pick) -> bool {
    let Ok(said) = apply(start, &pick.changes()) else { return false };
    match (Config::parse(start), Config::parse(&said)) {
        (Ok(before), Ok(after)) => before != after,
        _ => false,
    }
}

/// The names of the variants of `Pick`, read from the source of the enum: a line at the first depth of its braces that begins with a capital letter.
fn variants_of_pick(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut depth: isize = 0;
    let mut inside = false;
    for line in source.lines() {
        let text = line.trim();
        if !inside {
            if text.starts_with("pub enum Pick {") {
                inside = true;
                depth = 1;
            }
            continue;
        }
        if text.starts_with("//") || text.starts_with("#[") {
            continue;
        }
        if depth == 1 && text.starts_with(|ch: char| ch.is_ascii_uppercase()) {
            names.push(text.chars().take_while(|ch| ch.is_ascii_alphanumeric()).collect());
        }
        depth += text.matches('{').count() as isize;
        depth -= text.matches('}').count() as isize;
        if depth <= 0 {
            break;
        }
    }
    names
}

#[test]
fn a_value_of_every_row_changes_what_the_config_reads() {
    let table = rows();
    assert!(table.len() > 250, "the table was read: {} rows", table.len());
    let holding = holding_names();
    let (mut silent, mut single) = (Vec::new(), Vec::new());
    for (name, values) in &table {
        if values.len() < 2 {
            single.push(*name);
        }
        if !values.iter().any(|pick| ["", holding.as_str()].iter().any(|start| moves(start, pick))) {
            silent.push(*name);
        }
    }
    assert!(single.is_empty(), "a row with one value says nothing of which value is read: {single:?}");
    assert!(
        silent.is_empty(),
        "no value of these picks changes what the config reads, on an empty file or on one with a few names: the key that each writes is read by nobody (or a row needs a value that moves it): {silent:?}"
    );
}

#[test]
fn the_table_and_the_list_name_every_variant_of_pick_once_and_no_other() {
    let source = std::fs::read_to_string(crate::testkit::tree::root().join("core/src/config_edit.rs")).expect("the source of the picks");
    let named = variants_of_pick(&source);
    assert!(named.len() > 300, "the enum was read: {} variants", named.len());
    let table = rows();
    let mut have: Vec<&str> = table.iter().map(|(name, _)| *name).chain(LEFT_OUT.iter().map(|(name, _)| *name)).collect();
    have.sort_unstable();
    let twice: Vec<&str> = have.windows(2).filter(|pair| pair[0] == pair[1]).map(|pair| pair[0]).collect();
    let want: BTreeSet<&str> = named.iter().map(String::as_str).collect();
    let got: BTreeSet<&str> = have.iter().copied().collect();
    let without: Vec<&&str> = want.difference(&got).collect();
    let unknown: Vec<&&str> = got.difference(&want).collect();
    assert!(
        twice.is_empty() && without.is_empty() && unknown.is_empty(),
        "`pick_table.rs` is not what `Pick` says.\n  variants with no row and no line in LEFT_OUT: {without:?}\n  rows or lines of no variant: {unknown:?}\n  named twice (a variant that has a row is taken out of LEFT_OUT): {twice:?}"
    );
}
