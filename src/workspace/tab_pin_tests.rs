//! The pin of a pinned tab (`build133`, t2; the owner's picture 01 of 2026-11-04: a bare pin glyph stood after the tile of every pinned tab at rest, in a chip 44 points
//! wide that had no room for it, and the fan beside it spilled out of the fill). A pinned tab is the compact chip, the mark and nothing else; its pin is a small button
//! at the chip's right end, which stands where the close of another tab stands and is drawn only while the pointer is on the chip (`controls::IconButton::shown_with`,
//! as the close is), and a press on it unpins the tab. A window of GPUI's test platform with stand-in panes.

use super::popover_kit::{click, spots};
use super::strip_mark_tests::{WIDTHS, open, strip};
use super::*;
use gpui_kit::TestAppContext;

fn inside(inner: [f32; 4], outer: [f32; 4]) -> bool {
    inner[0] >= outer[0] - 0.5 && inner[1] >= outer[1] - 0.5 && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5 && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] - 0.01 && b[0] < a[0] + a[2] - 0.01 && a[1] < b[1] + b[3] - 0.01 && b[1] < a[1] + a[3] - 0.01
}

#[gpui_kit::test]
fn the_pin_of_a_pinned_tab_is_a_button_inside_its_compact_chip_and_off_its_tile(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let scene = open(cx, width, true);
        let all = strip(cx, &scene);
        let (chip, tile) = (all["tab-0"], all["tab-disc-0-0"]);
        assert_eq!(chip[2], tabs::pinned_width(crate::mark::stack::width(crate::mark::stack::STRIP, 3)), "at {width} a pinned tab is the compact chip that its stack of three needs (mended to the NEW fact, m2: it was `PINNED_WIDTH` round one tile)");
        let pin = *all.get("tab-pin-0").unwrap_or_else(|| panic!("at {width} the pin has a box: {:?}", all.keys().collect::<Vec<_>>()));
        assert!(inside(tile, chip), "at {width} the tile is inside the chip: chip {chip:?}, tile {tile:?}");
        assert!(inside(pin, chip), "at {width} the pin is inside the chip, not spilled out of its fill: chip {chip:?}, pin {pin:?}");
        assert!(!overlap(pin, tile), "at {width} the pin stands off the tile: pin {pin:?}, tile {tile:?}");
        assert!(pin[0] >= tile[0] + tile[2] - 0.5, "at {width} the pin is after the tile, where the close of another tab is after its title: pin {pin:?}, tile {tile:?}");
        assert!(!all.contains_key("tab-pin-1"), "at {width} a tab that is not pinned has no pin");
        // Both stand on the chip's centre line.
        let (middle, tile_middle) = (pin[1] + pin[3] / 2.0, tile[1] + tile[3] / 2.0);
        assert!((middle - tile_middle).abs() <= 1.0, "at {width} the pin is on the tile's centre line: {middle} and {tile_middle}");
    }
}

#[gpui_kit::test]
fn a_press_on_the_pin_unpins_the_tab_and_a_press_on_the_tile_does_not(cx: &mut TestAppContext) {
    let scene = open(cx, 700.0, true);
    strip(cx, &scene);
    click(cx, scene.handle, "tab-", "tab-disc-0-0");
    let pinned = |cx: &mut TestAppContext| cx.update(|cx| scene.view.read(cx).tabs.iter().filter(|tab| tab.pinned).count());
    assert_eq!(pinned(cx), 1, "a press on the tile brings the pane forward and keeps the tab pinned");
    strip(cx, &scene);
    click(cx, scene.handle, "tab-", "tab-pin-0");
    assert_eq!(pinned(cx), 0, "a press on the pin unpins the tab it is on");
}

#[test]
fn a_pin_is_never_drawn_at_rest_between_the_tabs() {
    // The owner's picture 01: the pin stood between the tabs all the time. The rule is the close's own (`close_at_rest`): the pin's picture waits for the pointer on its chip. Mended to the
    // NEW fact (the bar pack, his A1146): the pinned tab in front is a fill, and a fill with a blank place where the pin waits was a pill with half of it empty, so there the pin stands
    // inside the fill, as the x of the tab in front does; the fault of the picture, a bare pin between the tabs, stays out.
    assert!(!super::bar::pin_at_rest(false));
    assert!(super::bar::pin_at_rest(true));
}

#[gpui_kit::test]
fn the_picked_fill_is_the_chip_and_holds_the_title(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let scene = open(cx, width, false);
        let chips = strip(cx, &scene);
        let titles = spots(cx, scene.handle, "tabs-title-name-");
        let chip = chips["tab-0"];
        let title = *titles.get("tabs-title-name-0").unwrap_or_else(|| panic!("at {width} the title has a box: {:?}", titles.keys().collect::<Vec<_>>()));
        assert!(inside(title, chip), "at {width} the fill (the chip) holds the whole title: chip {chip:?}, title {title:?}");
        let tile = chips["tab-disc-0-0"];
        assert!(tile[1] >= chip[1] && tile[1] + tile[3] <= chip[1] + chip[3], "at {width} the tile is inside the fill: chip {chip:?}, tile {tile:?}");
    }
}
