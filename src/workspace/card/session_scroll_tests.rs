//! Which rows of the earlier sessions are built while the list is scrolled. The list of the Sessions panel is ONE scroll area and the rows of
//! the agents at work stand over the earlier sessions in it: the rows that are seen must be built wherever the section begins (the third
//! audit's F3-8: a constant of 120 points for what stood over the section left a blank gap above the first earlier row once twelve
//! sessions were at work).

use super::*;
use crate::workspace::popover_kit::{drawn};
use gpui_kit::test::TestWindowExt as _;

#[test]
fn a_measured_section_is_seen_where_it_is_in_the_list() {
    // Twelve rows of Running and their head stand over it: 418 points. The list is scrolled to 1,000, so the seen part of the section
    // begins 582 points down it, and the room built beyond it is the overscan on both sides.
    let (top, bottom) = seen_of_section(1000.0, 500.0, Some(418.0), 64.0);
    assert_eq!((top, bottom), (518.0, 1146.0));
    // The constant that the list used (120 points of Running, whatever stood there) began the build at 816 and left 298 points empty.
    assert!(top <= 1000.0 - 418.0, "what is seen begins at 582 and the build begins before it");
    assert!(bottom >= 1000.0 - 418.0 + 500.0, "and ends after what is seen");
}

#[test]
fn a_section_under_the_foot_of_the_viewport_builds_nothing_and_one_at_the_top_builds_from_its_top() {
    // Scrolled to the top with 800 points over it: nothing of the section is near the viewport.
    let (_, bottom) = seen_of_section(0.0, 500.0, Some(800.0), 64.0);
    assert!(bottom < 0.0, "the section is under the foot of the viewport, so no row of it is built: {bottom}");
    // Scrolled less than what stands over it: what is seen is above the section, and the build begins at its top, never above it.
    let (top, bottom) = seen_of_section(200.0, 500.0, Some(418.0), 64.0);
    assert_eq!(top, 0.0);
    assert_eq!(bottom, 200.0 - 418.0 + 500.0 + 64.0);
}

#[test]
fn a_section_whose_place_is_not_known_is_built_from_its_top_down_to_the_foot_of_what_could_be_seen() {
    // It may begin anywhere from the top of the list: the least that is safe is from its own top to where the foot of the viewport is if
    // nothing stood over it.
    assert_eq!(seen_of_section(0.0, 500.0, None, 64.0), (0.0, 564.0));
    assert_eq!(seen_of_section(1000.0, 500.0, None, 64.0), (0.0, 1564.0));
}

// DELETED (his A1089a, rule 8): the tests of rows of the Running group of the old panel at the left (and of the walks and fields that read them): no row of the group is drawn any more, a Thread at work is a row of the list's tabs.