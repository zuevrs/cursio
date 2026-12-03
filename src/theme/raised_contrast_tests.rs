//! The floor that the text of a terminal is held to where the programs chose their colours for the other ground (`RAISED_MIN_CONTRAST`, b4939): above the gentle one that `terminal_min_contrast` asks for, so text that
//! the gentle floor leaves is moved by the raised one and by it alone, and text that already reads, or is concealed on purpose, is left as it is.

use super::*;
use gpui::hsla;

#[test]
fn the_raised_floor_moves_the_text_that_the_gentle_floor_leaves_and_leaves_what_already_reads() {
    const { assert!(RAISED_MIN_CONTRAST > TERMINAL_MIN_CONTRAST, "the raised floor is the higher of the two") };
    // A grey that sits between the floors, on a light ground and on a dark one.
    for (ground, text) in [(hsla(0.0, 0.0, 1.0, 1.0), hsla(0.0, 0.0, 0.54, 1.0)), (hsla(0.0, 0.0, 0.05, 1.0), hsla(0.0, 0.0, 0.4, 1.0))] {
        let before = contrast(text, ground);
        assert!(before > TERMINAL_MIN_CONTRAST && before < RAISED_MIN_CONTRAST, "{text:?} on {ground:?} reads at {before}, between the floors");
        assert_eq!(readable(text, ground, TERMINAL_MIN_CONTRAST), text, "the gentle floor leaves it as it is");
        let lifted = readable(text, ground, RAISED_MIN_CONTRAST);
        assert!(contrast(lifted, ground) >= RAISED_MIN_CONTRAST, "the raised floor moves it until it reads: {lifted:?}");
        assert_eq!((lifted.h, lifted.s, lifted.a), (text.h, text.s, text.a), "only its lightness moves");
    }
    let (white, black) = (hsla(0.0, 0.0, 1.0, 1.0), hsla(0.0, 0.0, 0.0, 1.0));
    assert_eq!(readable(black, white, RAISED_MIN_CONTRAST), black, "text that reads on its ground is left as it is");
    assert_eq!(readable(white, white, RAISED_MIN_CONTRAST), white, "text that is hidden on purpose (the same colour as its ground) is left hidden");
}
