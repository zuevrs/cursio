//! One rhythm in the top bar (`build133`, t3; the owner's «не ровно» of 2026-11-04: a tab chip was 32 high beside icon buttons of 24 and chips of 24, and every part
//! of the bar kept its own gaps). Everything that is pressed in the bar is `design::rhythm::CONTROL` high and stands on the bar's one centre line, and the gaps between
//! them are the table's (`design::rhythm`). A window of GPUI's test platform with stand-in panes, read at four widths.

use super::popover_kit::spots;
use super::strip_mark_tests::{Scene, open};
use crate::design::rhythm;
use gpui_kit::TestAppContext;

const WIDTHS: [f32; 4] = [410.0, 700.0, 1100.0, 1600.0];

/// What the bar can draw that is pressed, by the names the scripts know; a name that a width does not draw (the room took it, or the window has no use for it) is not there.
/// MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the clock is a button of the strip's bar again, so it is read for its height and its centre line.
const PRESSED: [&str; 10] = ["tab-0", "tab-1", "new-tab", "tabs-all", "sessions", "strip-scope-chip", "palette", "bar-board", "files", "bar-more"];

fn bar(cx: &mut TestAppContext, scene: &Scene) -> std::collections::BTreeMap<&'static str, [f32; 4]> {
    let all = spots(cx, scene.handle, "");
    PRESSED.iter().filter_map(|name| all.get(*name).map(|spot| (*name, *spot))).collect()
}

/// Whether the groups of the bar's right end are drawn in capsules in this window.
fn drawn_in_capsules(cx: &mut TestAppContext, scene: &Scene) -> bool {
    spots(cx, scene.handle, "").contains_key("bar-capsule-window")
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
        // MENDED to the new fact (the strip stands in the bar and has a row of its own, 46 points in the comfortable look: `design::top_row().strip`): the bar's centre line is the middle of THAT row,
        // not of the 44 that every place had, and a tab is a chip of the row's one thickness (`strip.capsule`, his A1336: the capsules' too) where the buttons are `CONTROL` high (28); they all stand on the one centre line.
        let rows = crate::design::top_row();
        let centre = rows.strip.row / 2.0;
        // MENDED to the new fact (the capsule-size pack, his A1163b, rule 8): the buttons of the right end stand in capsules, where each is a disc of the plate (`rhythm::PLATE_DISC`) and not a
        // `CONTROL`; the clock of the Sessions stands bare on the bar and stays a control.
        let in_plate = drawn_in_capsules(cx, &scene);
        for (name, spot) in &drawn {
            // DELETED (rule 8, a pin of look; `pack_horizontal_bar_like_rex_1127`, his A1146c/g: one chip shape in the bar): the height of the project pill and of the chip of the list of tabs. They are capsules
            // of the strip's chip, as the tabs are, and no longer buttons of `CONTROL`; what stays for them is the centre line below.
            let height = if name.starts_with("tab-") {
                Some(rows.strip.capsule)
            } else if matches!(*name, "strip-scope-chip" | "tabs-all") {
                None
            } else if in_plate && *name != "sessions" {
                Some(rhythm::PLATE_DISC)
            } else {
                Some(rhythm::CONTROL)
            };
            if let Some(height) = height {
                assert!((spot[3] - height).abs() <= 0.5, "at {width} {name} is {} high, its height in the bar is {height}", spot[3]);
            }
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
        // MENDED to the new fact (the capsule-size pack, his A1163b, rule 8): in a capsule the discs of a group touch (their pitch is their width, as Rex Beta's buttons') and the two groups meet
        // across what the capsules have beyond their discs (the end room and the hairline of each) and the gap between two capsules of the strip (`rhythm::BETWEEN_CAPSULES`); bare on the bar the table's gaps stand.
        let thick = crate::design::top_row().strip.capsule;
        let plate_end = rhythm::room_in(thick, rhythm::PLATE_DISC) + rhythm::RIM;
        let (apart, groups) = if drawn_in_capsules(cx, &scene) {
            (0.0, 2.0 * plate_end + rhythm::BETWEEN_CAPSULES)
        } else {
            (rhythm::BETWEEN_BUTTONS, rhythm::BETWEEN_GROUPS)
        };
        for (left, right, want, what) in [
            ("tab-0", "tab-1", rhythm::BETWEEN_TABS, "two tabs"),
            ("palette", "bar-board", apart, "two buttons of a group"),
            ("files", "bar-more", apart, "two buttons of a group"),
            // MENDED to the new fact (b3931, his A1099c, rule 8): the strip's plus is the last button of the first group, as his picture of Rex Beta's bar has it, so the two groups of the right side meet
            // between the plus and Files, where they met between the Board and Files.
            ("new-tab", "files", groups, "the two groups of the right side"),
        ] {
            if let Some(found) = gap(&drawn, left, right) {
                seen += 1;
                assert!(near(found, want), "at {width} the gap between {left} and {right} ({what}) is {found}, the table says {want}");
            }
        }
    }
    assert!(seen >= 5, "the test looked at {seen} gaps only");
}
