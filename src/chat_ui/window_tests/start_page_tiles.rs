//! The new tab's page (`start_page`, `design32_new_tab_start_page`) in a window: one centred column a little above the middle (title, the two chips, the tiles, the hint),
//! how it is cut at which width (a grid, two columns, a list of rows, rows without their quiet line) and, in a pane too low for that, how the smaller tiles stand in rows instead
//! (`dense`) and nothing of the page is cut, that a pane too low for any of them scrolls the column under a title that stays, that it
//! takes the place of everything the Thread draws and is the first screen's only, and what a press, the arrows, Return, a digit and a letter ask of the Thread's owner. The
//! window of these tests is the Thread alone, so its width is the Thread's and the pane is `narrow::AROUND` wider. The agents are a list told by hand; the window's own
//! list is `workspace::start_page_tests`.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::{Boxes, click_named};
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use std::cell::RefCell;
use std::rc::Rc;

/// The tiles of the list that `the_list` gives, in the order they are drawn.
const TILES: [&str; 4] = ["chat-start-tile-claude-code", "chat-start-tile-codex", "chat-start-tile-opencode", "chat-start-tile-terminal"];

fn agent(name: &str, word: &str, in_use: bool) -> AgentRow {
    AgentRow { id: name.to_lowercase().replace(' ', "-"), name: name.into(), word: word.into(), command: name.to_lowercase(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// Three agents that are here, the first the one that a new tab takes, the last waiting for a sign-in, and the Terminal after them.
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

/// Seven agents and the Terminal, which is eight tiles: two rows of four in the grid, and the page that was cut at its foot in a low pane.
fn eight_tiles() -> AgentList {
    let rows = ["Claude Code", "Codex", "OpenCode", "Gemini CLI", "omp", "pi", "Cursor Agent"].iter().enumerate().map(|(at, name)| agent(name, "", at == 0)).collect();
    AgentList { rows, current: "Claude Code".into(), terminal: true, ..AgentList::default() }
}

/// The ends of the probe names of the tiles of `eight_tiles`, in the order they are drawn.
const EIGHT: [&str; 8] = ["claude-code", "codex", "opencode", "gemini-cli", "omp", "pi", "cursor-agent", "terminal"];

/// Tells the Thread where its tiles come from: this list, as the window would give it.
fn tell(view: &Entity<ChatView>, cx: &mut App, list: Option<AgentList>) {
    view.update(cx, |view, _| view.set_start_source(Rc::new(move |_: &gpui_kit::App| list.clone())));
}

/// The Thread is the page now, if it can be: the list is what the Thread was told, asked for here as the window asks for it (`Workspace::show_page`).
fn page_on(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) -> bool {
    view.update(cx, |view, cx| {
        let list = view.start_source().and_then(|source| source(cx));
        list.is_some_and(|list| view.set_page(&list, window, cx))
    })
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

fn middle(one: (f32, f32, f32, f32)) -> f32 {
    one.0 + one.2 / 2.0
}

fn start_names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-start-")).collect()
}

/// The line `start page:` of the report, which a script reads: the form, then each tile with the words that say how it stands.
fn report(view: &Entity<ChatView>, cx: &App) -> Option<String> {
    view.read(cx).page_describe(cx)
}

/// The form of the report: `grid`, `dense`, `two`, `list` or `bare`.
fn form(view: &Entity<ChatView>, cx: &App) -> String {
    report(view, cx).unwrap().split(" | ").next().unwrap().to_string()
}

/// The Thread alone in its window, the page on, at this size.
fn page_window(cx: &mut TestAppContext, list: AgentList, width: f32, height: f32) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<ChatView>, Boxes) {
    let (guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            tell(&view, cx, Some(list));
            assert!(page_on(&view, window, cx), "the Thread is the page");
            drawn(window, cx, width, height)
        })
        .unwrap();
    (guard, handle, view, boxes)
}

#[gpui_kit::test]
fn the_page_is_one_centred_column_a_little_above_the_middle(cx: &mut TestAppContext) {
    let (_guard, _handle, view, boxes) = page_window(cx, the_list(), 1024.0, 760.0);
    let (page, title, chips_folder, chips_where, hint) = (at(&boxes, "chat-start-page"), at(&boxes, "chat-start-title"), at(&boxes, "chat-new-folder"), at(&boxes, "chat-new-where"), at(&boxes, "chat-start-hint"));
    assert_eq!((page.0, page.1, page.2, page.3), (0.0, 0.0, 1024.0, 760.0), "the page fills the pane");
    let tiles = TILES.map(|name| at(&boxes, name));
    // The order of the column, top to bottom: the title, the row of chips, the tiles, the hint.
    assert!(bottom(title) <= chips_folder.1 && chips_folder.1 == chips_where.1, "the title, then the chips in one row: {title:?} {chips_folder:?} {chips_where:?}");
    assert!(bottom(chips_folder) <= tiles[0].1 && bottom(tiles[0]) <= hint.1, "then the tiles, then the hint: {chips_folder:?} {tiles:?} {hint:?}");
    // One column, centred: each of its parts is across the middle of the pane, and the tiles are ONE row of 112 by 96 with 8 points between them.
    for (name, one) in [("title", title), ("hint", hint)] {
        assert!((middle(one) - 512.0).abs() <= 1.5, "{name} is across the middle: {one:?}");
    }
    let row = (tiles[0].0, tiles[3].0 + tiles[3].2);
    assert!(((row.0 + row.1) / 2.0 - 512.0).abs() <= 1.5, "the row of tiles is across the middle: {tiles:?}");
    assert!(tiles.iter().all(|tile| (tile.2 - 112.0).abs() <= 0.5 && (tile.3 - 96.0).abs() <= 0.5), "each tile is 112 by 96: {tiles:?}");
    assert!(tiles.windows(2).all(|pair| (pair[1].0 - (pair[0].0 + pair[0].2) - 8.0).abs() <= 0.5 && (pair[1].1 - pair[0].1).abs() <= 0.5), "one row, in order, 8 points apart: {tiles:?}");
    let chips_row = (chips_folder.0.min(chips_where.0), (chips_folder.0 + chips_folder.2).max(chips_where.0 + chips_where.2));
    assert!(((chips_row.0 + chips_row.1) / 2.0 - 512.0).abs() <= 2.5, "the two chips are across the middle: {chips_folder:?} {chips_where:?}");
    // A little above the middle of the pane: its middle is over the pane's, by a few points and not by many.
    let column_middle = (title.1 + bottom(hint)) / 2.0;
    assert!(column_middle < 380.0 && 380.0 - column_middle <= 40.0, "the column's middle {column_middle} is a little over the pane's 380");
    assert!(row.1 - row.0 <= 640.0, "the column is 640 wide at most");
    // The one thing a Thread has none of here: no field, no chips of a field, no creature, no starters.
    for name in ["chat-field", "chat-input", "chat-send", "chat-mascot", "chat-state-room", "chat-state-starter-explain", "chat-new-agent"] {
        assert!(!boxes.contains_key(name) && !names_of(&boxes).iter().any(|drawn| drawn.starts_with(name)), "{name} is not on a page: {:?}", names_of(&boxes));
    }
    assert_eq!(cx.update(|cx| report(&view, cx)).as_deref(), Some("grid | claude-code lit ring | codex | opencode dim | terminal"), "a script reads the form, the lit tile and the ring");
}

#[gpui_kit::test]
fn seven_tiles_stand_four_and_three_and_each_row_is_centred(cx: &mut TestAppContext) {
    let (_guard, _handle, view, boxes) = page_window(cx, a_long_list(), 1024.0, 760.0);
    let ids = ["claude-code", "codex", "opencode", "gemini-cli", "cursor-agent", "omp", "terminal"];
    let tiles: Vec<_> = ids.iter().map(|id| at(&boxes, &format!("chat-start-tile-{id}"))).collect();
    let (first, second) = tiles.split_at(4);
    assert!(first.iter().all(|tile| (tile.1 - first[0].1).abs() <= 0.5), "the first four stand in one row: {first:?}");
    assert!(second.iter().all(|tile| (tile.1 - second[0].1).abs() <= 0.5), "and the last three in the next: {second:?}");
    assert!((second[0].1 - (first[0].1 + 96.0 + 8.0)).abs() <= 0.5, "8 points under the first: {first:?} {second:?}");
    let centre = |row: &[(f32, f32, f32, f32)]| (row[0].0 + row[row.len() - 1].0 + row[row.len() - 1].2) / 2.0;
    assert!((centre(first) - 512.0).abs() <= 1.5 && (centre(second) - 512.0).abs() <= 1.5, "both rows are centred on the middle of the pane: {first:?} {second:?}");
    assert!(cx.update(|cx| report(&view, cx)).unwrap().starts_with("grid | claude-code lit ring | codex | opencode | gemini-cli"));
}

#[gpui_kit::test]
fn the_page_takes_the_place_of_everything_the_thread_draws_and_goes_when_there_is_nothing_to_choose(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        // Without a list the Thread is not a page: it draws its field.
        assert!(!page_on(&view, window, cx), "a Thread that was not told where the tiles come from has no page");
        let without = drawn(window, cx, 900.0, 700.0);
        assert!(without.contains_key("chat-field") && start_names(&without).is_empty(), "{:?}", names_of(&without));
        // No agent is here: the Terminal alone is no choice, and there is no page.
        tell(&view, cx, Some(AgentList { terminal: true, ..AgentList::default() }));
        assert!(!page_on(&view, window, cx), "the Terminal alone is no choice");
        // Only the agents that are here: no tile for the Terminal where the list has none. The list is one the window can change under the page, as it does.
        let told = Rc::new(RefCell::new(Some(AgentList { terminal: false, ..the_list() })));
        let window_says = told.clone();
        view.update(cx, |view, _| view.set_start_source(Rc::new(move |_: &gpui_kit::App| window_says.borrow().clone())));
        assert!(page_on(&view, window, cx));
        let boxes = drawn(window, cx, 900.0, 700.0);
        assert!(boxes.contains_key("chat-start-tile-codex") && !boxes.contains_key("chat-start-tile-terminal"), "{:?}", start_names(&boxes));
        assert!(!boxes.contains_key("chat-field") && !boxes.contains_key("chat-new-agent"), "a page has no field: {:?}", names_of(&boxes));
        // The window gives no list any more (something was said in the Thread, or its agents are gone): the Thread is a Thread again.
        *told.borrow_mut() = None;
        let after = drawn(window, cx, 900.0, 700.0);
        assert!(start_names(&after).is_empty() && after.contains_key("chat-field"), "no page, and the field is back: {:?}", names_of(&after));
        assert_eq!(report(&view, cx), None, "and a script reads none");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_page_is_cut_for_each_width_of_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, the_list(), 1024.0, 760.0);
    cx.update_window(handle, |_, window, cx| {
        let rows = |boxes: &Boxes| TILES.iter().filter_map(|name| boxes.get(*name).copied()).collect::<Vec<_>>();
        // The Thread is `AROUND` (26) narrower than its pane: a Thread of 534 is a pane of 560 and has the grid, one of 533 has two columns, one of 384 (a pane of 410)
        // still has two, one of 383 has the list, one of 274 (a pane of 300) still has the list and one of 273 has rows with no quiet line.
        for (width, want) in [(1024.0f32, "grid"), (534.0, "grid"), (533.0, "two"), (384.0, "two"), (383.0, "list"), (274.0, "list"), (273.0, "bare"), (160.0, "bare")] {
            let boxes = drawn(window, cx, width, 760.0);
            assert_eq!(form(&view, cx), want, "a Thread of {width} points");
            let tiles = rows(&boxes);
            assert_eq!(tiles.len(), 4, "{width}: every tile is drawn in every form: {:?}", start_names(&boxes));
            assert!(tiles.iter().all(|tile| tile.0 >= -0.5 && tile.0 + tile.2 <= width + 0.5), "{width}: every tile is inside the pane: {tiles:?}");
            match want {
                "grid" => assert!(tiles.iter().all(|tile| (tile.2 - 112.0).abs() <= 0.5 && (tile.3 - 96.0).abs() <= 0.5), "{width}: tiles of 112 by 96: {tiles:?}"),
                "two" => {
                    // Two columns of smaller tiles, two and two: 96 by 52.
                    assert!(tiles.iter().all(|tile| (tile.2 - 96.0).abs() <= 0.5 && (tile.3 - 52.0).abs() <= 0.5), "{width}: smaller tiles: {tiles:?}");
                    assert!((tiles[0].1 - tiles[1].1).abs() <= 0.5 && (tiles[2].1 - tiles[3].1).abs() <= 0.5 && tiles[2].1 > tiles[0].1 + 52.0, "{width}: two and two: {tiles:?}");
                    assert!((tiles[0].0 - tiles[2].0).abs() <= 0.5 && tiles[1].0 > tiles[0].0 + 96.0, "{width}: in two columns: {tiles:?}");
                }
                _ => {
                    // A list: one column of rows of 40, Terminal last, a mark, the name, and (but under 300) the quiet line at the right.
                    assert!(tiles.iter().all(|tile| (tile.3 - 40.0).abs() <= 0.5 && (tile.0 - tiles[0].0).abs() <= 0.5), "{width}: rows of 40 in one column: {tiles:?}");
                    assert!(tiles.windows(2).all(|pair| pair[1].1 > pair[0].1 + 40.0 - 0.5), "{width}: one under the other, the Terminal last: {tiles:?}");
                    assert!(tiles.iter().all(|tile| tile.2 <= 360.5), "{width}: no row is wider than 360: {tiles:?}");
                }
            }
            let hint = crate::probe::drawn_of("chat-start-hint");
            assert!(hint.is_some(), "{width}: the hint stands under the tiles");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_page_too_low_for_every_form_scrolls_the_column_under_a_title_that_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, a_long_list(), 1024.0, 760.0);
    // Seven tiles stand whole in a page of 364 points as the grid, 276 as the smaller tiles in rows, 396 as the two columns and 492 as the rows (`start_page::form_of`): at 300 the
    // smaller tiles do (`a_pane_too_low_for_the_grid_...`, which this test said scrolled before the page took the next form that fits), so at 200 none does, the grid of the width is
    // kept, and the column scrolls.
    let low = cx.update_window(handle, |_, window, cx| drawn(window, cx, 1024.0, 200.0)).unwrap();
    let (title, first, last, hint) = (at(&low, "chat-start-title"), at(&low, "chat-start-tile-claude-code"), at(&low, "chat-start-tile-terminal"), at(&low, "chat-start-hint"));
    assert_eq!(cx.update(|cx| form(&view, cx)), "grid", "no form stands whole in it: the width's own is kept");
    assert!(title.1 >= 0.0 && title.1 <= 40.0, "the title is a step from the top: {title:?}");
    assert!(bottom(hint) > 200.0 || bottom(last) > 200.0, "the column is taller than the pane: {last:?} {hint:?}");
    assert!(first.1 > bottom(title), "the tiles are under the title");
    cx.update_window(handle, |_, window, cx| {
        let (x, y) = (512.0, first.1 + 40.0);
        let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(x), px(y)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(-120.0))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
        window.render_frame(cx);
    })
    .unwrap();
    let scrolled = cx.update_window(handle, |_, window, cx| drawn(window, cx, 1024.0, 200.0)).unwrap();
    let (title_after, first_after) = (at(&scrolled, "chat-start-title"), at(&scrolled, "chat-start-tile-claude-code"));
    assert_eq!(title_after, title, "the title stays where it was");
    assert!(first_after.1 < first.1 - 20.0, "the tiles moved up under it: {first:?} {first_after:?}");
    assert!(cx.update(|cx| report(&view, cx)).is_some());
    // The same pane with room for all of it does not scroll: the column is in the middle with the title as high as the column's middle puts it.
    let room = cx.update_window(handle, |_, window, cx| drawn(window, cx, 1024.0, 900.0)).unwrap();
    assert!(bottom(at(&room, "chat-start-hint")) < 900.0 && at(&room, "chat-start-title").1 > title.1, "{:?}", at(&room, "chat-start-title"));
}

#[gpui_kit::test]
fn a_pane_too_low_for_the_grid_has_the_smaller_tiles_in_fewer_rows_and_nothing_of_the_page_is_cut(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, eight_tiles(), 1024.0, 760.0);
    cx.update_window(handle, |_, window, cx| {
        // The lower pane of a split (about 800 by 290: the owner's picture of 2026-11-11), a narrow pane that is a little low (440 by 390), and a pane with room for the grid.
        for (width, tall, want) in [(800.0f32, 290.0f32, "dense"), (440.0, 390.0, "dense"), (800.0, 700.0, "grid")] {
            let boxes = drawn(window, cx, width, tall);
            let (page, hint) = (at(&boxes, "chat-start-page"), at(&boxes, "chat-start-hint"));
            let lowest = EIGHT.iter().map(|id| bottom(at(&boxes, &format!("chat-start-tile-{id}")))).fold(0.0f32, f32::max);
            assert_eq!(form(&view, cx), want, "eight tiles in a page of {width} by {tall}");
            assert!(
                lowest <= bottom(page) + 0.5 && bottom(hint) <= bottom(page) + 0.5,
                "{width} by {tall}: the lowest tile ends at {lowest} and the hint at {} in a page that ends at {}",
                bottom(hint),
                bottom(page)
            );
        }
    })
    .unwrap();
}

/// What the Thread asked of its owner while a test ran: `PagePick` as `id alt`, and `PageDone`.
fn watch_page(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Rc<RefCell<Vec<String>>>, impl Sized + use<>) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::PagePick { id, alt } => kept.borrow_mut().push(format!("{id} {alt}")),
            ChatEvent::PageDone => kept.borrow_mut().push("done".to_string()),
            _ => {}
        })
    });
    (seen, listening)
}

/// The keyboard is in the Thread's field handle (the page's), and the frames are drawn: what a person has the moment a new tab opens.
fn page_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_a_tile_asks_for_that_agent_and_a_press_on_the_lit_tile_takes_the_page_away(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, the_list(), 900.0, 700.0);
    let (seen, _listening) = watch_page(&view, cx);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-start-tile-codex")).unwrap();
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["codex false"], "a press on a tile is the choice of that agent, with no Option");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-start-tile-terminal")).unwrap();
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["codex false", "terminal false"], "the Terminal tile is a choice like the others");
    // The tile of a dim agent is pressable too: the window says why it cannot start, as the list does.
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-start-tile-opencode")).unwrap();
    cx.run_until_parked();
    assert_eq!(seen.borrow().last().map(String::as_str), Some("opencode false"), "a tile that is dim is asked for as any other");
    // The lit tile is the choice that is made: nothing is asked for, the page goes, and the keyboard is in the field.
    let before = seen.borrow().len();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-start-tile-claude-code")).unwrap();
    cx.run_until_parked();
    assert_eq!(seen.borrow().len(), before + 1);
    assert_eq!(seen.borrow().last().map(String::as_str), Some("done"), "the page is done: {:?}", seen.borrow());
    let (shown, keyboard) = cx
        .update_window(handle, |_, window, cx| {
            let boxes = drawn(window, cx, 900.0, 700.0);
            (boxes.contains_key("chat-field") && start_names(&boxes).is_empty(), view.read(cx).focus.is_focused(window))
        })
        .unwrap();
    assert!(shown, "the Thread is drawn, with its field, and no page");
    assert!(keyboard, "the keyboard is in the field");
}

#[gpui_kit::test]
fn the_arrows_move_the_ring_over_the_tiles_and_return_picks_the_tile_that_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, a_long_list(), 1024.0, 760.0);
    let (seen, _listening) = watch_page(&view, cx);
    page_has_the_keyboard(cx, handle, &view);
    let ring = |cx: &mut TestAppContext| -> String {
        let line = cx.update(|cx| report(&view, cx)).unwrap_or_default();
        line.split(" | ").skip(1).find(|tile| tile.contains(" ring")).map(|tile| tile.split(' ').next().unwrap().to_string()).unwrap_or_default()
    };
    assert_eq!(ring(cx), "claude-code", "the ring is on the lit tile at first");
    // Seven tiles, four and three: right walks them, down goes to the row under, and both come round.
    // The seven are 0 1 2 3 over 4 5 6: claude-code, codex, opencode, gemini-cli over cursor-agent, omp, terminal. Down from the fourth lands on the last of the shorter row.
    for (keys, want) in [("right", "codex"), ("right right", "gemini-cli"), ("down", "terminal"), ("left", "omp"), ("up", "codex"), ("left left", "terminal"), ("right", "claude-code")] {
        cx.simulate_keystrokes(handle, keys);
        cx.run_until_parked();
        assert_eq!(ring(cx), want, "after {keys}");
    }
    assert!(seen.borrow().is_empty(), "moving the ring asks for nothing: {:?}", seen.borrow());
    cx.simulate_keystrokes(handle, "escape");
    assert!(seen.borrow().is_empty() && ring(cx) == "claude-code", "Escape is nobody's on the page: {:?}", seen.borrow());
    // Return on the lit tile takes the page away, on another it is the choice, as a press is, with no Option.
    cx.simulate_keystrokes(handle, "right right enter");
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["opencode false"], "Return picks the tile that has the ring");
    // A digit is the Nth tile, and one past the last is nobody's.
    cx.simulate_keystrokes(handle, "9");
    assert_eq!(seen.borrow().len(), 1, "there is no ninth tile: {:?}", seen.borrow());
    cx.simulate_keystrokes(handle, "2");
    cx.simulate_keystrokes(handle, "7");
    assert_eq!(*seen.borrow(), ["opencode false", "codex false", "terminal false"], "the second tile and the seventh");
    cx.simulate_keystrokes(handle, "1");
    cx.run_until_parked();
    assert_eq!(seen.borrow().last().map(String::as_str), Some("done"), "the first tile is the lit one: the page is done");
}

#[gpui_kit::test]
fn the_keys_are_nobodys_when_the_keyboard_is_elsewhere_or_a_command_key_is_held(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, the_list(), 900.0, 700.0);
    let (seen, _listening) = watch_page(&view, cx);
    let ringed = |cx: &mut TestAppContext| cx.update(|cx| report(&view, cx)).unwrap().contains("codex ring");
    // With the keyboard elsewhere (the Thread is not the pane that has it) the arrows are nobody's here.
    cx.update_window(handle, |_, window, cx| {
        let nowhere = cx.focus_handle();
        window.focus(&nowhere, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.simulate_keystrokes(handle, "right");
    assert!(!ringed(cx), "the keyboard is not on the page");
    // With it there, a key with Command is the keymap's and the terminal's: it moves nothing and starts nothing.
    page_has_the_keyboard(cx, handle, &view);
    cx.simulate_keystrokes(handle, "cmd-right cmd-2 ctrl-a alt-x");
    assert!(!ringed(cx) && seen.borrow().is_empty(), "{:?}", seen.borrow());
    cx.simulate_keystrokes(handle, "right");
    assert!(ringed(cx), "and a plain arrow is the page's");
}

#[gpui_kit::test]
fn a_letter_starts_the_conversation_with_the_agent_that_has_the_ring_and_its_words_are_in_the_field(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("page-tiles-letter");
    let (_guard, handle, view, _) = page_window(cx, the_list(), 900.0, 700.0);
    let (seen, _listening) = watch_page(&view, cx);
    page_has_the_keyboard(cx, handle, &view);
    let typed = |cx: &mut TestAppContext, text: &str| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text(text, window, cx))).unwrap();
        cx.run_until_parked();
    };
    // Words that are only space start nothing.
    typed(cx, "  ");
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
    // The ring on Codex, then a word: the Thread is asked to go on with Codex, and the word is already in the field (the window carries it over).
    cx.simulate_keystrokes(handle, "right");
    typed(cx, "fix the cache");
    assert_eq!(*seen.borrow(), ["codex false"]);
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "fix the cache", "the words are in the field when the window carries it over");
}

#[gpui_kit::test]
fn a_letter_with_the_ring_on_the_lit_tile_takes_the_page_away_and_is_typed_in_the_field(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("page-tiles-letter-lit");
    let (_guard, handle, view, _) = page_window(cx, the_list(), 900.0, 700.0);
    let (seen, _listening) = watch_page(&view, cx);
    page_has_the_keyboard(cx, handle, &view);
    cx.simulate_keystrokes(handle, "h");
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["done"], "the lit agent is the one this Thread is with: the page is done");
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "h");
    assert_eq!(cx.update(|cx| report(&view, cx)), None, "and the page is gone");
}

#[gpui_kit::test]
fn a_ring_on_the_terminal_is_let_go_for_a_letter_which_goes_to_the_lit_agent(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("page-tiles-letter-shell");
    let (_guard, handle, view, _) = page_window(cx, the_list(), 900.0, 700.0);
    let (seen, _listening) = watch_page(&view, cx);
    page_has_the_keyboard(cx, handle, &view);
    cx.simulate_keystrokes(handle, "left");
    assert!(cx.update(|cx| report(&view, cx)).unwrap().contains("terminal ring"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("b", window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["done"], "no choice of the shell by a letter: the lit agent is the Thread's own");
}

#[gpui_kit::test]
fn every_tile_is_a_stop_of_the_tab_key_and_is_named_for_a_script(cx: &mut TestAppContext) {
    let (_guard, handle, view, boxes) = page_window(cx, the_list(), 900.0, 700.0);
    for name in TILES {
        assert!(boxes.contains_key(name), "{name} is named for a script: {:?}", start_names(&boxes));
    }
    for name in ["chat-start-page", "chat-start-title", "chat-start-hint"] {
        assert!(boxes.contains_key(name), "{name}: {:?}", start_names(&boxes));
    }
    assert!(!boxes.contains_key("chat-start-grid"), "the old grid's name is gone: the page is the one component");
    // Tab walks the tiles in the order they are drawn in.
    page_has_the_keyboard(cx, handle, &view);
    let mut stops = Vec::new();
    for _ in 0..4 {
        cx.simulate_keystrokes(handle, "tab");
        let at = cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap();
        stops.push(at.unwrap_or_default());
    }
    assert_eq!(stops, TILES, "Tab goes from tile to tile, in the order of the page");
}

#[gpui_kit::test]
fn the_hint_names_the_keys_in_the_wide_forms_and_says_it_in_words_in_the_narrow_ones(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _) = page_window(cx, the_list(), 1024.0, 760.0);
    cx.update_window(handle, |_, window, cx| {
        let wide = drawn(window, cx, 1024.0, 760.0);
        assert!(wide.contains_key("chat-start-hint"));
        let narrow = drawn(window, cx, 300.0, 760.0);
        assert!(narrow.contains_key("chat-start-hint") && at(&narrow, "chat-start-hint").2 <= 300.0 + 0.5, "{:?}", at(&narrow, "chat-start-hint"));
    })
    .unwrap();
}

