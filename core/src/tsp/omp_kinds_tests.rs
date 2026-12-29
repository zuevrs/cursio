//! Which kinds of omp's published list the hello claims, which it does not, and which of the claimed are not omp's: the lists that the doc of
//! `KINDS` gives, held against the code, against the doc itself and against omp's own list, which is a file of its own
//! (`src/vendors/fixtures/omp_tsp_kinds.txt`: `TSP_KINDS` of omp 19.4.8's package `@oh-my-pi/pi-wire`, one kind a line, nothing was run). A kind that is drawn
//! and claimed moves out of the list of what is not claimed, here and there, in one change. The list had 43 kinds in omp 18.13.0, 45 in 18.16.0
//! (`json` and `button` were new), 46 in 18.19.0 (`shell`) and has 52 now (`web` 18.21.0, `buttons`, `menu` and `doc` 18.22.0, `attachment` 19.4.1 and `el` 19.4.5 are new): the
//! canary `every_kind_of_omps_list_is_claimed_or_named_in_the_doc` is what says that a newer list has a kind that the doc has not heard of.

use super::omp_fixtures::*;
use super::*;
use std::collections::BTreeSet;

/// omp's published list of kinds, as the file has it.
const OMP_LIST: &str = include_str!("../vendors/fixtures/omp_tsp_kinds.txt");

/// The kinds of a list: one a line, `#` for a note.
fn kinds_of(list: &str) -> Vec<&str> {
    list.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect()
}

/// The doc of `KINDS`, as one line of words (a wrapped line does not hide a number from a test).
fn doc_of_kinds() -> String {
    let doc: Vec<&str> = crate::testkit::tree::read("core/src/tsp.rs").lines().filter_map(|line| line.strip_prefix("///")).collect();
    doc.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The kinds that the doc names as left out: the names in backticks between `The 16 that it does not are` and the colon that ends the list.
fn left_out_in(doc: &str) -> BTreeSet<String> {
    let (_, rest) = doc.split_once("that it does not are ").expect("the doc names the kinds that are not claimed");
    let (list, _) = rest.split_once(':').expect("the list ends with a colon");
    list.split('`').skip(1).step_by(2).map(str::to_string).collect()
}

/// The kinds of `list` that the doc has no place for: neither claimed (`KINDS`) nor named in the doc as one that is not.
fn unknown_to_the_doc(list: &[&str], doc: &str) -> Vec<String> {
    let left = left_out_in(doc);
    list.iter().filter(|kind| !KINDS.contains(kind) && !left.contains(**kind)).map(|kind| kind.to_string()).collect()
}

#[test]
fn the_tsp_kinds_are_the_ones_of_omps_published_list() {
    let list = kinds_of(OMP_LIST);
    let omps: BTreeSet<&str> = list.iter().copied().collect();
    assert_eq!(omps.len(), list.len(), "omp's list has no kind twice");
    assert_eq!(list.len(), 52, "the published list of omp 19.4.8");
    assert!(omps.contains("json") && omps.contains("button") && omps.contains("shell"), "the kinds that 18.13.0 had not: `json` and `button` of 18.16.0, `shell` after it");
    // Mended to the NEW fact (omp 19.4.8's list): six kinds came after `shell`, so the list is 52 and not 46.
    for newer in ["web", "buttons", "menu", "doc", "attachment", "el"] {
        assert!(omps.contains(newer), "omp's list has `{newer}`");
    }
    // The doc says the numbers of this list and of what is claimed, so that it cannot go on saying an older omp's.
    let doc = doc_of_kinds();
    for part in ["Omp's published list has 52 kinds", "and this claims 30 of them", "The 22 that it does not are"] {
        assert!(doc.contains(part), "the doc of `KINDS` says `{part}`");
    }
    for older in ["Omp 18.16.0 has 45 kinds", "The 15 that it does not are", "18.13.0 had 43, and", "Omp's published list has 46 kinds", "The 16 that it does not are"] {
        assert!(!doc.contains(older), "the older list is gone from the doc: `{older}`");
    }
}

#[test]
fn every_kind_of_omps_list_is_claimed_or_named_in_the_doc() {
    let doc = doc_of_kinds();
    let missing = unknown_to_the_doc(&kinds_of(OMP_LIST), &doc);
    assert!(missing.is_empty(), "omp's list has kinds that the doc of `KINDS` neither claims nor names as left out: {missing:?}");
    // The canary can fail: the doc as it stood at 19.4.1 does not have `el`, and a list of a newer omp that has a kind of another name is told.
    let older = doc.replace(", `doc` and `el`:", " and `doc`:");
    assert_ne!(older, doc, "the doc names `el` where this test expects it");
    assert_eq!(unknown_to_the_doc(&kinds_of(OMP_LIST), &older), ["el"]);
    assert_eq!(unknown_to_the_doc(&["col", "shell", "el", "a_kind_of_a_newer_omp"], &doc), ["a_kind_of_a_newer_omp"]);
}

#[test]
fn the_kinds_that_omp_has_and_this_does_not_claim_are_the_twenty_two_that_the_doc_names() {
    let list = kinds_of(OMP_LIST);
    let (claimed, omps): (BTreeSet<&str>, BTreeSet<&str>) = (KINDS.iter().copied().collect(), list.iter().copied().collect());
    assert_eq!(claimed.len(), KINDS.len(), "no kind is claimed twice");
    let left: Vec<&str> = omps.difference(&claimed).copied().collect();
    assert_eq!(
        left,
        [
            "agent", "attachment", "buttons", "chart", "checklist", "doc", "effort", "el", "image", "json", "math", "media", "menu", "meter", "picker", "prefs", "rate", "shell",
            "shimmer", "tool", "tree", "web"
        ]
    );
    assert_eq!(omps.intersection(&claimed).count(), 30, "of the 52, these are claimed");
    // The doc names exactly these as the kinds that are not claimed, no more and no fewer.
    let named = left_out_in(&doc_of_kinds());
    assert_eq!(named, left.iter().map(|kind| kind.to_string()).collect::<BTreeSet<_>>());
}

#[test]
fn the_claimed_kinds_that_are_not_omps_are_the_two_made_for_a_plugins_screen() {
    let list = kinds_of(OMP_LIST);
    let omps: BTreeSet<&str> = list.iter().copied().collect();
    let own: Vec<&str> = KINDS.iter().copied().filter(|kind| !omps.contains(kind)).collect();
    assert_eq!(own, ["select", "switch"], "omp never sends these: they are claimed for a plugin's screen (`blocks`)");
    // `button` was the third until 18.16.0, which sends its own: a `text` or an icon with a `title`, claimed with the shape that `blocks` reads.
    assert!(omps.contains("button") && KINDS.contains(&"button"));
    // `table` is omp's kind too, and `blocks` reads both shapes of it: its columns are `{ id, head }` and its rows `{ id, cells }` in omp,
    // and `label` and arrays for a plugin (`omp_table_tests`).
    assert!(omps.contains("table") && KINDS.contains(&"table"));
}

#[test]
fn the_hello_says_the_kinds_that_are_claimed_and_no_other() {
    let mut tsp = Tsp::new(SIZE, true);
    let hello = said(&feed(&mut tsp, 'q', json!({ "q": "hello", "v": [1], "app": "omp" })).reply).remove(0);
    let told: Vec<&str> = hello["kinds"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert_eq!(told, KINDS);
}
