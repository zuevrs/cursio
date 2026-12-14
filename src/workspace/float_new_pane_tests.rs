//! `New floating pane` (b2273; Rex's `pane.new_floating`, its words `popup scratchpad`): a new shell is started in the folder of the pane under the keyboard and
//! floats over it in the next free corner at once. The split is not touched, so a tab with one pane has a float too (a pop-out cannot: it takes a pane out of the
//! split); the cap of three and the pane that the float floats over (the one that wears the ring) are the floats' own. GPUI's test window, on a session that is
//! closed: the shell is a stand-in, and what a real one does with its folder is what a split already does.

use super::float::Corner;
use super::float_window_tests::{Scene, open, run};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::*;
use crate::palette::{Choice, Command, Show};
use gpui_kit::TestAppContext;

/// The press of the palette row, as the palette runs it.
fn new_float(cx: &mut TestAppContext, scene: &Scene) {
    run(cx, scene.1, &scene.2, |ws, window, cx| ws.run_command(Command::NewFloatingPane, window, cx));
}

/// The floats of the tab in front, first popped out first: the pane, its corner and the pane it floats over.
fn floats(cx: &mut TestAppContext, scene: &Scene) -> Vec<(PaneId, Corner, PaneId)> {
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        ws.float.of(ws.tabs[0].id).iter().map(|float| (float.pane, float.corner, float.owner)).collect()
    })
}

#[gpui_kit::test]
fn a_tab_of_one_pane_has_a_new_shell_floating_over_it_at_once_and_its_split_is_not_touched(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[101]]);
    let before = cx.update(|cx| scene.2.read(cx).panes.len());
    new_float(cx, &scene);
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        let tab = &ws.tabs[0];
        assert_eq!(tab.root.leaves(), [101], "the split is as it was");
        let made = ws.float.of(tab.id).to_vec();
        assert_eq!(made.len(), 1, "one float");
        let float = made[0];
        assert_ne!(float.pane, 101, "a pane of its own");
        assert_eq!((float.corner, float.owner, float.minimized), (Corner::BottomRight, 101, false), "in the first corner, over the pane that was there, drawn");
        assert_eq!(float.home, None, "it was never in the split, so it has no place to go back to but beside the pane it floats over");
        assert_eq!(tab.focused, float.pane, "the keyboard is in it");
        assert_eq!(ws.panes.len(), before + 1, "one pane was started");
        assert!(!ws.panes[&float.pane].shows_chat(), "a shell: a Thread never starts floating");
        assert_eq!(ws.float.panes(tab), vec![101, float.pane]);
        assert_eq!(ws.float_hand(float.pane), super::float::Hand::Return, "it is a float like any other: it can go back into the split");
    });
}

#[gpui_kit::test]
fn each_new_float_takes_the_next_free_corner_until_three_and_a_fourth_says_so_and_starts_nothing(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[101, 102]]);
    for _ in 0..3 {
        new_float(cx, &scene);
    }
    let corners: Vec<Corner> = floats(cx, &scene).into_iter().map(|(_, corner, _)| corner).collect();
    assert_eq!(corners, [Corner::BottomRight, Corner::BottomLeft, Corner::TopRight], "no two floats lie over each other");
    let panes = cx.update(|cx| scene.2.read(cx).panes.len());
    new_float(cx, &scene);
    assert_eq!(floats(cx, &scene).len(), 3, "a tab keeps three floats at most");
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        assert_eq!(ws.panes.len(), panes, "no shell was started for the one that was refused");
        let note = ws.panes[&ws.tabs[0].focused].note.as_ref().map(|note| note.text.as_str());
        assert_eq!(note, Some("A tab keeps three floating panes at most"));
    });
}

#[gpui_kit::test]
fn the_new_shell_starts_in_the_folder_of_the_pane_under_it(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[101, 102]]);
    run(cx, scene.1, &scene.2, |ws, _, cx| {
        ws.panes[&102].terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/tmp/under-the-float")));
        ws.tabs[0].focused = 102;
    });
    new_float(cx, &scene);
    let made = floats(cx, &scene);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].2, 102, "over the pane that had the keyboard");
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        assert_eq!(ws.panes[&made[0].0].terminal.read(cx).cwd, Some(PathBuf::from("/tmp/under-the-float")), "in its folder");
    });
}

#[gpui_kit::test]
fn with_the_keyboard_in_a_float_the_new_one_floats_over_the_pane_that_float_floats_over(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[101, 102, 103]]);
    run(cx, scene.1, &scene.2, |ws, window, cx| {
        ws.tabs[0].focused = 102;
        assert!(ws.pop_out(102, window, cx));
    });
    let (popped, _, owner) = floats(cx, &scene)[0];
    assert_eq!(popped, 102);
    cx.update(|cx| assert_eq!(scene.2.read(cx).tabs[0].focused, 102, "the float has the keyboard"));
    new_float(cx, &scene);
    let made = floats(cx, &scene);
    assert_eq!(made.len(), 2);
    assert_eq!(made[1].2, owner, "over the tiled pane under the float, not over the float: a float is the ring of no pane");
    assert_eq!(made[1].1, Corner::BottomLeft, "the corner that the first one left free");
}

#[gpui_kit::test]
fn the_line_of_the_pane_menu_stands_after_picture_in_picture_and_is_greyed_at_three_floats_and_a_press_floats_a_shell_over_that_pane(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[101, 102]]);
    let line_after = |cx: &mut TestAppContext, kind: PaneMenuKind| -> (Vec<String>, bool, Option<&'static str>) {
        cx.update(|cx| {
            let ws = scene.2.read(cx);
            let menu = pane_menu_lines(kind, ws.pane_facts(101, kind, cx));
            let keys: Vec<String> = menu.groups.iter().flatten().map(|line| line.key.clone()).collect();
            let line = menu.groups.iter().flatten().find(|line| line.key == "float-new").expect("the line is in the menu");
            (keys, line.enabled, line.why_not)
        })
    };
    for kind in [PaneMenuKind::Screen, PaneMenuKind::Head] {
        let (keys, enabled, why) = line_after(cx, kind);
        let at = keys.iter().position(|key| key == "float").expect("Float pane is in the menu");
        assert_eq!(keys[at + 1], "float-new", "{kind:?}: the line stands after it");
        assert_eq!(keys[at + 2], "zoom", "{kind:?}: and before Zoom");
        assert!(enabled && why.is_none(), "{kind:?}");
    }
    // The press floats a shell over this pane, whatever pane has the keyboard.
    run(cx, scene.1, &scene.2, |ws, window, cx| ws.pane_menu_do(PaneDo::NewFloat, 101, window, cx));
    assert_eq!(floats(cx, &scene).iter().map(|(_, _, owner)| *owner).collect::<Vec<_>>(), [101]);
    // At three floats the line is there, greyed, and says why (a pop-out says the same words).
    for _ in 0..2 {
        new_float(cx, &scene);
    }
    let (_, enabled, why) = line_after(cx, PaneMenuKind::Screen);
    assert!(!enabled, "three floats are the most");
    assert_eq!(why, Some("A tab keeps three floating panes at most"));
}

/// The palette's row of `command` in the tab in front: its title, whether it is quiet, and its second line.
fn row_of(cx: &mut TestAppContext, scene: &Scene, command: Command) -> Option<(String, Show, Option<String>)> {
    cx.update(|cx| {
        let found = scene.2.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(command));
        found.map(|entry| (entry.title, entry.show, entry.detail))
    })
}

/// What the pane with the keyboard says in its note line, as a press leaves it.
fn said(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        ws.panes[&ws.tabs[0].focused].note.as_ref().map(|note| note.text.clone())
    })
}

// Mended to the NEW fact: a tab that keeps three floats used to leave the row out (`None`), so that the word found nothing and a person was told nothing; the row stays, quiet, and its second
// line is what a press says (the next test).
#[gpui_kit::test]
fn the_palette_lists_the_row_always_quiet_with_its_reason_once_the_tab_keeps_three_floats_and_the_row_has_no_key(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[101, 102]]);
    let (title, show, why) = row_of(cx, &scene, Command::NewFloatingPane).expect("a tab with no float");
    assert_eq!((title.as_str(), show, why), ("New floating pane", Show::Nothing, None));
    for _ in 0..3 {
        assert_eq!(row_of(cx, &scene, Command::NewFloatingPane).map(|(_, show, _)| show), Some(Show::Nothing));
        new_float(cx, &scene);
    }
    let (_, show, why) = row_of(cx, &scene, Command::NewFloatingPane).expect("a tab that keeps three still lists the row");
    assert_eq!(show, Show::Off, "it has no room for a fourth");
    assert!(why.as_deref().is_some_and(|words| !words.is_empty()), "and says why: {why:?}");
    assert_eq!((Command::NewFloatingPane.title(), Command::NewFloatingPane.shortcut()), ("New floating pane", None));
}

#[gpui_kit::test]
fn the_quiet_row_of_a_tab_that_keeps_three_floats_says_what_its_press_says(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[101, 102]]);
    for _ in 0..3 {
        new_float(cx, &scene);
    }
    let (_, _, why) = row_of(cx, &scene, Command::NewFloatingPane).expect("the row stays");
    new_float(cx, &scene);
    assert_eq!(why, said(cx, &scene), "the second line of the row is the note of the press");
    assert_eq!(floats(cx, &scene).len(), 3, "and no fourth float was made");
}

#[gpui_kit::test]
fn float_pane_is_quiet_with_its_reason_where_the_pane_cannot_float_and_a_press_says_the_same(cx: &mut TestAppContext) {
    // Alone in its tab, the pane is the split of its tab: the row stays, quiet.
    let alone = open(cx, &[&[101]]);
    let (_, show, why) = row_of(cx, &alone, Command::PopOutPane).expect("the word finds the row where the pane cannot float");
    assert_eq!(show, Show::Off);
    assert!(why.as_deref().is_some_and(|words| !words.is_empty()), "and its second line says why: {why:?}");
    run(cx, alone.1, &alone.2, |ws, window, cx| ws.run_command(Command::PopOutPane, window, cx));
    assert_eq!(said(cx, &alone), why, "a press says the words of the row");
    assert!(floats(cx, &alone).is_empty(), "and nothing floated");
    // A window opened under a window waits for itself: the first one lets go of the window lock before the second opens.
    drop(alone);

    // With company the pane can float: the row is a row like any other.
    let pair = open(cx, &[&[101, 102]]);
    assert_eq!(row_of(cx, &pair, Command::PopOutPane).map(|(_, show, why)| (show, why)), Some((Show::Nothing, None)));
    // Over a float it is `Dock pane` that stands, and `Float pane` is not a second row for the same pane.
    run(cx, pair.1, &pair.2, |ws, window, cx| {
        ws.tabs[0].focused = 102;
        assert!(ws.pop_out(102, window, cx));
    });
    assert_eq!(row_of(cx, &pair, Command::PopOutPane), None);
    assert_eq!(row_of(cx, &pair, Command::ReturnPaneToSplit).map(|(_, show, _)| show), Some(Show::Nothing));
}
