//! The room that a lone tab asks of the strip (b4345) and what the bar's right side gives up for it (b4346), in windows of GPUI's test platform with stand-in panes: at the narrow widths a window can be
//! made to, a tab that is drawn at all is drawn whole, the search and the one menu are never cut by the window's edge, the plus goes to the menu before a capsule is cut, and the strip never stands and folds
//! on every other frame. Logic only: who is drawn, whether it is whole, whether the frame changes by itself; never how big anything is.

use super::sidebar_hide_tests::{point_at, read, resize_to};
use super::strip_bottom_tests::{all_boxes, frames, spot, strip_scene};
use crate::config::{StripAt, TabsHide, TabsLayout};
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};

/// The buttons of the bar's right side that stay in every window, and so must lie inside it.
const NEVER_CUT: [&str; 2] = ["palette", "bar-more"];
/// How far the rounding of a layout to whole points may move an edge.
const ROUNDING: f32 = 0.6;
/// Where the pointer goes to bring the bar that hides: the window's top edge, clear of every button across it.
const AT_THE_TOP: f32 = 2.0;
const BROUGHT_ALONG: f32 = 500.0;

/// Every name that stands in the bar's row in the last frame, to tell a frame from the one before it.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    all_boxes(cx, handle).into_keys().filter(|name| name.starts_with("tab") || name.starts_with("bar-") || ["palette", "new-tab", "sessions"].contains(&name.as_str())).collect()
}

/// The buttons that must stand whole and do not, with the width of the window they were drawn in.
fn cut(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Vec<String> {
    let boxes = all_boxes(cx, handle);
    NEVER_CUT
        .iter()
        .filter_map(|name| boxes.get(*name).map(|[x, _, w, _]| (name, *x, *w)))
        .filter(|(_, x, w)| *x < -ROUNDING || x + w > width + ROUNDING)
        .map(|(name, x, w)| format!("{name} at {x} and {w} wide in a window of {width}"))
        .collect()
}

#[gpui_kit::test]
fn a_lone_tab_that_is_drawn_is_drawn_whole_and_the_search_and_the_menu_are_never_cut_at_any_width(cx: &mut TestAppContext) {
    let (_held, handle, _workspace) = strip_scene(cx, 1280.0, 1, TabsLayout::Horizontal, StripAt::Top, TabsHide::Never);
    let whole = spot(cx, handle, "tab-0")[2];
    let mut widths: Vec<f32> = (300..=900).step_by(20).map(|width| width as f32).collect();
    widths.reverse();
    for width in widths {
        resize_to(cx, handle, width);
        frames(cx, handle);
        let cut = cut(cx, handle, width);
        assert!(cut.is_empty(), "a window of {width}: {cut:?}");
        let boxes = all_boxes(cx, handle);
        match boxes.get("tab-0") {
            Some([_, _, tab, _]) => assert!(*tab >= whole - ROUNDING, "a window of {width}: the tab is drawn {tab} wide, and the same tab has {whole} in a wide window: its name is cut"),
            None => assert!(boxes.contains_key("tabs-all"), "a window of {width}: the tab is not drawn and the chip of the tabs is the way to it"),
        }
        let first = drawn(cx, handle);
        frames(cx, handle);
        assert_eq!(drawn(cx, handle), first, "a window of {width}: the bar changed by itself between two frames, the strip stands and folds on every other one");
    }
}

#[gpui_kit::test]
fn the_plus_is_a_line_of_the_menu_when_the_strip_is_folded_and_the_right_side_would_not_fit(cx: &mut TestAppContext) {
    // MENDED to the new fact (`pack_tab_list_one_rule_1202`, his A1212c, rule 8): the bar has the one control of the tabs first, 36 points of the row, so the left group of the bar (the control, the clock and the
    // scope's chip) now ends 204 points from the window's edge and the strip has no room at all in a window of 300, which the app never opens (under 560): the right side wraps to a second row there and the
    // tab is drawn over it, whole (`a_lone_tab_that_is_drawn_is_drawn_whole...` reads that this is still so at 300). The window that is narrow in the way this test means, a strip with room for the chip and
    // none for the plus, is 36 points wider than the 300 it was: 360.
    let (_held, handle, workspace) = strip_scene(cx, 360.0, 1, TabsLayout::Horizontal, StripAt::Top, TabsHide::Never);
    frames(cx, handle);
    let boxes = all_boxes(cx, handle);
    assert!(boxes.contains_key("tabs-all"), "at 360 points the strip is the chip of the tabs: {boxes:?}");
    assert!(!boxes.contains_key("new-tab"), "the plus gave way: a capsule is not cut for it");
    assert!(read(cx, &workspace, |ws| ws.bar_away.borrow().contains(&"new-tab")), "and the one menu says it, so it is not lost");
    assert!(cut(cx, handle, 360.0).is_empty(), "nothing the person needs is cut by the window's edge");
    // With room for the plus it stands again, and the menu no longer says it.
    resize_to(cx, handle, 640.0);
    frames(cx, handle);
    assert!(all_boxes(cx, handle).contains_key("new-tab"));
    assert!(!read(cx, &workspace, |ws| ws.bar_away.borrow().contains(&"new-tab")));
}

/// A chip that is the whole of its capsule fills it, so that when it lights the capsule lights and there is no ring of the capsule's own fill round a lit chip (his A1151b and A1158a): the chip of the
/// project's picker, a capsule of one chip. Logic of who holds whom: the boxes of the chip and of the capsule, never a size. MENDED to the new fact (the one-plate pack, his A1176a, rule 8): this was said of
/// the tab of the tabs' capsule too, whose chip was as thick as its capsule, so the plate of the open tab lay flush with it and read as a second capsule laid over the first; the chips of the tabs now stand
/// INSIDE their capsule with room all round (`strip_capsules::plate_in`; `strip_capsules_tests` reads it for the first, the middle and the last tab, at the top and at the foot), so only the picker is read here.
#[gpui_kit::test]
fn a_chip_that_is_the_whole_of_its_capsule_fills_it(cx: &mut TestAppContext) {
    for tabs in [1, 3] {
        let (_held, handle, _workspace) = strip_scene(cx, 1280.0, tabs, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto);
        // The bar that hides is away until the pointer brings it from the window's top edge.
        point_at(cx, handle, BROUGHT_ALONG, AT_THE_TOP);
        frames(cx, handle);
        let boxes = all_boxes(cx, handle);
        let (capsule, chip) = ("strip-capsule-picker", "strip-scope-chip");
        let (Some([_, capsule_y, _, capsule_h]), Some([_, chip_y, _, chip_h])) = (boxes.get(capsule), boxes.get(chip)) else {
            panic!("{tabs} tabs: no capsule with a chip in it was drawn: {:?}", boxes.keys().collect::<Vec<_>>());
        };
        assert!(
            (capsule_y - chip_y).abs() <= ROUNDING && (capsule_h - chip_h).abs() <= ROUNDING,
            "{tabs} tabs: {chip} is the whole of {capsule}: it stands at {chip_y} and {chip_h} tall in a capsule at {capsule_y} and {capsule_h} tall"
        );
    }
}

// Deleted by the capsule-size pack (rule 8, a pin of LOOK): `a_capsule_of_several_tabs_leaves_room_round_each` said the chip of a capsule of several tabs was shorter than the capsule's inside, a
// margin round each. The one-plate pack (his A1176a) is that margin again, and it is read by `strip_capsules_tests` for every tab of the row, so the pin of the old size is not brought back.

/// The tab that is the whole of its capsule wears no plate, so it has to answer the pointer itself: the wash lies over its fill when the pointer is on it, as it does on the project's chip beside it. (A tab that is
/// open among several is lit by its plate and takes no wash of its own; the lone tab was counted with them and stood dead under the pointer.) Logic: whether a fill is painted over the chip, never which colour.
#[gpui_kit::test]
fn the_tab_that_is_the_whole_of_its_capsule_lights_under_the_pointer(cx: &mut TestAppContext) {
    let (_held, handle, _workspace) = strip_scene(cx, 1280.0, 1, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto);
    point_at(cx, handle, BROUGHT_ALONG, AT_THE_TOP);
    frames(cx, handle);
    let [x, y, w, h] = spot(cx, handle, "tab-0");
    // The fills that are painted exactly where the chip is and are not whole: a wash is see-through.
    let washes = |cx: &mut TestAppContext| -> usize {
        cx.update_window(handle, |_, window, _| {
            let scale = window.scale_factor();
            let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
            window
                .painted_quads()
                .into_iter()
                .filter(|quad| {
                    let bounds = quad.bounds;
                    let there = (points(bounds.origin.x) - x).abs() <= 0.5
                        && (points(bounds.origin.y) - y).abs() <= 0.5
                        && (points(bounds.size.width) - w).abs() <= 0.5
                        && (points(bounds.size.height) - h).abs() <= 0.5;
                    there && quad.background.as_solid().is_some_and(|fill| fill.to_rgb().a > 0.0 && fill.to_rgb().a < 0.5)
                })
                .count()
        })
        .expect("the window is open")
    };
    let at_rest = washes(cx);
    point_at(cx, handle, x + w / 2.0, y + h / 2.0);
    frames(cx, handle);
    assert!(washes(cx) > at_rest, "the pointer is on the only tab of the strip and nothing is laid over it: it does not answer ({at_rest} washes at rest)");
}
