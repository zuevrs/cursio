//! The card has ONE label (`build_rail_card_inside_one_look`, his A992a): the quiet 11 points of the anatomy (`anatomy::label`), over the stack of the asks that wait. It was
//! 11 points semibold on a line of 16, a second bold style beside the plain words of the rows that no other card has.

use super::*;
use crate::theme::Appearance;

#[test]
fn the_one_label_of_the_card_is_the_quiet_eleven_of_the_anatomy_and_never_bold() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let mut mine = label("Waiting for you \u{b7} 2 of 3", theme);
        let mut anatomy_label = anatomy::label(&theme, "Waiting for you \u{b7} 2 of 3");
        let (mine, other) = (mine.style().clone(), anatomy_label.style().clone());
        // It is the label of every card, written once in the design: the same size, the same line, the same faint ink.
        assert_eq!((mine.text.font_size, mine.text.line_height, mine.text.color), (other.text.font_size, other.text.line_height, other.text.color), "{appearance:?}");
        assert_eq!(mine.text.font_size, Some(px(11.0).into()), "{appearance:?}: eleven points");
        assert_eq!(mine.text.color, Some(theme.text_faint), "{appearance:?}: the faint ink");
        // A weight that is not set is the regular one; it was semibold, a second bold style beside the head's name, and no row of a list in the card is bold.
        assert!(mine.text.font_weight.is_none_or(|weight| weight.0 <= FontWeight::NORMAL.0), "{appearance:?}: {:?}", mine.text.font_weight);
        assert_eq!(rail::LABEL as f32, 14.0, "its line is the 14 that the card counts (`rail::LABEL`)");
    }
}
