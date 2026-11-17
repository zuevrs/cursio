//! The new tab's page (`start_page`, `design32_new_tab_start_page`, `design56_new_tab_modern`) in a window: one column a little above the middle (title, its quiet line, the two
//! chips, the cells, the hint) with the gaps of the spacing scale between its parts, the cells as ONE grid of 136 by 72 in as many to a row as the width holds with the chips at its left
//! edge, the head and the hint the height leaves room for (the head on one line and no hint in a low or a narrow pane), that nothing of the page is cut and a pane too low for even
//! that scrolls the column under a title that stays, how a cell says how its agent stands (the dot, the word, the key), that no ring is drawn on a cell that nobody chose, that it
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
fn the_page_is_one_column_a_little_above_the_middle_with_the_gaps_of_the_scale_and_its_chips_at_the_left_of_the_grid(cx: &mut TestAppContext) {
    let (_guard, _handle, view, boxes) = page_window(cx, the_list(), 1024.0, 760.0);
    let (page, title, quiet) = (at(&boxes, "chat-start-page"), at(&boxes, "chat-start-title"), at(&boxes, "chat-start-quiet"));
    let (chips_folder, chips_where, hint) = (at(&boxes, "chat-new-folder"), at(&boxes, "chat-new-where"), at(&boxes, "chat-start-hint"));
    assert_eq!((page.0, page.1, page.2, page.3), (0.0, 0.0, 1024.0, 760.0), "the page fills the pane");
    let cells = TILES.map(|name| at(&boxes, name));
    // The order of the column, top to bottom: the title, its quiet line, the row of chips, the cells, the hint, and the gaps between them are rungs of the scale: 8, 24, 16 and 24.
    assert!(chips_folder.1 == chips_where.1 && bottom(cells[0]) <= hint.1, "the chips in one row, the cells over the hint: {chips_folder:?} {chips_where:?} {cells:?} {hint:?}");
    for (what, got, want) in [
        ("under the title", quiet.1 - bottom(title), 8.0),
        ("from the quiet line to the chips", chips_folder.1 - bottom(quiet), 24.0),
        ("from the chips to the cells", cells[0].1 - bottom(chips_folder), 16.0),
        ("from the cells to the hint", hint.1 - bottom(cells[0]), 24.0),
    ] {
        assert!((got - want).abs() <= 0.5, "the gap {what} is {want}, not {got}");
    }
    // The type's boxes: a title of 28 over a line of 16, chips of 28, and one line of the hint as high as its key caps (18).
    assert!((title.3 - 28.0).abs() <= 0.5 && (quiet.3 - 16.0).abs() <= 0.5 && (hint.3 - 18.0).abs() <= 0.5, "the lines of the head and of the hint: {title:?} {quiet:?} {hint:?}");
    assert!((chips_folder.3 - 28.0).abs() <= 0.5 && (chips_where.3 - 28.0).abs() <= 0.5, "chips are 28 high: {chips_folder:?} {chips_where:?}");
    // One column, centred: the title, its line and the hint are across the middle of the pane, and the cells are ONE grid: four of 136 by 72 with 12 points between them.
    for (name, one) in [("title", title), ("quiet line", quiet), ("hint", hint)] {
        assert!((middle(one) - 512.0).abs() <= 1.5, "{name} is across the middle: {one:?}");
    }
    let row = (cells[0].0, cells[3].0 + cells[3].2);
    assert!(((row.0 + row.1) / 2.0 - 512.0).abs() <= 1.5, "the grid is across the middle: {cells:?}");
    assert!(cells.iter().all(|cell| (cell.2 - 136.0).abs() <= 0.5 && (cell.3 - 72.0).abs() <= 0.5), "each cell is 136 by 72, the Terminal's too: {cells:?}");
    assert!(cells.windows(2).all(|pair| (pair[1].0 - (pair[0].0 + pair[0].2) - 12.0).abs() <= 0.5 && (pair[1].1 - pair[0].1).abs() <= 0.5), "one row, in order, 12 points apart: {cells:?}");
    assert!((row.1 - row.0 - 580.0).abs() <= 0.5, "four cells and three gaps are 580 wide: {cells:?}");
    // The chips stand at the grid's left edge, 8 points apart, and are not centred on their own.
    assert!((chips_folder.0 - cells[0].0).abs() <= 0.5, "the first chip starts where the grid does: {chips_folder:?} {cells:?}");
    assert!((chips_where.0 - (chips_folder.0 + chips_folder.2) - 8.0).abs() <= 0.5, "8 points between the two chips: {chips_folder:?} {chips_where:?}");
    // A little above the middle of the pane: its middle is over the pane's, by a few points and not by many.
    let column_middle = (title.1 + bottom(hint)) / 2.0;
    assert!(column_middle < 380.0 && 380.0 - column_middle <= 40.0, "the column's middle {column_middle} is a little over the pane's 380");
    assert!(row.1 - row.0 <= 640.0, "the column is 640 wide at most");
    // The one thing a Thread has none of here: no field, no chips of a field. (His word of 2026-11-17, A949h: the creature is out of every room, so its name is no longer asked for here;
    // `no_corner_creature.rs` pins that it is not drawn.)
    for name in ["chat-field", "chat-input", "chat-send", "chat-state-room", "chat-new-agent"] {
        assert!(!boxes.contains_key(name) && !names_of(&boxes).iter().any(|drawn| drawn.starts_with(name)), "{name} is not on a page: {:?}", names_of(&boxes));
    }
    assert_eq!(cx.update(|cx| report(&view, cx)).as_deref(), Some("chips 4 hint | claude-code lit ring | codex | opencode dim | terminal"), "a script reads the form, the lit tile and the ring");
}

#[gpui_kit::test]
fn seven_cells_stand_four_and_three_on_one_grid_and_the_last_row_starts_under_the_first_column(cx: &mut TestAppContext) {
    let (_guard, _handle, view, boxes) = page_window(cx, a_long_list(), 1024.0, 760.0);
    let ids = ["claude-code", "codex", "opencode", "gemini-cli", "cursor-agent", "omp", "terminal"];
    let tiles: Vec<_> = ids.iter().map(|id| at(&boxes, &format!("chat-start-tile-{id}"))).collect();
    let (first, second) = tiles.split_at(4);
    assert!(first.iter().all(|tile| (tile.1 - first[0].1).abs() <= 0.5), "the first four stand in one row: {first:?}");
    assert!(second.iter().all(|tile| (tile.1 - second[0].1).abs() <= 0.5), "and the last three in the next: {second:?}");
    assert!((second[0].1 - (first[0].1 + 72.0 + 12.0)).abs() <= 0.5, "12 points under the first: {first:?} {second:?}");
    // ONE grid of equal columns: the three of the last row stand under the first three of the first, and the one that is missing leaves its place empty. The first page centred each row on
    // its own, so a row of three was 6 points to the left of the row over it and the grid was ragged.
    for (under, over) in second.iter().zip(first) {
        assert!((under.0 - over.0).abs() <= 0.5 && (under.2 - over.2).abs() <= 0.5, "a cell of the last row is under the one over it: {under:?} {over:?}");
    }
    let centre = |row: &[(f32, f32, f32, f32)]| (row[0].0 + row[row.len() - 1].0 + row[row.len() - 1].2) / 2.0;
    assert!((centre(first) - 512.0).abs() <= 1.5, "the grid itself is centred on the middle of the pane: {first:?}");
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
        // The Thread is `AROUND` (26) narrower than its pane, and the column has 16 points of air at each side. Four cells are ONE row where the line of the column holds them (a Thread
        // of 612, a pane of 638, holds four: 580 of its 580), two and two where it holds two or three (a Thread of 611 down to 316: three would be 432 of a line of 579, and the grid is
        // as even as it can be: 2 and 2 and not 3 and 1), and one under the other under that (a Thread of 315: two need 284). The head of two lines is from a pane of 420 (a Thread
        // of 394), the hint from a pane of 320 (a Thread of 294: its line is about 230 wide) and a pane of 319 has none.
        for (width, want) in [
            (1024.0f32, "chips 4 hint"),
            (612.0, "chips 4 hint"),
            (611.0, "chips 2 hint"),
            (464.0, "chips 2 hint"),
            (394.0, "chips 2 hint"),
            (393.0, "chips 2 line hint"),
            (316.0, "chips 2 line hint"),
            (315.0, "chips 1 line hint"),
            (294.0, "chips 1 line hint"),
            (293.0, "chips 1 line"),
            (274.0, "chips 1 line"),
            (160.0, "chips 1 line"),
        ] {
            let boxes = drawn(window, cx, width, 760.0);
            assert_eq!(form(&view, cx), want, "a Thread of {width} points");
            let tiles = rows(&boxes);
            assert_eq!(tiles.len(), 4, "{width}: every tile is drawn in every form: {:?}", start_names(&boxes));
            assert!(tiles.iter().all(|tile| tile.0 >= -0.5 && tile.0 + tile.2 <= width + 0.5), "{width}: every tile is inside the pane: {tiles:?}");
            // A cell is 136 by 72 at every width, the Terminal's too (its key is in its corner, not beside its name); it gives its width only where the line is narrower than a cell (a
            // Thread of 160 has 128), and its height never.
            let cell_w = 136.0f32.min(width - 32.0);
            assert!(
                tiles.iter().all(|tile| (tile.3 - 72.0).abs() <= 0.5 && (tile.2 - cell_w).abs() <= 0.5),
                "{width}: a cell is {cell_w} by 72 at every width, the Terminal's too: {tiles:?}"
            );
            let per_row: usize = want.split(' ').nth(1).unwrap().parse().unwrap();
            let first_row = tiles.iter().filter(|tile| (tile.1 - tiles[0].1).abs() <= 0.5).count();
            assert_eq!(first_row, per_row, "{width}: {per_row} chips in a row: {tiles:?}");
            assert_eq!(crate::probe::drawn_of("chat-start-hint").is_some(), want.ends_with("hint"), "{width}: the hint is there where the form says it is");
            let (title, folder) = (at(&boxes, "chat-start-title"), at(&boxes, "chat-new-folder"));
            let one_line = ((title.1 + title.3 / 2.0) - (folder.1 + folder.3 / 2.0)).abs() <= 1.5;
            assert_eq!(one_line, want.contains(" line"), "{width}: the title and the chips are on one line where the form says so: {title:?} {folder:?}");
            if !one_line {
                assert!((folder.0 - tiles[0].0).abs() <= 0.5, "{width}: the chips start where the grid does: {folder:?} {tiles:?}");
            }
            // The grid is as wide as its first row says it is, and centred: the cells of every other row stand under the cells of the first.
            let first_row_cells: Vec<_> = tiles.iter().filter(|tile| (tile.1 - tiles[0].1).abs() <= 0.5).collect();
            assert!(tiles.iter().all(|tile| first_row_cells.iter().any(|over| (over.0 - tile.0).abs() <= 0.5)), "{width}: every cell stands under a cell of the first row: {tiles:?}");
        }
    })
    .unwrap();
}

/// How wide the nine names of a new tab's cells are in the system font at the size the page sets them in (13 points, medium), in points: what CoreText says of one line of each
/// (`NSFont.systemFont(ofSize: 13, weight: .medium)`, macOS 15.6, rounded UP to a tenth), in the order of the cells. The page draws no font of its own, so these are the Mac's; the text system of
/// these tests sets every letter 0.6 em wide whatever the letter is (a `Cursor Agent` of 93.6), so a name's real width cannot be measured in them and is told here. `Cursor Agent` is the longest.
const NAMES_AT_13_MEDIUM: [(&str, f32); 9] = [
    ("Claude Code", 79.5),
    ("Codex", 39.5),
    ("omp", 27.4),
    ("pi", 11.4),
    ("OpenCode", 66.0),
    ("dsh", 22.8),
    ("Cursor Agent", 82.1),
    ("Browser", 50.8),
    ("Terminal", 53.1),
];

#[gpui_kit::test]
fn in_a_pane_of_165_points_the_nine_names_stand_whole_in_one_column_and_cursor_agent_keeps_the_cells_own_air_at_its_right(cx: &mut TestAppContext) {
    // His picture of 2026-11-15 22:02: two panes of 165 points, one column of the nine cells of a new tab (seven agents, the Browser and the Terminal), and `Cursor Agent` touching the edge of its tile.
    // A pane of 165 is a Thread of 139 (`AROUND` is 26): the column has 107 points of line (16 of air at each side), so a cell gives 29 of its 136 back and the name has what is left inside the
    // cell's padding of 12 at each side: 83 points.
    let rows = NAMES_AT_13_MEDIUM[..7].iter().enumerate().map(|(at, (name, _))| agent(name, "", at == 0)).collect();
    let list = AgentList { rows, current: "Claude Code".into(), terminal: true, browser: true, ..AgentList::default() };
    let (_guard, handle, view, _) = page_window(cx, list, 1024.0, 1100.0);
    let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx, 165.0 - 26.0, 1100.0)).unwrap();
    assert_eq!(cx.update(|cx| form(&view, cx)), "chips 1 line", "a pane of 165 is one column, with the head on one line and no hint");
    let cells: Vec<_> = NAMES_AT_13_MEDIUM.iter().map(|(name, _)| at(&boxes, &format!("chat-start-tile-{}", name.to_lowercase().replace(' ', "-")))).collect();
    assert!(
        cells.iter().all(|cell| (cell.0 - cells[0].0).abs() <= 0.5 && (cell.2 - 107.0).abs() <= 0.5 && (cell.3 - 72.0).abs() <= 0.5),
        "nine cells of 107 by 72, every one from the same left edge: {cells:?}"
    );
    assert!(cells.windows(2).all(|pair| (pair[1].1 - bottom(pair[0]) - 12.0).abs() <= 0.5), "one under the other, 12 points apart: {cells:?}");
    // A name starts 12 points inside its cell and its box ends 12 points inside the cell's right edge (107 less 24 is 83): a name that is wider than its box is cut with an ellipsis, and one that
    // is not leaves what is left of the box and then the padding between its last letter and the cell's edge, which is at least the padding.
    for ((name, wide), cell) in NAMES_AT_13_MEDIUM.iter().zip(&cells) {
        let air = (cell.0 + cell.2) - (cell.0 + 12.0 + wide);
        assert!(air >= 12.0, "{name} is {wide} points wide in a cell of {}: {air} points of air at its right, where the cell's own padding is 12", cell.2);
    }
}

#[gpui_kit::test]
fn a_page_too_low_for_every_form_scrolls_the_column_under_a_title_that_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, a_long_list(), 1024.0, 760.0);
    // Seven tiles are two rows of cells: the head of two lines and the hint stand whole in a page of 334 points, the head on one line with the two rows in 216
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
fn a_pane_too_low_for_the_roomy_form_has_the_head_on_one_line_and_nothing_of_the_page_is_cut_where_it_can_stand_whole(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, eight_tiles(), 1024.0, 760.0);
    cx.update_window(handle, |_, window, cx| {
        // Eight cells are two rows of four in a wide pane: 318 points with the hint and the head of two lines (334 with the least of air over it), 276 without the hint, 200 with the head on one
        // line. A page that is as high as a form says holds it whole: 800 by 340 (the hint), 800 by 300 (no hint), the lower pane of a split (about 800 by 290: the owner's picture of
        // 2026-11-11, the head on one line) and a narrow pane of 440 by 390 (four rows of two). A lower one keeps the head on one line and no hint, and its column scrolls under the
        // title (`a_page_too_low_for_every_form_scrolls_the_column_under_a_title_that_stays`): 800 by 190, 800 by 140 and 440 by 200 hold 216 points of cells at the least.
        for (width, tall, want, whole) in [
            (800.0f32, 340.0f32, "chips 4 hint", true),
            (800.0, 300.0, "chips 4", true),
            (800.0, 290.0, "chips 4 line", true),
            (500.0, 460.0, "chips 3 hint", true),
            (440.0, 460.0, "chips 2", true),
            (440.0, 390.0, "chips 2 line", true),
            (800.0, 700.0, "chips 4 hint", true),
            (800.0, 190.0, "chips 4 line", false),
            (800.0, 140.0, "chips 4 line", false),
            (440.0, 200.0, "chips 2 line", false),
        ] {
            let boxes = drawn(window, cx, width, tall);
            let page = at(&boxes, "chat-start-page");
            let title = at(&boxes, "chat-start-title");
            let lowest = EIGHT.iter().map(|id| bottom(at(&boxes, &format!("chat-start-tile-{id}")))).fold(0.0f32, f32::max);
            let hint_end = boxes.get("chat-start-hint").map_or(0.0, |hint| bottom(*hint));
            assert_eq!(form(&view, cx), want, "eight tiles in a page of {width} by {tall}");
            assert!(title.1 >= 0.0 && bottom(title) <= bottom(page), "{width} by {tall}: the title is in the page: {title:?}");
            if whole {
                assert!(
                    lowest <= bottom(page) + 0.5 && hint_end <= bottom(page) + 0.5,
                    "{width} by {tall}: the lowest tile ends at {lowest} and the hint at {hint_end} in a page that ends at {}",
                    bottom(page)
                );
            } else {
                assert!(lowest > bottom(page), "{width} by {tall}: no form stands whole, so the column is taller than the page and scrolls: {lowest} in a page that ends at {}", bottom(page));
            }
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
    // Tab walks the page in the order it is drawn in. Mended to the new fact (build321_new_tab_pickers_work, his A931d): the two chips are buttons now (the folder's and the
    // Computer's), so they are stops of the Tab key, and they stand over the tiles, so they come first.
    page_has_the_keyboard(cx, handle, &view);
    let mut stops = Vec::new();
    for _ in 0..TILES.len() + 2 {
        cx.simulate_keystrokes(handle, "tab");
        let at = cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap();
        stops.push(at.unwrap_or_default());
    }
    let mut want = vec!["chat-new-folder", "chat-new-where"];
    want.extend(TILES);
    assert_eq!(stops, want, "Tab goes from chip to chip and then from tile to tile, in the order of the page");
}

#[gpui_kit::test]
fn the_hint_is_one_line_of_key_caps_and_words_where_the_pane_holds_it_and_is_left_out_where_it_would_be_cut(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _) = page_window(cx, the_list(), 1024.0, 760.0);
    cx.update_window(handle, |_, window, cx| {
        let wide = drawn(window, cx, 1024.0, 760.0);
        let hint = at(&wide, "chat-start-hint");
        assert!((hint.3 - 18.0).abs() <= 0.5, "one line, as high as a key cap: {hint:?}");
        // The line is about 230 points and a pane of 320 (a Thread of 294) has 262 of line under the air of its column: it stands whole, inside the page.
        let narrow = drawn(window, cx, 294.0, 760.0);
        let hint = at(&narrow, "chat-start-hint");
        assert!(hint.0 >= -0.5 && hint.0 + hint.2 <= 294.0 + 0.5 && (hint.3 - 18.0).abs() <= 0.5, "{hint:?}");
        // A pane of 319 points (a Thread of 293) has no hint at all: a line that would be cut in half is left out.
        assert!(!drawn(window, cx, 293.0, 760.0).contains_key("chat-start-hint"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_terminals_key_stands_at_the_corner_of_its_cell_at_every_width_and_the_browser_and_the_shell_have_no_dot(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _) = page_window(cx, AgentList { browser: true, ..the_list() }, 1024.0, 760.0);
    cx.update_window(handle, |_, window, cx| {
        for width in [1024.0f32, 612.0, 394.0, 316.0, 200.0, 160.0] {
            let boxes = drawn(window, cx, width, 760.0);
            let (shell, key) = (at(&boxes, "chat-start-tile-terminal"), at(&boxes, "chat-start-key"));
            // The Terminal's cell is as big as the others and its key is one quiet line at the top right, 12 points from the right edge and on the line of the mark (12 from the top, 28 high).
            let cell_w = 136.0f32.min(width - 32.0);
            assert!((shell.2 - cell_w).abs() <= 0.5 && (shell.3 - 72.0).abs() <= 0.5, "{width}: the Terminal's cell is {cell_w} by 72: {shell:?}");
            assert!(key.3 <= 14.5, "{width}: the key is one line of a quiet word and not two: {key:?}");
            assert!((shell.0 + shell.2 - 12.0 - (key.0 + key.2)).abs() <= 0.5, "{width}: it ends 12 points inside the cell's right edge: {key:?} {shell:?}");
            assert!((key.1 + key.3 / 2.0 - (shell.1 + 12.0 + 14.0)).abs() <= 1.5, "{width}: it is on the line of the mark: {key:?} {shell:?}");
            assert!(key.0 >= shell.0 + 12.0 + 28.0 - 0.5, "{width}: it is at the right of the mark: {key:?} {shell:?}");
            // A dot says that an AGENT is ready: the Terminal has its key where the dot would be and the Browser nothing, and neither says a word.
            for gone in ["chat-start-dot-terminal", "chat-start-word-terminal", "chat-start-dot-browser", "chat-start-word-browser"] {
                assert!(!boxes.contains_key(gone), "{width}: {gone} is not drawn: {:?}", start_names(&boxes));
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_ready_agent_has_the_green_dot_and_one_that_waits_for_a_sign_in_says_so_in_its_corner_and_has_no_dot(cx: &mut TestAppContext) {
    // The page asks the window for its list at every frame, and the window's answer is a cell that this test changes (a page keeps the source it was made with, so the source is told first).
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let told = Rc::new(RefCell::new(Some(the_list())));
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            let window_says = told.clone();
            view.update(cx, |view, _| view.set_start_source(Rc::new(move |_: &gpui_kit::App| window_says.borrow().clone())));
            assert!(page_on(&view, window, cx), "the Thread is the page");
            drawn(window, cx, 1024.0, 760.0)
        })
        .unwrap();
    // Claude Code and Codex are ready: the dot is 6 by 6 at the top right of the cell, 12 points from its edge and on the line of the mark, and they say no word.
    for id in ["claude-code", "codex"] {
        let (cell, dot) = (at(&boxes, &format!("chat-start-tile-{id}")), at(&boxes, &format!("chat-start-dot-{id}")));
        assert!((dot.2 - 6.0).abs() <= 0.5 && (dot.3 - 6.0).abs() <= 0.5, "{id}: the dot is 6 by 6: {dot:?}");
        assert!((cell.0 + cell.2 - 12.0 - (dot.0 + dot.2)).abs() <= 0.5, "{id}: it ends 12 points inside the cell's right edge: {dot:?} {cell:?}");
        assert!((dot.1 + dot.3 / 2.0 - (cell.1 + 12.0 + 14.0)).abs() <= 1.5, "{id}: it is on the line of the mark: {dot:?} {cell:?}");
        assert!(!boxes.contains_key(&format!("chat-start-word-{id}")), "{id}: a ready agent says no word: {:?}", start_names(&boxes));
    }
    // OpenCode waits for a sign-in: the word stands where the dot would, and there is no dot, so that a dot always means ready.
    let (cell, word) = (at(&boxes, "chat-start-tile-opencode"), at(&boxes, "chat-start-word-opencode"));
    assert!(!boxes.contains_key("chat-start-dot-opencode"), "an agent that waits for a sign-in has no green dot: {:?}", start_names(&boxes));
    assert!((cell.0 + cell.2 - 12.0 - (word.0 + word.2)).abs() <= 0.5, "the word ends 12 points inside the cell's right edge: {word:?} {cell:?}");
    assert!(word.3 <= 14.5 && (word.1 + word.3 / 2.0 - (cell.1 + 12.0 + 14.0)).abs() <= 1.5, "one quiet line, on the line of the mark: {word:?} {cell:?}");
    // The list changes under the page (the sign-in is done): the dot is there and the word is gone, in the next frame.
    cx.update_window(handle, |_, window, cx| {
        *told.borrow_mut() = Some(AgentList { rows: vec![agent("Claude Code", "", true), agent("Codex", "", false), agent("OpenCode", "", false)], ..the_list() });
        let after = drawn(window, cx, 1024.0, 760.0);
        assert!(after.contains_key("chat-start-dot-opencode") && !after.contains_key("chat-start-word-opencode"), "signed in: the dot and no word: {:?}", start_names(&after));
    })
    .unwrap();
}

#[gpui_kit::test]
fn no_ring_is_drawn_on_a_cell_that_nobody_chose_and_the_ring_follows_the_keys_and_goes_with_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = page_window(cx, the_list(), 900.0, 700.0);
    let drawn_ring = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.read(cx).page_ring(window, cx)).unwrap();
    // The page has opened with the keyboard on it and no key pressed: the lit cell is lit and Return would start it (the report says `ring` of it), but nothing is ringed: a ring on a
    // cell that nobody chose was 5.4 : 1 against the pane and the loudest thing on the page.
    page_has_the_keyboard(cx, handle, &view);
    assert_eq!(cx.update(|cx| report(&view, cx)).as_deref(), Some("chips 4 hint | claude-code lit ring | codex | opencode dim | terminal"), "Return starts the lit cell");
    assert_eq!(drawn_ring(cx), None, "and no ring is drawn on it");
    // An arrow chooses: the ring is on the cell the key moved it to, and follows the keys.
    cx.simulate_keystrokes(handle, "right");
    assert_eq!(drawn_ring(cx).as_deref(), Some("codex"), "the ring is on the cell that the arrow chose");
    cx.simulate_keystrokes(handle, "left left");
    assert_eq!(drawn_ring(cx).as_deref(), Some("terminal"), "and the keys go round: left from the first is the last");
    // The keyboard goes elsewhere (the Thread is not the pane that has it): the cell is still the one Return would start, once the keyboard is back, and no ring is drawn meanwhile.
    cx.update_window(handle, |_, window, cx| {
        let nowhere = cx.focus_handle();
        window.focus(&nowhere, cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(drawn_ring(cx), None, "a page that has no keyboard has no ring");
    // The keyboard is back on the page: the ring is where the keys left it.
    page_has_the_keyboard(cx, handle, &view);
    assert_eq!(drawn_ring(cx).as_deref(), Some("terminal"), "the keys left it on the Terminal");
    // A press on a cell is a choice and takes the page's ring away with the page's choice; a page that is told its choice again has none until a key is pressed.
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-start-tile-codex")).unwrap();
    cx.run_until_parked();
    assert_eq!(drawn_ring(cx), None, "a press is the pointer's and rings nothing");
}
