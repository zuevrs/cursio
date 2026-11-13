//! The new tab's page (`start_page`, `design32_new_tab_start_page`, `design35_start_page_compact`) in a window: one centred column a little above the middle (title, the two chips,
//! the tiles, the hint), the tiles as chips of 112 by 36 in as many to a row as the width holds, the head and the hint the height leaves room for (the head on one line and no hint
//! in a low or a narrow pane), that nothing of the page is cut and a pane too low for even that scrolls the column under a title that stays, that it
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

/// Seven agents and the Terminal, which is eight chips: two rows of four in a wide pane, which stand whole in a pane that is high enough and scroll under the title in a lower one.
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

/// The form of the report: `chips N` with the number in a row, then `line` where the head is one line and `hint` where the hint stands (`chips 4 line`, `chips 3 line hint`).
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
    // One column, centred: each of its parts is across the middle of the pane, and the tiles are ONE row of chips of 112 by 36 with 8 points between them.
    for (name, one) in [("title", title), ("hint", hint)] {
        assert!((middle(one) - 512.0).abs() <= 1.5, "{name} is across the middle: {one:?}");
    }
    let row = (tiles[0].0, tiles[3].0 + tiles[3].2);
    assert!(((row.0 + row.1) / 2.0 - 512.0).abs() <= 1.5, "the row of tiles is across the middle: {tiles:?}");
    // The agents are chips of 112 by 36, and the Terminal's is as high and 124 wide: this row has the room for its key beside its name.
    assert!(
        tiles[..3].iter().all(|tile| (tile.2 - 112.0).abs() <= 0.5) && (tiles[3].2 - 124.0).abs() <= 0.5 && tiles.iter().all(|tile| (tile.3 - 36.0).abs() <= 0.5),
        "each tile is a chip of 112 by 36, the Terminal's 124 wide: {tiles:?}"
    );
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
    assert_eq!(cx.update(|cx| report(&view, cx)).as_deref(), Some("chips 4 hint | claude-code lit ring | codex | opencode dim | terminal"), "a script reads the form, the lit tile and the ring");
}

#[gpui_kit::test]
fn seven_tiles_stand_four_and_three_and_each_row_is_centred(cx: &mut TestAppContext) {
    let (_guard, _handle, view, boxes) = page_window(cx, a_long_list(), 1024.0, 760.0);
    let ids = ["claude-code", "codex", "opencode", "gemini-cli", "cursor-agent", "omp", "terminal"];
    let tiles: Vec<_> = ids.iter().map(|id| at(&boxes, &format!("chat-start-tile-{id}"))).collect();
    let (first, second) = tiles.split_at(4);
    assert!(first.iter().all(|tile| (tile.1 - first[0].1).abs() <= 0.5), "the first four stand in one row: {first:?}");
    assert!(second.iter().all(|tile| (tile.1 - second[0].1).abs() <= 0.5), "and the last three in the next: {second:?}");
    assert!((second[0].1 - (first[0].1 + 36.0 + 8.0)).abs() <= 0.5, "8 points under the first: {first:?} {second:?}");
    let centre = |row: &[(f32, f32, f32, f32)]| (row[0].0 + row[row.len() - 1].0 + row[row.len() - 1].2) / 2.0;
    assert!((centre(first) - 512.0).abs() <= 1.5 && (centre(second) - 512.0).abs() <= 1.5, "both rows are centred on the middle of the pane: {first:?} {second:?}");
    assert!(cx.update(|cx| report(&view, cx)).unwrap().starts_with("chips 4 hint | claude-code lit ring | codex | opencode | gemini-cli"));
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
        // The Thread is `AROUND` (26) narrower than its pane. Four chips are ONE row where the line of the column holds them (a Thread of 534, a pane of 560, holds four: 472 of its
        // 502), two and two where it holds three (a Thread of 384, a pane of 410) or two (274, a pane of 300), and one under the other in a Thread of 160. The head of two lines is
        // from a pane of 420 (a Thread of 394), the hint in full from 560, in short from 410 and in words from 300, and a pane of 299 has none.
        for (width, want) in [
            (1024.0f32, "chips 4 hint"),
            (534.0, "chips 4 hint"),
            (533.0, "chips 4 hint"),
            (394.0, "chips 2 hint"),
            (393.0, "chips 2 line hint"),
            (384.0, "chips 2 line hint"),
            (383.0, "chips 2 line hint"),
            (274.0, "chips 2 line hint"),
            (273.0, "chips 2 line"),
            (160.0, "chips 1 line"),
        ] {
            let boxes = drawn(window, cx, width, 760.0);
            assert_eq!(form(&view, cx), want, "a Thread of {width} points");
            let tiles = rows(&boxes);
            assert_eq!(tiles.len(), 4, "{width}: every tile is drawn in every form: {:?}", start_names(&boxes));
            assert!(tiles.iter().all(|tile| tile.0 >= -0.5 && tile.0 + tile.2 <= width + 0.5), "{width}: every tile is inside the pane: {tiles:?}");
            // The Terminal's chip is 124 wide where its row has the room for its key beside its name, which a Thread of 273 and of 274 has not.
            let terminal_w = if width == 274.0 || width == 273.0 { 112.0 } else { 124.0 };
            assert!(
                tiles.iter().all(|tile| (tile.3 - 36.0).abs() <= 0.5) && tiles[..3].iter().all(|tile| (tile.2 - 112.0).abs() <= 0.5) && (tiles[3].2 - terminal_w).abs() <= 0.5,
                "{width}: a chip is 112 by 36 at every width, the Terminal's {terminal_w} wide: {tiles:?}"
            );
            let per_row: usize = want.split(' ').nth(1).unwrap().parse().unwrap();
            let first_row = tiles.iter().filter(|tile| (tile.1 - tiles[0].1).abs() <= 0.5).count();
            assert_eq!(first_row, per_row, "{width}: {per_row} chips in a row: {tiles:?}");
            assert_eq!(crate::probe::drawn_of("chat-start-hint").is_some(), want.ends_with("hint"), "{width}: the hint is there where the form says it is");
            let (title, folder) = (at(&boxes, "chat-start-title"), at(&boxes, "chat-new-folder"));
            let one_line = ((title.1 + title.3 / 2.0) - (folder.1 + folder.3 / 2.0)).abs() <= 1.5;
            assert_eq!(one_line, want.contains(" line"), "{width}: the title and the chips are on one line where the form says so: {title:?} {folder:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_page_too_low_for_every_form_scrolls_the_column_under_a_title_that_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, a_long_list(), 1024.0, 760.0);
    // Seven tiles are two rows of chips: the head of two lines and the hint stand whole in a page of 236 points, the head on one line with the two rows in 132
    // (`start_page::form_of`): at 100 none does, the lowest form is kept, and the column scrolls.
    let low = cx.update_window(handle, |_, window, cx| drawn(window, cx, 1024.0, 100.0)).unwrap();
    let (title, first, last) = (at(&low, "chat-start-title"), at(&low, "chat-start-tile-claude-code"), at(&low, "chat-start-tile-terminal"));
    assert_eq!(cx.update(|cx| form(&view, cx)), "chips 4 line", "no form stands whole in it: the lowest is kept");
    assert!(title.1 >= 0.0 && title.1 <= 40.0, "the title is a step from the top: {title:?}");
    assert!(bottom(last) > 100.0, "the column is taller than the pane: {last:?}");
    assert!(!low.contains_key("chat-start-hint"), "the page that is cut has no hint to cut in half");
    assert!(first.1 > bottom(title), "the tiles are under the title");
    cx.update_window(handle, |_, window, cx| {
        let (x, y) = (512.0, first.1 + 20.0);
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
    let scrolled = cx.update_window(handle, |_, window, cx| drawn(window, cx, 1024.0, 100.0)).unwrap();
    let (title_after, first_after) = (at(&scrolled, "chat-start-title"), at(&scrolled, "chat-start-tile-claude-code"));
    assert_eq!(title_after, title, "the title stays where it was");
    assert!(first_after.1 < first.1 - 20.0, "the tiles moved up under it: {first:?} {first_after:?}");
    assert!(cx.update(|cx| report(&view, cx)).is_some());
    // The same pane with room for all of it does not scroll: the column is in the middle with the title as high as the column's middle puts it.
    let room = cx.update_window(handle, |_, window, cx| drawn(window, cx, 1024.0, 900.0)).unwrap();
    assert!(bottom(at(&room, "chat-start-hint")) < 900.0 && at(&room, "chat-start-title").1 > title.1, "{:?}", at(&room, "chat-start-title"));
}

#[gpui_kit::test]
fn a_pane_too_low_for_the_roomy_form_has_the_head_on_one_line_and_nothing_of_the_page_is_cut(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, eight_tiles(), 1024.0, 760.0);
    cx.update_window(handle, |_, window, cx| {
        // The lower pane of a split (about 800 by 290: the owner's picture of 2026-11-11), a narrow pane that has room for its hint (440 by 390), a pane with room for all of it,
        // and the low ones: 800 by 190, 800 by 140 and 440 by 200 have the head on one line and no hint, and what they draw stands in the page.
        for (width, tall, want) in [
            (800.0f32, 290.0f32, "chips 4 hint"),
            (440.0, 390.0, "chips 3 hint"),
            (800.0, 700.0, "chips 4 hint"),
            (800.0, 190.0, "chips 4 line"),
            (800.0, 140.0, "chips 4 line"),
            (440.0, 200.0, "chips 3 line"),
        ] {
            let boxes = drawn(window, cx, width, tall);
            let page = at(&boxes, "chat-start-page");
            let lowest = EIGHT.iter().map(|id| bottom(at(&boxes, &format!("chat-start-tile-{id}")))).fold(0.0f32, f32::max);
            let hint_end = boxes.get("chat-start-hint").map_or(0.0, |hint| bottom(*hint));
            assert_eq!(form(&view, cx), want, "eight tiles in a page of {width} by {tall}");
            assert!(
                lowest <= bottom(page) + 0.5 && hint_end <= bottom(page) + 0.5,
                "{width} by {tall}: the lowest tile ends at {lowest} and the hint at {hint_end} in a page that ends at {}",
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
        // A pane of 299 points (a Thread of 273) has no hint at all: a line that would be cut in half is left out.
        assert!(!drawn(window, cx, 273.0, 760.0).contains_key("chat-start-hint"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_terminals_key_stands_beside_its_name_on_one_line_where_its_row_has_the_room_and_is_left_to_its_tip_where_it_has_not(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _) = page_window(cx, eight_tiles(), 1024.0, 760.0);
    cx.update_window(handle, |_, window, cx| {
        // The Thread is `AROUND` (26) narrower than its pane, and the line of the column is the Thread less its air (32). It holds four chips of a row with the Terminal's wider one from 484
        // (a Thread of 516), two of 112 and 124 from 244 (a Thread of 276: the Terminal is the second of a full row), and a chip of its own from 124 (156). Under that the chip is as wide
        // as the others, says its name and nothing more, and the key is in its tip.
        for (width, wide) in [(1024.0f32, true), (534.0, true), (516.0, true), (515.0, false), (384.0, true), (276.0, true), (275.0, false), (274.0, false), (200.0, true), (156.0, true), (155.0, false)] {
            let boxes = drawn(window, cx, width, 760.0);
            let shell = at(&boxes, "chat-start-tile-terminal");
            let want = if wide { 124.0 } else { 112.0 };
            assert!((shell.2 - want).abs() <= 0.5 && (shell.3 - 36.0).abs() <= 0.5, "a Thread of {width}: the chip of the Terminal is {want} by 36: {shell:?}");
            assert_eq!(boxes.contains_key("chat-start-key"), wide, "a Thread of {width}: the key is in the chip only where the chip has the room: {:?}", start_names(&boxes));
            if wide {
                let key = at(&boxes, "chat-start-key");
                assert!(key.3 <= 14.0, "{width}: the key is one line of a quiet word and not two: {key:?}");
                assert!((key.1 + key.3 / 2.0 - (shell.1 + shell.3 / 2.0)).abs() <= 1.5, "{width}: it is on the line of the name, which is across the middle of the chip: {key:?} {shell:?}");
                assert!(key.0 >= shell.0 + 35.0 && key.0 + key.2 <= shell.0 + shell.2 - 1.5, "{width}: it is at the right of the mark and inside the chip: {key:?} {shell:?}");
            }
            // Every chip stands inside the page, and the row that the Terminal ends is across its middle, the wider chip or not.
            let tiles: Vec<_> = EIGHT.iter().map(|id| at(&boxes, &format!("chat-start-tile-{id}"))).collect();
            assert!(tiles.iter().all(|tile| tile.0 >= -0.5 && tile.0 + tile.2 <= width + 0.5), "{width}: every chip is inside the page: {tiles:?}");
            let row: Vec<_> = tiles.iter().filter(|tile| (tile.1 - shell.1).abs() <= 0.5).collect();
            let (first, last) = (row[0], row[row.len() - 1]);
            assert!(((first.0 + last.0 + last.2) / 2.0 - width / 2.0).abs() <= 1.5, "{width}: the row of the Terminal is across the middle of the page: {row:?}");
        }
    })
    .unwrap();
}

/// The page of a pane at each size, printed as a table (`--ignored --nocapture`): the form, the height the column needs to stand whole (from the page's top to the end of the
/// last thing it draws) and whether the box of a tile leaves the page's box. `width` is the PANE's width (the page is `AROUND` narrower) and `tall` is the page's own height,
/// which is the pane less its head. A table printer and no check: the rule it measures is pinned by `start_page::tests::a_page_too_low_for_the_roomy_form_...` and
/// `whatever_the_size_of_the_pane_what_is_drawn_is_not_cut_...`, and in a window by the tests above.
#[gpui_kit::test]
#[ignore = "prints a table; run by hand with --ignored --nocapture"]
fn the_table_of_the_page_at_each_size_of_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, eight_tiles(), 1024.0, 760.0);
    let mut lines = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        let sizes: Vec<(f32, f32)> = [300.0f32, 410.0, 560.0, 700.0, 1000.0]
            .into_iter()
            .flat_map(|width| [120.0f32, 160.0, 190.0, 240.0, 300.0, 400.0, 640.0].into_iter().map(move |tall| (width, tall)))
            .chain([(1460.0, 273.0), (1460.0, 370.0), (750.0, 150.0), (750.0, 210.0)])
            .collect();
        for (width, tall) in sizes {
            let boxes = drawn(window, cx, width - crate::chat_ui::narrow::AROUND, tall);
            let page = at(&boxes, "chat-start-page");
            let tiles: Vec<_> = EIGHT.iter().map(|id| at(&boxes, &format!("chat-start-tile-{id}"))).collect();
            let hint = boxes.get("chat-start-hint").copied();
            let title = at(&boxes, "chat-start-title");
            let end = tiles.iter().map(|tile| bottom(*tile)).chain(hint.map(bottom)).fold(0.0f32, f32::max);
            let leaving = tiles.iter().filter(|tile| bottom(**tile) > bottom(page) + 0.5 || tile.0 < -0.5 || tile.0 + tile.2 > page.2 + 0.5).count();
            let rows = tiles.iter().map(|tile| tile.1.round() as i32).collect::<std::collections::BTreeSet<_>>().len();
            lines.push(format!(
                "| {width:>4} | {tall:>3} | {} | {rows} | {:>3.0} | {leaving} of 8 | {} | {} |",
                form(&view, cx),
                end - page.1,
                if bottom(title) <= bottom(page) + 0.5 { "stands" } else { "OUT" },
                hint.map_or("none".to_string(), |hint| if bottom(hint) <= bottom(page) + 0.5 { "whole".to_string() } else { "past the foot".to_string() }),
            ));
        }
    })
    .unwrap();
    eprintln!("\n| pane W | page H | form | rows | needs | tiles leaving the page | title | hint |\n|---|---|---|---|---|---|---|---|");
    for line in lines {
        eprintln!("{line}");
    }
}
