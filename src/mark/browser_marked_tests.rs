//! The tile of a pane of the Browser kind that a person marked (`browser_tile_of`): their picture and their colour show in it, and a pane they never marked is the globe on the grey
//! of a shell, which is what `browser_tile` draws.

use super::*;
use crate::widgets::Face;

#[test]
fn a_browser_pane_that_was_never_marked_is_the_globe_on_the_grey_of_a_shell() {
    let tile = browser_tile_of(Mark::default());
    assert_eq!(tile.face, browser_tile().face, "the globe");
    assert_eq!((tile.tint.rgb, tile.tint.chosen, tile.status), (crate::workspace::SHELL_GREY, false, None), "nobody's colour, and nothing asked of anyone");
}

#[test]
fn a_picture_that_was_chosen_takes_the_place_of_the_globe() {
    let marked = Mark::parse(":rocket");
    let tile = browser_tile_of(marked);
    assert_eq!(tile.face, Face::Glyph(marked.glyph_path().expect("rocket is a picture of the table")));
    assert_ne!(tile.face, browser_tile().face, "not the globe any more");
    assert!(tile.tint.chosen, "a picture that was chosen is the person's act, whatever the colour is");
    assert_eq!(tile.tint.rgb, crate::workspace::SHELL_GREY, "no colour was chosen, so the colour is still nobody's");
}

#[test]
fn a_colour_that_was_chosen_tints_the_globe() {
    let marked = Mark::parse("sky");
    let tile = browser_tile_of(marked);
    assert_eq!(tile.face, browser_tile().face, "no picture was chosen, so the globe stays");
    assert_eq!((tile.tint.rgb, tile.tint.chosen), (marked.tint_rgb().expect("sky is a colour of the table"), true));
}

#[test]
fn a_colour_and_a_picture_show_together() {
    let marked = Mark::parse("coral:flame");
    let tile = browser_tile_of(marked);
    assert_eq!(tile.face, Face::Glyph(marked.glyph_path().expect("flame is a picture of the table")));
    assert_eq!((tile.tint.rgb, tile.tint.chosen), (marked.tint_rgb().expect("coral is a colour of the table"), true));
    assert_eq!(tile.status, None, "a page asks for nobody, marked or not");
}
