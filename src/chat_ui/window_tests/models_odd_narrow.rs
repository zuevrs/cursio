//! The first menu of each of the eleven dialects of `chat_options::fixtures` in a pane of 300 points and under, and with an effort word that is very long: the menu,
//! its list and its rows stand inside the pane, and the chip of the model does not reach past it. The pane is the window here, as in `model_menu_under_300`. The same
//! shapes as data are `tests/models_odd_shapes.rs`.

use super::effort_card::without_motion;
use super::menus_and_slash::{close_menu, drawn_again, names_with, open_part};
use super::models_odd_menu::{dialects, first_menu, step};
use super::*;
use crate::testkit::chat_options::fixtures;

/// How near the pane's edge the menu and its lists are kept (`model_menu::EDGE`).
const EDGE: f32 = 4.0;
/// A pane of 300 and under: the narrowest that draws its field (174), one of the widths of `model_menu_under_300`, the last point under 300 and the first of 300.
const WIDTHS: [f32; 4] = [174.0, 253.0, 299.0, 300.0];

/// The first menu of the agent in a window `width` points wide, with the list of its models beside it where it has a row of them (omp's row is the door to its own window and
/// opens none), and what is drawn. None where the chip cannot be pressed in a pane that wide.
fn opened_at(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting], width: f32) -> Option<Boxes> {
    step(cx, handle, close_menu);
    step(cx, handle, |window, cx| {
        window.resize(gpui_kit::size(px(width), px(700.0)));
        window.bounds_changed(cx);
        let boxes = first_menu(window, cx, terminal, view, who, items)?;
        if who != "omp" && boxes.contains_key("chat-model-row-model") { Some(open_part(window, cx, "model")) } else { Some(boxes) }
    })
}

/// The agent's settings with an effort word of 200 letters in use, as an agent that names its levels so would say them.
fn with_a_long_word(items: Vec<chat::Setting>) -> Vec<chat::Setting> {
    let word = "w".repeat(200);
    items
        .into_iter()
        .map(|mut setting| {
            if setting.category == "thought_level" || setting.id == "thought_level" {
                setting.choices.push(chat::Choose { value: word.clone(), name: word.clone(), note: String::new(), group: String::new() });
                setting.current = word.clone();
            }
            setting
        })
        .collect()
}

/// What is wrong with the way `boxes` stand in a pane `width` wide: a menu or a list that is not inside it (an edge from its sides under 300; from 300 up the menu is as it was,
/// 296 wide, which leaves 2 points at each side of a pane of 300), a row or a block that reaches past it, a menu that holds nothing.
fn faults(boxes: &Boxes, width: f32) -> Vec<String> {
    let mut out = Vec::new();
    let edge = if width < 300.0 { EDGE } else { 0.0 };
    for name in ["chat-model-menu", "chat-model-side"] {
        if let Some(frame) = boxes.get(name)
            && (frame.0 < edge - 0.5 || frame.0 + frame.2 > width - edge + 0.5)
        {
            out.push(format!("{name} {frame:?} is not inside the pane"));
        }
    }
    for name in names_with(boxes, "chat-setting-").into_iter().chain(names_with(boxes, "chat-effort-card")) {
        let (left, right) = (boxes[&name].0, boxes[&name].0 + boxes[&name].2);
        if left < -0.5 || right > width + 0.5 {
            out.push(format!("{name} {:?} reaches past the pane", boxes[&name]));
        }
    }
    if !boxes.contains_key("chat-model-menu") && names_with(boxes, "chat-setting-").is_empty() {
        out.push("nothing is open".to_string());
    }
    out
}

#[gpui_kit::test]
fn every_dialect_has_its_menu_and_its_list_inside_a_pane_of_300_and_under(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let (mut broken, mut shut_out) = (Vec::new(), Vec::new());
    without_motion(cx, |cx| {
        for width in WIDTHS {
            for (label, who, said) in dialects() {
                let items = fixtures::learned(&said);
                match opened_at(cx, handle, &terminal, &view, who, &items, width) {
                    Some(boxes) => broken.extend(faults(&boxes, width).into_iter().map(|fault| format!("{label} at {width}: {fault}"))),
                    None => shut_out.push(format!("{label} at {width}")),
                }
            }
        }
        step(cx, handle, close_menu);
    });
    eprintln!("the chip of the model cannot be pressed in: {shut_out:?}");
    assert!(broken.is_empty(), "{broken:#?}");
    assert!(shut_out.iter().all(|cell| cell.ends_with(" at 174") || cell.ends_with(" at 253")), "a pane of 299 and 300 has the chip of every dialect: {shut_out:?}");
}

#[gpui_kit::test]
fn a_very_long_effort_word_in_use_stays_inside_the_chip_the_menu_and_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let mut broken = Vec::new();
    without_motion(cx, |cx| {
        for width in [174.0, 300.0, 860.0] {
            for (label, who, said) in dialects() {
                let items = with_a_long_word(fixtures::learned(&said));
                if let Some(boxes) = opened_at(cx, handle, &terminal, &view, who, &items, width) {
                    broken.extend(faults(&boxes, width).into_iter().map(|fault| format!("{label} at {width}: {fault}")));
                }
                // The chip that opens the menu is drawn inside the pane, whatever its words are.
                step(cx, handle, close_menu);
                let bar = step(cx, handle, drawn_again);
                for name in names_with(&bar, "chat-setting-").into_iter().filter(|name| name.matches('-').count() == 2) {
                    if bar[&name].0 + bar[&name].2 > width + 0.5 {
                        broken.push(format!("{label} at {width}: the chip {name} {:?} reaches past the pane", bar[&name]));
                    }
                }
            }
        }
    });
    assert!(broken.is_empty(), "{broken:#?}");
}
