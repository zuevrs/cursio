//! `Minimize all floating panes` is a toggle and the menus of the chips start with `Show all` (b2272; Rex's `pane.minimize_all_floating`, «minimizes every
//! floating window, or shows them all again», with its `FloatingVisibilityMemory`; Tern's `stash-all`, «or brings them all back»). The tests drive GPUI's test
//! window and the window's own commands; what it looks like in the real strip is for a run of the scripted app.

use super::float_window_tests::{Scene, open, run};
use super::*;
use crate::palette::{Choice, Command};
use gpui_kit::TestAppContext;

/// A tab of five panes of which the second, third and fourth float. The numbers are far from the ones that a pane that the window starts gets.
fn three_floats(cx: &mut TestAppContext) -> Scene {
    let scene = open(cx, &[&[11, 12, 13, 14, 15]]);
    run(cx, scene.1, &scene.2, |ws, window, cx| {
        for pane in [12, 13, 14] {
            assert!(ws.pop_out(pane, window, cx));
        }
    });
    scene
}

/// The floats of the tab in front that are put away, first popped out first.
fn away(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.float.minimized(ws.tabs[0].id).map(|float| float.pane).collect()
    })
}

/// The press of the palette row that puts the floats away, as the palette runs it.
fn press(cx: &mut TestAppContext, scene: &Scene) {
    run(cx, scene.1, &scene.2, |ws, window, cx| ws.run_command(Command::MinimizeAllFloatingPanes, window, cx));
}

#[gpui_kit::test]
fn the_second_press_brings_back_the_floats_the_first_put_away_and_leaves_the_one_a_hand_put_away(cx: &mut TestAppContext) {
    let scene = three_floats(cx);
    let (handle, view) = (scene.1, scene.2.clone());
    // The person put the first float away with its own minus.
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(12, window, cx)));
    assert_eq!(away(cx, &view), [12]);
    // The press puts the two that are drawn away: none is drawn now.
    press(cx, &scene);
    assert_eq!(away(cx, &view), [12, 13, 14]);
    // The next press brings back those two, each to its own box, and not the one that a hand put away.
    press(cx, &scene);
    assert_eq!(away(cx, &view), [12], "the float that was put away by hand stays away");
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = ws.tabs[0].id;
        assert_eq!(ws.float.drawn(tab).map(|float| float.pane).collect::<Vec<_>>(), [13, 14]);
        assert_eq!(ws.float.get(tab, 13).map(|float| float.corner), Some(super::float::Corner::BottomLeft), "to the corner it had");
        assert_ne!(ws.tabs[0].focused, 12, "and the keyboard is in no pane that is not drawn");
    });
    // It is a toggle: the third press puts them away, the fourth brings them back, as many times as it is pressed.
    press(cx, &scene);
    assert_eq!(away(cx, &view), [12, 13, 14]);
    press(cx, &scene);
    assert_eq!(away(cx, &view), [12]);
}

#[gpui_kit::test]
fn a_float_that_came_back_by_its_chip_and_was_put_away_by_hand_again_is_not_one_the_press_put_away(cx: &mut TestAppContext) {
    let scene = three_floats(cx);
    let (handle, view) = (scene.1, scene.2.clone());
    press(cx, &scene);
    assert_eq!(away(cx, &view), [12, 13, 14]);
    // The chip of the second float brings it back, and a hand puts it away again.
    run(cx, handle, &view, |ws, window, cx| assert!(ws.restore_float(13, window, cx)));
    assert_eq!(away(cx, &view), [12, 14]);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(13, window, cx)));
    assert_eq!(away(cx, &view), [12, 13, 14]);
    // The press brings back the two that it put away, not this one.
    press(cx, &scene);
    assert_eq!(away(cx, &view), [13]);
}

#[gpui_kit::test]
fn a_float_that_goes_back_into_the_split_leaves_what_the_press_remembers(cx: &mut TestAppContext) {
    let scene = three_floats(cx);
    let (handle, view) = (scene.1, scene.2.clone());
    press(cx, &scene);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.return_to_split(13, window, cx)));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.float.put_away_by_all(ws.tabs[0].id), [12, 14], "a pane that is no float any more is not asked to come back");
    });
    press(cx, &scene);
    assert_eq!(away(cx, &view), Vec::<PaneId>::new(), "the two that were left come back");
}

/// A float of the plain model, as a pane of a tab pops out.
fn float(pane: PaneId, minimized: bool) -> super::float::Float {
    super::float::Float { pane, corner: super::float::Corner::BottomRight, size: None, owner: 1, home: None, minimized }
}

#[test]
fn what_the_press_remembers_is_kept_by_tab_and_goes_with_a_float_that_comes_back_leaves_or_changes_its_number() {
    let mut floats = super::float::Floats::default();
    for pane in [2, 3, 4] {
        floats.add(7, float(pane, true));
    }
    floats.add(8, float(5, true));
    // Nothing was put away by the press: a float that is away is not one it can bring back.
    assert!(floats.put_away_by_all(7).is_empty() && !floats.all_can_come_back(7));
    floats.remember_put_away(7, &[2, 3]);
    floats.remember_put_away(7, &[3]);
    assert_eq!(floats.put_away_by_all(7), [2, 3], "a float that is told twice is one");
    assert!(floats.put_away_by_all(8).is_empty(), "another tab has its own memory");
    assert!(floats.all_can_come_back(7));
    // One that came back is let go, and so is one that left the tab.
    floats.came_back(7, 2);
    assert_eq!(floats.put_away_by_all(7), [3]);
    floats.take(7, 3);
    assert!(floats.put_away_by_all(7).is_empty() && !floats.all_can_come_back(7));
    // A float of the memory that is drawn is not one the press can bring back, and a tab that has one drawn is not one that waits for the way back.
    floats.remember_put_away(7, &[4]);
    floats.get_mut(7, 4).expect("a float").minimized = false;
    assert!(floats.put_away_by_all(7).is_empty());
    floats.get_mut(7, 4).expect("a float").minimized = true;
    assert_eq!(floats.put_away_by_all(7), [4]);
    floats.add(7, float(9, false));
    assert!(!floats.all_can_come_back(7), "a float is drawn: the press puts away");
    // A pane that changed its number is the same float, and a tab that ended forgets.
    floats.replace(7, 4, 40);
    assert_eq!(floats.put_away_by_all(7), [40]);
    floats.forget_tab(7);
    assert!(floats.put_away_by_all(7).is_empty());
}

#[gpui_kit::test]
fn the_row_says_what_a_press_does_and_is_listed_only_while_a_press_has_something_to_do(cx: &mut TestAppContext) {
    let scene = three_floats(cx);
    let (handle, view) = (scene.1, scene.2.clone());
    let row = |cx: &mut TestAppContext| -> Option<String> {
        cx.update(|cx| {
            let found = view.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::MinimizeAllFloatingPanes));
            found.map(|entry| entry.title)
        })
    };
    assert_eq!(row(cx).as_deref(), Some("Minimize all floating panes"), "floats are drawn: the row puts them away");
    press(cx, &scene);
    assert_eq!(row(cx).as_deref(), Some("Show all floating panes"), "none is drawn and the press put them away: the row is the way back");
    press(cx, &scene);
    assert_eq!(row(cx).as_deref(), Some("Minimize all floating panes"));
    // All three put away by hand, no press made: there is nothing that the row would bring back, so it is not listed (the chips' `Show all` is the way).
    run(cx, handle, &view, |ws, window, cx| {
        for pane in [12, 13, 14] {
            ws.minimize_float(pane, window, cx);
        }
    });
    assert_eq!(row(cx), None);
    assert_eq!((Command::MinimizeAllFloatingPanes.title(), Command::MinimizeAllFloatingPanes.shortcut()), ("Minimize all floating panes", None), "and no key");
}

/// The menu of the chip of `pane`, opened as a right press on it does, read as the words of its lines.
fn chip_menu(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> String {
    run(cx, scene.1, &scene.2, |ws, window, cx| ws.open_chip_menu(pane, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0)), window, cx));
    cx.update(|cx| scene.2.read(cx).pane_menu.as_ref().expect("the menu is open").says.clone())
}

#[gpui_kit::test]
fn the_menu_of_a_chip_starts_with_show_all_while_two_or_more_are_put_away_and_the_line_brings_every_one_back(cx: &mut TestAppContext) {
    let scene = three_floats(cx);
    let (handle, view) = (scene.1, scene.2.clone());
    // One put away: the menu is what it was.
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(12, window, cx)));
    assert_eq!(chip_menu(cx, &scene, 12), "Show pane, Return to split, Close pane");
    // Two put away, one of them by hand and one with the minus too: the first line is Show all.
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(13, window, cx)));
    assert_eq!(chip_menu(cx, &scene, 12), "Show all, Show pane, Return to split, Close pane");
    assert_eq!(chip_menu(cx, &scene, 13), "Show all, Show pane, Return to split, Close pane");
    // The line brings back every float of the tab that is away, and the keyboard stays where it was.
    let kept = cx.update(|cx| view.read(cx).tabs[0].focused);
    run(cx, handle, &view, |ws, window, cx| ws.pane_menu_do(PaneDo::ShowAll, 12, window, cx));
    assert_eq!(away(cx, &view), Vec::<PaneId>::new());
    cx.update(|cx| assert_eq!(view.read(cx).tabs[0].focused, kept, "no float took the keyboard"));
}

#[gpui_kit::test]
fn the_menu_of_the_more_chip_starts_with_show_all(cx: &mut TestAppContext) {
    let scene = three_floats(cx);
    let (handle, view) = (scene.1, scene.2.clone());
    run(cx, handle, &view, |ws, window, cx| {
        for pane in [12, 13, 14] {
            ws.minimize_float(pane, window, cx);
        }
        // The chips that have no room are listed by the `+N` chip: here the last two.
        ws.open_more_chips_menu(vec![13, 14], gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0)), window, cx);
    });
    cx.update(|cx| {
        let says = view.read(cx).pane_menu.as_ref().map(|menu| menu.says.clone()).expect("the menu is open");
        assert!(says.starts_with("Show all, Show "), "{says}");
        assert_eq!(says.matches("Show all").count(), 1, "{says}");
    });
}
