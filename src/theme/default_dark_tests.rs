//! The dark look that a new person gets (`Theme::dark`, the scheme `dark`, "Cursio Dark"): Cursor Dark's neutral grey with a light blue accent (the owner's answer of 2026-11-26, A1129a:
//! a grey with no blue in it, a light blue accent). What is held here is how the greys stand and what is read on them, never a number: the list at the side is the window's own grey and is
//! darker than the pane, as Cursor has it (the list was a step lighter than the pane before), every grey is neutral, the cursor and the selection are the accent, the words read on the pane
//! and what is written on the accent reads on it. The id and the name did not move, so a person who chose this look gets the new grey.

use super::*;

/// A colour as the three bytes that a screen shows of it.
fn levels(colour: Hsla) -> [u8; 3] {
    let rgb = to_rgb(colour);
    [rgb.r, rgb.g, rgb.b]
}

#[test]
fn the_default_dark_look_is_neutral_grey_with_its_list_as_dark_as_the_window_and_darker_than_the_pane() {
    let scheme = schemes::default_for(Appearance::Dark);
    assert_eq!((scheme.id, scheme.name), ("dark", "Cursio Dark"), "the id and the name stay: a person who chose the look gets the new grey");
    assert_eq!(schemes::find("dark").map(|found| found.id), Some("dark"));
    let theme = Theme::from_scheme(scheme);
    assert_eq!(theme, Theme::dark(), "the window wears the colours that `Theme::dark` writes out");

    // The order Cursor has: the window and the list are one grey, and the pane is lighter than it (ours had the list lighter than the pane).
    let pane = to_hsla(theme.term.bg);
    assert_eq!(theme.sidebar, theme.ground, "the list is the window's own grey");
    assert!(luminance(theme.ground) < luminance(pane), "the window and the list are darker than the pane: {:?} and {:?}", levels(theme.ground), levels(pane));

    // A grey with no blue in it: the tones, the cards and the floating sheet have one number for red, green and blue.
    for (name, grey) in [("pane", pane), ("raised", theme.raised), ("ground", theme.ground), ("list", theme.sidebar), ("well", theme.sunken), ("sheet", theme.overlay), ("card", theme.card)] {
        let [red, green, blue] = levels(grey);
        assert!(red == green && green == blue, "{name} is a grey with a hue in it: {:?}", levels(grey));
    }

    // The accent is one colour for the links, the block of the cursor and the selection.
    assert_eq!(levels(theme.accent), [theme.term.cursor.r, theme.term.cursor.g, theme.term.cursor.b], "the block of the cursor is the accent");
    assert_eq!(levels(Hsla { a: 1.0, ..theme.term.selection }), levels(theme.accent), "the selection is the accent, see-through");

    assert!(contrast(theme.text, pane) >= 4.5, "the text on the pane: {:.2}", contrast(theme.text, pane));
    assert!(contrast(theme.accent, theme.on_fill) >= 4.5, "what is written on the accent: {:.2}", contrast(theme.accent, theme.on_fill));
}
