//! The send of the card's reply field is the field's own round disc, in the two looks that the Thread's send has (`build_rail_card_inside_one_look`, his A992a): at rest, with nothing
//! written, a plate of the text's ink over the field with a quiet arrow; lit, with words to send, the text's ink with the ground of the pane for the arrow. It
//! was a square of 28 with a corner of 6 filled 45 % towards the primary, a light grey box in a dark field: the loudest shape of the card when nothing was written and a second
//! button beside the field's cap. `chat_ui::cards::send_colours` is private to the Thread's files, so the rail keeps a twin of it (`send_look`). The Thread lays its see-through tints on
//! its field; the rail has no ground that lets what is behind the window through (his A979b, `solid_rail.rs`), so at rest each is laid on the field's own ground and is solid.
//! The tones of the rest (the plate and the arrow, b4719) are not pinned: what is held is the states against one another, and that a lit arrow is read.

use super::*;
use crate::theme::{Appearance, contrast, over, to_hsla};
use gpui_kit::{AbsoluteLength, Fill};

#[test]
fn the_send_has_the_colours_of_the_threads_send_at_rest_and_lit() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let pane = to_hsla(theme.term.bg);
        let field = theme.field_ground();
        let (rest, lit) = (send_look(&theme, false), send_look(&theme, true));
        // At rest: the theme's own hover and press, each laid on the field's ground so that it is solid.
        assert_eq!((rest.hover, rest.press), (over(theme.pill_hover, field), over(design::press(&theme), field)), "{appearance:?}");
        // Lit: the ink of the words with the ground of the pane for the arrow, and under the pointer it goes away from the arrow, not towards it.
        let (hover, press) = crate::controls::deep_states(theme.text, pane);
        assert_eq!((lit.fill, lit.arrow, lit.hover, lit.press), (theme.text, pane, hover, press), "{appearance:?}");
        // What the disc is drawn on is solid (`contrast` takes both as solid), at rest and lit. The arrow of a Send that has words reads at 3 to 1 on its fill and under the pointer; the
        // arrow of the muted one is the disabled arrow of Cursor's button (the ink at 36 per cent, b4719): nothing is pressed there, and the floor is not asked of it.
        for (name, look) in [("rest", rest), ("lit", lit)] {
            for ground in [look.fill, look.hover, look.press] {
                assert!(ground.a == 1.0, "{appearance:?} {name}: a ground of the rail is solid: {ground:?}");
                if name == "lit" {
                    assert!(contrast(look.arrow, ground) >= 3.0, "{appearance:?} {name}: the arrow is {:.2} to 1 on its fill", contrast(look.arrow, ground));
                }
            }
        }
        // What is not written is not loud: at rest the disc is nearer to the card than the lit one is to it.
        let card = design::fill(&theme, Tone::Floating);
        assert!(contrast(rest.fill, card) < contrast(lit.fill, card), "{appearance:?}: the send at rest is quieter than the one with words to send");
    }
}

#[test]
fn the_send_is_one_round_disc_of_the_size_of_a_row_button_and_nothing_is_square() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        for lit in [false, true] {
            let look = send_look(&theme, lit);
            let mut disc = send_disc(theme, lit);
            let style = disc.style().clone();
            assert_eq!(style.background, Some(Fill::from(look.fill)), "{appearance:?} lit {lit}: the disc is filled with its look");
            let corner = &style.corner_radii;
            for radius in [corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left] {
                // `rounded_full` is a radius far over half the size: the disc has no corner.
                assert!(
                    matches!(radius, Some(AbsoluteLength::Pixels(round)) if round >= px(crate::controls::ICON_BUTTON / 2.0)),
                    "{appearance:?} lit {lit}: the disc is round, not a box with a corner: {radius:?}"
                );
            }
            assert_eq!(style.size.width, Some(px(crate::controls::ICON_BUTTON).into()), "{appearance:?} lit {lit}");
            assert_eq!(style.size.height, Some(px(crate::controls::ICON_BUTTON).into()), "{appearance:?} lit {lit}");
        }
    }
}
