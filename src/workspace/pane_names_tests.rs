//! The name a person gives a pane (`pane_names.rs`): the three ways in (the line of the pane's menu, the palette's command and the pencil of the head), where the name shows
//! (the title of the head, the lines and notes that name the pane, the search), what an empty name, Escape and Enter do, and that the name is kept in the layout and comes
//! back on the pane the layout is restored into. The window is GPUI's test platform and the panes are stand-ins.

use super::door_tests::quiet_workspace;
use super::float_window_tests::{open, run};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::popover_kit::{click, drawn, spots, window};
use super::*;
use crate::chrome_buttons::Hidden;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A window that restores `state` as a window that a new server's layout is restored into does (`Workspace::restore`).
fn restored(cx: &mut TestAppContext, state: State) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    })
}

/// The name that was given to the pane, as the window has it.
fn given(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId) -> Option<String> {
    cx.update(|cx| view.read(cx).given_name(id).map(str::to_string))
}

/// A name typed into the card of the pane and kept as Enter keeps it.
fn name_it(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, id: PaneId, typed: &str) {
    run(cx, handle, view, |ws, window, cx| ws.start_pane_rename(id, window, cx));
    run(cx, handle, view, |ws, window, cx| ws.type_into_pane_naming(typed, window, cx));
    run(cx, handle, view, |ws, window, cx| ws.finish_pane_rename(true, true, window, cx));
}

/// Whether the palette lists the command now.
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
}

#[gpui_kit::test]
fn a_pane_wears_the_name_it_was_given_in_its_head_and_in_the_lines_that_name_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[3]]);
    let before = cx.update(|cx| view.read(cx).head_title(2, cx));
    name_it(cx, handle, &view, 2, "  api server  ");
    assert_eq!(given(cx, &view, 2), Some("api server".to_string()), "the name is tidied as a tab's name is");
    assert_eq!(given(cx, &view, 1), None, "the other panes keep what they were called");
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.head_title(2, cx), "api server", "the title of its head");
        assert_eq!(ws.pane_name(2, cx), "api server", "the notes and menus that name the pane");
        assert_eq!(ws.head_title(1, cx), ws.head_name(1, cx), "a pane with no name is called what it always was");
    });
    assert_ne!(before, "api server");
}

#[gpui_kit::test]
fn an_empty_name_takes_the_name_away_and_escape_keeps_the_one_the_pane_had(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[3]]);
    name_it(cx, handle, &view, 2, "db");
    // Escape: what was typed is not kept.
    run(cx, handle, &view, |ws, window, cx| ws.start_pane_rename(2, window, cx));
    run(cx, handle, &view, |ws, window, cx| ws.type_into_pane_naming("something else", window, cx));
    run(cx, handle, &view, |ws, window, cx| ws.finish_pane_rename(false, true, window, cx));
    assert_eq!(given(cx, &view, 2), Some("db".to_string()), "the name the pane had stays");
    assert_eq!(cx.update(|cx| view.read(cx).pane_being_named()), None, "and the card is gone");
    // Nothing typed: the pane is called what it was called before.
    name_it(cx, handle, &view, 2, "   ");
    assert_eq!(given(cx, &view, 2), None, "an empty name takes the name away");
}

#[gpui_kit::test]
fn enter_keeps_what_was_typed_in_the_card_and_escape_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[3]]);
    run(cx, handle, &view, |ws, window, cx| ws.start_pane_rename(2, window, cx));
    assert_eq!(cx.update(|cx| view.read(cx).pane_being_named()), Some(2), "the card is open for the pane");
    let card = drawn(cx, handle, "pane-naming-");
    assert_eq!(card, vec!["pane-naming-2".to_string()], "and it is drawn in that pane alone");
    cx.simulate_keystrokes(handle, "d b enter");
    assert_eq!(given(cx, &view, 2), Some("db".to_string()), "Enter keeps what was typed");
    assert_eq!(cx.update(|cx| view.read(cx).pane_being_named()), None, "and puts the card away");
    run(cx, handle, &view, |ws, window, cx| ws.start_pane_rename(2, window, cx));
    cx.simulate_keystrokes(handle, "x y escape");
    assert_eq!(given(cx, &view, 2), Some("db".to_string()), "Escape keeps the name the pane had");
    assert_eq!(cx.update(|cx| view.read(cx).pane_being_named()), None);
}

#[gpui_kit::test]
fn the_menu_of_a_pane_has_a_line_that_names_it_and_the_palette_command_names_the_pane_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    // The line is in both menus. Mended to the new fact: which group of the menu it stands in is the menu's own arrangement (the lines of a group are at most four, and the group of the splits
    // is full now), and no test pins it.
    for kind in [PaneMenuKind::Screen, PaneMenuKind::Head] {
        let keys: Vec<Vec<String>> = cx.update(|cx| {
            let ws = view.read(cx);
            pane_menu_lines(kind, ws.pane_facts(2, kind, cx)).keys().into_iter().map(|group| group.into_iter().map(str::to_string).collect()).collect()
        });
        assert!(keys.iter().flatten().any(|key| key == "rename"), "{kind:?}: the line that names the pane is in the menu: {keys:?}");
    }
    // Pressed, the line opens the card for the pane the menu is of, whichever pane has the keyboard.
    run(cx, handle, &view, |ws, window, cx| ws.open_head_menu(3, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0)), window, cx));
    click(cx, handle, "pane-menu-", "pane-menu-rename");
    assert_eq!(cx.update(|cx| view.read(cx).pane_being_named()), Some(3), "the card is the menu's pane's");
    assert!(cx.update(|cx| view.read(cx).pane_menu.is_none()), "and the menu is put away");
    run(cx, handle, &view, |ws, window, cx| ws.finish_pane_rename(false, true, window, cx));
    // The palette's command names the pane that has the keyboard.
    assert!(Command::ALL.contains(&Command::RenamePane), "the palette lists the command");
    assert_eq!(Command::RenamePane.shortcut(), None, "it has no key of its own");
    assert!(listed(cx, &view, Command::RenamePane));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(2, window, cx));
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::RenamePane, window, cx));
    assert_eq!(cx.update(|cx| view.read(cx).pane_being_named()), Some(2));
}

#[gpui_kit::test]
fn the_search_finds_the_tab_that_holds_a_pane_by_the_name_it_was_given(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[3]]);
    let holds = |cx: &mut TestAppContext, word: &str| {
        cx.update(|cx| view.read(cx).tab_entries(cx).iter().filter(|entry| entry.keywords.contains(word)).count())
    };
    assert_eq!(holds(cx, "api server"), 0);
    name_it(cx, handle, &view, 2, "api server");
    assert_eq!(holds(cx, "api server"), 1, "the tab of pane 2 is found by it, and no other");
}

#[gpui_kit::test]
fn the_page_of_a_new_tab_has_no_name_to_give(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    run(cx, handle, &view, |ws, _, _| {
        ws.panes.get_mut(&2).expect("pane 2").page = true;
    });
    assert!(cx.update(|cx| !view.read(cx).can_rename_pane(2) && view.read(cx).can_rename_pane(1)));
    run(cx, handle, &view, |ws, window, cx| ws.start_pane_rename(2, window, cx));
    assert_eq!(cx.update(|cx| view.read(cx).pane_being_named()), None, "no card opens for it");
}

#[gpui_kit::test]
fn the_pencil_of_the_head_is_off_until_a_person_turns_it_on_and_names_its_own_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[3]]);
    assert!(spots(cx, handle, "pane-rename-").is_empty(), "no head draws it while nothing was turned on");
    // The person turns it on in Customize View: the list says `+pane-rename`.
    run(cx, handle, &view, |ws, _, _| {
        ws.config.pane_buttons_hidden = Some(Hidden::default().with("pane-rename", false).written().to_vec());
    });
    let boxes = spots(cx, handle, "pane-rename-");
    assert!(boxes.contains_key("pane-rename-1") && boxes.contains_key("pane-rename-2"), "every pane of the tab has the pencil in its head: {:?}", boxes.keys().collect::<Vec<_>>());
    click(cx, handle, "pane-rename-", "pane-rename-2");
    assert_eq!(cx.update(|cx| view.read(cx).pane_being_named()), Some(2), "the pencil is the pane's own: it names that pane");
}

#[gpui_kit::test]
fn the_names_are_kept_in_the_layout_and_come_back_on_the_panes_that_are_made_again(cx: &mut TestAppContext) {
    // A layout of another server: the pane is made again and has another number, and the name goes with it.
    let text = serde_json::json!({
        "server_id": 4_000_000_023_u64,
        "active": 0,
        "tabs": [{ "root": { "leaf": { "pane": 7, "cwd": null } }, "focused": 7, "name": "work" }],
        "pane_names": { "7": "api server" }
    })
    .to_string();
    let state: State = serde_json::from_str(&text).expect("a layout this build reads");
    let (_guard, _handle, view) = restored(cx, state);
    let (pane, saved) = cx.update(|cx| {
        let ws = view.read(cx);
        (ws.tabs[0].root.leaves()[0], ws.state(cx))
    });
    assert_eq!(given(cx, &view, pane), Some("api server".to_string()), "the pane that was made again wears the name");
    assert_eq!(saved.pane_names.get(&pane).map(String::as_str), Some("api server"), "and the name is saved again under the number the pane has now");
}

#[test]
fn a_layout_with_no_names_reads_as_one_and_writes_no_key() {
    let state: State = serde_json::from_str("{}").expect("an old layout is read");
    assert!(state.pane_names.is_empty(), "a file from before the names has none");
    let written = serde_json::to_value(&state).expect("a layout is written as json");
    assert!(written.get("pane_names").is_none(), "an empty list of names is not written: {written}");
    let mut named = State::default();
    named.pane_names.insert(4, "db".to_string());
    let again: State = serde_json::from_value(serde_json::to_value(&named).expect("written")).expect("read again");
    assert_eq!(again.pane_names.get(&4).map(String::as_str), Some("db"));
}
