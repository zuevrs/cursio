//! The shape of the strip over the field, in Cursor's numbers (his A1013c, 2026-11-19, the third word about this strip after A948e and A979l: build326 docked it on the field, and what it
//! docked was a band 28 points high, almost as tall as the one-row field of 44, with ONE small filled chip in its corner and a hairline under it, which read as a second empty row,
//! «выглядит не красиво»). Cursor's bar over its input is one point of line and a row of 26, and what stands in it is a word in the quiet ink with `4px 8px` round it, which has a
//! box only under the pointer (`workbench.glass.main.js`, the files row of the composer: `height: 26px`, `padding: 4px 8px`, `font-size: 12px`, `color: var(--cursor-icon-secondary)`).
//! The strip is the same here, and each number is pinned beside where Cursor has it; what the window DRAWS of it (the strip's box on the field's edge, its corners and its line, the
//! pill and the chips in one place) is `window_tests::files_strip_docked`, which reads `STRIP` from the same constant, so that the two cannot part.

use super::*;
use crate::chat_ui::foot_chips::{self, chip_fill, chip_ink, chip_wash};
use crate::chat_ui::foot_row::{self, Chip, Kind};
use crate::theme::schemes;
use field::working as work;

#[test]
fn the_strip_is_cursors_line_and_row_of_26_and_a_chip_is_a_word_with_8_round_it_and_a_box_only_under_the_pointer() {
    // The bar: `border: 1px` over a row of `height: 26px`, 27 together (it was `CHIP + 2`, 28, and a chip of 24 had a point and a half of air over it and under it).
    assert_eq!(CHIP, 26.0, "the row of the strip is the box of the working line, which is Cursor's 26");
    assert_eq!(foot_chips::STRIP, 1.0 + 26.0, "Cursor's bar is a line of one point and a row of 26");
    // A chip is Cursor's toggle: 24 high (the height of its section heads), a point of air over it and under it in the row.
    assert_eq!(PILL, 24.0);
    assert_eq!((foot_chips::STRIP - 1.0 - PILL) / 2.0, 1.0, "a point of air over the chip and one under it");
    // `padding: 4px 8px` of the toggle: 8 round the words of a chip, and the strip keeps 8 at each end for the first and the last (both were 12: a filled chip's box stood level with
    // the `+`). The planner counts the same 8 (`foot_row::SIDE`), and the words at the same 12 (`foot_row::LABEL`) with six tenths of it for a letter, over what the face has.
    assert_eq!(foot_row::SIDE, 8.0, "8 points at each side of the words of a chip, and the planner counts the same 8");
    assert_eq!(foot_chips::STRIP_SIDE, 8.0, "8 points kept at each end of the strip");
    assert_eq!(foot_row::LABEL, 12.0, "the words of a chip are 12 points (Cursor's `font-size: 12px`), as the chips under the field are");
    let queue = Chip { kind: Kind::Queue, text: "Queue 2".into(), dot: None, lead: false };
    assert!((queue.width() - (2.0 * 8.0 + 7.0 * 7.2)).abs() < 0.01, "a chip is 8 + its letters at 7.2 + 8, not 12 + letters at 6.6 + 12: {}", queue.width());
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
