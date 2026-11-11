//! The start screen of an empty Thread (`start_grid`, `design29_new_tab_start_screen`) in a window: where the grid stands (in the room over the field, taking none of it),
//! how it is cut at which width and height, that it is the first screen's only, what a press, the arrows, Return and a first letter ask for, and that the corner creature
//! keeps its clearance from it. The window of these tests is the Thread alone, so its width is the Thread's and the pane is `narrow::AROUND` wider. The agents are a
//! list told by hand; the window's own list is `workspace::start_grid_tests`.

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

/// Six agents and the Terminal: seven tiles, which stand four and three.
fn a_long_list() -> AgentList {
    let rows = ["Claude Code", "Codex", "OpenCode", "Gemini CLI", "Cursor Agent", "omp"].iter().enumerate().map(|(at, name)| agent(name, "", at == 0)).collect();
    AgentList { rows, current: "Claude Code".into(), terminal: true, ..AgentList::default() }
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

/// The line `start grid:` of the report, which a script reads: the form, then each tile with the words that say how it stands.
fn report(view: &Entity<ChatView>, cx: &App) -> Option<String> {
    view.read(cx).start_describe(cx)
}

#[gpui_kit::test]
fn the_grid_stands_in_the_room_over_the_field_centred_and_takes_no_room_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let without = drawn(window, cx, 1024.0, 760.0);
        assert!(start_names(&without).is_empty(), "a Thread that was not told where the tiles come from has no grid: {:?}", start_names(&without));
        tell(&view, cx, Some(the_list()));
        let boxes = drawn(window, cx, 1024.0, 760.0);
        let (grid, field, block) = (at(&boxes, "chat-start-grid"), at(&boxes, "chat-field"), at(&boxes, "chat-state-room"));
        // It lies over the room and takes none of it: the block and the field stand where they stood, and the starters under them.
        assert_eq!((at(&without, "chat-field"), at(&without, "chat-state-room")), (field, block), "the grid takes no room: the field and the block stand where they stood");
        let chips = CHIPS.map(|name| at(&boxes, name));
        assert!(chips.iter().all(|chip| chip.1 >= bottom(field)), "the starters are under the field, as they were: {chips:?} {field:?}");
        // Over the block (the Thread begins at the top of this window) and centred in the room over it, and across the middle of the Thread.
        assert!(bottom(grid) <= block.1, "the grid is over the row over the field: {grid:?} {block:?}");
        assert!((grid.1 + grid.3 / 2.0 - block.1 / 2.0).abs() <= 1.0, "centred in the room over the block: {grid:?} {block:?}");
        assert!((grid.0 + grid.2 / 2.0 - 1024.0 / 2.0).abs() <= 1.5, "and across the middle: {grid:?}");
        // Four tiles of 112 by 96 in ONE row, in the order of the list, with 8 points between them; the grid is as wide as they are.
        let tiles = TILES.map(|name| at(&boxes, name));
        assert!(tiles.iter().all(|tile| (tile.2 - 112.0).abs() <= 0.5 && (tile.3 - 96.0).abs() <= 0.5), "each tile is 112 by 96: {tiles:?}");
        assert!(tiles.windows(2).all(|pair| (pair[1].0 - (pair[0].0 + pair[0].2) - 8.0).abs() <= 0.5 && (pair[1].1 - pair[0].1).abs() <= 0.5), "one row, in order: {tiles:?}");
        assert!((grid.2 - (4.0 * 112.0 + 3.0 * 8.0)).abs() <= 0.5 && (grid.3 - 96.0).abs() <= 0.5, "the grid is its tiles: {grid:?}");
        assert_eq!(report(&view, cx).as_deref(), Some("grid | claude-code lit ring | codex | opencode dim | terminal"), "a script reads the form, the lit tile and the ring");
    })
    .unwrap();
}

#[gpui_kit::test]
fn seven_tiles_stand_four_and_three_and_each_row_is_centred(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(a_long_list()));
        let boxes = drawn(window, cx, 1024.0, 760.0);
        let (grid, block) = (at(&boxes, "chat-start-grid"), at(&boxes, "chat-state-room"));
        let ids = ["claude-code", "codex", "opencode", "gemini-cli", "cursor-agent", "omp", "terminal"];
        let tiles: Vec<_> = ids.iter().map(|id| at(&boxes, &format!("chat-start-tile-{id}"))).collect();
        let (first, second) = tiles.split_at(4);
        assert!(first.iter().all(|tile| (tile.1 - first[0].1).abs() <= 0.5), "the first four stand in one row: {first:?}");
        assert!(second.iter().all(|tile| (tile.1 - second[0].1).abs() <= 0.5), "and the last three in the next: {second:?}");
        assert!((second[0].1 - (first[0].1 + 96.0 + 8.0)).abs() <= 0.5, "8 points under the first: {first:?} {second:?}");
        // Each row is centred: the three of the second row are not set at the left under the four.
        let middle = |row: &[(f32, f32, f32, f32)]| (row[0].0 + row[row.len() - 1].0 + row[row.len() - 1].2) / 2.0;
        assert!((middle(first) - middle(second)).abs() <= 1.0, "both rows are centred on the same line: {first:?} {second:?}");
        assert!((grid.3 - (2.0 * 96.0 + 8.0)).abs() <= 0.5, "the grid is two rows: {grid:?}");
        assert!(bottom(grid) <= block.1 && grid.1 >= 0.0, "and it is in the room over the field: {grid:?} {block:?}");
        assert!(report(&view, cx).unwrap().starts_with("grid | claude-code lit ring | codex | opencode | gemini-cli"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_grid_is_for_the_first_screen_and_goes_with_the_first_message(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(the_list()));
        let up = drawn(window, cx, 900.0, 700.0);
        assert!(TILES.iter().all(|name| up.contains_key(*name)), "{:?}", names_of(&up));
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }], cx)
        });
        let after = drawn(window, cx, 900.0, 700.0);
        assert!(start_names(&after).is_empty(), "no grid after the first message: {:?}", start_names(&after));
        assert_eq!(report(&view, cx), Some("grid | claude-code lit ring | codex | opencode dim | terminal".into()), "the report still knows the list; the window gives none once a message is said");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_grid_has_no_tile_for_an_agent_that_is_not_there_and_none_at_all_where_no_agent_is(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        // The window tells no list (a Thread on another computer, a Manager's, one that has said something): no grid.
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
fn the_grid_has_a_form_for_each_width_and_the_quiet_row_where_the_pane_is_low(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(the_list()));
        let mark_alone = 2.0 * 8.0 + 16.0;
        let form = |view: &Entity<ChatView>, cx: &App| report(view, cx).unwrap().split(" | ").next().unwrap().to_string();
        // The Thread is `AROUND` (26) narrower than its pane: a Thread of 534 is a pane of 560 and has the grid, one of 533 has two columns, one of 383 (a pane of 409) has
        // the quiet row, one of 274 (a pane of 300) still has it and one of 273 has nothing of it.
        for (width, want) in [(1024.0f32, "grid"), (534.0, "grid"), (533.0, "two"), (384.0, "two"), (383.0, "marks"), (274.0, "marks"), (273.0, "gone")] {
            let boxes = drawn(window, cx, width, 760.0);
            assert_eq!(form(&view, cx), want, "a Thread of {width} points");
            let tiles: Vec<_> = TILES.iter().filter_map(|name| boxes.get(*name).copied()).collect();
            match want {
                "grid" => {
                    assert!(tiles.iter().all(|tile| (tile.2 - 112.0).abs() <= 0.5 && (tile.3 - 96.0).abs() <= 0.5), "{width}: tiles of 112 by 96: {tiles:?}");
                    let grid = at(&boxes, "chat-start-grid");
                    assert!(tiles.iter().all(|tile| tile.0 >= grid.0 - 0.5 && tile.0 + tile.2 <= grid.0 + grid.2 + 0.5), "{width}: every tile is in the grid");
                    assert!(grid.0 >= 0.0 && grid.0 + grid.2 <= width, "{width}: and the grid in the Thread: {grid:?}");
                }
                "two" => {
                    // Two columns of smaller tiles: the four tiles are two and two, 96 by 52.
                    assert!(tiles.iter().all(|tile| (tile.2 - 96.0).abs() <= 0.5 && (tile.3 - 52.0).abs() <= 0.5), "{width}: smaller tiles: {tiles:?}");
                    assert!((tiles[0].1 - tiles[1].1).abs() <= 0.5 && (tiles[2].1 - tiles[3].1).abs() <= 0.5 && tiles[2].1 > tiles[0].1 + 52.0, "{width}: two and two: {tiles:?}");
                    assert!((tiles[0].0 - tiles[2].0).abs() <= 0.5 && tiles[1].0 > tiles[0].0 + 96.0, "{width}: in two columns: {tiles:?}");
                }
                "marks" => {
                    // The lit one (the Thread's agent) keeps its name, so that the row still says which agent the first message goes to; the rest are marks.
                    let row = at(&boxes, "chat-start-grid");
                    assert!(tiles[0].2 > mark_alone + 8.0 && (tiles[0].3 - crate::controls::HIT).abs() <= 0.5, "{width}: the lit tile keeps its name: {tiles:?}");
                    assert!(tiles[1..].iter().all(|tile| (tile.2 - mark_alone).abs() <= 0.5), "{width}: the others are a mark and its sides: {tiles:?}");
                    assert!(tiles.iter().all(|tile| tile.0 >= row.0 - 0.5 && tile.0 + tile.2 <= row.0 + row.2 + 0.5), "{width}: every tile is inside the row: {tiles:?} {row:?}");
                    // Under the field, as the row was: this form hangs with the starters and the grid is not in the room.
                    assert!(row.1 >= bottom(at(&boxes, "chat-field")) - 0.5, "{width}: under the field: {row:?}");
                }
                _ => {
                    assert!(start_names(&boxes).is_empty(), "{width}: {:?}", start_names(&boxes));
                    assert!(boxes.contains_key("chat-field") && boxes.contains_key("chat-new-agent"), "{width}: the field and the agent in the row over it stay: {:?}", names_of(&boxes));
                }
            }
        }
        // A pane under 460 points tall has no room for tiles, however wide it is: the quiet row stands, and 460 is the lowest that has the grid.
        for (height, want) in [(900.0f32, "grid"), (500.0, "grid"), (460.0, "grid"), (459.0, "marks"), (420.0, "marks")] {
            let _ = drawn(window, cx, 1024.0, height);
            assert_eq!(form(&view, cx), want, "a pane of {height} points tall");
        }
        // And the grid is cut by the room that the pane leaves over the field, as the layout gives it (the top of the block of the field): seven tiles are two rows and
        // need 224 points of it, and a pane that leaves less has the quiet row, with the tiles of the same names.
        tell(&view, cx, Some(a_long_list()));
        let mut seen = (false, false);
        for height in [900.0f32, 700.0, 600.0, 560.0, 540.0, 520.0, 500.0, 480.0, 460.0] {
            let boxes = drawn(window, cx, 1024.0, height);
            let room = at(&boxes, "chat-state-room").1;
            let want = if room >= 2.0 * 96.0 + 8.0 + 2.0 * 12.0 { "grid" } else { "marks" };
            assert_eq!(form(&view, cx), want, "a pane of {height} points tall leaves {room} over the field");
            assert!(boxes.contains_key("chat-start-grid") && boxes.contains_key("chat-start-tile-terminal"), "{height}: {:?}", start_names(&boxes));
            seen = (seen.0 || want == "grid", seen.1 || want == "marks");
        }
        assert_eq!(seen, (true, true), "the heights are on both sides of the room that two rows need");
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

/// The keyboard is in the Thread's field, and the frames are drawn: what a person has the moment a new tab opens.
fn field_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_a_tile_asks_for_that_agent_and_a_press_on_the_lit_tile_only_puts_the_cursor_in_the_field(cx: &mut TestAppContext) {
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
    // The tile of a dim agent is pressable too: the pane says why it cannot start, as the list does.
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "chat-start-tile-opencode");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(seen.borrow().last().map(String::as_str), Some("opencode false"), "a tile that is dim is asked for as any other");
    let before = seen.borrow().len();
    // The lit tile is the choice that is made: a press on it asks for nothing, and puts the cursor in the field (the keyboard was nowhere).
    cx.update_window(handle, |_, window, cx| {
        let nowhere = cx.focus_handle();
        window.focus(&nowhere, cx);
        assert!(!view.read(cx).focus.is_focused(window));
        click_named(window, cx, "chat-start-tile-claude-code");
        assert!(view.read(cx).focus.is_focused(window), "the cursor is in the field");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(seen.borrow().len(), before, "no event for the tile that is lit: {:?}", seen.borrow());
}

#[gpui_kit::test]
fn the_arrows_move_the_ring_over_the_tiles_while_the_field_is_empty_and_return_picks_the_tile_that_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let (seen, _listening) = watch_picks(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(a_long_list()));
        let _ = drawn(window, cx, 1024.0, 760.0);
    })
    .unwrap();
    field_has_the_keyboard(cx, handle, &view);
    let ring = |cx: &mut TestAppContext| -> String {
        let line = cx.update(|cx| report(&view, cx)).unwrap();
        line.split(" | ").skip(1).find(|tile| tile.contains(" ring")).map(|tile| tile.split(' ').next().unwrap().to_string()).unwrap_or_default()
    };
    assert_eq!(ring(cx), "claude-code", "the ring is on the Thread's own agent at first");
    // Seven tiles, four and three: right walks them, down goes to the row under, and both come round.
    // The seven are 0 1 2 3 over 4 5 6: claude-code, codex, opencode, gemini-cli over cursor-agent, omp, terminal. Down from the fourth lands on the last of the shorter row.
    for (keys, want) in [("right", "codex"), ("right right", "gemini-cli"), ("down", "terminal"), ("left", "omp"), ("up", "codex"), ("left left", "terminal"), ("right", "claude-code")] {
        cx.simulate_keystrokes(handle, keys);
        cx.run_until_parked();
        assert_eq!(ring(cx), want, "after {keys}");
    }
    assert!(seen.borrow().is_empty(), "moving the ring asks for nothing: {:?}", seen.borrow());
    // Return on the lit tile is the field's, which sends nothing from an empty field; on another it is the choice, as a press is, with no ⌥.
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert!(seen.borrow().is_empty(), "Return on the lit tile asks for nothing: {:?}", seen.borrow());
    let focused = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).unwrap();
    let inside = |cx: &mut TestAppContext| cx.update_window(handle, |_, _window, cx| { let v = view.read(cx); format!("shown={} value={:?} files={} offering={} ring_id={:?}", v.placing.start_shown.borrow().is_some(), v.composer.read(cx).value().to_string(), v.files.len(), v.offering.is_some(), v.placing.start_ring) }).unwrap();
    eprintln!("DEBUG before: focused={} ring={} {}", focused(cx), ring(cx), inside(cx));
    cx.simulate_keystrokes(handle, "right right");
    eprintln!("DEBUG after two rights: focused={} ring={} {}", focused(cx), ring(cx), inside(cx));
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    eprintln!("DEBUG after enter: focused={} ring={} seen={:?}", focused(cx), ring(cx), seen.borrow());
    assert_eq!(*seen.borrow(), ["opencode false"], "Return picks the tile that has the ring");
    assert_eq!(ring(cx), "claude-code", "and the ring is back on the lit one: the Thread that stands there now has its own");
    // The Terminal is a tile like the others for the keys.
    cx.simulate_keystrokes(handle, "left enter");
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["opencode false", "terminal false"]);
}

#[gpui_kit::test]
fn the_keys_are_the_fields_when_something_is_in_it_or_the_keyboard_is_elsewhere(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let (seen, _listening) = watch_picks(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(the_list()));
        let _ = drawn(window, cx, 900.0, 700.0);
    })
    .unwrap();
    let ringed = |cx: &mut TestAppContext| cx.update(|cx| report(&view, cx)).unwrap().contains("codex ring");
    // With the keyboard elsewhere (the Thread is not the pane that has it) the arrows are nobody's here.
    cx.update_window(handle, |_, window, cx| {
        let nowhere = cx.focus_handle();
        window.focus(&nowhere, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.simulate_keystrokes(handle, "right");
    assert!(!ringed(cx), "the keyboard is not in the field");
    // With words in the field they are the field's: the ring stays where it was.
    field_has_the_keyboard(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("hello", window, cx)));
        window.render_frame(cx);
    })
    .unwrap();
    cx.simulate_keystrokes(handle, "right");
    cx.run_until_parked();
    assert!(!ringed(cx), "words are in the field: the arrows are its own");
    assert!(seen.borrow().is_empty(), "and nothing was chosen: {:?}", seen.borrow());
}

#[gpui_kit::test]
fn the_first_letter_starts_the_thread_with_the_agent_that_has_the_ring_and_a_ring_on_the_lit_tile_or_the_shell_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let (seen, _listening) = watch_picks(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(the_list()));
        let _ = drawn(window, cx, 900.0, 700.0);
    })
    .unwrap();
    let typed = |cx: &mut TestAppContext, text: &str| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text(text, window, cx))).unwrap();
        cx.run_until_parked();
    };
    let clear = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.clear_field(window, cx))).unwrap();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    };
    field_has_the_keyboard(cx, handle, &view);
    // The ring was never moved: the Thread has its own agent, and a letter is just a letter.
    typed(cx, "a");
    assert!(seen.borrow().is_empty(), "the ring is on the lit tile: {:?}", seen.borrow());
    clear(cx);
    // The ring on Codex, then a letter: the Thread is asked to go on with Codex, and the letter goes along (the window carries what is in the field).
    cx.simulate_keystrokes(handle, "right");
    typed(cx, "f");
    assert_eq!(*seen.borrow(), ["codex false"]);
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "f", "the letter is in the field when the window carries it over");
    // The ring is let go with the letter: another letter asks for nothing more.
    typed(cx, "ix");
    assert_eq!(seen.borrow().len(), 1, "one choice for one start: {:?}", seen.borrow());
    clear(cx);
    // A ring on the Terminal and a letter: the shell takes no letter, so the letter stays in this Thread's field and the ring is let go.
    cx.simulate_keystrokes(handle, "left");
    assert!(cx.update(|cx| report(&view, cx)).unwrap().contains("terminal ring"));
    typed(cx, "b");
    assert_eq!(seen.borrow().len(), 1, "no choice for the shell by a letter: {:?}", seen.borrow());
    assert!(cx.update(|cx| report(&view, cx)).unwrap().contains("claude-code lit ring"), "the ring is back on the Thread's agent");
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
        assert!(boxes.contains_key("chat-start-grid"));
        assert!(!boxes.contains_key("chat-start-row"), "the quiet row's old name is gone: there is one component");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_creature_keeps_its_clearance_from_the_grid_and_its_tiles_in_every_form(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(&view, cx, Some(a_long_list()));
        let mut seen_once = false;
        // Heights from where the creature has no room to where it has plenty, at the widths of a narrow, a middle pane and a wide one (the three forms): wherever the creature is
        // drawn, it is `CLEAR` away from the grid and from each tile in one direction at least, as it is from the field and the starters.
        for width in [420.0f32, 700.0, 1440.0] {
            for height in (420..=900).step_by(20) {
                let boxes = drawn(window, cx, width, height as f32);
                let Some(creature) = LAST.with(|last| last.borrow().clone()) else { continue };
                seen_once = true;
                let creature = creature.at;
                let tiles = ["claude-code", "codex", "opencode", "gemini-cli", "cursor-agent", "omp", "terminal"].map(|id| format!("chat-start-tile-{id}"));
                for name in ["chat-start-grid", "chat-field", "chat-state-starter-explain", "chat-state-starter-tests"].into_iter().chain(tiles.iter().map(String::as_str)) {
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
