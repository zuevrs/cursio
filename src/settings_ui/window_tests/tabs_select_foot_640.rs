//! The select `Tab position` of the Appearance page in a window 600 wide and 640 high, with its chip taken to every place the page can put it, from under the head to the foot (b3240): the list that opens from it is
//! whole, has all four words inside it, is inside the window, never on its own chip, and inside the page wherever either side of the page has the room for it; where neither has (the page is a hand high in a
//! window that is not tall, and a chip at its foot has two fingers of it under and over), the list is drawn over what is round the page, as a menu is. The cut that was seen at a real window is looked for here as
//! the layout draws it (a list of 108 points for a list that wants 140, with the fourth word under its edge); what the system's own window does to a popup that goes beyond its edge is not drawn by the test platform,
//! so the list is held to the window's edges.

use super::rows_keyboard::tap;
use super::welcome_settings::narrow;
use super::*;

const WIDTH: f32 = 600.0;
const HEIGHT: f32 = 640.0;

/// The page is taken down or up so that the chip's top stands `top` points from the window's top, as far as the page's scroll lets it.
fn chip_top_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, top: f32) -> Drawn {
    let now = drawn(cx, handle);
    let by = now.at("select-tabs-side").y - top;
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let (offset, most) = (f32::from(view.scroll.offset().y), f32::from(view.scroll.max_offset().y));
            view.scroll.set_offset(gpui_kit::point(px(0.0), px((offset - by).clamp(-most, 0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    // A scrolled body knows its length one frame late.
    drawn(cx, handle);
    drawn(cx, handle)
}

#[gpui_kit::test]
fn at_600_by_640_the_list_of_tab_position_is_whole_inside_the_window_wherever_its_chip_stands(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").expect("a valid config");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let first = narrow(cx, handle, WIDTH, HEIGHT);
    let body = first.at("settings-body");
    assert!(body.right() <= WIDTH + 0.5 && body.bottom() <= HEIGHT + 0.5, "the page is inside the window: {body:?}");
    let chip_height = first.at("select-tabs-side").h;
    // Under the head, a hand's breadth lower, half way down, and then closer and closer to the foot of the page.
    let from_body_top = [0.0, 8.0, 48.0, body.h / 2.0, body.h - chip_height - 96.0, body.h - chip_height - 48.0, body.h - chip_height - 16.0, body.h - chip_height - 2.0];
    let mut tried = Vec::new();
    for from_top in from_body_top {
        let now = chip_top_at(cx, handle, &view, body.y + from_top);
        let chip = now.at("select-tabs-side");
        // A place the page cannot put it at is not one that a press could land on.
        if chip.y < body.y - 0.5 || chip.bottom() > body.bottom() + 0.5 {
            continue;
        }
        click(cx, handle, "select-tabs-side");
        let open = drawn(cx, handle);
        let list = open.at("select-tabs-side-list");
        let what = format!("chip {chip:?}, list {list:?}, page {body:?}");
        // The page's own room is used where either side of it holds the list; where neither does, the list is over what is round the page (`controls::select_place`).
        let (under, over) = (body.bottom() - chip.bottom(), chip.y - body.y);
        if under.max(over) >= list.h + 12.0 {
            assert!(list.y >= body.y - 0.5 && list.bottom() <= body.bottom() + 0.5, "the list is not inside the page though the page had the room: {what}");
        }
        assert!(list.x >= -0.5 && list.right() <= WIDTH + 0.5 && list.bottom() <= HEIGHT + 0.5, "the list is not inside the window: {what}");
        assert!(list.y >= chip.bottom() - 0.5 || list.bottom() <= chip.y + 0.5, "the list covers its chip: {what}");
        for word in ["top", "bottom", "left", "right"] {
            let row = open.at(&format!("tabs-side-{word}"));
            assert!(row.y >= list.y - 0.5 && row.bottom() <= list.bottom() + 0.5, "the word {word} is cut by the list's own edge ({row:?}): {what}");
        }
        tried.push(from_top);
        // Escape puts the list away and leaves the page as it is.
        tap(cx, handle, "escape");
        assert!(!drawn(cx, handle).has("tabs-side-top"), "Escape puts the list away: {what}");
    }
    assert!(tried.len() >= 4, "the chip was taken to {} places only ({tried:?}) in a page {body:?}", tried.len());
}
