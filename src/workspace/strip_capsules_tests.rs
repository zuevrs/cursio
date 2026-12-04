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

// ---- one chip, one plate (his A1176a: «мне не нравится как выглядят чипы горизонтально») ----

/// How far a chip stands inside the capsule that holds it, at its left, top, right and bottom (`[x, y, w, h]` boxes of the last frame). The probes of a capsule say the inside of its hairline, so
/// what is read here is what is left of the capsule's own fill between the hairline and the chip.
fn room_round(chip: [f32; 4], capsule: [f32; 4]) -> [f32; 4] {
    [chip[0] - capsule[0], chip[1] - capsule[1], capsule[0] + capsule[2] - (chip[0] + chip[2]), capsule[1] + capsule[3] - (chip[1] + chip[3])]
}

#[test]
fn the_plate_of_a_capsule_lies_inside_it_by_the_capsules_gap_and_keeps_the_capsules_corner_less_that_gap() {
    use crate::design::{capsule_corner, rhythm};
    // MENDED to the new fact (his A1254f, rule 8): the gap is the capsule's own, `CAPSULE_GAP`, one point more than a track's (`PLATE_GAP`, which a Manager's group and its helpers keep); the test
    // reads the relation to the constant and no number, so it stays.
    // The rule, for every thickness a row can have: the plate is the capsule less the gap at each side, and a pill whatever its thickness is, so its corner (half its thickness) is the capsule's
    // less the gap and the line of the capsule's own fill that is seen round it is one width all the way round; the room that the capsule keeps at its ends is what lies between its hairline and
    // that plate.
    for thick in [22.0, 26.0, 30.0, 32.0, 34.0, 40.0] {
        let plate = super::strip_capsules::plate_in(thick);
        let gap = super::strip_capsules::CAPSULE_GAP;
        assert!((plate.thick - (thick - 2.0 * gap)).abs() < 1e-4, "{thick}: the plate lies the gap inside each side: {plate:?}");
        assert!((capsule_corner(plate.thick) - (capsule_corner(thick) - gap)).abs() < 1e-4, "{thick}: concentric with the capsule: {plate:?}");
        assert!((rhythm::room_in(thick, plate.thick) - plate.air).abs() < 1e-4, "{thick}: the room the capsule keeps at its ends is the air round the plate: {plate:?}");
        assert!(plate.air > 0.0, "{thick}: some of the capsule's fill is seen round the plate");
    }
    // A capsule too thin to hold a plate and a gap has no plate, and never a plate of a negative size.
    assert_eq!(super::strip_capsules::plate_in(2.0).thick, 0.0);
}

#[gpui_kit::test]
fn a_chip_of_the_tabs_lies_in_its_capsule_with_the_same_room_above_below_and_at_the_end_it_stands_at_along_the_top_and_at_the_foot(cx: &mut TestAppContext) {
    // The first, the middle and the last tab of a row of three, in the bar along the top and in the one at the foot: the one function lays both (his A1176b). The chip is the box that the
    // plate lies on (`strip_plate_tests`), so what is read here is where the plate stands in the capsule: never flush with the hairline (that read as a second capsule laid over the
    // first), the same room on both sides of its thickness, and at an end of the row the same room again as above and below.
    for (at, rest_y) in [(StripAt::Top, 2.0), (StripAt::Bottom, WINDOW_HEIGHT - 2.0)] {
        let (_held, handle, _workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, at, TabsHide::Auto);
        point_at(cx, handle, ALONG, rest_y);
        frames(cx, handle);
        let seen = all_boxes(cx, handle);
        let capsule = box_of(&seen, TABS);
        let chips = [box_of(&seen, "tab-0"), box_of(&seen, "tab-1"), box_of(&seen, "tab-2")];
        let at_the_ends = [room_round(chips[0], capsule)[0], room_round(chips[2], capsule)[2]];
        for (n, chip) in chips.iter().enumerate() {
            let room = room_round(*chip, capsule);
            assert!(room[1] > 0.4 && room[3] > 0.4, "{at:?}: tab {n} is not flush with the capsule's hairline: {room:?}");
            assert!((room[1] - room[3]).abs() <= 0.6, "{at:?}: tab {n} has the same room above and below: {room:?}");
            assert!((room[1] - chips[0][1] + capsule[1]).abs() <= 0.6, "{at:?}: and the same on every tab: {room:?}");
        }
        let above = room_round(chips[0], capsule)[1];
        assert!((at_the_ends[0] - above).abs() <= 0.6, "{at:?}: the first tab stands as far from the capsule's left end as from its top: {at_the_ends:?} and {above}");
        assert!((at_the_ends[1] - above).abs() <= 0.6, "{at:?}: the last tab stands as far from its right end: {at_the_ends:?} and {above}");
    }
}
