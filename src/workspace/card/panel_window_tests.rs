//! The panel at the right as the window draws it (design65, his A949j 2026-11-17: «весь правый сайдбар тоже просто ужасный по дизайну»): the head is ONE row of 36 points with two
//! plain words and no line round the pair, the tools stand at its right and the foot is gone. The test platform draws no picture, so what is read here is the layout the window
//! decided and the boxes its frame names (`probe`); the numbers are the table's (`panel_table_tests.rs`).

use super::*;
use crate::config::InterfaceStyle;
use super::ship_view::message_well;
use crate::workspace::files_view::{search_well, DOCK_HEAD};
use crate::workspace::glass_edges_window_tests::{open_scene, resize, LOOKS, SCENES};
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The window the scenes are read in, wide enough for the panel at any width the tests give it.
const SIZE: (f32, f32) = (1180.0, 760.0);

/// How close two edges are to be called one: half a point.
const SAME: f32 = 0.5;

/// A project on the disk, as small as one is: two folders and two files, so that the tree has rows to draw. The folder is the test's own and goes with it.
pub(super) struct Project(pub(super) PathBuf);

impl Project {
    pub(super) fn make(name: &str) -> Project {
        let root = std::env::temp_dir().join(format!("cursio-panel-window-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["src", "docs"] {
            std::fs::create_dir_all(root.join(dir)).expect("the folder is made");
        }
        for file in ["README.md", "Cargo.toml"] {
            std::fs::write(root.join(file), "x\n").expect("the file is written");
        }
        // A clone on `main`, as far as the window reads one (`disk::branch_of` reads the HEAD file): the window asks the folder for its branch as it settles and takes the one that
        // `set_branch` gave it away if the folder says none. The listing never shows `.git`.
        std::fs::create_dir_all(root.join(".git")).expect("the folder is made");
        std::fs::write(root.join(".git").join("HEAD"), "ref: refs/heads/main\n").expect("HEAD is written");
        Project(root)
    }

    /// A folder with nothing in it.
    fn empty(name: &str) -> Project {
        let root = std::env::temp_dir().join(format!("cursio-panel-window-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("the folder is made");
        Project(root)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The panel at the right open on the Files, `width` points wide (it is never under its least, `PANEL_LEAST`, and is taken as the width of a layout from before the share: the first frame makes it
/// a share of the room), over `project`, in a look: the window is settled and the tree has been made into rows.
pub(super) fn files_window(
    cx: &mut TestAppContext,
    style: InterfaceStyle,
    light: bool,
    width: f32,
    project: &Project,
) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let scene = *SCENES.iter().find(|scene| scene.name == "one pane, Files dock at right").expect("the scene is in the table");
    let (guard, handle, view) = open_scene(cx, scene, style, light, SIZE);
    view.update(cx, |ws, cx| {
        let mut tree = files::Tree::new(project.0.clone());
        tree.set_branch(Some("main".to_string()));
        ws.files.tree = Some(tree);
        ws.files.card.view = View::Files;
        ws.files.width = Some(files_panel::Made::Points(width));
        ws.sync_files_list(cx);
    });
    resize(cx, handle, SIZE);
    (guard, handle, view)
}

/// Where the panel stands in the window, as the layout decided it.
fn dock_of(cx: &mut TestAppContext, view: &Entity<Workspace>) -> crate::layout::Rect {
    view.read_with(cx, |ws, _| ws.card_room(SIZE).files).expect("the panel at the right is open")
}

/// Whether the look can be read here: the Glass is a Mac's.
fn readable(style: InterfaceStyle) -> bool {
    style != InterfaceStyle::Glass || crate::theme::glass_supported()
}

/// Every control of the head stands in its row of the card, and the room that the head keeps for the switch holds the two words in every look (the Glass's face sets them wider than the
/// Classic's does). What made something new stood in a foot once and in the head after it; it is a line of the `...` now (`panel_menu.rs`), so the head has no control of that kind. Deleted
/// with the head of three tools (his A1089a, rule 8, pins of LOOK): the row of 36 as a number, the tools' boxes of 24 side by side and in their order, and the words of the switch as two
/// plain ones with no track.
#[gpui_kit::test]
fn every_control_of_the_head_stands_in_its_row_and_the_room_kept_for_the_switch_holds_its_words_in_every_look(cx: &mut TestAppContext) {
    let project = Project::make("head");
    let mut widths = Vec::new();
    for (name, style) in LOOKS {
        if !readable(style) {
            continue;
        }
        let (_guard, handle, view) = files_window(cx, style, false, 400.0, &project);
        let seen = spots(cx, handle, "");
        let dock = dock_of(cx, &view);
        let head = [dock.y, dock.y + DOCK_HEAD];
        let (switch, files, changes) = (seen["card-switch"], seen["card-files"], seen["card-changes"]);
        assert!((switch[0] - files[0]).abs() <= SAME, "{name}: the switch begins where Files does: {switch:?} {files:?}");
        assert!((switch[0] + switch[2] - (changes[0] + changes[2])).abs() <= SAME, "{name}: it ends where Changes does: {switch:?} {changes:?}");
        widths.push((name, switch[2]));
        // One row: every control of the head is inside it.
        for control in ["card-files", "card-changes", "files-search", "files-more"] {
            let spot = seen.get(control).copied().unwrap_or_else(|| panic!("{name}: {control} is in the head: {:?}", seen.keys().collect::<Vec<_>>()));
            assert!(spot[1] >= head[0] - SAME && spot[1] + spot[3] <= head[1] + SAME, "{name}: {control} is in the head's row: {spot:?} of {head:?}");
        }
        // The tools are at the right of the switch, and what makes something new is not in the head any longer.
        for tool in ["files-search", "files-more"] {
            assert!(seen[tool][0] >= switch[0] + switch[2] - SAME, "{name}: {tool} is at the right of the switch: {:?} {switch:?}", seen[tool]);
        }
        for control in ["files-new-file", "files-new-folder"] {
            assert!(!seen.contains_key(control), "{name}: {control} is a line of the `...` and has no button in the head");
        }
        cx.update_window(handle, |_, window, _| window.remove_window()).ok();
    }
    // The room the head keeps for the two words (`HEAD_SWITCH`) is the widest that any look sets them: the Glass's face sets them wider than the Classic's does.
    for (name, width) in &widths {
        assert!(*width <= HEAD_SWITCH + SAME, "the room the head keeps for the switch is enough in every look: {widths:?} of {HEAD_SWITCH} ({name} goes over)");
    }
}

/// The head gives way in the order the table says, at any width of the panel and under the bar's buttons where they lie over it: what is drawn of it has no two controls over one
/// another, all of it is inside the card, and the tools that are drawn are the number that `card::head_tools` says there is room for.
#[gpui_kit::test]
fn the_head_keeps_every_control_apart_and_inside_its_card_at_every_width_and_gives_the_tools_the_room_that_is_left(cx: &mut TestAppContext) {
    let project = Project::make("widths");
    const HEAD: [&str; 11] = ["card-files", "card-changes", "files-search", "files-collapse", "files-fill", "files-more", "files-close", "palette", "bar-board", "files", "bar-more"];
    let mut drawn_tools = std::collections::BTreeSet::new();
    for (name, style) in LOOKS {
        if !readable(style) {
            continue;
        }
        for width in [PANEL_LEAST, 340.0, 400.0, 520.0] {
            let (_guard, handle, view) = files_window(cx, style, false, width, &project);
            let seen = spots(cx, handle, "");
            let (dock, under) = view.read_with(cx, |ws, _| {
                let dock = ws.card_room(SIZE).files.expect("the panel is open");
                (dock, ws.dock_under_the_group(dock))
            });
            let look = format!("{name}, {width} points wide (the bar's buttons take {under} of the head)");
            let drawn: Vec<(&str, [f32; 4])> = HEAD.iter().filter_map(|control| seen.get(*control).map(|spot| (*control, *spot))).collect();
            for (ix, (a_name, a)) in drawn.iter().enumerate() {
                for (b_name, b) in &drawn[ix + 1..] {
                    let apart = a[0] + a[2] <= b[0] + SAME || b[0] + b[2] <= a[0] + SAME || a[1] + a[3] <= b[1] + SAME || b[1] + b[3] <= a[1] + SAME;
                    assert!(apart, "{look}: {a_name} {a:?} lies over {b_name} {b:?}");
                }
                if !["palette", "bar-board", "files", "bar-more"].contains(a_name) {
                    assert!(a[0] >= dock.x - SAME && a[0] + a[2] <= dock.right() + SAME, "{look}: {a_name} {a:?} is inside the card {dock:?}");
                }
            }
            let tools = ["files-search", "files-more", "files-collapse", "files-fill"].iter().filter(|tool| seen.contains_key(**tool)).count();
            let close = seen.contains_key("files-close");
            assert_eq!(tools, head_tools(dock.w - under, 0.0, HEAD_TOOLS, close), "{look}: the tools drawn are those there is room for");
            // They go last first (the one that fills the window, then the one that shuts the folders, then the `...`), and the find tool is the one that stays. Mended to the new fact: the head has a
            // fourth tool, the one that fills the window, and it is the first to go. This project has no changes and no pull request, so the count and the chip that it would keep the room of are not there.
            for (ix, tool) in ["files-search", "files-more", "files-collapse", "files-fill"].iter().enumerate() {
                assert_eq!(seen.contains_key(*tool), ix < tools, "{look}: {tool} is drawn when {tools} of the tools are");
            }
            drawn_tools.insert(tools);
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
    }
    assert!(drawn_tools.contains(&HEAD_TOOLS), "the panel as it begins has room for all of its tools: {drawn_tools:?}");
}

/// The find icon opens the field in the row under the head, and the field is that row only while it has the keyboard or holds words: left empty, it folds into the icon again. Every
/// way that opened the search (`find_file`: the key, the palette's line, the icon) opens the same row.
#[gpui_kit::test]
fn the_find_icon_opens_the_field_as_the_row_under_the_head_and_the_row_folds_when_it_is_left_empty(cx: &mut TestAppContext) {
    let project = Project::make("find");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 280.0, &project);
    let dock = dock_of(cx, &view);
    let seen = spots(cx, handle, "files-");
    assert!(seen.contains_key("files-search") && !seen.contains_key("files-search-field"), "folded into the icon at rest: {:?}", seen.keys().collect::<Vec<_>>());
    // The icon opens it, with the keyboard in it.
    click(cx, handle, "files-", "files-search");
    let seen = spots(cx, handle, "files-");
    let row = seen.get("files-search-field").copied().unwrap_or_else(|| panic!("the field is the row under the head: {:?}", seen.keys().collect::<Vec<_>>()));
    assert!(row[1] >= dock.y + DOCK_HEAD - SAME, "the row is under the head: {row:?} in {dock:?}");
    assert!((row[3] - crate::controls::CONTROL).abs() <= SAME, "and as tall as a field: {row:?}");
    assert!(view.read_with(cx, |ws, cx| ws.files.search.as_ref().is_some_and(|field| field.read(cx).text().is_empty())), "nothing is typed in it");
    // The keyboard goes back to the pane with nothing typed: the row folds into the icon.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.end_search(window, cx))).unwrap();
    let seen = spots(cx, handle, "files-");
    assert!(!seen.contains_key("files-search-field") && seen.contains_key("files-search"), "folded again: {:?}", seen.keys().collect::<Vec<_>>());
    // The other way in, as the key and the palette take it, opens the same row.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.find_file(window, cx))).unwrap();
    assert!(spots(cx, handle, "files-").contains_key("files-search-field"), "the key opens the row the icon opens");
    cx.update_window(handle, |_, window, _| window.remove_window()).ok();
}

/// MENDED to the new fact (his A1284a, 2026-12-06: every field is one pocket, and a line at rest is part of it; the old pin said that the well has no shadow of any kind at rest): the well of the
/// field is the pocket that `controls::field_well` is, in both states, with the lit border only while the keyboard is in it.
#[test]
fn the_well_of_the_field_is_the_pocket_of_every_field_and_lit_only_while_the_keyboard_is_in_it() {
    use gpui_kit::Styled as _;
    let theme = crate::theme::Theme::new(crate::theme::Appearance::Dark);
    for (focused, state) in [(false, crate::controls::FieldState::Rest), (true, crate::controls::FieldState::Focused)] {
        let (mut well, mut field) = (search_well(&theme, focused), crate::controls::field_well(&theme, state));
        assert_eq!(well.style().box_shadow, field.style().box_shadow, "the line of every field (focused: {focused})");
        assert_eq!(well.style().background, field.style().background, "and its fill (focused: {focused})");
    }
    assert_ne!(search_well(&theme, false).style().box_shadow, search_well(&theme, true).style().box_shadow, "the keyboard lights the line");
}

/// The foot is laid in the tones of the head: the well of a commit's message is the well of the find field, the pocket of every field at rest and its lit border with the keyboard in it.
/// (It had no line at rest; MENDED with the test above, his A1284a.)
#[test]
fn the_well_of_the_commit_message_is_the_well_of_the_find_field_at_rest_and_with_the_keyboard() {
    use gpui_kit::Styled as _;
    let theme = crate::theme::Theme::new(crate::theme::Appearance::Dark);
    for focused in [false, true] {
        let (mut message, mut find) = (message_well(theme, focused), search_well(&theme, focused));
        assert_eq!(message.style().box_shadow, find.style().box_shadow, "the one line, the field's own (focused: {focused})");
        assert_eq!(message.style().background, find.style().background, "and the one fill (focused: {focused})");
    }
}

// ---- the tree (design65 item 3) ----------------------------------------------------------------------------------------------------------------------

/// What a script is told of the Files view of the panel (`card_describe`): the line of the root row and, for a folder with nothing in it, its state.
fn told(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    view.read_with(cx, |ws, cx| {
        let mut out = String::new();
        ws.card_describe(View::Files, &mut out, cx);
        out
    })
}

/// The tree has a root row: the folder and, faint after it, its branch, one row tall like every row, the first thing under the head. It folds the whole tree into itself (no row is drawn
/// under it, and a script is told so) and opens it again; the rows under it are one row tall each and begin where it begins.
#[gpui_kit::test]
fn the_tree_has_a_root_row_that_says_the_folder_and_folds_the_tree_and_every_row_is_one_row_tall(cx: &mut TestAppContext) {
    let project = Project::make("root");
    let row_height = crate::scale::row_height(crate::scale::Row::File);
    let folder = crate::projects::name_of(&project.0);
    for (name, style) in LOOKS {
        if !readable(style) {
            continue;
        }
        let (_guard, handle, view) = files_window(cx, style, false, 280.0, &project);
        let seen = spots(cx, handle, "");
        let dock = dock_of(cx, &view);
        let root = seen.get("files-root").copied().unwrap_or_else(|| panic!("{name}: the root row is drawn: {:?}", seen.keys().collect::<Vec<_>>()));
        assert!((root[3] - row_height).abs() <= SAME, "{name}: the root row is one row tall: {root:?} of {row_height}");
        assert!(root[1] >= dock.y + DOCK_HEAD - SAME && root[1] <= dock.y + DOCK_HEAD + 12.0, "{name}: it is the first thing under the head: {root:?} in {dock:?}");
        // It says the folder and the branch, and that the tree is open.
        let said = told(cx, &view);
        assert!(said.contains(&format!("files root: {folder} main (open)\n")), "{name}: the root row says the folder, the branch and that it is open: {said}");
        // The rows: the two folders and the two files, each one row tall and under the root row, from where the root row begins.
        let mut off = Vec::new();
        for file in ["file-src", "file-docs", "file-readme-md", "file-cargo-toml"] {
            let Some(row) = seen.get(file).copied() else {
                off.push(format!("{file} is not a row"));
                continue;
            };
            if (row[3] - row_height).abs() > SAME {
                off.push(format!("{file} is not one row tall: {row:?} of {row_height}"));
            }
            if row[1] < root[1] + root[3] - SAME {
                off.push(format!("{file} is not under the root row: {row:?}"));
            }
            if (row[0] - root[0]).abs() > 1.0 {
                off.push(format!("{file} does not begin where the root row does: {row:?}"));
            }
        }
        assert!(off.is_empty(), "{name}: {off:#?} (the root row is {root:?}; every box: {seen:?})");
        // A click on the root row folds the tree into it: no row is left under it, and a script is told so. A second click opens the tree again.
        click(cx, handle, "files-", "files-root");
        let folded = spots(cx, handle, "");
        assert!(folded.contains_key("files-root"), "{name}: the root row stays where the tree is folded: {:?}", folded.keys().collect::<Vec<_>>());
        assert!(!folded.keys().any(|key| key.starts_with("file-")), "{name}: no row of the tree is drawn where it is folded: {:?}", folded.keys().collect::<Vec<_>>());
        assert!(told(cx, &view).contains(&format!("files root: {folder} main (folded)\n")), "{name}: a script is told that the tree is folded");
        click(cx, handle, "files-", "files-root");
        let opened = spots(cx, handle, "");
        assert!(opened.contains_key("file-src") && opened.contains_key("file-cargo-toml"), "{name}: the rows are back: {:?}", opened.keys().collect::<Vec<_>>());
        assert!(told(cx, &view).contains(&format!("files root: {folder} main (open)\n")), "{name}: and the root row says it is open");
        cx.update_window(handle, |_, window, _| window.remove_window()).ok();
    }
}

/// A key that is held repeats, and a repeat is nobody's second press (`is_held`): every stop of the panels does what its press does when Enter or Space reaches it (`stop_keys`), and the
/// root row folded the tree and opened it again at every repeat, as a button that reverts a hunk would have gone on to revert the next.
#[gpui_kit::test]
fn an_enter_that_is_held_on_a_stop_of_the_panel_presses_it_once_and_not_at_every_repeat(cx: &mut TestAppContext) {
    let project = Project::make("held");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 280.0, &project);
    spots(cx, handle, "");
    let folder = crate::projects::name_of(&project.0);
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        let stop = view.read(cx).card_stop_handle("files-root", cx);
        window.focus(&stop, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let enter = |cx: &mut TestAppContext, is_held: bool| {
        cx.update_window(handle, |_, window, cx| {
            let keystroke = crate::testkit::keys::parse("enter").expect("a keystroke");
            window.dispatch_event(gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent { keystroke, is_held, prefer_character_input: false }), cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    enter(cx, false);
    assert!(told(cx, &view).contains(&format!("files root: {folder} main (folded)\n")), "the press folded the tree: {}", told(cx, &view));
    // Five repeats come behind the press: six turns of a fold are the fold it began with, so a repeat that acts leaves the tree open.
    for _ in 0..5 {
        enter(cx, true);
    }
    assert!(told(cx, &view).contains(&format!("files root: {folder} main (folded)\n")), "a repeat is nobody's second press: {}", told(cx, &view));
}

// ---- the empty and the short, and the rim (design65 item 4) -------------------------------------------------------------------------------------------

/// What of the window is drawn inside `dock` from `below` down, by name: the rest of a panel that is meant to be blank. The line along the panel's edge that the keyboard moves it by is
/// no part of what it holds.
fn drawn_under(seen: &std::collections::BTreeMap<String, [f32; 4]>, dock: &crate::layout::Rect, below: f32) -> Vec<String> {
    seen.iter()
        .filter(|(key, spot)| {
            spot[1] >= below - SAME
                && spot[1] < dock.y + dock.h
                && spot[0] >= dock.x - SAME
                && spot[0] + spot[2] <= dock.x + dock.w + SAME
                && !key.contains("edge")
        })
        .map(|(key, _)| key.clone())
        .collect()
}

/// The line round a panel is the design's one rim (`design::edge`: one point inside the box, no border), the same for both panels and in both looks, wherever a card has a line at all
/// (`card_has_outline`: the Glass in Light has none).
#[gpui_kit::test]
fn both_panels_have_the_one_rim_of_the_design_where_a_card_has_a_line(cx: &mut TestAppContext) {
    use gpui_kit::Styled as _;
    let project = Project::make("rim");
    for (name, style) in LOOKS {
        if !readable(style) {
            continue;
        }
        for light in [false, true] {
            let (_guard, handle, view) = files_window(cx, style, light, 280.0, &project);
            let dock = dock_of(cx, &view);
            for id in ["files", "sessions"] {
                let (shadows, outlined, theme) = view.read_with(cx, |ws, _| {
                    let mut card = ws.dock_card(id, dock);
                    (card.style().box_shadow.clone().unwrap_or_default(), ws.card_has_outline(), ws.theme)
                });
                let ring = crate::design::edge_ring(crate::design::edge(&theme, crate::design::Tone::Panel));
                let look = format!("{name} {}", if light { "light" } else { "dark" });
                assert_eq!(shadows.contains(&ring), outlined, "{look}: {id} has the design's rim exactly where a card has a line: {shadows:?} against {ring:?}");
            }
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
    }
}

/// Floating Files sits over panes rather than desktop glass, so it must stay opaque on every look instead of letting panes bleed through.
#[gpui_kit::test]
fn floating_files_sheet_uses_opaque_sheet_surface_on_glass_and_classic(cx: &mut TestAppContext) {
    use gpui_kit::{Fill, Styled as _};
    let project = Project::make("float-opaque");
    for (name, style) in LOOKS {
        if !readable(style) {
            continue;
        }
        for light in [false, true] {
            let (_guard, handle, view) = files_window(cx, style, light, 280.0, &project);
            let dock = dock_of(cx, &view);
            let (bg, shadows, theme) = view.update(cx, |ws, _| {
                ws.files.fills = true;
                let mut card = ws.dock_card("files", dock);
                (card.style().background.clone(), card.style().box_shadow.clone().unwrap_or_default(), ws.theme)
            });
            let solid = crate::design::fill(&theme, crate::design::Tone::Floating);
            let look = format!("{name} {}", if light { "light" } else { "dark" });
            assert!((solid.a - 1.0).abs() < f32::EPSILON, "{look}: floating tone is solid");
            assert_eq!(bg, Some(Fill::from(solid)), "{look}: floating Files uses the opaque floating surface");
            let ring = crate::design::edge_ring(crate::design::edge(&theme, crate::design::Tone::Floating));
            assert!(shadows.contains(&ring), "{look}: floating Files keeps the floating rim");
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
    }
}

/// A folder with nothing in it says `Nothing here yet` in one faint line under the root row, with the one quiet action `New file`; the rest of the panel is blank (no picture, no box, no
/// second sentence). The action makes a file: it opens the line a name is typed in.
#[gpui_kit::test]
fn an_empty_folder_says_nothing_here_yet_under_the_root_row_with_one_quiet_action(cx: &mut TestAppContext) {
    let empty = Project::empty("empty");
    for (name, style) in LOOKS {
        if !readable(style) {
            continue;
        }
        let (_guard, handle, view) = files_window(cx, style, false, 280.0, &empty);
        let seen = spots(cx, handle, "");
        let dock = dock_of(cx, &view);
        let at = |key: &str| seen.get(key).copied().unwrap_or_else(|| panic!("{name}: {key} is drawn: {:?}", seen.keys().collect::<Vec<_>>()));
        let (root, state, action) = (at("files-root"), at("state-files-empty"), at("files-empty-new-file"));
        assert!(state[1] >= root[1] + root[3] - SAME, "{name}: the line is under the root row: {state:?} {root:?}");
        assert!(action[1] >= state[1] - SAME && action[1] + action[3] <= state[1] + state[3] + SAME, "{name}: the action is in that block: {action:?} {state:?}");
        let under = drawn_under(&seen, &dock, state[1] + state[3]);
        assert!(under.is_empty(), "{name}: the rest of the panel is blank: {under:?}");
        let said = told(cx, &view);
        assert!(said.contains("files state: Nothing here yet\n"), "{name}: a script is told what the panel says: {said}");
        // The action makes a file: the line that a name is typed in opens under the root row.
        click(cx, handle, "files-", "files-empty-new-file");
        let seen = spots(cx, handle, "files-");
        assert!(seen.contains_key("files-new-name"), "{name}: the action opens the line a name is typed in: {:?}", seen.keys().collect::<Vec<_>>());
        cx.update_window(handle, |_, window, _| window.remove_window()).ok();
    }
}

/// A short tree leaves the room under its rows blank and quiet: nothing of the panel is drawn under the last row (no foot, no hint, no box of its own).
#[gpui_kit::test]
fn a_short_tree_leaves_the_room_under_its_rows_blank(cx: &mut TestAppContext) {
    let project = Project::make("short");
    for (name, style) in LOOKS {
        if !readable(style) {
            continue;
        }
        let (_guard, handle, view) = files_window(cx, style, false, 280.0, &project);
        let seen = spots(cx, handle, "");
        let dock = dock_of(cx, &view);
        let last = ["file-src", "file-docs", "file-readme-md", "file-cargo-toml"]
            .iter()
            .map(|key| {
                let row = seen.get(*key).copied().unwrap_or_else(|| panic!("{name}: {key} is a row: {:?}", seen.keys().collect::<Vec<_>>()));
                row[1] + row[3]
            })
            .fold(0.0_f32, f32::max);
        assert!(dock.y + dock.h - last > 300.0, "{name}: four rows leave most of the panel blank: the rows end at {last}, the panel is {dock:?}");
        let under = drawn_under(&seen, &dock, last);
        assert!(under.is_empty(), "{name}: nothing of the panel is drawn under the rows: {under:?}");
        cx.update_window(handle, |_, window, _| window.remove_window()).ok();
    }
}

// ---- the Changes half (design65 item 5) ---------------------------------------------------------------------------------------------------------------

use crate::disk::Change;
use crate::gitops::{Branch, File, Kind, Status};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;

/// A window whose Changes view lists seven files in three groups, Staged over Changes over Untracked, as git was read and not asked: one staged file, five changed ones and a new one. The
/// rows are numbered in the order they are drawn: the staged file is 0, the five changed ones 1 to 5 and the new one 6.
fn groups(window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
    let mut ws = quiet_workspace(window, cx);
    tab_of(&mut ws, &[1], "main", window, cx);
    ws.files.following = ws.current_directory(cx);
    let root = PathBuf::from("/tmp/panel-groups-window");
    let changes: Vec<Change> = (0..5).map(|ix| Change { path: format!("src/mod_{ix}.rs"), mark: files::Mark::Modified, from: None }).collect();
    let mut tree = files::Tree::far(root.clone());
    tree.set_changes(changes.clone());
    ws.files.tree = Some(tree);
    ws.files.open = true;
    ws.files.card.view = View::Changes;
    let mut status_files: Vec<File> = changes
        .iter()
        .map(|change| File { path: change.path.clone(), from: None, index: None, worktree: Some(Kind::Modified), conflict: None, untracked: false })
        .collect();
    status_files.push(File { path: "src/staged.rs".to_string(), from: None, index: Some(Kind::Modified), worktree: None, conflict: None, untracked: false });
    status_files.push(File { path: "notes.md".to_string(), from: None, index: None, worktree: None, conflict: None, untracked: true });
    let branch = Branch { name: Some("main".to_string()), oid: Some("0123456789abcdef".to_string()), upstream: None, ahead: 0, behind: 0 };
    ws.files.card.ship.read = Some(ship::Read {
        root,
        status: Status { branch, files: status_files, more: 0 },
        branch_changes: None,
        // A read is believed for six seconds of the wall clock and then git is asked again (`viewed_window_tests::five`): dated ahead, it is fresh for as long as the test runs.
        at: Instant::now() + std::time::Duration::from_secs(3600),
        of: changes,
        settled: Vec::new(),
    });
    // Nothing is asked of git in a unit test.
    ws.files.card.ship.reading = None;
    ws
}

/// A repository with nothing changed in it, as the window has read it: the folder is the test's own (it has a `.git`), its branch is `main`, and git is not asked.
fn clean(root: &std::path::Path, window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
    let mut ws = quiet_workspace(window, cx);
    tab_of(&mut ws, &[1], "main", window, cx);
    ws.files.following = ws.current_directory(cx);
    let mut tree = files::Tree::new(root.to_path_buf());
    tree.set_branch(Some("main".to_string()));
    ws.files.tree = Some(tree);
    ws.files.open = true;
    ws.files.card.view = View::Changes;
    let branch = Branch { name: Some("main".to_string()), oid: Some("0123456789abcdef".to_string()), upstream: None, ahead: 0, behind: 0 };
    ws.files.card.ship.read = Some(ship::Read {
        root: root.to_path_buf(),
        status: Status { branch, files: Vec::new(), more: 0 },
        branch_changes: None,
        at: Instant::now() + std::time::Duration::from_secs(3600),
        of: Vec::new(),
        settled: Vec::new(),
    });
    ws.files.card.ship.reading = None;
    ws
}

/// The rows of the Changes list that are drawn, by their number, with where each is.
fn change_rows(seen: &std::collections::BTreeMap<String, [f32; 4]>) -> Vec<(usize, [f32; 4])> {
    seen.iter()
        .filter_map(|(key, spot)| {
            let ix = key.strip_prefix("change-")?.parse::<usize>().ok()?;
            Some((ix, *spot))
        })
        .collect()
}

/// The head of a group of the Changes list is a row of `GROUP_HEAD` with the space of `GROUP_GAP` over it (a group is told from the one above by that space alone, and the two make the
/// `GROUP` the scroll's reckoning is made of); every row is one row tall; a press on a head folds the group's files into it, the other groups stay as they were and the keys walk only what
/// is drawn; a second press lists them again.
#[gpui_kit::test]
fn the_head_of_a_group_is_a_row_that_folds_its_files_into_itself_and_every_row_is_one_row_tall(cx: &mut TestAppContext) {
    const { assert!(GROUP_HEAD + GROUP_GAP == GROUP) };
    let (_guard, handle, view) = window(cx, groups);
    let row_height = crate::scale::row_height(crate::scale::Row::Change);
    let seen = spots(cx, handle, "");
    let at = |seen: &std::collections::BTreeMap<String, [f32; 4]>, key: &str| {
        seen.get(key).copied().unwrap_or_else(|| panic!("{key} is drawn: {:?}", seen.keys().collect::<Vec<_>>()))
    };
    let (staged, changes, untracked) = (at(&seen, "ship-group-staged"), at(&seen, "ship-group-changes"), at(&seen, "ship-group-untracked"));
    for (group, head) in [("Staged", staged), ("Changes", changes), ("Untracked", untracked)] {
        assert!((head[3] - GROUP_HEAD).abs() <= SAME, "the head of {group} is a row of {GROUP_HEAD}: {head:?}");
    }
    let listed = change_rows(&seen);
    assert_eq!(listed.iter().map(|(ix, _)| *ix).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5, 6], "the staged file, the five changed ones and the new one are rows: {:?}", seen.keys().collect::<Vec<_>>());
    for (ix, row) in &listed {
        assert!((row[3] - row_height).abs() <= SAME, "row {ix} is one row tall: {row:?} of {row_height}");
    }
    // The space over a head: the last row of the group over it ends the space before the head begins.
    let (last_staged, last_changed) = (at(&seen, "change-0"), at(&seen, "change-5"));
    assert!((changes[1] - (last_staged[1] + last_staged[3]) - GROUP_GAP).abs() <= SAME, "Changes stands {GROUP_GAP} under the last row of Staged: {changes:?} {last_staged:?}");
    assert!((untracked[1] - (last_changed[1] + last_changed[3]) - GROUP_GAP).abs() <= SAME, "Untracked stands {GROUP_GAP} under the last row of Changes: {untracked:?} {last_changed:?}");
    assert_eq!(view.read_with(cx, |ws, _| ws.ship_visual_rows().len()), 7, "the keys walk the seven rows");
    // A press on the head of Changes folds its five files into it: the two other groups are as they were, the head of the next follows at the same space, and the keys walk two rows.
    click(cx, handle, "ship-group", "ship-group-changes");
    let seen = spots(cx, handle, "");
    assert_eq!(change_rows(&seen).iter().map(|(ix, _)| *ix).collect::<Vec<_>>(), [0, 6], "only the other groups list their files: {:?}", seen.keys().collect::<Vec<_>>());
    let (changes, untracked) = (at(&seen, "ship-group-changes"), at(&seen, "ship-group-untracked"));
    assert!((untracked[1] - (changes[1] + changes[3]) - GROUP_GAP).abs() <= SAME, "the next group follows the folded head at the same space: {changes:?} {untracked:?}");
    assert_eq!(view.read_with(cx, |ws, _| ws.ship_visual_rows().len()), 2, "the keys walk only what is drawn");
    // A second press lists them again.
    click(cx, handle, "ship-group", "ship-group-changes");
    let seen = spots(cx, handle, "");
    assert_eq!(change_rows(&seen).len(), 7, "the five files are back: {:?}", seen.keys().collect::<Vec<_>>());
    assert_eq!(view.read_with(cx, |ws, _| ws.ship_visual_rows().len()), 7);
    cx.update_window(handle, |_, window, _| window.remove_window()).ok();
}

/// A repository with nothing changed says in one sentence that nothing changed and on which branch: the state is drawn, and a script is told the sentence.
#[gpui_kit::test]
fn a_clean_branch_says_no_changes_and_which_branch_it_is_in_one_sentence(cx: &mut TestAppContext) {
    let project = Project::make("clean");
    let root = project.0.clone();
    let (_guard, handle, view) = window(cx, move |window, cx| clean(&root, window, cx));
    let seen = spots(cx, handle, "state-changes");
    assert!(seen.contains_key("state-changes-empty"), "the empty state of the list is drawn: {:?}", seen.keys().collect::<Vec<_>>());
    // Nothing is listed, so no count stands over it and nothing is there to fold: the scope and the words under it are all the panel has to say.
    let head = spots(cx, handle, "changes-");
    assert!(head.contains_key("changes-scope") && !head.contains_key("changes-fold"), "a list with nothing in it has no fold: {:?}", head.keys().collect::<Vec<_>>());
    let said = view.read_with(cx, |ws, cx| {
        let mut out = String::new();
        ws.card_describe(View::Changes, &mut out, cx);
        out
    });
    // Mended to the new fact: the branch is in the sentence and no line stands under it (the place has one sentence and one action).
    assert!(said.contains("changes state: No changes on main\n"), "the sentence says the branch: {said}");
    assert!(!said.contains("changes state line:"), "and no second line stands under it: {said}");
    cx.update_window(handle, |_, window, _| window.remove_window()).ok();
}
