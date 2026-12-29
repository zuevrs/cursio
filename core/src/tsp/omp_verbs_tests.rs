//! The verbs of the program that this terminal reads and those that it drops without a word (`READ_VERBS`, `UNREAD_VERBS`), held
//! against the verbs of omp 18.13.0 (`TspVerb` of `pi-wire/src/tsp.ts`: `q o f b t x` from the program, `r e` back) and 19.4.8 (`TspVerb` has `s` since 19.4.5, and its header still names
//! `t` as the palette).

use super::omp_fixtures::*;
use super::*;

#[test]
fn the_verbs_of_the_program_are_read_or_dropped_and_together_they_are_the_ones_that_omp_sends() {
    let mut all: Vec<char> = READ_VERBS.iter().chain(&UNREAD_VERBS).copied().collect();
    all.sort_unstable();
    // Mended to the NEW fact (omp 19.4.5's stylesheets): the verb `s` is the program's now, and is dropped as the palette and the blob are.
    assert_eq!(all, ['b', 'f', 'o', 'q', 's', 't', 'x'], "omp's verbs for the program are q o f b t x and, since 19.4.5, s; and r and e come back");
}

#[test]
fn a_palette_and_a_blob_are_dropped_without_a_word_and_change_nothing() {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    let before = tsp.doc.snapshot();
    // A palette for the surface, as omp sends it after the open, and the bytes of a blob by the address of its content.
    let palette = feed(&mut tsp, 't', json!({ "sf": "s:1", "dark": { "bg": "#101010", "fg": "#eeeeee" }, "name": { "dark": "omp-dark" } }));
    let blob = feed(&mut tsp, 'b', json!({ "id": "ab12", "data": "AAAA" }));
    // A stylesheet of the program's own (omp 19.4.5, `TspStylesheet`: `name`, `css`, and `sf` for the surface), which a terminal that did not list `styles` is never sent.
    let sheet = feed(&mut tsp, 's', json!({ "sf": "s:1", "name": "mine", "css": ".x { color: red }" }));
    for (verb, fed) in UNREAD_VERBS.into_iter().zip([palette, blob, sheet]) {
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
