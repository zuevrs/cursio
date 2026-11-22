//! The chip of the model says its name by the room that the row has, and not by a count of letters: where the words keep their least and the chip still has room, a long name
//! is said whole; where it has less, the layout cuts the name at the room with an ellipsis; and where not even a short chip fits, the chip says its mark and its level as it
//! always did. A short name is said whole in every row that has a chip of its name. Read by the boxes that the window names, in a scan of the panes from 300 to 900 points.

use super::composer_and_bar::{boxes_drawn, setting};
use super::field_glide::settle;
use super::*;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// A name of 38 letters, as long as a gateway's names are, and one that fits whatever the row.
const LONG: &str = "DeepSeek V4.1 Flash 1M Context Preview";
const SHORT: &str = "Opus 4.5";

/// The Thread of a Claude Code that has answered once, with `model` as the name that its model has.
fn a_thread_with(model: &str) -> Vec<Event> {
    vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Settings { items: vec![setting("model", "Model", "model", "sonnet", model)] },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The window `width` wide, drawn until it settles (the bar is measured one frame after the card), and the boxes of what is named in it.
fn drawn_at(window: &mut Window, cx: &mut App, width: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    settle(window, cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// How wide the name in the chip is at each pane of the scan (none where the chip says its mark and its level only, or its mark alone), with the boxes of that pane.
fn scan(cx: &mut TestAppContext, model: &str) -> Vec<(u32, Option<f32>, Boxes)> {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_thread_with(model));
    let mut seen = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        for pane in (300..=900).step_by(10) {
            let boxes = drawn_at(window, cx, pane as f32);
            seen.push((pane, boxes.get("chat-model-name").map(|name| name.2), boxes));
        }
    })
    .unwrap();
    seen
}

#[gpui_kit::test]
fn a_long_name_is_said_whole_in_a_wide_row_and_cut_at_the_room_in_a_row_that_has_less(cx: &mut TestAppContext) {
    let seen = scan(cx, LONG);
    let widths: Vec<(u32, f32)> = seen.iter().filter_map(|(pane, name, _)| name.map(|name| (*pane, name))).collect();
    let (wide, least) = (widths.last().expect("a pane of 900 draws the name").1, widths.iter().map(|(_, name)| *name).fold(f32::MAX, f32::min));
    println!("the name of the chip by the pane (points): {widths:?}");
    // The name that a row of the least room says is the one that a count of 22 letters made; the wide row says all 38 of them, so it is wider by the share of the letters.
    assert!(wide >= 1.4 * least, "the wide row says the name whole: {wide} points against {least} where the row has no more than the least: {widths:?}");
    // The room makes the cut: some pane between the two says more than the least and less than the whole, and a wider pane never says less of the name than a narrower one.
    assert!(widths.iter().any(|(_, name)| *name > least + 4.0 && *name < wide - 4.0), "a row with room for part of the name cuts it at the room, not at a count: {widths:?}");
    assert!(widths.windows(2).all(|pair| pair[0].1 <= pair[1].1 + 0.5), "a wider pane never says less of the name than a narrower one: {widths:?}");
    for (pane, name, boxes) in &seen {
        let Some(name) = name else { continue };
        let (chip, model, input) = (boxes["chat-setting-model"], boxes["chat-model-name"], boxes["chat-input"]);
        let when = format!("at {pane} points with a name of {name}");
        // The name is inside its chip, the chip is inside the row, and the words keep their least where the chip says its name.
        assert!(model.0 >= chip.0 - 0.5 && model.0 + model.2 <= chip.0 + chip.2 + 0.5, "the name is inside the chip {when}: {model:?} in {chip:?}");
        assert!(input.0 + input.2 <= chip.0 + 0.5, "the chip does not stand over the words {when}: {input:?} and {chip:?}");
        assert!(input.2 >= field::TEXT_LEAST - 1.0, "the words keep their least {when}: {input:?}");
    }
}

#[gpui_kit::test]
fn a_short_name_is_said_whole_in_every_row_that_has_the_name_of_its_chip(cx: &mut TestAppContext) {
    let seen = scan(cx, SHORT);
    let widths: Vec<f32> = seen.iter().filter_map(|(_, name, _)| *name).collect();
    assert!(widths.len() >= 5, "the name of a short model is drawn in the panes that have room for it: {widths:?}");
    let (most, least) = (widths.iter().copied().fold(f32::MIN, f32::max), widths.iter().copied().fold(f32::MAX, f32::min));
    assert!(most - least <= 1.0, "a short name is as wide as its letters in every row, grown by none and cut by none: {widths:?}");
}
