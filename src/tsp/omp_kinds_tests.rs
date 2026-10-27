//! Which kinds of omp 18.13.0 the hello claims, which it does not, and which of the claimed are not omp's: the lists that the doc of
//! `KINDS` gives, held against the code. A kind that is drawn and claimed moves out of the list of what is not claimed, here and
//! there, in one change.

use super::omp_fixtures::*;
use super::*;
use std::collections::BTreeSet;

/// `TSP_KINDS` of omp 18.13.0 (`pi-wire/src/tsp.ts`), in its order.
const OMP_18_13: [&str; 43] = [
    "col", "row", "card", "section", "rule", "spacer", "text", "md", "code", "diff", "ansi", "math", "image", "media", "kv", "table", "tree", "badge",
    "kbd", "icon", "spinner", "shimmer", "elapsed", "progress", "rate", "list", "item", "tabs", "editor", "input", "status", "seg", "overlay", "toast",
    "rows", "picker", "prefs", "tool", "checklist", "agent", "chart", "meter", "effort",
];

#[test]
fn the_kinds_that_omp_has_and_this_does_not_claim_are_the_fourteen_that_the_doc_names() {
    let (claimed, omps): (BTreeSet<&str>, BTreeSet<&str>) = (KINDS.iter().copied().collect(), OMP_18_13.iter().copied().collect());
    assert_eq!(omps.len(), 43, "omp's list has no kind twice");
    assert_eq!(claimed.len(), KINDS.len(), "nor has this");
    let left: Vec<&str> = omps.difference(&claimed).copied().collect();
    assert_eq!(left, ["agent", "chart", "checklist", "effort", "image", "math", "media", "meter", "picker", "prefs", "rate", "shimmer", "tool", "tree"]);
    assert_eq!(omps.intersection(&claimed).count(), 29, "of the 43, these are claimed");
}

#[test]
fn the_claimed_kinds_that_are_not_omps_are_the_three_made_for_a_plugins_screen() {
    let omps: BTreeSet<&str> = OMP_18_13.iter().copied().collect();
    let own: Vec<&str> = KINDS.iter().copied().filter(|kind| !omps.contains(kind)).collect();
    assert_eq!(own, ["button", "select", "switch"], "omp never sends these: they are claimed for a plugin's screen (`blocks`)");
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
