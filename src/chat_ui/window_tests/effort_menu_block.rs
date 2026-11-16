//! The effort slider INSIDE the model's first menu (`build43_effort_in_menu`, the owner's "Перенести внутрь меню", the second way of
//! `design17_first_run_and_menu`, as Synara's): for an agent whose levels go from less to more (three to eight of them, `effort_card::takes_a_card`)
//! the menu has no row of `Effort` and no card beside it. The body of the card (the head with the level's name, `Faster` and `Smarter`, the track
//! with a stop for each level, `Recommended` under the agent's own default) stands under the rows, after a hairline, in the one panel, which is as
//! wide as that body needs. An agent whose levels are not an order keeps its row and its list. These read what the window draws (the names that a
//! script knows the parts by and where each stands), how wide the panel is, and when the show of the top stop asks for a frame.

use super::effort_card::{FIVE, settings_with, without_motion};
use super::effort_card_frames::{bring_to_front, confirm, pass};
use super::*;
use crate::chat_ui::effort_card::{CARD_W, frames_asked};
use std::time::Duration;

/// Two levels are not a track: the agent keeps its row of `Effort` and the list that the row opens.
const TWO: [(&str, &str, &str); 2] = [("low", "Low", ""), ("high", "High", "")];
/// Seven are too many for one: the same.
// MENDED for build86 e2, over its line: seven levels (and eight) now have the block, as the track holds up to eight stops a finger apart; the list that is too
// long for a track and keeps its row is nine.
const NINE: [(&str, &str, &str); 9] = [
    ("off", "Off", ""),
    ("minimal", "Minimal", ""),
    ("low", "Low", ""),
    ("medium", "Medium", ""),
    ("high", "High", ""),
    ("xhigh", "Xhigh", ""),
    ("max", "Max", ""),
    ("ultra", "Ultra", ""),
    ("beyond", "Beyond", ""),
];

/// How much a pane that is wide enough shows of the panel's width over the block: the menu's padding (4 points) at each side of the body.
const PANEL_AIR: f32 = 8.0;
/// How wide the panel was for every agent before the block: `model_menu::PANEL`.
const PLAIN_PANEL: f32 = 264.0;

/// Whether `inner` is inside `outer`, to half a point.
pub(super) fn within(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 0.5 && inner.1 >= outer.1 - 0.5 && inner.0 + inner.2 <= outer.0 + outer.2 + 0.5 && inner.1 + inner.3 <= outer.1 + outer.3 + 0.5
}

/// The first menu of the model's chip over `list`, `lit` the agent's level: a press on the chip and nothing else, so that no list is open.
fn first_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, list: &[(&str, &str, &str)], lit: &str) -> Boxes {
    menu_over(cx, handle, terminal, view, &settings_with(list, lit))
}

/// The first menu of the model's chip over the settings `items` of Claude: a press on the chip and nothing else, so that no list is open.
pub(super) fn menu_over(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, items: &[chat::Setting]) -> Boxes {
    menu_as(cx, handle, terminal, view, "Claude", items)
}

/// The same for the agent that calls itself `who` (its look is its own).
pub(super) fn menu_as(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting]) -> Boxes {
    // The menu that is open is closed in an update of its own: it is gone after that update, and a chip that is pressed while the old menu is still
    // there is a press outside it, which closes the one that was to open.
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
            terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
        });
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.click(("setting", chip_of(items, "model")), cx);
        window.render_frame(cx);
        drawn_again(window, cx)
    })
    .unwrap()
}

/// Shuts what is open, in steps of their own.
fn shut(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_levels_stand_in_the_menu_under_its_rows_after_a_hairline_and_the_row_of_effort_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let boxes = first_menu(cx, handle, &terminal, &view, &FIVE, "medium");
        let names = names_with(&boxes, "chat-");
        assert!(!boxes.contains_key("chat-model-row-effort") && !boxes.contains_key("chat-model-row-effort-lit"), "the levels are no row of the menu: {names:?}");
        assert!(!boxes.contains_key("chat-model-side"), "and nothing stands beside the menu, a card or a list: {names:?}");
        let (menu, model, card, rule) = (boxes["chat-model-menu"], boxes["chat-model-row-model"], boxes["chat-effort-card"], boxes["chat-effort-rule"]);
        assert!(within(card, menu) && within(model, menu), "the rows and the block are inside the one panel: {model:?} {card:?} {menu:?}");
        assert!(
            rule.1 >= model.1 + model.3 - 0.5 && rule.1 + rule.3 <= card.1 + 0.5 && rule.3 <= 1.5,
            "a hairline stands between the last row and the block, which is under it: {model:?} {rule:?} {card:?}"
        );
        assert!(card.1 + card.3 <= menu.1 + menu.3 + 0.5, "the block is the last thing in the panel: {card:?} {menu:?}");
        assert!((card.2 - CARD_W).abs() <= 0.5, "the block is as wide as the card was: {card:?}");
        // (Mended for the thin strip, A868 to A874: the title and the level on one line over the track; `Faster`, `Smarter` and `Recommended` are gone.)
        for name in ["chat-effort-title", "chat-effort-name", "chat-effort-track", "chat-effort-handle"] {
            assert!(boxes.contains_key(name) && within(boxes[name], card), "{name} is drawn inside the block: {:?} {card:?}", boxes.get(name));
        }
        for gone in ["chat-effort-faster", "chat-effort-smarter", "chat-effort-recommended"] {
            assert!(!boxes.contains_key(gone), "{gone} is not drawn: {:?}", names_with(&boxes, "chat-effort-"));
        }
        assert!((card.3 - crate::chat_ui::effort_card::STRIP_BLOCK).abs() <= 0.5, "the strip is the height the plan of the menu counts: {card:?}");
        assert_eq!(
            names_with(&boxes, "chat-effort-stop-"),
            ["chat-effort-stop-0", "chat-effort-stop-1", "chat-effort-stop-2", "chat-effort-stop-3", "chat-effort-stop-4"],
            "a stop for each level, in order along the track"
        );
        assert_eq!(
            names_with(&boxes, "chat-setting-effort-"),
            ["chat-setting-effort-default", "chat-setting-effort-low", "chat-setting-effort-medium", "chat-setting-effort-high", "chat-setting-effort-max"],
            "each stop is also the name that the row of the list had, so that what knew them goes on knowing them"
        );
        let track = boxes["chat-effort-track"];
        assert!(within(track, card), "the track is inside the block: {track:?} {card:?}");
        shut(cx, handle);
    });
}

#[gpui_kit::test]
fn the_panel_is_as_wide_as_the_block_needs_where_it_has_one_and_as_it_was_where_it_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let with_block = first_menu(cx, handle, &terminal, &view, &FIVE, "medium");
        shut(cx, handle);
        let without = first_menu(cx, handle, &terminal, &view, &TWO, "low");
        let (wide, plain) = (with_block["chat-model-menu"], without["chat-model-menu"]);
        assert!(
            ((wide.2 - plain.2) - (CARD_W + PANEL_AIR - PLAIN_PANEL)).abs() <= 0.5,
            "the panel with the block is {} points wider than the one without (the block's {CARD_W} and the menu's air, where it was {PLAIN_PANEL}): {wide:?} {plain:?}",
            CARD_W + PANEL_AIR - PLAIN_PANEL
        );
        let card = with_block["chat-effort-card"];
        assert!(
            ((card.0 - wide.0) - (wide.0 + wide.2 - card.0 - card.2)).abs() <= 1.0,
            "the block has the panel's air at its right as it has at its left, so it is as wide as the panel less that air: {wide:?} {card:?}"
        );
        shut(cx, handle);
    });
}

#[gpui_kit::test]
fn an_agent_whose_levels_are_not_an_order_for_a_track_keeps_its_row_of_effort_and_its_list(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        for (what, list, lit) in [("two", TWO.to_vec(), "low"), ("nine", NINE.to_vec(), "medium")] {
            let boxes = first_menu(cx, handle, &terminal, &view, &list, lit);
            let names = names_with(&boxes, "chat-");
            assert!(boxes.contains_key("chat-model-row-effort") && boxes.contains_key("chat-model-row-model"), "{what}: the rows are Effort and Model, as they were: {names:?}");
            assert!(!boxes.contains_key("chat-effort-card") && !boxes.contains_key("chat-effort-rule"), "{what}: no block, no hairline for it: {names:?}");
            let (menu, effort, model) = (boxes["chat-model-menu"], boxes["chat-model-row-effort"], boxes["chat-model-row-model"]);
            assert!(effort.1 < model.1 && within(effort, menu), "{what}: Effort is over Model, inside the menu: {effort:?} {model:?}");
            cx.update_window(handle, |_, window, cx| {
                let side = open_part(window, cx, "effort");
                assert_eq!(names_with(&side, "chat-setting-effort-").len(), list.len(), "{what}: its press opens the list of its levels: {:?}", names_with(&side, "chat-"));
                assert!(!side.contains_key("chat-effort-card"), "{what}: the list is not a card");
            })
            .unwrap();
            shut(cx, handle);
        }
    });
}

/// How many frames the block asked for while `span` went by.
fn frames_in(cx: &mut TestAppContext, handle: AnyWindowHandle, span: Duration) -> u32 {
    let before = frames_asked();
    pass(cx, handle, span);
    frames_asked() - before
}

#[gpui_kit::test]
fn the_show_asks_for_frames_only_while_the_menu_is_open_and_the_handle_is_at_the_top_stop(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    first_menu(cx, handle, &terminal, &view, &FIVE, "high");
    // The block has just come: what moves while it settles is over after half a second, and a block at a lower stop then asks for nothing.
    pass(cx, handle, Duration::from_millis(500));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "at a lower stop, at rest, the block asks for no frame at all");

    // A press on the top stop: the handle goes there, the agent takes it, and the show asks for a frame at the pace of the display (a display of
    // 120 Hz gets every second refresh: 62 or 63 frames a second, never more than 66).
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-effort-stop-4")).unwrap();
    confirm(cx, &terminal, "max");
    pass(cx, handle, Duration::from_millis(600));
    let shown = frames_in(cx, handle, Duration::from_secs(2));
    assert!((118..=132).contains(&shown), "sixty frames a second for two seconds at the top stop on a display of 120 Hz: {shown}");

    // A press on the first stop: the handle leaves the top and the show is called off with every frame it asked for.
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-effort-stop-0")).unwrap();
    confirm(cx, &terminal, "default");
    // MENDED for build64 (s4): the card asks for frames for half a second after the handle last moved, so that the trail thins out and the press
    // settles; a move from the top to the first stop takes a third of a second, so the quiet begins a second after the press, not 0.6.
    pass(cx, handle, Duration::from_millis(1000));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "off the top stop, after the short moves, no frame is asked for");

    // At the top again, and then the menu is shut: nothing asks for a frame after it.
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-effort-stop-4")).unwrap();
    confirm(cx, &terminal, "max");
    pass(cx, handle, Duration::from_millis(600));
    assert!(frames_in(cx, handle, Duration::from_secs(1)) >= 50, "the show runs again at the top stop");
    shut(cx, handle);
    cx.run_until_parked();
    let boxes = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(!boxes.contains_key("chat-model-menu") && !boxes.contains_key("chat-effort-card"), "the menu is shut: {:?}", names_with(&boxes, "chat-"));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "a menu that is shut asks for no frame, and the callback that asked goes with the block");
}
