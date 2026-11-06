//! Which kinds of omp 18.16.0 the hello claims, which it does not, and which of the claimed are not omp's: the lists that the doc of
//! `KINDS` gives, held against the code and against the doc itself. A kind that is drawn and claimed moves out of the list of what is not
//! claimed, here and there, in one change. 18.16.0 has two kinds that 18.13.0 had not, `json` and `button` (`build153`, A5).

use super::omp_fixtures::*;
use super::*;
use std::collections::BTreeSet;

/// `TSP_KINDS` of omp 18.16.0 (`packages/wire/src/tsp.ts`), in its order. The text that it was read from (nothing was run) leaves out the two
/// lines that are shorter than the rest, `md` and `kv`, so they stand where 18.13.0's list had them.
const OMP_18_16: [&str; 45] = [
    "col", "row", "card", "section", "rule", "spacer", "text", "md", "code", "diff", "ansi", "math", "image", "media", "kv", "table", "tree", "json",
    "badge", "kbd", "icon", "spinner", "shimmer", "elapsed", "progress", "rate", "list", "item", "tabs", "editor", "input", "button", "status", "seg",
    "overlay", "toast", "rows", "picker", "prefs", "tool", "checklist", "agent", "chart", "meter", "effort",
];

/// The doc of `KINDS`, as one line of words (a wrapped line does not hide a number from a test).
fn doc_of_kinds() -> String {
    let doc: Vec<&str> = include_str!("../tsp.rs").lines().filter_map(|line| line.strip_prefix("///")).collect();
    doc.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_tsp_kinds_are_the_ones_of_omp_18_16_0() {
    let omps: BTreeSet<&str> = OMP_18_16.iter().copied().collect();
    assert_eq!(omps.len(), 45, "omp's list has no kind twice");
    assert!(omps.contains("json") && omps.contains("button"), "the two kinds that 18.13.0 had not");
    // The doc says the numbers of this list and of what is claimed, so that it cannot go on saying an older omp's.
    let doc = doc_of_kinds();
    for part in ["Omp 18.16.0 has 45 kinds", "and this claims 30 of them", "The 15 that it does not are"] {
        assert!(doc.contains(part), "the doc of `KINDS` says `{part}`");
    }
    assert!(!doc.contains("18.13.0 has 43 kinds"), "the older list is gone from the doc");
}

#[test]
fn the_kinds_that_omp_has_and_this_does_not_claim_are_the_fifteen_that_the_doc_names() {
    let (claimed, omps): (BTreeSet<&str>, BTreeSet<&str>) = (KINDS.iter().copied().collect(), OMP_18_16.iter().copied().collect());
    assert_eq!(claimed.len(), KINDS.len(), "no kind is claimed twice");
    let left: Vec<&str> = omps.difference(&claimed).copied().collect();
    assert_eq!(
        left,
        ["agent", "chart", "checklist", "effort", "image", "json", "math", "media", "meter", "picker", "prefs", "rate", "shimmer", "tool", "tree"]
    );
    assert_eq!(omps.intersection(&claimed).count(), 30, "of the 45, these are claimed");
    // Every kind that the doc names as left out is in the list that is drawn from it.
    let doc = doc_of_kinds();
    for kind in &left {
        assert!(doc.contains(&format!("`{kind}`")), "the doc names `{kind}` as a kind that is not claimed");
    }
}

#[test]
fn the_claimed_kinds_that_are_not_omps_are_the_two_made_for_a_plugins_screen() {
    let omps: BTreeSet<&str> = OMP_18_16.iter().copied().collect();
    let own: Vec<&str> = KINDS.iter().copied().filter(|kind| !omps.contains(kind)).collect();
    assert_eq!(own, ["select", "switch"], "omp never sends these: they are claimed for a plugin's screen (`blocks`)");
    // `button` was the third until 18.16.0, which sends its own: a `text` or an icon with a `title`, claimed with the shape that `blocks` reads.
    assert!(omps.contains("button") && KINDS.contains(&"button"));
    // `table` is omp's kind too, claimed with the shape that `blocks` reads: its columns are `{ id, head }` and its rows `{ id, cells }`
    // in omp, and `label` and arrays in `blocks`.
    assert!(omps.contains("table") && KINDS.contains(&"table"));
}

#[test]
fn the_hello_says_the_kinds_that_are_claimed_and_no_other() {
    let mut tsp = Tsp::new(SIZE, true);
    let hello = said(&feed(&mut tsp, 'q', json!({ "q": "hello", "v": [1], "app": "omp" })).reply).remove(0);
    let told: Vec<&str> = hello["kinds"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert_eq!(told, KINDS);
}
