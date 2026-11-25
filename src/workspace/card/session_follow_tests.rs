//! The Sessions list follows the person. The row of the agent that is in front is marked, and a list of many rows scrolls it into view when its
//! tab comes to the front; a key that walks the list to a row never leaves the ring outside what is seen. A list of agents that keeps the open
//! one marked and the picked one in view was what Cursor's list did and ours did not (zone S15 of the polish program).

use super::*;

/// `count` agents at work, named `agent 1` to `agent N`: more than a list of this height holds, so that some rows are under its foot.
fn agents(count: usize) -> Vec<(&'static str, &'static str)> {
    (1..=count).map(|at| (&*Box::leak(format!("agent {at}").into_boxed_str()), "Claude")).collect()
}

#[test]
fn a_row_is_turned_to_by_the_least_that_shows_it_whole() {
    // What is seen is 100 to 400 of a list.
    assert_eq!(scroll_to_show(100.0, 300.0, 150.0, 30.0), None, "a row that is seen is left where it is");
    assert_eq!(scroll_to_show(100.0, 300.0, 370.0, 30.0), None, "and so is one that ends exactly at the foot");
    assert_eq!(scroll_to_show(100.0, 300.0, 70.0, 30.0), Some(70.0), "a row above comes to the top");
    assert_eq!(scroll_to_show(100.0, 300.0, 390.0, 30.0), Some(120.0), "a row under comes to the foot: 390 + 30 - 300");
    assert_eq!(scroll_to_show(100.0, 300.0, 150.0, 400.0), Some(150.0), "a row taller than the view has its top shown");
    assert_eq!(scroll_to_show(0.0, 300.0, 0.0, 30.0), None, "the first row of a list at its top is seen");
}
