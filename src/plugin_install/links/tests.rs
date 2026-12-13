//! The line that says what a copy of a plugin's folder left out: nothing where nothing was, and where something was, how many and the first.

use super::*;

#[test]
fn a_copy_that_left_nothing_out_says_nothing() {
    assert_eq!(LeftOut::default().words(), None);
}

#[test]
fn the_line_says_how_many_links_were_left_out_and_names_the_first() {
    let one = LeftOut { count: 1, first: Some("dist/link".to_string()) };
    let said = one.words().expect("a link that was left out is told");
    assert!(said.starts_with("1 link was left out"), "{said}");
    assert!(said.contains("dist/link"), "the link that was left out is named: {said}");
    let three = LeftOut { count: 3, first: Some("a-link".to_string()) };
    let said = three.words().expect("three links are told");
    assert!(said.starts_with("3 links were left out"), "{said}");
    assert!(said.contains("a-link"), "the first of them is named: {said}");
}
