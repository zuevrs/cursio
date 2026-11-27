//! The Sessions list follows the person. The row of the agent that is in front is marked, and a list of many rows scrolls it into view when its
//! tab comes to the front; a key that walks the list to a row never leaves the ring outside what is seen. A list of agents that keeps the open
//! one marked and the picked one in view was what Cursor's list did and ours did not (zone S15 of the polish program).

use super::*;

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

/// The list of tabs fades the rows at its edges, so a row that a key walked to is not left at the very edge where it is half gone: it comes in with the margin of the fade (`reveal_margin`) between
/// it and the edge it came from, and a row that is whole but inside that margin is turned too. The first row of the list is still at its top, which no turn goes above.
#[test]
fn in_the_list_of_tabs_a_row_is_turned_to_clear_of_the_fade_at_the_edge_it_comes_in_at() {
    let (view, height) = (300.0, 30.0);
    let margin = crate::workspace::sidebar::fade::reveal_margin(view, height);
    assert!(margin > 0.0, "a list that fades keeps a margin: {margin}");
    // What is seen is 100 to 400 of the list.
    assert_eq!(scroll_to_show_clear(100.0, view, 100.0 + margin + 10.0, height), None, "a row in the clear part is left where it is");
    assert_eq!(scroll_to_show_clear(100.0, view, 100.0, height), Some(100.0 - margin), "a row whole at the very top is inside the fade and comes down by the margin");
    assert_eq!(scroll_to_show_clear(100.0, view, 70.0, height), Some(70.0 - margin), "a row above comes in with the margin over it");
    assert_eq!(scroll_to_show_clear(100.0, view, 370.0, height), Some(370.0 + height - view + margin), "a row whole at the very foot is inside the fade and comes up by the margin");
    assert_eq!(scroll_to_show_clear(100.0, view, 390.0, height), Some(390.0 + height - view + margin), "a row under comes in with the margin under it");
    assert_eq!(scroll_to_show_clear(50.0, view, 0.0, height), Some(0.0), "the first row of the list is at its top, not above it");
    assert_eq!(scroll_to_show_clear(100.0, 30.0, 150.0, 30.0), Some(150.0), "a window that is no taller than the row has no room for a margin and shows the row's top");
}
