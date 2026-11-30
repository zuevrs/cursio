//! The capsules of a strip that floats (b3314), in windows of GPUI's test platform with stand-in panes. Rex Beta lays its toolbar as three capsules, the row of
//! the tabs, the picker of the project and the buttons, only while the toolbar hides; a strip that stays is a flat bar. Here the strip that hides (`tabs_hide = "auto"`) is the same: the chip of the
//! project and the buttons are in a capsule each while it is down, and the tabs come in one more when it is up, along the top and at the foot; with the strip always there nothing is a capsule.
//! What these read is where the pieces stand, never how large or how coloured a capsule is.

use super::sidebar_hide_tests::{point_at, read};
use super::strip_bottom_tests::{WINDOW_HEIGHT, all_boxes, frames, inside, strip_scene};
use crate::config::{StripAt, TabsHide, TabsLayout};
use gpui_kit::TestAppContext;

/// The three capsules by the names that a script finds them by.
const PICKER: &str = "strip-capsule-picker";
const TABS: &str = "strip-capsule-tabs";
const BUTTONS: &str = "strip-capsule-buttons";

/// Across the window: a place over the strip's row that is far from both ends.
const ALONG: f32 = 500.0;

/// What the capsule of the tabs holds: the tabs and the strip they scroll in. The plus is not one of them along the top: it is the last button of the right group (b3931), in the capsule of the buttons.
const TABS_PIECES: [&str; 4] = ["tab-0", "tab-1", "tab-2", "tab-strip"];

fn box_of(seen: &std::collections::BTreeMap<String, [f32; 4]>, name: &str) -> [f32; 4] {
    *seen.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", seen.keys().collect::<Vec<_>>()))
}

#[gpui_kit::test]
fn a_strip_that_stays_is_flat_on_the_bar_and_has_no_capsule(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Never);
    let seen = all_boxes(cx, handle);
    for name in [PICKER, TABS, BUTTONS] {
        assert!(!seen.contains_key(name), "{name} is not drawn while the strip stays: the bar is flat");
    }
    for name in TABS_PIECES.iter().chain(["new-tab"].iter()) {
        assert!(seen.contains_key(*name), "{name} is in the bar as it was");
    }
    assert!(!read(cx, &workspace, |ws| ws.strip_in_capsules()), "the rule says no");
}

#[gpui_kit::test]
fn a_strip_that_hides_has_the_chip_of_the_project_and_the_buttons_in_a_capsule_each_and_the_tabs_in_one_more_when_it_is_up(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto);
    assert!(read(cx, &workspace, |ws| ws.strip_in_capsules()), "the rule says yes");
    // Down: MENDED to the new fact (his A1144d, rule 8): this read the capsule of the project's chip and the capsule of the buttons standing in the bar while the strip was away. The whole row goes with the strip now
    // (`bar_row_hides`), so none of the three capsules is drawn while it is down.
    let seen = all_boxes(cx, handle);
    for name in [PICKER, TABS, BUTTONS, "strip-scope-chip", "palette", "bar-more"] {
        assert!(!seen.contains_key(name), "{name} is not drawn while the row is away: {:?}", seen.keys().collect::<Vec<_>>());
    }
    // Up: the tabs come in a capsule, the chip of the project and the buttons in a capsule each, and the free end of the strip stays outside the tabs'. The plus comes with them, but as the last button of the group in the capsule of the buttons (b3931).
    point_at(cx, handle, ALONG, 2.0);
    frames(cx, handle);
    let seen = all_boxes(cx, handle);
    let tabs = box_of(&seen, TABS);
    for name in ["palette", "bar-more"] {
        assert!(inside(box_of(&seen, name), box_of(&seen, BUTTONS)), "{name} stands in the capsule of the buttons");
    }
    for name in TABS_PIECES {
        assert!(inside(box_of(&seen, name), tabs), "{name} stands in the capsule of the tabs: {tabs:?}");
    }
    assert!(inside(box_of(&seen, "new-tab"), box_of(&seen, BUTTONS)), "the plus stands in the capsule of the buttons, with the strip up");
    let free = box_of(&seen, "strip-free");
    assert!(free[0] >= tabs[0] + tabs[2] - 0.6, "the free end of the strip is beside the capsule and not in it: {free:?} against {tabs:?}");
    assert!(inside(box_of(&seen, "strip-scope-chip"), box_of(&seen, PICKER)), "the project's chip is in its capsule still");
    assert!(box_of(&seen, PICKER)[0] + box_of(&seen, PICKER)[2] <= tabs[0] + 0.6, "the picker's capsule is before the tabs'");
    assert!(tabs[0] + tabs[2] <= box_of(&seen, BUTTONS)[0] + 0.6, "and the buttons' after");
}

#[gpui_kit::test]
fn a_bar_at_the_foot_that_hides_has_its_three_capsules_in_the_row_there_and_none_at_the_top(cx: &mut TestAppContext) {
    // MENDED to the new fact (his A1163a, rule 8): this was `a_strip_at_the_foot_that_hides_has_its_tabs_in_a_capsule_in_the_row_there_and_the_bar_keeps_its_two`, and it pinned the project's capsule and the buttons'
    // staying in the bar at the top while only the tabs' capsule went to the foot, with the plus after the tabs. The whole bar is the row at the foot: the three capsules stand in it as they stand in the
    // row along the top, and the plus is the last button of the buttons' capsule.
    let (_held, handle, _workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    let seen = all_boxes(cx, handle);
    for name in [PICKER, TABS, BUTTONS] {
        assert!(!seen.contains_key(name), "{name} is not drawn while the bar at the foot is down: {:?}", seen.keys().collect::<Vec<_>>());
    }
    point_at(cx, handle, ALONG, WINDOW_HEIGHT - 2.0);
    frames(cx, handle);
    let seen = all_boxes(cx, handle);
    let (tabs, row) = (box_of(&seen, TABS), box_of(&seen, "strip-foot"));
    for name in [PICKER, TABS, BUTTONS] {
        assert!(inside(box_of(&seen, name), row), "the capsule {name} stands in the row at the foot: {:?} in {row:?}", box_of(&seen, name));
    }
    for name in TABS_PIECES {
        assert!(inside(box_of(&seen, name), tabs), "{name} stands in the capsule of the tabs: {tabs:?}");
    }
    assert!(inside(box_of(&seen, "new-tab"), box_of(&seen, BUTTONS)), "the plus stands in the capsule of the buttons, as it does along the top");
    assert!(box_of(&seen, PICKER)[0] + box_of(&seen, PICKER)[2] <= tabs[0] + 0.6 && tabs[0] + tabs[2] <= box_of(&seen, BUTTONS)[0] + 0.6, "the capsules stand in their order");
}
