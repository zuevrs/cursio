//! No empty floor under the block of the levels (`build126_menus_and_cards_plain`, t1; the owner asked why the gap under the reasoning is so big).
//! The block ends under `Recommended` and the card's own padding: from the bottom of that word to the bottom of the panel it is at most 24 points,
//! for an agent whose levels carry words of their own (a tip each, as ACP gives them) and for one whose levels carry none, at every width of a pane.
//! The room for the lit level's tip is reserved only while some level has one and only as tall as the tallest tip, and it stands over the track,
//! inside the card's rhythm, so that the track does not move under the hand when the handle goes from a level with a tip to one without.

use super::effort_card::{FIVE, settings_with, without_motion};
use super::effort_card_widths::in_a_pane;
use super::*;

/// The panel and the card's padding together: the least that stands under `Recommended` (`CARD_PAD` of the card, 4 points of the panel).
const FLOOR_AT_MOST: f32 = 24.0;

/// An agent whose levels carry words of their own, as Codex's do: one line for a short tip, two for a long one, and none for the level that is the
/// agent's own choice and the one beside it.
const TIPS: [(&str, &str, &str); 5] = [
    ("default", "Default", ""),
    ("low", "Low", "Fast responses with lighter reasoning"),
    ("medium", "Medium", ""),
    ("high", "High", "Balances speed and reasoning depth for everyday tasks, and thinks longer when it must"),
    ("max", "Max", "Greater reasoning depth for complex problems"),
];

/// The first menu of Claude's model chip over `items`, in a pane `width` wide that stands between the margins, as the app has panes.
fn menu_at(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, margins: (f32, f32), width: f32, items: &[chat::Setting]) -> Boxes {
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(margins.0 + width + margins.1), px(760.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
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

/// How far the panel ends under the bottom of `Recommended`.
fn floor(boxes: &Boxes) -> f32 {
    let (menu, recommended) = (boxes["chat-model-menu"], boxes["chat-effort-recommended"]);
    (menu.1 + menu.3) - (recommended.1 + recommended.3)
}

/// How far the track ends over the bottom of the panel: what does not change while the handle goes from one level to another.
fn track_height_over_the_floor(boxes: &Boxes) -> f32 {
    let (menu, track) = (boxes["chat-model-menu"], boxes["chat-effort-track"]);
    (menu.1 + menu.3) - (track.1 + track.3)
}

#[gpui_kit::test]
fn the_panel_ends_within_24_points_under_recommended_where_no_level_has_a_tip(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_a_pane(cx, (56.0, 8.0));
    let mut seen = Vec::new();
    without_motion(cx, |cx| {
        for width in [410.0, 700.0, 1100.0] {
            let boxes = menu_at(cx, handle, &terminal, &view, (56.0, 8.0), width, &settings_with(&FIVE, "medium"));
            assert!(!boxes.contains_key("chat-effort-note"), "no tip anywhere: nothing is kept for one at {width}");
            seen.push((width, floor(&boxes)));
            cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
        }
    });
    // The numbers are printed for the report (`--nocapture`), and the test says all of them at once when one is too big.
    eprintln!("floor under Recommended, no tip anywhere (pane width, points): {seen:?}");
    assert!(seen.iter().all(|(_, under)| *under <= FLOOR_AT_MOST), "no tip anywhere: more than {FLOOR_AT_MOST} points under Recommended (pane width, points): {seen:?}");
}

#[gpui_kit::test]
fn the_panel_ends_within_24_points_under_recommended_where_some_levels_have_a_tip_whichever_is_lit(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_a_pane(cx, (56.0, 8.0));
    let mut seen = Vec::new();
    without_motion(cx, |cx| {
        for width in [410.0, 700.0, 1100.0] {
            // `medium` has no tip, `low` has one line, `high` has two: the floor is the same for each of them and is not a blank floor.
            for lit in ["medium", "low", "high", "default"] {
                let boxes = menu_at(cx, handle, &terminal, &view, (56.0, 8.0), width, &settings_with(&TIPS, lit));
                seen.push((width, lit, floor(&boxes)));
                cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
            }
        }
    });
    eprintln!("floor under Recommended, some levels have a tip (pane width, lit level, points): {seen:?}");
    assert!(
        seen.iter().all(|(_, _, under)| *under <= FLOOR_AT_MOST),
        "some levels have a tip: more than {FLOOR_AT_MOST} points under Recommended (pane width, lit level, points): {seen:?}"
    );
}

#[gpui_kit::test]
fn the_track_does_not_move_when_the_handle_goes_from_a_level_with_a_tip_to_one_without(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_a_pane(cx, (56.0, 8.0));
    without_motion(cx, |cx| {
        for width in [410.0, 700.0, 1100.0] {
            let mut seen = Vec::new();
            for lit in ["medium", "low", "high", "max", "default"] {
                let boxes = menu_at(cx, handle, &terminal, &view, (56.0, 8.0), width, &settings_with(&TIPS, lit));
                seen.push((lit, track_height_over_the_floor(&boxes), boxes["chat-effort-track"].1 + boxes["chat-effort-track"].3 - boxes["chat-effort-title"].1));
                cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
            }
            let (first, others) = (seen[0], &seen[1..]);
            for other in others {
                assert!(
                    (other.1 - first.1).abs() <= 0.5 && (other.2 - first.2).abs() <= 0.5,
                    "a pane {width} wide: the track stands {} over the panel's floor and {} under the title with {}, and {} and {} with {}",
                    first.1,
                    first.2,
                    first.0,
                    other.1,
                    other.2,
                    other.0
                );
            }
        }
    });
}

#[gpui_kit::test]
fn the_tip_of_the_lit_level_is_drawn_in_the_block_over_the_track_and_never_under_recommended(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_a_pane(cx, (56.0, 8.0));
    without_motion(cx, |cx| {
        let boxes = menu_at(cx, handle, &terminal, &view, (56.0, 8.0), 700.0, &settings_with(&TIPS, "high"));
        let (card, note, track, recommended) = (boxes["chat-effort-card"], boxes["chat-effort-note"], boxes["chat-effort-track"], boxes["chat-effort-recommended"]);
        assert!(note.1 + note.3 <= track.1 + 0.5, "the tip is over the track: {note:?} over {track:?}");
        assert!(note.1 + note.3 <= recommended.1 + 0.5, "and so over Recommended: {note:?} over {recommended:?}");
        assert!(note.0 >= card.0 - 0.5 && note.0 + note.2 <= card.0 + card.2 + 0.5, "and inside the card: {note:?} in {card:?}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

#[gpui_kit::test]
fn the_model_menu_and_what_stands_in_it_fit_the_menu_at_three_widths_of_a_pane(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_a_pane(cx, (56.0, 8.0));
    without_motion(cx, |cx| {
        for width in [300.0, 410.0, 700.0] {
            let boxes = menu_at(cx, handle, &terminal, &view, (56.0, 8.0), width, &settings_with(&TIPS, "high"));
            let menu = boxes["chat-model-menu"];
            // The panel keeps 4 points of its own on each side of what it holds.
            let inner = menu.2 - 8.0;
            let mut looked_at = 0;
            for (name, child) in boxes.iter().filter(|(name, _)| name.starts_with("chat-model-row") || name.starts_with("chat-effort-") || name.starts_with("chat-model-group")) {
                looked_at += 1;
                assert!(child.2 <= inner + 0.5, "{name} is {} wide in a pane {width} wide: wider than the inside of the menu, {inner}", child.2);
                assert!(
                    child.0 >= menu.0 - 0.5 && child.0 + child.2 <= menu.0 + menu.2 + 0.5,
                    "{name} stands out of the menu in a pane {width} wide: {child:?} in {menu:?}"
                );
            }
            assert!(looked_at >= 6, "the rows and the block of the levels were looked at at {width}: {looked_at}");
            cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
        }
    });
}
