//! The plus of the strip along the top (b3931, his A1099c): it is the last button of the bar's right capsule (the eye, the search, the plus: as his picture of Rex Beta's bar has them), so it stays
//! where it is whatever the tabs do. Windows of GPUI's test platform with stand-in panes. What these read is where the plus stands against the strip, the buttons of its group and itself in other
//! windows, never how far from them.

use super::strip_bottom_tests::{all_boxes, strip_scene};
use crate::config::{StripAt, TabsHide, TabsLayout};
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

/// The slack that the rounding of a layout to whole points may give an edge.
const ROUNDING: f32 = 0.6;

fn box_of(seen: &BTreeMap<String, [f32; 4]>, name: &str) -> [f32; 4] {
    *seen.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", seen.keys().collect::<Vec<_>>()))
}

// MENDED to the new fact (b3931, his A1099c, rule 8): the row said the plus stands at the head of the right group, before the search, and this test pinned it there. His picture of Rex Beta's bar,
// the one that he saw, has the right capsule as the eye, the command and the plus, the plus LAST, and where a row's text and his picture disagree the picture is what he saw. So the plus is
// after the strip, after the free end of the strip and after the search (and the eye and the Board where they are drawn), before the menu that stands in the other capsule, and in the one
// place whether the strip holds one tab or six.
#[gpui_kit::test]
fn the_plus_is_the_last_button_of_the_right_capsule_and_stands_in_one_place_with_one_tab_or_many(cx: &mut TestAppContext) {
    for width in [1000.0, 700.0] {
        let mut places: Vec<(u32, [f32; 4])> = Vec::new();
        for count in [1, 3, 6] {
            let (_held, handle, _workspace) = strip_scene(cx, width, count, TabsLayout::Horizontal, StripAt::Top, TabsHide::Never);
            let seen = all_boxes(cx, handle);
            let (plus, strip, free, search, menu) =
                (box_of(&seen, "new-tab"), box_of(&seen, "tab-strip"), box_of(&seen, "strip-free"), box_of(&seen, "palette"), box_of(&seen, "bar-more"));
            assert!(plus[0] >= strip[0] + strip[2] - ROUNDING, "{count} tabs in {width} points: the plus {plus:?} is not after the strip {strip:?}");
            assert!(plus[0] >= free[0] + free[2] - ROUNDING, "{count} tabs in {width} points: the plus {plus:?} is not after the free end of the strip {free:?}");
            for name in ["bar-activity", "palette", "bar-board"] {
                if let Some(button) = seen.get(name) {
                    assert!(button[0] + button[2] <= plus[0] + ROUNDING, "{count} tabs in {width} points: {name} {button:?} is not before the plus {plus:?}, which is the last of its capsule");
                }
            }
            assert!(search[0] + search[2] <= plus[0] + ROUNDING, "{count} tabs in {width} points: the plus {plus:?} is not after the search {search:?}");
            assert!(plus[0] + plus[2] <= menu[0] + ROUNDING, "{count} tabs in {width} points: the plus {plus:?} is not before the menu {menu:?}, which is in the other capsule");
            places.push((count, plus));
        }
        let (_, first) = places[0];
        for (count, plus) in &places {
            assert!(
                (plus[0] - first[0]).abs() <= ROUNDING && (plus[1] - first[1]).abs() <= ROUNDING,
                "in {width} points the plus of {count} tabs is at {plus:?} and the plus of one tab is at {first:?}: it moved with the tabs"
            );
        }
    }
}
