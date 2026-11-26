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
    // Down: the strip is not there, so the capsule of the tabs is not; what the bar keeps of its own stands in two.
    let seen = all_boxes(cx, handle);
    assert!(!seen.contains_key(TABS), "no strip, no capsule of its tabs");
    let (picker, buttons) = (box_of(&seen, PICKER), box_of(&seen, BUTTONS));
    assert!(inside(box_of(&seen, "strip-scope-chip"), picker), "the chip of the project stands in its capsule: {picker:?}");
    for name in ["palette", "bar-more"] {
        assert!(inside(box_of(&seen, name), buttons), "{name} stands in the capsule of the buttons: {buttons:?}");
    }
    // Up: the tabs come in a capsule, and the free end of the strip stays outside it. The plus comes with them, but as the last button of the group in the capsule of the buttons (b3931).
    point_at(cx, handle, ALONG, 2.0);
    frames(cx, handle);
    let seen = all_boxes(cx, handle);
    let tabs = box_of(&seen, TABS);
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
fn a_strip_at_the_foot_that_hides_has_its_tabs_in_a_capsule_in_the_row_there_and_the_bar_keeps_its_two(cx: &mut TestAppContext) {
    let (_held, handle, _workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    let seen = all_boxes(cx, handle);
    assert!(!seen.contains_key(TABS), "the strip at the foot is not drawn while it is down");
    assert!(seen.contains_key(PICKER) && seen.contains_key(BUTTONS), "the bar at the top keeps the capsules of its own");
    point_at(cx, handle, ALONG, WINDOW_HEIGHT - 2.0);
    frames(cx, handle);
    let seen = all_boxes(cx, handle);
    let (tabs, row) = (box_of(&seen, TABS), box_of(&seen, "strip-foot"));
    assert!(inside(tabs, row), "the capsule of the tabs stands in the row at the foot: {tabs:?} in {row:?}");
    // The row at the foot has no right group, so its plus stays after the tabs, in their capsule.
    for name in TABS_PIECES.iter().chain(["new-tab"].iter()) {
        assert!(inside(box_of(&seen, name), tabs), "{name} stands in the capsule of the tabs: {tabs:?}");
    }
}
