//! The most columns and rows that a pane may have are written once (b3850). The server holds a size that it is asked for to them (`sizes::clamped`) and a window holds a snapshot that it is shown to them (`Sink::restore`):
//! two copies of a bound are two numbers, and a later change that moves one leaves the window drawing what the server does not hold, or the server holding what the window cuts.

/// How many lines of `text` declare the constant `name`.
fn declared(text: &str, name: &str) -> usize {
    let head = format!("const {name}:");
    text.lines().filter(|line| line.contains(&head)).count()
}

#[test]
fn the_two_bounds_of_a_pane_s_size_are_one_value_written_in_the_file_of_the_server_and_read_by_the_window() {
    let window = crate::testkit::tree::read("src/session.rs");
    let server = crate::testkit::tree::read("core/src/server_sizes.rs");
    for name in ["MOST_COLS", "MOST_ROWS"] {
        assert_eq!(declared(server, name), 1, "the file of the server writes {name} once");
        assert_eq!(declared(window, name), 0, "the window writes {name} as well: two numbers where there should be one, and one of them is read in the other's place");
    }
    assert!(window.contains("sizes::{MOST_COLS, MOST_ROWS}"), "the window reads both from the file of the server");
}
