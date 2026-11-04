//! One rhythm in the top bar (`build133`, t3; the owner's «не ровно» of 2026-11-04: a tab chip was 32 high beside icon buttons of 24 and chips of 24, and every part
//! of the bar kept its own gaps). Everything that is pressed in the bar is `design::rhythm::CONTROL` high and stands on the bar's one centre line, and the gaps between
//! them are the table's (`design::rhythm`). A window of GPUI's test platform with stand-in panes, read at four widths.

use super::popover_kit::spots;
use super::strip_mark_tests::{Scene, open};
use crate::design::rhythm;
use gpui_kit::TestAppContext;

const WIDTHS: [f32; 4] = [410.0, 700.0, 1100.0, 1600.0];

/// What the bar can draw that is pressed, by the names the scripts know; a name that a width does not draw (the room took it, or the window has no use for it) is not there.
const PRESSED: [&str; 12] = ["tab-0", "tab-1", "new-tab", "tabs-all", "sessions", "tabs-layout", "palette", "bar-new-task", "bar-board", "files", "bar-more", "projects-chip"];

fn bar(cx: &mut TestAppContext, scene: &Scene) -> std::collections::BTreeMap<&'static str, [f32; 4]> {
    let all = spots(cx, scene.handle, "");
    PRESSED.iter().filter_map(|name| all.get(*name).map(|spot| (*name, *spot))).collect()
}

/// The gap between the right edge of `left` and the left edge of `right`, when both are drawn in this width.
fn gap(bar: &std::collections::BTreeMap<&'static str, [f32; 4]>, left: &str, right: &str) -> Option<f32> {
    let (a, b) = (bar.get(left)?, bar.get(right)?);
    Some(b[0] - (a[0] + a[2]))
}

#[gpui_kit::test]
fn everything_that_is_pressed_in_the_bar_is_one_height_on_one_centre_line(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let scene = open(cx, width, false);
        let drawn = bar(cx, &scene);
        eprintln!("{width}: {:?}", drawn.iter().map(|(name, spot)| format!("{name} {spot:?}")).collect::<Vec<_>>());
        for least in ["tab-0", "palette", "bar-more"] {
            assert!(drawn.contains_key(least), "at {width} the bar draws {least}: {:?}", drawn.keys().collect::<Vec<_>>());
        }
        let centre = crate::workspace::BAR_HEIGHT / 2.0;
        for (name, spot) in &drawn {
            assert!((spot[3] - rhythm::CONTROL).abs() <= 0.5, "at {width} {name} is {} high, the bar's one height is {}", spot[3], rhythm::CONTROL);
            let middle = spot[1] + spot[3] / 2.0;
            assert!((middle - centre).abs() <= 0.5, "at {width} {name} stands on y {middle}, the bar's centre line is {centre}");
        }
    }
}

#[gpui_kit::test]
fn the_gaps_of_the_bar_are_the_tables(cx: &mut TestAppContext) {
    let mut seen = 0;
    for width in WIDTHS {
        let scene = open(cx, width, false);
        let drawn = bar(cx, &scene);
        let near = |value: f32, want: f32| (value - want).abs() <= 0.5;
        for (left, right, want, what) in [
            ("tab-0", "tab-1", rhythm::BETWEEN_TABS, "two tabs"),
            ("palette", "bar-new-task", rhythm::BETWEEN_BUTTONS, "two buttons of a group"),
            ("bar-new-task", "bar-board", rhythm::BETWEEN_BUTTONS, "two buttons of a group"),
            ("files", "bar-more", rhythm::BETWEEN_BUTTONS, "two buttons of a group"),
            ("sessions", "tabs-layout", rhythm::BETWEEN_THINGS, "two things at the left of the bar"),
            ("bar-board", "files", rhythm::BETWEEN_GROUPS, "the two groups of the right side"),
        ] {
            if let Some(found) = gap(&drawn, left, right) {
                seen += 1;
                assert!(near(found, want), "at {width} the gap between {left} and {right} ({what}) is {found}, the table says {want}");
            }
        }
    }
    assert!(seen >= 6, "the test looked at {seen} gaps only");
}
