//! The look of the row of a fold under the pointer, on every scheme there is: the one colour that the pictures of the fold
//! (`golden_long_fold_hover`) showed wrong. What the pane draws for a fold, and what a press and the wheel do, is pinned in
//! `long_fold_window_tests`.
use super::*;
use crate::theme::schemes;
use gpui_kit::black;

/// The pane's card is drawn a little see-through, so the pane that a picture shows is not exactly the tone it is made of: on Cursio Light the
/// tone is 255 and the picture has 240. A solid step off the tone (`hover` of `Raised`, 241 there) was one level from that pane, and the pointer
/// on the row showed nothing in Light. The window's one hover is the text's ink at 6 per cent over whatever is under it, which shows on the tone
/// and on the card as it is drawn.
#[test]
fn the_row_of_a_fold_under_the_pointer_is_the_one_wash_and_shows_on_the_pane_as_drawn() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let fill = fold_row_hover(&theme);
        assert_eq!(fill, design::wash(&theme), "{}: the one hover of the window, and no tone of its own", scheme.name);
        assert!(fill.a < 1.0, "{}: a solid fill is right on the tone it was made of and on nothing else", scheme.name);
        // The pane as its tone, and as a card that is a little see-through draws it (6 per cent towards black, as Cursio Light's comes out).
        for (pane, kind) in [(theme.raised, "its tone"), (mix(theme.raised, black(), 0.06), "a see-through card")] {
            let seen = contrast(over(fill, pane), pane);
            assert!(seen >= 1.05, "{} on the pane as {kind}: the row under the pointer is {seen:.3} to 1 from it, no step that the eye finds", scheme.name);
        }
    }
}
