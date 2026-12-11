//! The cursor's rows on the Terminal page: the shape and the blink as rows of choices, the fade as a switch (the controls that exist), the words
//! of the page's vocabulary, and the fade's switch dim while the blink is off.

use super::*;
use crate::config::{CursorBlink, CursorShapeSetting};

/// The page taken down so that the control `name` is in the window of the body, as a script would scroll, and drawn again.
pub(super) fn into_view(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn_to(cx, handle, view, name);
    let (body, at) = (first.at("settings-body"), first.at(name));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let top = f32::from(view.scroll.offset().y);
            view.scroll.set_offset(gpui_kit::point(px(0.0), px((top - (at.y - body.y - 150.0)).min(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

// Mended to the new fact (`build169`, k2): the five shapes are a select (four words or more), so the page draws its chip, `select-cursor-shape`, and the five
// words stand in its list, under the names they had in the track, only while it is open: each press of a shape opens the list first.
#[gpui_kit::test]
fn the_terminal_page_has_a_row_each_for_the_shape_the_blink_and_the_fade_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in [
        "select-cursor-shape",
        "cursor-blink-off",
        "cursor-blink-on",
        "cursor-blink-auto",
        "cursor-fade",
        "settings-row-cursor",
        "settings-row-blink",
        "settings-row-fade",
    ] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("cursor-")).collect::<Vec<_>>());
    }
    assert!(!boxes.has("cursor-shape-auto"), "the words of the shape are in the list, which is shut");
    // The chip of the shape and the three of the blink stand inside the card.
    let body = boxes.at("settings-body");
    let ends = ["select-cursor-shape", "cursor-blink-auto"].map(|name| into_view(cx, handle, &view, name).at(name));
    assert!(ends.iter().all(|end| end.x >= body.x && end.right() <= body.right() + 0.5), "inside the card {body:?}: {ends:?}");
    // The five words of the shape are the rows of the list, one under the other.
    into_view(cx, handle, &view, "select-cursor-shape");
    click(cx, handle, "select-cursor-shape");
    let list = drawn(cx, handle);
    let words = ["auto", "block", "rounded", "bar", "underline"].map(|name| list.at(&format!("cursor-shape-{name}")));
    assert!(words.iter().all(|word| (word.x - words[0].x).abs() < 0.5), "the five stand in one column: {words:?}");
    assert!(words.windows(2).all(|pair| same(pair[1].y - pair[0].y, controls::MENU_PITCH)), "one under the other: {words:?}");
    let presses = [
        ("cursor-shape-rounded", Pick::CursorShape(CursorShapeSetting::Rounded)),
        ("cursor-shape-bar", Pick::CursorShape(CursorShapeSetting::Bar)),
        ("cursor-shape-underline", Pick::CursorShape(CursorShapeSetting::Underline)),
        ("cursor-shape-block", Pick::CursorShape(CursorShapeSetting::Block)),
        ("cursor-blink-on", Pick::CursorBlink(CursorBlink::On)),
        ("cursor-blink-auto", Pick::CursorBlink(CursorBlink::Auto)),
        ("cursor-fade", Pick::CursorFade(false)),
    ];
    for (ix, (name, pick)) in presses.iter().enumerate() {
        if name.starts_with("cursor-shape-") {
            // The list is open for the first of them already: the others open it again.
            if ix > 0 {
                into_view(cx, handle, &view, "select-cursor-shape");
                click(cx, handle, "select-cursor-shape");
            }
        } else {
            into_view(cx, handle, &view, name);
        }
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(pick), "a press on {name}");
    }
    assert_eq!(picked.borrow().len(), presses.len(), "one pick for each press: {:?}", picked.borrow());
}

/// How clear the switch of the fade is drawn: the most opaque fill that the window was given inside its box.
fn how_clear_the_fade_switch_is(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> f32 {
    how_clear(cx, handle, view, "cursor-fade")
}

/// How clear the control `name` is drawn: the most opaque fill that the window was given inside its box (a control that does nothing yet is dim).
pub(super) fn how_clear(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> f32 {
    let boxes = into_view(cx, handle, view, name);
    let spot = boxes.at(name);
    cx.update_window(handle, |_, window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter_map(|quad| {
                let fill = quad.background.as_solid()?;
                let (x, y) = (quad.bounds.origin.x.0 / scale, quad.bounds.origin.y.0 / scale);
                let (w, h) = (quad.bounds.size.width.0 / scale, quad.bounds.size.height.0 / scale);
                let inside = x >= spot.x - 1.0 && y >= spot.y - 1.0 && x + w <= spot.right() + 1.0 && y + h <= spot.bottom() + 1.0;
                (inside && fill.a > 0.0).then_some(fill.a)
            })
            .fold(0.0, f32::max)
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_switch_of_the_fade_is_dim_while_the_blink_is_off_and_whole_when_it_is_on_or_auto_and_it_still_turns(cx: &mut TestAppContext) {
    let mut clear = Vec::new();
    for blink in [CursorBlink::Off, CursorBlink::On, CursorBlink::Auto] {
        let config = Config::parse(&format!("[terminal]\ncursor_blink = \"{}\"", blink.word())).unwrap();
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
        let (picked, _listening) = listen(cx, &view);
        let line = said(cx, &view);
        let dim = blink == CursorBlink::Off;
        assert!(line.contains(&format!("cursor: shape auto, blink {}, fade on", blink.word())), "{line}");
        assert_eq!(line.contains("(dimmed: the blink is off)"), dim, "{line}");
        clear.push((blink, how_clear_the_fade_switch_is(cx, handle, &view)));
        // A dim switch is a switch that does nothing yet, and it still turns: the choice can be made before the blink is.
        click(cx, handle, "cursor-fade");
        assert_eq!(*picked.borrow(), [Pick::CursorFade(false)], "{blink:?}");
    }
    let (off, on, auto) = (clear[0].1, clear[1].1, clear[2].1);
    assert!(on > 0.99 && auto > 0.99, "the switch is whole while the cursor blinks: {clear:?}");
    assert!(off > 0.0 && off < 0.6, "and has the look of what cannot be used while it does not (`controls::DISABLED`): {clear:?}");
}

#[gpui_kit::test]
fn a_search_for_the_cursor_finds_its_three_rows_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (query, title) in [("cursor shape", "Cursor"), ("blinking", "Blink"), ("cursor fade", "Fade"), ("underline", "Cursor")] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == title), "searching for {query:?} finds {title:?} on Terminal: {hits:?}");
    }
}
