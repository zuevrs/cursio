//! The table of the panel at the right (the comment over `HEAD_EDGE` in `card.rs`; design65, his A949j) held as numbers, so that a later change
//! of the panel is checked against what the study found and not against what the code happened to say: one test for each row of the table
//! that has a number, in the order of the table. A pin here that a deliberate change breaks is mended to the new fact and says so over the line.

use super::{HEAD_BARE, HEAD_CLOSE, HEAD_EDGE, HEAD_SWITCH, HEAD_TOOL, head_tools, head_tools_room};
use crate::config::Density;
use crate::scale::Row;

/// The row of the table `row`: a line of the tree and a changed file are one height, 26 and 24 compact, between the 22 of the explorer that
/// Cursor carries and the 28 of the tree of its Glass.
#[test]
fn a_line_of_the_files_and_a_changed_file_are_26_points_and_24_compact() {
    for row in [Row::File, Row::Change] {
        assert_eq!(Density::Comfortable.row_height(row), 26.0, "{row:?}");
        assert_eq!(Density::Compact.row_height(row), 24.0, "{row:?}: the least that is still a hit area");
    }
}

/// The row of the table `head`: the tools of the head are icons of 24, give way last first and never take the room of the switch and of the way to put the panel away, and where that way is the
/// bar's own Files button (nothing of the head is its) they have its room as well. Mended to the new fact (his A1089a, rule 8): the head has two tools now (`HEAD_TOOLS`: find a file and the
/// `...`), and the function is tried with a head that asks for three, the number it was made for; the pins of the number of tools and of the widths of the old panel (280 holds three, 240 two)
/// are gone, pins of LOOK.
#[test]
fn the_tools_of_the_head_give_way_last_first_and_never_take_the_room_of_the_switch_and_the_cross() {
    const ASKED: usize = 3;
    assert_eq!(HEAD_TOOL, 24.0, "a tool is an icon button");
    assert_eq!(head_tools_room(0), 0.0);
    assert_eq!(head_tools_room(ASKED), 72.0);
    // With the cross drawn the switch and the cross come first.
    assert_eq!(HEAD_BARE, 3.0 * HEAD_EDGE + HEAD_SWITCH + HEAD_CLOSE);
    assert_eq!(head_tools(HEAD_BARE - 1.0, 0.0, ASKED, true), 0);
    assert_eq!(head_tools(HEAD_BARE, 0.0, ASKED, true), 0);
    assert_eq!(head_tools(HEAD_BARE + HEAD_TOOL, 0.0, ASKED, true), 1);
    assert_eq!(head_tools(HEAD_BARE + 2.0 * HEAD_TOOL - 0.5, 0.0, ASKED, true), 1, "a tool that does not fit whole is not drawn");
    assert_eq!(head_tools(HEAD_BARE + 3.0 * HEAD_TOOL, 0.0, ASKED, true), 3);
    assert_eq!(head_tools(10_000.0, 0.0, ASKED, true), 3, "never more than the head asks for");
    assert_eq!(head_tools(10_000.0, 0.0, 1, true), 1, "a head that asks for one (a computer, where nothing is made from here) gets one");
    assert_eq!(head_tools(10_000.0, 0.0, 0, true), 0);
    // The tabs of plugins that stand in the switch keep their room before the tools.
    assert_eq!(head_tools(HEAD_BARE + 3.0 * HEAD_TOOL, 30.0, ASKED, true), 1);
    // Without the cross (the bar's button is over the head) its room and its gap are the tools'.
    assert_eq!(head_tools(HEAD_BARE - HEAD_EDGE - HEAD_CLOSE + 3.0 * HEAD_TOOL, 0.0, ASKED, false), 3);
    assert_eq!(head_tools(HEAD_BARE - HEAD_EDGE - HEAD_CLOSE + 3.0 * HEAD_TOOL - 0.5, 0.0, ASKED, false), 2);
    // Narrowing a point at a time takes them last first and never brings one back.
    let mut before = ASKED;
    let mut width = 400.0;
    while width >= HEAD_BARE {
        let now = head_tools(width, 0.0, ASKED, true);
        assert!(now <= before, "{width}: a tool is back");
        before = now;
        width -= 1.0;
    }
}
