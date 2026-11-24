//! The one line round a card (`card_line`, his A1085g): Rex Beta's card has its line seven levels over the card, where the theme's own hairline (`Theme::card_border`, which the rails, the
//! blocks of a Thread and the pushed lines of a sheet keep) is twelve on a Dark glass. What is pinned is how the line relates to that hairline in every scheme and both lights, so that the
//! card, the list that the pointer brings and a sheet cannot drift apart; no number of the look is pinned.

use super::card_line;
use crate::theme::{Appearance, Theme, schemes};

fn themes() -> Vec<(&'static str, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name, Theme::from_scheme(scheme))).collect()
}

#[test]
fn the_card_line_is_the_colour_of_the_themes_hairline_and_never_stronger_and_a_light_look_keeps_its_own() {
    for (name, theme) in themes() {
        let line = card_line(&theme);
        assert!(line.a > 0.0, "{name}: a card line that is seen");
        assert!(line.a <= theme.card_border.a, "{name}: the card's line is never stronger than the theme's hairline: {line:?} against {:?}", theme.card_border);
        assert_eq!((line.h, line.s, line.l), (theme.card_border.h, theme.card_border.s, theme.card_border.l), "{name}: the same colour as the hairline, only its share differs");
        if theme.appearance == Appearance::Light {
            assert_eq!(line, theme.card_border, "{name}: a Light look keeps the card's own line");
        } else {
            assert!(line.a < theme.card_border.a, "{name}: a Dark look takes Rex's step, which is less than the hairline the rails keep");
        }
    }
}
