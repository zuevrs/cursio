//! The ink and the boxes of a pill of the row over the field (his A1013c, 2026-11-19, and his A1146f, 2026-11-27): a pill is a word in the quiet ink with no box at rest, the wash of a hover
//! under the pointer and the picked step while its tray is open, and each is read on the ground it stands on. The numbers of the strip that this test held (a line of one point and a row of 26,
//! a chip of 24 with a point of air round it, 8 round its words and the width that those make) are deleted with the band they measured (pack_composer_popups_like_cursor_1127, rule 8): the pills
//! are outline pills standing over the field, and what the window DRAWS of the row is `window_tests::files_strip_docked`, which reads `POD` and `STRIP` from the code that draws it.

use super::*;
use crate::chat_ui::foot_chips::{self, chip_fill, chip_ink, chip_wash};
use crate::chat_ui::foot_row;
use crate::theme::schemes;
use field::working as work;

#[test]
fn a_pill_is_a_word_in_the_quiet_ink_with_no_box_at_rest_and_a_box_only_under_the_pointer_or_while_its_tray_is_open() {
    // The row keeps 8 at each end for the first and the last, and the words of a pill are 12 points (Cursor's `font-size: 12px`), as the chips under the field are.
    assert_eq!(foot_chips::STRIP_SIDE, 8.0, "8 points kept at each end of the row");
    assert_eq!(foot_row::LABEL, 12.0, "the words of a pill are 12 points, as the chips under the field are");
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        // No fill at rest, the chip alone on the strip or among others (a lone chip on a band is what read as a button put there); the wash of a hover under the pointer; the
        // picked step while its card is open.
        assert_eq!(chip_fill(&theme, false), None, "{name}: a chip has no box at rest");
        assert_eq!(chip_fill(&theme, true), Some(design::selected(&theme, Tone::Raised)), "{name}: the box of an open chip is the picked step");
        assert_eq!(chip_wash(&theme, false), design::hover(&theme, Tone::Raised), "{name}: the box under the pointer is the wash of a hover");
        assert_eq!(chip_wash(&theme, true), design::selected(&theme, Tone::Raised), "{name}: the pointer on an open chip does not take the picked step away");
        // The ink: `color: var(--cursor-icon-secondary)` at rest, which is the quiet ink of the Thread here (the one the working line beside it is set in); the text's own while the
        // pointer is on it or its card is open (Cursor: opacity .8 to 1).
        assert_eq!(chip_ink(theme, false), dim(theme), "{name}: the quiet ink at rest");
        assert_eq!(chip_ink(theme, true), theme.text, "{name}: the full ink under the pointer and while open");
        // It is read where it stands: on the strip's ground at rest and while the agent works (the field steps back then), and the full ink on the boxes it lights.
        for working in [false, true] {
            let ground = work::fill_of(theme, working);
            let rest = contrast(chip_ink(theme, false), ground);
            assert!(rest >= READABLE, "{name}: the quiet ink reads {rest:.2} : 1 on the strip (working: {working}), under {READABLE}");
        }
        for (what, light) in [("wash", chip_wash(&theme, false)), ("open", chip_wash(&theme, true))] {
            let lit = contrast(chip_ink(theme, true), light);
            assert!(lit >= READABLE, "{name}: the full ink reads {lit:.2} : 1 on the {what} box, under {READABLE}");
        }
    }
}
