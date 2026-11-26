//! The plus of the strip along the top (b3931, his A1099c): it is the first button of the bar's right group, so it stays where it is whatever the tabs do, as the plus of Rex Beta's right capsule
//! does, and a second press asks the hand to go nowhere. Windows of GPUI's test platform with stand-in panes. What these read is where the plus stands against the strip, the search and itself in
//! other windows, never how far from them.

use super::strip_bottom_tests::{all_boxes, strip_scene};
use crate::config::{StripAt, TabsHide, TabsLayout};
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

/// The slack that the rounding of a layout to whole points may give an edge.
const ROUNDING: f32 = 0.6;

fn box_of(seen: &BTreeMap<String, [f32; 4]>, name: &str) -> [f32; 4] {
    *seen.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", seen.keys().collect::<Vec<_>>()))
}

#[gpui_kit::test]
fn the_plus_stands_in_one_place_with_one_tab_or_many_after_the_strip_and_before_the_search(cx: &mut TestAppContext) {
    for width in [1000.0, 700.0] {
        let mut places: Vec<(u32, [f32; 4])> = Vec::new();
        for count in [1, 3, 6] {
            let (_held, handle, _workspace) = strip_scene(cx, width, count, TabsLayout::Horizontal, StripAt::Top, TabsHide::Never);
            let seen = all_boxes(cx, handle);
            let (plus, strip, free, search) = (box_of(&seen, "new-tab"), box_of(&seen, "tab-strip"), box_of(&seen, "strip-free"), box_of(&seen, "palette"));
            assert!(plus[0] >= strip[0] + strip[2] - ROUNDING, "{count} tabs in {width} points: the plus {plus:?} is not after the strip {strip:?}");
            assert!(plus[0] >= free[0] + free[2] - ROUNDING, "{count} tabs in {width} points: the plus {plus:?} is not after the free end of the strip {free:?}");
            assert!(plus[0] + plus[2] <= search[0] + ROUNDING, "{count} tabs in {width} points: the plus {plus:?} is not before the search {search:?}");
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
