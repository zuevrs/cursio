//! The row of agents under the field of an empty Thread (`start_row`, `design28_new_tab_choice`) in a window: where it stands, which shape it has at which width, that it
//! is the first screen's only, what a press on a tile asks for, and that the corner creature keeps its clearance from it. The window of these tests is the Thread alone,
//! so its width is the Thread's and the pane is `narrow::AROUND` wider. The agents are a list told by hand; the window's own list is `workspace::start_row_tests`.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::{click_named, Boxes};
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use crate::chat_ui::mascot::paint::{CLEAR, LAST};
use std::cell::RefCell;
use std::rc::Rc;

/// The three starters, in the order they are drawn.
const CHIPS: [&str; 3] = ["chat-state-starter-explain", "chat-state-starter-review", "chat-state-starter-tests"];
/// The tiles of the list that `the_list` gives, in the order they are drawn.
const TILES: [&str; 4] = ["chat-start-tile-claude-code", "chat-start-tile-codex", "chat-start-tile-opencode", "chat-start-tile-terminal"];

fn agent(name: &str, word: &str, in_use: bool) -> AgentRow {
    AgentRow { id: name.to_lowercase().replace(' ', "-"), name: name.into(), word: word.into(), command: name.to_lowercase(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// Three agents that are here, the first the Thread's own, the last waiting for a sign-in, and the Terminal after them.
fn the_list() -> AgentList {
    AgentList {
        rows: vec![agent("Claude Code", "", true), agent("Codex", "", false), agent("OpenCode", "Sign in", false)],
        current: "Claude Code".into(),
        terminal: true,
        ..AgentList::default()
    }
}

/// Tells the Thread where its tiles come from: this list, as the window would give it.
fn tell(view: &Entity<ChatView>, cx: &mut App, list: Option<AgentList>) {
    view.update(cx, |view, _| view.set_start_source(Rc::new(move |_: &gpui_kit::App| list.clone())));
}

/// The window at `width` by `height`, drawn until it settles, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_of(boxes)))
}

fn names_of(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-")).collect()
}

fn bottom(one: (f32, f32, f32, f32)) -> f32 {
    one.1 + one.3
}

fn start_names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-start-")).collect()
}

#[gpui_kit::test]
fn the_row_stands_under_the_field_over_the_starters_and_takes_no_room(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let without = drawn(window, cx, 900.0, 700.0);
        assert!(start_names(&without).is_empty(), "a Thread that was not told where the tiles come from has no row: {:?}", start_names(&without));
        tell(&view, cx, Some(the_list()));
        let boxes = drawn(window, cx, 900.0, 700.0);
        let (row, field, room) = (at(&boxes, "chat-start-row"), at(&boxes, "chat-field"), at(&boxes, "chat-state-room"));
        // It hangs, as the starters do: the block is where it was and so is the field, and the room is as high over the block as under it.
        assert_eq!((at(&without, "chat-field"), at(&without, "chat-state-room")), (field, room), "the row takes no room: the field and the block stand where they stood");
        assert!((room.1 - (700.0 - bottom(room))).abs() <= 1.5, "{room:?}");
        // Under the field, over the starters, at the edge that they have.
        assert!(row.1 >= bottom(field) - 0.5, "the row is under the field: {row:?} {field:?}");
        let chips = CHIPS.map(|name| at(&boxes, name));
        assert!(chips.iter().all(|chip| chip.1 >= bottom(row) - 0.5), "the starters are under the row: {chips:?} {row:?}");
        assert!(row.0 >= field.0 - 0.5 && row.0 + row.2 <= field.0 + field.2 + 0.5, "the row is inside the field's width: {row:?} {field:?}");
        // A tile for each agent that is here and then the Terminal, in the order of the list, in one line, whole, and inside the row.
        let tiles = TILES.map(|name| at(&boxes, name));
        assert!(tiles.windows(2).all(|pair| pair[1].0 >= pair[0].0 + pair[0].2 - 0.5 && (pair[1].1 - pair[0].1).abs() <= 0.5), "one line, in order: {tiles:?}");
        assert!(tiles.iter().all(|tile| (tile.3 - crate::controls::HIT).abs() <= 0.5 && tile.1 >= row.1 - 0.5 && bottom(*tile) <= bottom(row) + 0.5), "{tiles:?} {row:?}");
        // The field's left edge is where the fill of a starter's chip begins too (the probe of a chip is its label's box, a padding in).
        assert!((row.0 - field.0).abs() <= 0.5 && (tiles[0].0 - field.0).abs() <= 0.5, "the row and its first tile are at the field's left edge: {row:?} {tiles:?} {field:?}");
        // At this width every tile has its name beside its mark.
        assert!(tiles.iter().all(|tile| tile.2 > 40.0), "named tiles are wider than a mark: {tiles:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_is_for_the_first_screen_and_goes_with_the_first_message(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(the_list()));
        let up = drawn(window, cx, 900.0, 700.0);
        assert!(TILES.iter().all(|name| up.contains_key(*name)), "{:?}", names_of(&up));
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }], cx)
        });
        let after = drawn(window, cx, 900.0, 700.0);
        assert!(start_names(&after).is_empty(), "no row after the first message: {:?}", start_names(&after));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_has_no_tile_for_an_agent_that_is_not_there_and_none_at_all_where_no_agent_is(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        // The window tells no list (a Thread on another computer, a Manager's, one that has said something): no row.
        tell(&view, cx, None);
        assert!(start_names(&drawn(window, cx, 900.0, 700.0)).is_empty());
        // No agent is here: the Terminal alone is no choice.
        tell(&view, cx, Some(AgentList { terminal: true, ..AgentList::default() }));
        assert!(start_names(&drawn(window, cx, 900.0, 700.0)).is_empty());
        // Only the agents that are here: no tile for the Terminal where the list has none.
        tell(&view, cx, Some(AgentList { terminal: false, ..the_list() }));
        let boxes = drawn(window, cx, 900.0, 700.0);
        assert!(boxes.contains_key("chat-start-tile-codex") && !boxes.contains_key("chat-start-tile-terminal"), "{:?}", start_names(&boxes));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_narrow_pane_has_marks_and_the_lit_one_keeps_its_name_and_a_narrower_one_has_no_row(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(the_list()));
        let mark_alone = 2.0 * 8.0 + 16.0;
        // The Thread is `AROUND` (26) narrower than its pane: a Thread of 534 is a pane of 560 and has the names, one of 533 has marks.
        for (width, names) in [(900.0f32, true), (534.0, true), (533.0, false), (400.0, false), (274.0, false)] {
            let boxes = drawn(window, cx, width, 700.0);
            let tiles = TILES.map(|name| at(&boxes, name));
            let row = at(&boxes, "chat-start-row");
            assert_eq!(
                view.read(cx).start_describe(cx).as_deref(),
                Some(if names { "names | claude-code lit | codex | opencode dim | terminal" } else { "marks | claude-code lit | codex | opencode dim | terminal" }),
                "{width}: a script reads the shape and the lit tile from the report"
            );
            assert!(tiles.iter().all(|tile| tile.0 >= row.0 - 0.5 && tile.0 + tile.2 <= row.0 + row.2 + 0.5), "{width}: every tile is inside the row: {tiles:?} {row:?}");
            if names {
                assert!(tiles.iter().all(|tile| tile.2 > mark_alone + 8.0), "{width}: each tile has its name: {tiles:?}");
            } else {
                // The lit one (the Thread's agent) keeps its name, so that the row still says which agent the first message goes to; the rest are marks.
                assert!(tiles[0].2 > mark_alone + 8.0, "{width}: the lit tile keeps its name: {tiles:?}");
                assert!(tiles[1..].iter().all(|tile| (tile.2 - mark_alone).abs() <= 0.5), "{width}: the others are a mark and its sides: {tiles:?}");
            }
        }
        // Under 300 points of pane (a Thread of 273) the row is not drawn, and the rest of the room is.
        let narrow = drawn(window, cx, 273.0, 700.0);
        assert!(start_names(&narrow).is_empty(), "273: {:?}", start_names(&narrow));
        assert!(narrow.contains_key("chat-field") && narrow.contains_key("chat-new-agent"), "273: the field and the agent in the row over it stay: {:?}", names_of(&narrow));
        assert_eq!(view.read(cx).start_describe(cx).as_deref(), Some("gone | claude-code lit | codex | opencode dim | terminal"), "273: the report says that the row is not drawn");
    })
    .unwrap();
}

/// What the Thread asked of its owner while a test ran: `PickAgent` as `id alt`.
fn watch_picks(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Rc<RefCell<Vec<String>>>, impl Sized + use<>) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PickAgent { id, alt } = event {
                kept.borrow_mut().push(format!("{id} {alt}"));
            }
        })
    });
    (seen, listening)
}

#[gpui_kit::test]
fn a_press_on_a_tile_asks_for_that_agent_and_the_lit_tile_and_the_row_ask_for_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let (seen, _listening) = watch_picks(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(the_list()));
        let _ = drawn(window, cx, 900.0, 700.0);
        click_named(window, cx, "chat-start-tile-codex");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["codex false"], "a press on a tile is the choice of the row `Agent`, with no ⌥");
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "chat-start-tile-terminal");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["codex false", "terminal false"], "the Terminal tile is the row `Terminal` of the list");
    cx.update_window(handle, |_, window, cx| {
        // The lit tile is the choice that is made: a press on it is no choice of anything.
        click_named(window, cx, "chat-start-tile-claude-code");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(seen.borrow().len(), 2, "no event for the tile that is lit: {:?}", seen.borrow());
}

#[gpui_kit::test]
fn every_tile_is_a_stop_of_the_tab_key_and_is_named_for_a_script(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(the_list()));
        let boxes = drawn(window, cx, 900.0, 700.0);
        for name in TILES {
            assert!(boxes.contains_key(name), "{name} is named for a script: {:?}", start_names(&boxes));
            assert!(view.read(cx).stops.borrow().contains_key(name), "{name} has a focus handle of its own, so that the keyboard stays on it from one frame to the next");
        }
        assert!(boxes.contains_key("chat-start-row"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_creature_keeps_its_clearance_from_the_row_and_its_tiles(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(the_list()));
        let mut seen_once = false;
        // Heights from where the creature has no room to where it has plenty, at the widths of a middle pane and a wide one: wherever it is drawn, it is `CLEAR` away from
        // the row and from each tile in one direction at least, as it is from the field and the starters.
        for width in [700.0f32, 1440.0] {
            for height in (420..=900).step_by(20) {
                let boxes = drawn(window, cx, width, height as f32);
                let Some(creature) = LAST.with(|last| last.borrow().clone()) else { continue };
                seen_once = true;
                let creature = creature.at;
                for name in ["chat-start-row", "chat-field", "chat-state-starter-explain", "chat-state-starter-tests"].into_iter().chain(TILES) {
                    let Some(&(x, y, w, h)) = boxes.get(name) else { continue };
                    let apart = creature.x - (x + w) >= CLEAR || x - creature.right() >= CLEAR || creature.y - (y + h) >= CLEAR || y - creature.bottom() >= CLEAR;
                    assert!(apart, "{width}x{height}: {name} at {:?} is within {CLEAR} points of the creature at {creature:?}", (x, y, w, h));
                }
            }
        }
        assert!(seen_once, "the creature is drawn at some size: the test looks at it");
    })
    .unwrap();
}
