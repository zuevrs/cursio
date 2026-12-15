//! The plain lines that are written for a terminal with no window for a program's surface say the number of a progress as the bar of the window does: whole per cent, `100%` only
//! where the bar is full, and never under nothing or over the whole.

use super::omp_fixtures::*;
use super::*;

/// What is written for a surface that holds a progress of this value in its main region.
fn written_for(value: f64) -> String {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    add_to(&mut tsp, "main", json!({ "id": "p", "k": "progress", "p": { "label": "Index", "value": value } }), 2);
    String::from_utf8(tsp.paint()).unwrap()
}

#[test]
fn the_number_of_a_progress_in_plain_lines_is_the_number_of_its_bar() {
    // (the value that the program gave, what is said).
    let table = [(0.0, "Index 0%"), (0.4, "Index 40%"), (0.994, "Index 99%"), (0.996, "Index 99%"), (1.0, "Index 100%"), (3.0, "Index 100%"), (-0.5, "Index 0%")];
    for (value, said) in table {
        let out = written_for(value);
        assert!(out.contains(said), "{value}: {said:?} is not in {out:?}");
        assert_eq!(out.contains("100%"), value >= 1.0, "{value}: a full bar is the only one that says 100%: {out:?}");
    }
}
