//! The blank page of a new tab (`blank_page`): the colour of the pane's ground whatever the system's own colour is, in the scheme of that ground, and the system's colour only where no ground
//! is known yet. It is the page that a web view shows until the next one paints, so it is what a navigation from a new tab shows first.
use super::*;

#[test]
fn the_blank_page_is_the_colour_of_the_ground_it_is_given_in_the_scheme_of_that_colour() {
    let dark = blank_page(Some([30, 31, 34, 255]));
    assert!(dark.contains("background:rgb(30,31,34)") && dark.contains("content=\"dark\""), "{dark}");
    let light = blank_page(Some([250, 250, 248, 255]));
    assert!(light.contains("background:rgb(250,250,248)") && light.contains("content=\"light\""), "{light}");
    // The edges: black is dark and white is light, and a ground that is a middle grey is told by its weight.
    assert!(blank_page(Some([0, 0, 0, 255])).contains("content=\"dark\""));
    assert!(blank_page(Some([255, 255, 255, 255])).contains("content=\"light\""));
    assert!(blank_page(Some([200, 40, 40, 255])).contains("content=\"dark\""), "a strong red weighs little: {}", blank_page(Some([200, 40, 40, 255])));
}

#[test]
fn where_no_ground_is_known_the_blank_page_is_the_systems_own_and_a_page_with_a_ground_names_no_system_colour() {
    assert_eq!(blank_page(None), BLANK);
    for ground in [[0, 0, 0, 255], [30, 31, 34, 255], [255, 255, 255, 255]] {
        let page = blank_page(Some(ground));
        assert!(!page.contains("Canvas"), "the colour of the system is not named once the ground is known: {page}");
        assert!(!page.contains("<script") && page.starts_with("<!doctype html>"), "{page}");
    }
}
