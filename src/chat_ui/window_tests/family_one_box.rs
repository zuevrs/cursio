//! The card of the helpers is the OPEN STATE of the tab `Agents N`. Shut, the card leaves one tab, `Agents N`, whose number is every helper that was started (the done ones too) and
//! whose dot is the state of the one that most wants a look. While the card is open the tab is not drawn: the head of the card says the same words, and a press on the head shuts the
//! card (his A1116, `agents_card_without_chip.rs`). A helper's new question still opens the card by itself, and a press beside it shuts it. Read at 900 points from the boxes that the
//! window names and the quads that it painted (the test platform draws no picture). No agent runs: the window is told the panes by hand.
//!
//! What stood here and is gone with that fact: the card as ONE box with the strip and the field (a stack of 140, 172 and 192 points, the card round at its top and square at its foot, its
//! line of a point, the strip under it without a top line and without round corners, and the strip's own line and corners back when the card was shut). Those were pins of LOOK that read
//! a strip which is not drawn while the card is up, so they are deleted and not mended.

use super::composer_and_bar::frames_of;
use super::edit_and_revert::Boxes;
use super::foot_ask_opens::{asking, listen, say, size_to, working};
use super::foot_height::frames_with_card;
use super::*;
use crate::chat_ui::foot_chips::dot_ink;
use crate::chat_ui::foot_row::Dot;
use crate::family::Kin;
use crate::rail::Look;

const AGENTS: &str = "chat-foot-chip-agents";
const SHORT: [&str; 3] = ["Allow once", "Always allow", "Reject"];

/// A worker that is over and well.
fn done(pane: u32, name: &str) -> Kin {
    Kin { pane, name: name.into(), look: Look::Done, said: Some("Settings page written".into()), offers: None, how: None, mark: None, held: None }
}

/// A helper that failed.
fn failed(pane: u32, name: &str) -> Kin {
    Kin { pane, name: name.into(), look: Look::Error, said: Some("Build failed: missing semicolon".into()), offers: None, how: None, mark: None, held: None }
}

/// One quad of the last frame, in points: its box, its fill where it is one colour, and its line (top, right, bottom, left).
pub(super) struct Painted {
    pub(super) at: (f32, f32, f32, f32),
    pub(super) fill: Option<gpui_kit::Rgba>,
    pub(super) line: [f32; 4],
}

pub(super) fn painted(window: &Window) -> Vec<Painted> {
    let scale = window.scale_factor();
    let points = |at: gpui_kit::ScaledPixels| f64::from(at) as f32 / scale;
    window
        .painted_quads()
        .into_iter()
        .map(|quad| {
            let (bounds, widths) = (quad.bounds, quad.border_widths);
            Painted {
                at: (points(bounds.origin.x), points(bounds.origin.y), points(bounds.size.width), points(bounds.size.height)),
                fill: quad.background.as_solid().map(|fill| fill.to_rgb()),
                line: [points(widths.top), points(widths.right), points(widths.bottom), points(widths.left)],
            }
        })
        .collect()
}

pub(super) fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5
}

/// Whether two boxes are the same one, to half a point.
pub(super) fn same(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    near(a.0, b.0) && near(a.1, b.1) && near(a.2, b.2) && near(a.3, b.3)
}

/// Whether two colours are the same one, to a hundredth of each part.
pub(super) fn alike(a: gpui_kit::Rgba, b: gpui_kit::Rgba) -> bool {
    (a.r - b.r).abs() <= 0.01 && (a.g - b.g).abs() <= 0.01 && (a.b - b.b).abs() <= 0.01 && (a.a - b.a).abs() <= 0.01
}

#[gpui_kit::test]
fn the_head_of_two_helpers_one_at_work_and_one_that_asks_fits_on_one_line_in_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![working(4, "builder"), asking(5, "reviewer", "Run cargo test?", &SHORT)]);
        view.update(cx, |_, cx| cx.notify());
        let boxes = frames_of(window, cx);
        let (words, pill, card, stop_all) = (boxes["chat-family-words"], boxes["chat-family-pill"], boxes["chat-foot-card"], boxes["chat-family-stop-all"]);
        let head = "2 workers started \u{b7} 1 working, 1 needs you";
        assert_eq!(view.read(cx).family_describe(cx).first().map(String::as_str), Some(format!("family bar: {head}").as_str()), "the words of the head");
        // The words keep the width that they need and are not cut for want of room: one line high, with room left between them and `Stop all` (the words give way to
        // what stands beside them before the room does, and the room that is left over is what is between the two).
        assert!(near(words.3, crate::design::card::HEAD_LINE), "one line high: {words:?}");
        assert!(stop_all.0 - (words.0 + words.2) > crate::design::card::GAP + 8.0, "room is left over after the words, so none of them is cut: {words:?} then {stop_all:?}");
        assert!(words.0 + words.2 <= card.0 + card.2 - crate::design::card::PAD && near(pill.2, card.2), "inside the card: {words:?} in {card:?}");
    })
    .unwrap();
}

/// The tab `Agents N` as the row plans it now: its words and its dot, and where it is drawn, the dot's colour as it was painted in the tab.
fn the_tab(window: &Window, view: &Entity<ChatView>, boxes: &Boxes, cx: &App) -> (String, Option<Dot>, Option<gpui_kit::Rgba>) {
    let (words, dot) = view.read(cx).agents_chip(cx).expect("the tab is planned");
    let chip = *boxes.get(AGENTS).expect("the tab is drawn");
    let drawn = painted(window).into_iter().find(|quad| near(quad.at.2, 7.0) && near(quad.at.3, 7.0) && quad.at.0 >= chip.0 - 0.5 && quad.at.0 + quad.at.2 <= chip.0 + chip.2 + 0.5 && quad.at.1 >= chip.1 - 0.5 && quad.at.1 + quad.at.3 <= chip.1 + chip.3 + 0.5);
    (words, dot, drawn.and_then(|quad| quad.fill))
}

#[gpui_kit::test]
fn the_tab_counts_every_helper_that_was_started_and_has_one_dot_of_the_state_that_most_wants_a_look(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        let theme = view.read(cx).theme;
        // Each: the helpers, what the tab says and the dot that it has.
        let table: [(&str, Vec<Kin>, &str, Dot); 4] = [
            ("two that are done", vec![done(4, "builder"), done(5, "fixer")], "Agents 2", Dot::Done),
            ("one at work and one done", vec![working(4, "builder"), done(5, "fixer")], "Agents 2", Dot::Working),
            ("one that failed and one done", vec![failed(4, "fixer"), done(5, "builder"), done(6, "scout")], "Agents 3", Dot::Danger),
            ("one that asks, one at work and one that failed", vec![asking(4, "reviewer", "Run cargo test?", &SHORT), working(5, "builder"), failed(6, "fixer")], "Agents 3", Dot::Waiting),
        ];
        let mut widths = Vec::new();
        for (what, kids, words, dot) in table {
            say(&told, kids);
            view.update(cx, |_, cx| cx.notify());
            let mut boxes = frames_of(window, cx);
            // A helper's question opens the tray by itself, and the pill stays in the row while that tray stands (mended to the new fact, pack_composer_popups_like_cursor_1127: it was not drawn while its card stood,
            // A1116): the person shuts the tray, and the pill is what is left.
            if view.read(cx).foot_open() == Some(AGENTS) {
                assert!(boxes.contains_key(AGENTS), "{what}: the pill stays in the row while the tray that the question opened stands");
                view.update(cx, |view, cx| view.foot_close(cx));
                boxes = frames_of(window, cx);
            }
            let (said, planned, drawn) = the_tab(window, &view, &boxes, cx);
            assert_eq!((said.as_str(), planned), (words, Some(dot)), "{what}: the tab counts every helper and has the dot of the one that most wants a look");
            let ink = dot_ink(dot, theme).to_rgb();
            assert!(drawn.is_some_and(|drawn| alike(drawn, ink)), "{what}: the dot that is drawn in the tab is {dot:?} ({ink:?}): {drawn:?}");
            widths.push((what, boxes[AGENTS].2));
        }
        // The tab always has its dot, so the number is what moves its width: the same digits are the same width whatever the dot, and ten helpers are wider than two.
        assert!(near(widths[0].1, widths[1].1), "two helpers are the same width of tab with the dot of done and with the dot of work: {widths:?}");
        say(&told, (0..12).map(|pane| done(pane + 4, "builder")).collect());
        view.update(cx, |_, cx| cx.notify());
        let boxes = frames_of(window, cx);
        let (said, _, _) = the_tab(window, &view, &boxes, cx);
        assert_eq!(said, "Agents 12", "the done ones are counted too");
        assert!(boxes[AGENTS].2 > widths[0].1 + 3.0, "and a number of two digits is a wider tab: {} against {}", boxes[AGENTS].2, widths[0].1);
    })
    .unwrap();
}

/// A press and a let-go of the left button at a point of the window, through the real input path.
fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

#[gpui_kit::test]
fn a_press_beside_the_card_shuts_it_and_a_press_in_it_or_on_the_strip_does_not_shut_it_by_itself(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let open = cx
        .update_window(handle, |_, window, cx| {
            let told = listen(&view, cx);
            size_to(window, cx, 900.0);
            say(&told, vec![working(4, "builder")]);
            let open = frames_with_card(window, cx, &view, AGENTS);
            assert_eq!(view.read(cx).foot_open(), Some(AGENTS));
            open
        })
        .unwrap();
    // A press on an empty place of the card's own is no press away from it. What a press away does is done after the press has done what it was for, so it is read in the
    // next turn of the window.
    let card = open["chat-foot-card"];
    cx.update_window(handle, |_, window, cx| press_at(window, cx, card.0 + 3.0, card.1 + card.3 - 3.0)).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).foot_open(), Some(AGENTS), "a press inside the card leaves it open")).unwrap();
    // A press beside it, over the Thread above it, shuts it.
    cx.update_window(handle, |_, window, cx| press_at(window, cx, card.0 + card.2 / 2.0, (card.1 / 2.0).max(10.0))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).foot_open(), None, "a press beside the card shuts it");
        let shut = frames_of(window, cx);
        assert!(!shut.contains_key("chat-foot-card") && shut.contains_key(AGENTS), "the tab is what is left: {:?}", names_with(&shut, "chat-foot"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_card_that_is_taller_than_the_thread_has_room_for_scrolls_inside_its_box_and_keeps_its_line_all_round_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        window.resize(gpui_kit::size(px(900.0), px(330.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        say(&told, (0..9).map(|pane| done(pane + 4, &format!("helper-{pane}"))).collect());
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        let card = boxes["chat-foot-card"];
        assert!(card.3 < 36.0 + 9.0 * 28.0, "the card is cut to the room that the Thread has: {card:?}");
        assert!(card.1 >= 0.0, "and it is inside the window: {card:?}");
        let quads = painted(window);
        // Mended to the new fact (pack_composer_popups_like_cursor_1127): the edge of a frame is an inner shadow (`Surface::edged`) and no border any more, so no quad has a line; what holds is that the frame is the box that
        // scrolls and not as tall as what is in it.
        let frame = quads.iter().find(|quad| same(quad.at, card));
        assert!(frame.is_some(), "its frame is as tall as the box that scrolls, not as tall as what is in it: {:?}", quads.iter().filter(|quad| near(quad.at.0, card.0)).map(|quad| (quad.at, quad.line)).collect::<Vec<_>>());
    })
    .unwrap();
}
