//! What the hello of a program that speaks the protocol says of the window, and what the window says of motion after it: the hello is
//! answered in the server, which knows the screen's size and theme and nothing of the system, so `reduceMotion` and `hour12` are not
//! in it (omp reads them as optional, "absent from older terminals"), and the window says `motion` when it draws a surface.

use super::omp_fixtures::*;
use super::*;

#[test]
fn the_hello_says_what_the_server_knows_and_not_what_only_a_window_does() {
    let mut tsp = Tsp::new(SIZE, true);
    let hello = said(&omp_query(&mut tsp).reply).remove(0);
    for key in ["dark", "cols", "cell", "kinds", "features", "apc", "credits"] {
        assert!(hello.get(key).is_some(), "`{key}` is what the server knows: {hello}");
    }
    for key in ["reduceMotion", "hour12"] {
        assert!(hello.get(key).is_none(), "`{key}` was a `false` that nobody had read, and is a fact that only a window has: {hello}");
    }
}

#[test]
fn a_window_says_whether_it_moves_for_each_new_surface_and_again_when_that_changes() {
    // (what it has said: surfaces opened, whether reduced) (opened now) (reduced now) -> what is said.
    let table = [
        (None, 0, false, None, "nothing is open, so there is no one to tell"),
        (None, 0, true, None, "reduced or not"),
        (None, 1, false, Some(false), "the first surface: said, though it is the usual"),
        (None, 1, true, Some(true), "the first surface, with less motion"),
        (Some((1, false)), 1, false, None, "said, and nothing changed"),
        (Some((1, true)), 1, true, None, "the same, with less motion"),
        (Some((1, false)), 1, true, Some(true), "the person turned it on while the surface was open"),
        (Some((1, true)), 1, false, Some(false), "and off"),
        (Some((1, false)), 2, false, Some(false), "a new surface is told again: the program that began again has not heard"),
        (Some((3, true)), 4, true, Some(true), "and so is one that follows with less motion"),
    ];
    for (told, opened, reduce, due, why) in table {
        assert_eq!(events::motion_due(told, opened, reduce), due, "{why}");
    }
}

#[test]
fn the_motion_event_is_the_protocols_own_word_and_carries_no_surface() {
    assert_eq!(said(&events::motion(true)), [json!({ "ev": "motion", "reduce": true })]);
    assert_eq!(said(&events::motion(false)), [json!({ "ev": "motion", "reduce": false })]);
}

#[test]
fn a_surface_is_new_each_time_one_is_opened_in_the_server_or_taken_in_by_a_window() {
    let mut tsp = Tsp::new(SIZE, true);
    assert_eq!(tsp.doc.opened(), 0);
    open_regions(&mut tsp);
    assert_eq!(tsp.doc.opened(), 1, "an open");
    add_to(&mut tsp, "main", json!({ "id": "t1", "k": "text", "p": { "text": "hello" } }), 2);
    assert_eq!(tsp.doc.opened(), 1, "a frame is no new surface");
    feed(&mut tsp, 'o', json!({ "id": "s:2", "mode": "inline", "title": "again", "role": "omp.session" }));
    assert_eq!(tsp.doc.opened(), 2, "another surface, though one of the same mode took the place of the first");

    // A window that looks for the first time is told what is open, as one piece of news, and counts what it was told.
    let mut window = Doc::default();
    window.apply_native(&Native::Snapshot { structured: false, surfaces: tsp.doc.snapshot() });
    assert_eq!(window.opened(), 1, "one surface is open, and one is what the window was told of");
    window.apply_native(&Native::Frame { sf: "s:2".into(), ops: vec![json!(["add", "n", "s:2", null, { "id": "n", "k": "text" }])] });
    assert_eq!(window.opened(), 1, "news of a frame is no new surface");
    window.apply_native(&Native::Open(tsp.doc.snapshot().remove(0)));
    assert_eq!(window.opened(), 2, "an open that follows is one");
    window.clear();
    assert_eq!(window.opened(), 2, "what is closed does not undo that it was new");
}
