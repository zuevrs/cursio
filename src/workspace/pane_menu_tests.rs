//! The one full menu of a pane (`menus.rs`, `build81`, `f5`): the right button on a pane's screen and on its head bring up the list of the
//! picture, in Cursio's words, with a picture before each line and its keys at the end. GPUI's test window; each line in the real window
//! is `pane_menu_full_gui.sh`.

use super::float_window_tests::{open, run, settle, with_a_float};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::popover_kit::{click, drawn, spots};
use super::*;
use gpui_kit::TestAppContext;

fn at() -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0))
}

/// Opens the menu `kind` of the pane `id` where the right button would.
fn open_menu(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<Workspace>, id: PaneId, kind: PaneMenuKind) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| match kind {
            PaneMenuKind::Screen => ws.open_pane_menu(id, at(), window, cx),
            PaneMenuKind::Head => ws.open_head_menu(id, at(), window, cx),
        })
    })
    .expect("the window is open");
}

/// The keys of the lines of the menu `kind` of the pane `id`, one list for each group, as the model makes them.
fn keys_of(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId, kind: PaneMenuKind) -> Vec<Vec<String>> {
    cx.update(|cx| {
        let ws = view.read(cx);
        pane_menu_lines(kind, ws.pane_facts(id, kind, cx)).keys().into_iter().map(|group| group.into_iter().map(str::to_string).collect()).collect()
    })
}

fn keys(groups: &[&[&str]]) -> Vec<Vec<String>> {
    groups.iter().map(|group| group.iter().map(|key| key.to_string()).collect()).collect()
}

/// The groups of a menu follow the rule of every menu (`menus_dead_ends_tests::assert_the_rule`), and the menu has THESE lines, whichever groups they stand in: which lines a pane
/// offers is what a person can do; how they are grouped is how the menu looks, and is not held to one arrangement.
fn has_these_lines(groups: &[Vec<String>], expected: &[&str]) {
    let flat: Vec<Vec<&str>> = groups.iter().map(|group| group.iter().map(String::as_str).collect()).collect();
    super::menus_dead_ends_tests::assert_the_rule(&flat);
    let mut have: Vec<&str> = flat.into_iter().flatten().collect();
    let mut want = expected.to_vec();
    have.sort_unstable();
    want.sort_unstable();
    assert_eq!(have, want, "the lines of the menu");
}

/// Names the editor and tells the machine to have it (for as long as the guard lives), so that the line that reads the scrollback is not greyed
/// whatever this Mac has installed: naming an editor that is not installed is Auto's, and with none installed the line is greyed.
fn name_an_editor(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<Workspace>) -> crate::editor::Pretend {
    run(cx, handle, view, |ws, _, _| ws.config.editor = Some("zed".to_string()));
    crate::editor::pretend_has(&[crate::editor::Editor::Zed])
}

#[gpui_kit::test]
fn the_menu_of_a_terminal_pane_is_the_list_of_the_picture_with_a_picture_and_its_keys_on_each_line(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let _editor = name_an_editor(cx, handle, &view);
    // Mended to the new fact (the lines between groups): the arrangement of the groups was a pin of the look and is deleted; the lines are held (b2273: `New floating pane` after Float
    // pane; b1618: a pane with company has `Close other panes` after Close pane), with the rule that every group has one to four lines and what closes stands last.
    has_these_lines(
        &keys_of(cx, &view, 1, PaneMenuKind::Screen),
        &["paste", "select-all", "split-right", "split-down", "float", "float-new", "zoom", "move", "rename", "find", "open-scrollback", "clear", "reset", "restart", "close", "close-others"],
    );
    cx.update(|cx| {
        let ws = view.read(cx);
        let menu = pane_menu_lines(PaneMenuKind::Screen, ws.pane_facts(1, PaneMenuKind::Screen, cx));
        assert!(menu.groups.iter().flatten().all(|line| line.icon.is_some()), "every line has a picture of the app's own set");
        let close = menu.groups.last().and_then(|group| group.first()).expect("the last group is Close pane");
        assert!(close.destructive && close.key == "close", "Close pane ends the pane, so it is in the red of the theme");
    });
}

#[gpui_kit::test]
fn the_lines_are_drawn_in_the_order_of_the_model_one_pitch_apart_and_one_separator_between_groups(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let _editor = name_an_editor(cx, handle, &view);
    open_menu(cx, handle, &view, 1, PaneMenuKind::Screen);
    let groups = keys_of(cx, &view, 1, PaneMenuKind::Screen);
    let found = spots(cx, handle, "pane-menu-");
    let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
    let mut separator = None;
    let mut last: Option<String> = None;
    for group in &groups {
        let mut first_of_group = true;
        for key in group {
            let name = format!("pane-menu-{key}");
            assert!(found.contains_key(&name), "{name} is drawn: {:?}", found.keys().collect::<Vec<_>>());
            if let Some(before) = &last {
                let gap = found[&name][1] - found[before][1];
                if first_of_group {
                    assert!(gap > controls::MENU_PITCH + 2.0, "a line is drawn between {before} and {name}: {gap}");
                    match separator {
                        Some(expected) => assert!(near(gap, expected), "every separator has the same gap ({expected} against {gap})"),
                        None => separator = Some(gap),
                    }
                } else {
                    assert!(near(gap, controls::MENU_PITCH), "{before} and {name} are one pitch apart: {gap}");
                }
            }
            first_of_group = false;
            last = Some(name);
        }
    }
    // The words of every line start in one column: the picture takes the same room on each.
    let lefts: Vec<f32> = groups.iter().flatten().map(|key| found[&format!("pane-menu-{key}")][0]).collect();
    assert!(lefts.iter().all(|left| near(*left, lefts[0])), "{lefts:?}");
}

#[gpui_kit::test]
fn the_menu_of_a_thread_has_the_lines_that_apply_to_it_and_no_screen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let _editor = name_an_editor(cx, handle, &view);
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&2].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/w/2".into(), ready: true, session: Some("sess-2".into()) },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();
    // Mended to the new fact (the lines between groups): the lines are held, not the arrangement.
    has_these_lines(
        &keys_of(cx, &view, 2, PaneMenuKind::Screen),
        &["paste", "split-right", "split-down", "float", "float-new", "zoom", "move", "rename", "close", "close-others"],
    );
    // The head's menu has the same lines, and the head's own lines (which are a Thread's) between them and Close.
    let head = keys_of(cx, &view, 2, PaneMenuKind::Head);
    let flat: Vec<&String> = head.iter().flatten().collect();
    for key in ["paste", "split-right", "split-down", "float", "zoom", "move", "close"] {
        assert!(flat.iter().any(|have| have.as_str() == key), "{key} is in a Thread's head menu: {head:?}");
    }
    for key in ["select-all", "open-scrollback", "clear", "restart"] {
        assert!(!flat.iter().any(|have| have.as_str() == key), "{key} is not for a Thread: {head:?}");
    }
    assert_eq!(head.last(), Some(&keys(&[&["close", "close-others"]])[0]), "Close pane and Close other panes are the last group of the head's menu too (b1618)");
}

#[gpui_kit::test]
fn the_head_menu_has_every_line_of_the_screen_menu_in_its_order_and_none_twice(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let _editor = name_an_editor(cx, handle, &view);
    for id in [1, 2, 3, 4] {
        let screen: Vec<String> = keys_of(cx, &view, id, PaneMenuKind::Screen).into_iter().flatten().collect();
        let head: Vec<String> = keys_of(cx, &view, id, PaneMenuKind::Head).into_iter().flatten().collect();
        let mut rest = head.iter();
        for key in &screen {
            assert!(rest.any(|have| have == key), "pane {id}: {key} of the screen's menu is in the head's, after the one before it: {head:?}");
        }
        let mut seen = std::collections::BTreeSet::new();
        for key in &head {
            assert!(seen.insert(key), "pane {id}: {key} is said once in the head's menu: {head:?}");
        }
        // Mended to the new fact (b1618): the last line is `Close other panes` where the pane has company (1, 2, 3), and Close pane for the one that is alone (4).
        assert_eq!(head.last().map(String::as_str), Some(if id == 4 { "close" } else { "close-others" }), "pane {id}");
    }
    // The pane that is all its tab has cannot be broken out of it. MENDED to the new fact: the way out into a tab of its own is a place of the list that `Move to…` opens, and no line of the menu.
    let places = |cx: &mut TestAppContext, id: PaneId| -> Vec<String> { cx.update(|cx| view.read(cx).move_places(id, cx).into_iter().flatten().map(|line| line.key).collect()) };
    let alone = places(cx, 4);
    assert!(!alone.iter().any(|key| key == "break-out"), "{alone:?}");
    let shared = places(cx, 1);
    assert!(shared.iter().any(|key| key == "break-out"), "{shared:?}");
}

#[gpui_kit::test]
fn the_menu_of_a_float_returns_it_and_has_no_zoom_and_the_head_menu_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    let _editor = name_an_editor(cx, handle, &view);
    // Mended to the new fact (the lines between groups): b2273 stands (`New floating pane` after Dock pane), the arrangement of the groups is not held.
    has_these_lines(
        &keys_of(cx, &view, 2, PaneMenuKind::Screen),
        &["paste", "select-all", "split-right", "split-down", "float-return", "float-new", "move", "rename", "find", "open-scrollback", "clear", "reset", "restart", "close", "close-others"],
    );
    open_menu(cx, handle, &view, 2, PaneMenuKind::Head);
    let names = drawn(cx, handle, "pane-menu-");
    assert!(names.contains(&"pane-menu-float-return".to_string()) && !names.contains(&"pane-menu-zoom".to_string()), "{names:?}");
}

#[gpui_kit::test]
fn the_line_that_closes_the_pane_says_that_the_tab_goes_with_a_pane_that_is_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let _editor = name_an_editor(cx, handle, &view);
    open_menu(cx, handle, &view, 4, PaneMenuKind::Screen);
    cx.update(|cx| {
        let says = view.read(cx).pane_menu.as_ref().map(|menu| menu.says.clone()).unwrap_or_default();
        assert!(says.ends_with("Close pane (closes tab)"), "{says}");
    });
    // A pane that has company in its tab says nothing of the kind.
    open_menu(cx, handle, &view, 1, PaneMenuKind::Screen);
    cx.update(|cx| {
        let says = view.read(cx).pane_menu.as_ref().map(|menu| menu.says.clone()).unwrap_or_default();
        assert!(!says.contains("closes tab"), "{says}");
    });
}

#[gpui_kit::test]
fn each_line_of_the_menu_does_what_its_words_and_keys_say(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let _editor = name_an_editor(cx, handle, &view);
    let leaves = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).tabs[0].root.leaves());

    // Zoom pane: the pane fills its tab, and the line says Unzoom pane the next time.
    open_menu(cx, handle, &view, 1, PaneMenuKind::Screen);
    click(cx, handle, "pane-menu-", "pane-menu-zoom");
    settle(cx, handle);
    cx.update(|cx| assert_eq!(view.read(cx).tabs[0].zoomed, Some(1), "the line zoomed the pane"));
    open_menu(cx, handle, &view, 1, PaneMenuKind::Screen);
    let names = drawn(cx, handle, "pane-menu-");
    assert!(names.contains(&"pane-menu-unzoom".to_string()) && !names.contains(&"pane-menu-zoom".to_string()), "{names:?}");
    click(cx, handle, "pane-menu-", "pane-menu-unzoom");
    settle(cx, handle);
    cx.update(|cx| assert_eq!(view.read(cx).tabs[0].zoomed, None, "and Unzoom pane puts it back"));

    // Find: the find bar of the pane's screen opens, in the pane the menu is of.
    cx.update(|cx| assert!(view.read(cx).panes[&2].view.read(cx).find.is_none()));
    open_menu(cx, handle, &view, 2, PaneMenuKind::Screen);
    click(cx, handle, "pane-menu-", "pane-menu-find");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.panes[&2].view.read(cx).find.is_some(), "the line opened the find bar of the pane it is of");
        assert_eq!(ws.tabs[0].focused, 2, "and the keyboard is in that pane");
        assert!(ws.panes[&1].view.read(cx).find.is_none());
    });

    // Close pane: a plain pane ends at once, and the others stay.
    open_menu(cx, handle, &view, 3, PaneMenuKind::Screen);
    click(cx, handle, "pane-menu-", "pane-menu-close");
    settle(cx, handle);
    assert_eq!(leaves(cx), vec![1, 2], "the line closed the pane it is of");
    cx.update(|cx| assert!(view.read(cx).pane_menu.is_none(), "and the menu is put away"));
}

#[gpui_kit::test]
fn the_split_lines_split_the_pane_the_menu_is_of_and_the_head_menu_has_them_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[4]]);
    let _editor = name_an_editor(cx, handle, &view);
    // The head of a pane that has room has the two buttons: the head's menu does not say them again beside the menu's own.
    open_menu(cx, handle, &view, 1, PaneMenuKind::Head);
    let names = drawn(cx, handle, "pane-menu-");
    for name in ["pane-menu-split-right", "pane-menu-split-down"] {
        assert_eq!(names.iter().filter(|have| have.as_str() == name).count(), 1, "{name} once: {names:?}");
    }
    click(cx, handle, "pane-menu-", "pane-menu-split-right");
    // The pane that the split made is of a server that does not exist: the window is told so, as the other tests of the splits tell it.
    cx.update(|cx| {
        view.update(cx, |ws, _| {
            for id in ws.tabs.iter().flat_map(|tab| tab.root.leaves()) {
                ws.session.unregister(id);
            }
        })
    });
    settle(cx, handle);
    cx.update(|cx| {
        let leaves = view.read(cx).tabs[0].root.leaves();
        assert_eq!(leaves.len(), 3, "a split to the right made a pane");
        assert_eq!((leaves[0], leaves[2]), (1, 2), "and it stands in the place of the pane, which the menu was of: {leaves:?}");
    });
}

#[gpui_kit::test]
fn a_line_that_cannot_be_used_is_greyed_with_its_tip_on_a_mac_and_left_out_of_the_menu_of_a_pc(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5], &[6]]);
    let _editor = name_an_editor(cx, handle, &view);
    cx.update(|cx| {
        let ws = view.read(cx);
        // A pane that can pop out has the line in both.
        for windows in [false, true] {
            let float = ws.pane_facts_as(windows, 1, PaneMenuKind::Screen, cx).float.expect("a pane with company can pop out");
            assert!(float.enabled, "windows {windows}: {float:?}");
        }
        // MENDED to the new fact (`Hand::is_never`): pane 6 is all its tab has, and no change of the floats makes it a pane that can pop out, so neither menu has a line for it, greyed or not.
        for windows in [false, true] {
            assert!(ws.pane_facts_as(windows, 6, PaneMenuKind::Screen, cx).float.is_none(), "windows {windows}: a pane that can never pop out has no line");
        }
    });
    // A tab that keeps three floats already can have one more when one of them goes: the line stays, greyed, on a Mac, and a PC's menu leaves it out.
    run(cx, handle, &view, |ws, window, cx| {
        for id in [2, 3, 4] {
            assert!(ws.pop_out(id, window, cx), "pane {id} pops out");
        }
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        let mac = ws.pane_facts_as(false, 5, PaneMenuKind::Screen, cx);
        let float = mac.float.as_ref().expect("a Mac's menu has the line, greyed");
        assert!(!float.enabled && float.why_not == Some("A tab keeps three floating panes at most"), "{float:?}");
        let pc = ws.pane_facts_as(true, 5, PaneMenuKind::Screen, cx);
        assert!(pc.float.is_none(), "a PC's menu leaves out a line that cannot be used, and says no grey word of why");
        for line in [&pc.float, &pc.scrollback, &pc.restart].into_iter().flatten() {
            assert!(line.enabled, "{} is greyed in the menu of a PC", line.label);
        }
    });
}

#[test]
fn the_rule_that_leaves_a_greyed_line_out_is_a_pc_s_alone_and_never_takes_a_line_that_can_be_used() {
    let line = |enabled| super::menus::MenuLine { enabled, ..super::menus::MenuLine::new("Restart shell", "restart", "", super::menus::LineDo::Pane(PaneDo::Restart)) };
    assert!(super::menus::drawn_as(false, &line(false)), "a Mac draws it greyed");
    assert!(!super::menus::drawn_as(true, &line(false)), "a PC leaves it out");
    assert!(super::menus::drawn_as(true, &line(true)) && super::menus::drawn_as(false, &line(true)), "a line that can be used is drawn on both");
}
