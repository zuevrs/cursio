//! How the rows of the Thread end over the field while the way back to the latest is up. The rows ran on to the foot of the list and were cut there by
//! the field's own edge, with the pill lying on the last words that passed under it. Now the foot lets go of them over bare ground that the pill stands on:
//! in the pane's own colour where the pane has one that is solid (a soft band, the rows going out over it), and where the pane is see-through (the glass, and
//! every plain look, whose card is not wholly its own) the rows are cut over the foot, as they are cut under what sticks at the top
//! (`cursor::below_stand`), for nothing of the Thread's own can be painted in the colour of such a pane.

use super::scroll_scan::*;
use super::*;
use crate::chat_ui::scroller::{FADE, ZONE};
use std::collections::BTreeMap;

/// The window: shorter than the answers, so that the reader is in the middle of one.
const PANE: (f32, f32) = (860.0, 520.0);
/// The strip at the right edge of the list that the foot leaves to the scrollbar.
const SCROLLBAR: f32 = 12.0;

/// Three turns, each with an answer of paragraphs and fenced code: a block of code is a solid box of its own tone, which is what shows where a row is
/// cut and where it is not.
fn conversation() -> Vec<Event> {
    let mut said = Vec::new();
    for turn in 0..3 {
        said.push(Event::User { text: format!("Prompt number {turn}: please do the thing, and show the code"), queued: false, files: Vec::new() });
        let mut text = format!("Answer {turn}\n\n");
        for part in 0..8 {
            text.push_str(&format!("A paragraph of the answer, part {part}, which goes on a little.\n\n```rust\nfn part_{part}() {{\n    let x = {part};\n}}\n```\n\n"));
        }
        said.push(Event::Said { text, fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// A look whose card is wholly its own colour: the pane is solid.
fn solid_card() -> Theme {
    let theme = Theme::new(Appearance::Dark);
    Theme { card: gpui_kit::Hsla { a: 1.0, ..theme.card }, ..theme }
}

fn opened_with(cx: &mut TestAppContext, theme: Theme) -> Opened {
    let scene = Scene { name: "thread_foot", history: conversation(), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, PANE);
    cx.update_window(opened.handle, |_, _, cx| opened.view.update(cx, |view, cx| view.set_theme(theme, cx))).expect("the window is open");
    opened.settle(cx, 300);
    opened
}

fn drawn(cx: &mut TestAppContext, opened: &Opened) -> BTreeMap<String, (f32, f32, f32, f32)> {
    cx.update_window(opened.handle, |_, window, cx| frames_of(window, cx)).expect("the window is open")
}

#[gpui_kit::test]
fn where_the_pane_is_solid_the_rows_go_out_in_a_soft_band_that_the_pill_stands_on(cx: &mut TestAppContext) {
    let theme = solid_card();
    assert!(!theme.pane_is_see_through(), "the look of this test is a solid pane");
    let opened = opened_with(cx, theme);
    opened.put(cx, Start::End);
    let rest = drawn(cx, &opened);
    assert!(
        !rest.contains_key("chat-latest") && !rest.contains_key("chat-fade") && !rest.contains_key("chat-fade-ground"),
        "at the end of the Thread there is no way back and no band: {:?}",
        rest.keys().collect::<Vec<_>>()
    );

    opened.put(cx, Start::Above(60.0));
    let up = drawn(cx, &opened);
    let (list, pill) = (opened.read(cx), up.get("chat-latest").copied().expect("a reader above the end has the way back"));
    let (fade, ground) = (up["chat-fade"], up["chat-fade-ground"]);
    assert!((ground.3 - ZONE).abs() <= 0.5 && (fade.3 - FADE).abs() <= 0.5, "the clear ground is {ZONE} high and the soft edge over it {FADE}: {ground:?} {fade:?}");
    assert!((ground.1 + ground.3 - list.bottom).abs() <= 1.0, "the ground ends where the list does: {ground:?} against {}", list.bottom);
    assert!((fade.1 + fade.3 - ground.1).abs() <= 0.5, "the soft edge is right over the ground: {fade:?} over {ground:?}");
    assert!(
        (ground.0 - list.left).abs() <= 0.5 && (ground.2 - (list.width - SCROLLBAR)).abs() <= 0.5,
        "all the width of the list but the strip of the scrollbar: {ground:?} in a list {} wide at {}",
        list.width,
        list.left
    );
    // The pill has bare ground under it and air over it: no word of the Thread is under it or touches it.
    assert!(pill.1 >= ground.1 + S2 - 0.5 && pill.1 + pill.3 <= ground.1 + ground.3, "the pill stands on the ground, with air over it: {pill:?} on {ground:?}");

    // The way back goes when the reader is at the end, and the band with it.
    opened.to_the_end(cx);
    let back = drawn(cx, &opened);
    assert!(!back.contains_key("chat-latest") && !back.contains_key("chat-fade"), "no way back, no band: {:?}", back.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn where_the_pane_is_see_through_there_is_no_band_to_paint_and_the_rows_are_cut_over_the_foot(cx: &mut TestAppContext) {
    let theme = Theme::new(Appearance::Dark);
    assert!(theme.pane_is_see_through(), "a plain look is see-through: the card is not wholly its own colour");
    let opened = opened_with(cx, theme);
    opened.put(cx, Start::Above(60.0));
    let (mut cut, mut seen) = (0, 0);
    for step in 0..24 {
        if step > 0 {
            opened.wheel(cx, Wheel::Pixels(23.0));
            opened.settle(cx, 100);
        }
        let boxes = drawn(cx, &opened);
        if !boxes.contains_key("chat-latest") {
            continue;
        }
        seen += 1;
        assert!(!boxes.contains_key("chat-fade") && !boxes.contains_key("chat-fade-ground"), "a pane that is see-through has no ground to paint: {:?}", boxes.keys().collect::<Vec<_>>());
        let line = opened.read(cx).bottom - ZONE;
        cut += cut_at(cx, &opened, line);
    }
    assert!(seen >= 12, "the way back was up in {seen} of the places");
    assert!(cut >= 4, "boxes that reach over the line {ZONE} points over the foot were cut at it: {cut}");
}

/// How many solid boxes reach over `line` and are cut AT it: where they are drawn is not under it.
fn cut_at(cx: &mut TestAppContext, opened: &Opened, line: f32) -> usize {
    cx.update_window(opened.handle, |_, window, _| {
        let scale = window.scale_factor();
        let points = |at: gpui_kit::ScaledPixels| f64::from(at) as f32 / scale;
        window
            .painted_quads()
            .iter()
            .filter(|quad| quad.background.as_solid().is_some_and(|fill| fill.a > 0.99))
            .filter(|quad| {
                let (top, height) = (points(quad.bounds.origin.y), points(quad.bounds.size.height));
                let shown = points(quad.content_mask.bounds.origin.y) + points(quad.content_mask.bounds.size.height);
                top < line - 1.0 && top + height > line + 1.0 && (shown - line).abs() < 0.5
            })
            .count()
    })
    .expect("the window is open")
}

/// A press at a point of the window: the left button down and up.
fn press_at(cx: &mut TestAppContext, opened: &Opened, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    cx.update_window(opened.handle, |_, window, cx| {
        let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
        let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_press_on_the_clear_ground_reaches_no_row_that_is_not_drawn_there_and_the_same_press_higher_up_does(cx: &mut TestAppContext) {
    for theme in [solid_card(), Theme::new(Appearance::Dark)] {
        let look = if theme.pane_is_see_through() { "see-through" } else { "solid" };
        // Eight short turns: every message of his is a box of one line, which a press opens for editing.
        let scene = Scene { name: "thread_foot_press", history: finished(8), later: Vec::new(), front: true, find: false };
        let opened = scene.open(cx, (520.0, 700.0));
        cx.update_window(opened.handle, |_, _, cx| opened.view.update(cx, |view, cx| view.set_theme(theme, cx))).expect("the window is open");
        opened.settle(cx, 300);
        opened.put(cx, Start::Above(60.0));
        // Up in steps of ten points until the box of one of his messages stands in the ground.
        let mut found = None;
        for _ in 0..80 {
            opened.wheel(cx, Wheel::Pixels(10.0));
            opened.frame(cx);
            let list = opened.read(cx);
            let boxes = drawn(cx, &opened);
            let ground_top = list.bottom - ZONE;
            let in_ground = boxes.iter().find(|(name, at)| name.starts_with("msg-box-") && at.1 + at.3 > ground_top + 14.0 && at.1 < list.bottom - 14.0).map(|(name, at)| (name.clone(), *at));
            if let Some(hit) = in_ground {
                found = Some((hit, boxes, list, ground_top));
                break;
            }
        }
        let ((name, at), boxes, list, ground_top) = found.unwrap_or_else(|| panic!("{look}: on the way up the box of one of his messages stands in the ground"));
        let (low, high) = (at.1.max(ground_top), (at.1 + at.3).min(list.bottom));
        press_at(cx, &opened, at.0 + 24.0, (low + high) / 2.0);
        opened.settle(cx, 300);
        let edits: Vec<String> = drawn(cx, &opened).keys().filter(|key| key.starts_with("msg-edit-box-")).cloned().collect();
        assert!(
            edits.is_empty() && cx.update(|cx| the_edit_of(&opened.view, cx)).is_none(),
            "{look}: the press was on the ground, where {name} ({at:?}) is not drawn: it opened nothing ({edits:?})"
        );
        // The same press on another message of his that is drawn, higher up, is a press on it: the test would see one that got through.
        let clear = boxes.iter().find(|(key, box_)| key.starts_with("msg-box-") && **key != name && box_.1 > list.top + 64.0 && box_.1 + box_.3 < ground_top - 4.0);
        let (other, at) = clear.map(|(key, box_)| (key.clone(), *box_)).unwrap_or_else(|| panic!("{look}: another box of his is above the ground: {boxes:?}"));
        press_at(cx, &opened, at.0 + 24.0, at.1 + at.3 / 2.0);
        opened.settle(cx, 300);
        assert!(cx.update(|cx| the_edit_of(&opened.view, cx)).is_some(), "{look}: a press on {other} ({at:?}) over the ground opens it for editing, as it did");
    }
}

/// The solid boxes that are painted where the way back to the latest stands and are not its own: what the pane shows of each (left, top, right, bottom). The
/// pill's own fill is the box of its words and the room of its padding round them; the ground of the whole window is as wide as the list.
fn painted_under_the_pill(cx: &mut TestAppContext, opened: &Opened, pill: (f32, f32, f32, f32)) -> Vec<(f32, f32, f32, f32)> {
    let wide = opened.read(cx).width;
    cx.update_window(opened.handle, |_, window, _| {
        let scale = window.scale_factor();
        let points = |at: gpui_kit::ScaledPixels| f64::from(at) as f32 / scale;
        window
            .painted_quads()
            .iter()
            .filter(|quad| quad.background.as_solid().is_some_and(|fill| fill.a > 0.99))
            .filter_map(|quad| {
                let (mask, own) = (quad.content_mask.bounds, quad.bounds);
                let left = points(own.origin.x).max(points(mask.origin.x));
                let top = points(own.origin.y).max(points(mask.origin.y));
                let right = (points(own.origin.x) + points(own.size.width)).min(points(mask.origin.x) + points(mask.size.width));
                let bottom = (points(own.origin.y) + points(own.size.height)).min(points(mask.origin.y) + points(mask.size.height));
                if right <= left || bottom <= top || right - left >= wide - 1.0 {
                    return None;
                }
                let (side, air) = (S3 + 2.0, 4.0);
                let inside = left >= pill.0 - side && right <= pill.0 + pill.2 + side && top >= pill.1 - air && bottom <= pill.1 + pill.3 + air;
                let over = left < pill.0 + pill.2 - 1.0 && right > pill.0 + 1.0 && top < pill.1 + pill.3 - 1.0 && bottom > pill.1 + 1.0;
                (over && !inside).then_some((left, top, right, bottom))
            })
            .collect()
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn no_box_of_the_thread_is_painted_under_the_way_back_to_the_latest_in_any_step_of_the_scan(cx: &mut TestAppContext) {
    // The look that every plain scheme has: the pane is see-through, so the rows are cut over the foot and nothing of them is under the pill.
    let opened = opened_with(cx, Theme::new(Appearance::Dark));
    opened.put(cx, Start::Above(60.0));
    let (mut seen, mut under) = (0, Vec::new());
    for step in 0..24 {
        if step > 0 {
            opened.wheel(cx, Wheel::Pixels(23.0));
            opened.settle(cx, 100);
        }
        let boxes = drawn(cx, &opened);
        let Some(pill) = boxes.get("chat-latest").copied() else { continue };
        seen += 1;
        let painted = painted_under_the_pill(cx, &opened, pill);
        if !painted.is_empty() {
            under.push((step, pill, painted));
        }
    }
    assert!(seen >= 12, "the way back was up in {seen} of the places");
    assert!(under.is_empty(), "boxes of the Thread were painted under the way back to the latest in {} of {seen} places, as (place, the pill, the boxes): {:?}", under.len(), &under[..under.len().min(3)]);
}
