//! The verbs of the program that this terminal reads and those that it drops without a word (`READ_VERBS`, `UNREAD_VERBS`), held
//! against the verbs of omp 18.13.0 (`TspVerb` of `pi-wire/src/tsp.ts`: `q o f b t x` from the program, `r e` back).

use super::omp_fixtures::*;
use super::*;

#[test]
fn the_verbs_of_the_program_are_read_or_dropped_and_together_they_are_the_ones_that_omp_sends() {
    let mut all: Vec<char> = READ_VERBS.iter().chain(&UNREAD_VERBS).copied().collect();
    all.sort_unstable();
    assert_eq!(all, ['b', 'f', 'o', 'q', 't', 'x'], "omp's `TspVerb` is q o f b t x for the program, and r and e come back");
}

#[test]
fn a_palette_and_a_blob_are_dropped_without_a_word_and_change_nothing() {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    let before = tsp.doc.snapshot();
    // A palette for the surface, as omp sends it after the open, and the bytes of a blob by the address of its content.
    let palette = feed(&mut tsp, 't', json!({ "sf": "s:1", "dark": { "bg": "#101010", "fg": "#eeeeee" }, "name": { "dark": "omp-dark" } }));
    let blob = feed(&mut tsp, 'b', json!({ "id": "ab12", "data": "AAAA" }));
    for (verb, fed) in UNREAD_VERBS.into_iter().zip([palette, blob]) {
        assert!(fed.reply.is_empty() && fed.native.is_empty(), "`{verb}` is dropped with no reply and no news: {:?}", fed.reply);
    }
    assert_eq!(tsp.doc.snapshot(), before, "and the document is what it was");
}

#[test]
fn the_verbs_that_are_read_do_say_something_when_they_are_wrong() {
    // The contrast of the test above: a read verb with a body that is no good is answered with an error, so silence is the drop.
    let mut tsp = Tsp::new(SIZE, true);
    for verb in ['o', 'f'] {
        assert!(READ_VERBS.contains(&verb));
        let told = said(&feed(&mut tsp, verb, json!({})).reply);
        assert!(told.iter().any(|event| event["ev"] == "error"), "`{verb}` is read and found wrong: {told:?}");
    }
}
