//! No line of the menu of a pane is bare: every line that the window makes for a Terminal, for a Thread, for a pane with company, for the only pane of a tab and for a float has a picture
//! (a fact that is only told, `HeaderMenuDo::Info`, is the one without), and so does every place of the list that `Move to…` opens. The acts that only a head makes are held in
//! `menus::tests` (`every_act_that_a_line_of_the_head_can_have...`); this walks the lines as the window makes them, so that a line that a maker adds without a picture is found here.

use super::float_window_tests::{open, run};
use super::menus::{LineDo, MenuLine, PaneMenuKind, pane_menu_lines};
use super::pane_view::HeaderMenuDo;
use super::*;
use crate::palette::Command;
use gpui_kit::TestAppContext;

/// The lines of both menus of the pane `id`, as the window makes them.
fn menus_of(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId) -> Vec<(PaneMenuKind, MenuLine)> {
    cx.update(|cx| {
        let ws = view.read(cx);
        [PaneMenuKind::Screen, PaneMenuKind::Head]
            .into_iter()
            .flat_map(|kind| pane_menu_lines(kind, ws.pane_facts(id, kind, cx)).groups.into_iter().flatten().map(move |line| (kind, line)))
            .collect()
    })
}

#[gpui_kit::test]
fn every_line_of_every_menu_that_a_pane_has_has_a_picture(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    // Pane 2 is a Thread of an agent that has a session, pane 1 is a float, pane 3 is a shell with company, pane 4 is the only pane of its tab.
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
    run(cx, handle, &view, |ws, window, cx| {
        ws.focus_pane(1, window, cx);
        ws.run_command(Command::PopOutPane, window, cx);
    });
    for id in [1, 2, 3, 4] {
        let lines = menus_of(cx, &view, id);
        assert!(lines.len() > 8, "pane {id} has a menu: {} lines", lines.len());
        for (kind, line) in lines {
            let fact = matches!(line.what, LineDo::Head(HeaderMenuDo::Info));
            assert_eq!(line.icon.is_none(), fact, "pane {id}, the menu {kind:?}: {} has no picture", line.key);
        }
    }
    // The places that `Move to…` opens: the tabs, and the places that are new. Each has a picture.
    for id in [1, 2, 3, 4] {
        let places = cx.update(|cx| view.read(cx).move_places(id, cx));
        let lines: Vec<&MenuLine> = places.iter().flatten().collect();
        assert!(!lines.is_empty(), "pane {id} has somewhere to go");
        assert!(lines.iter().all(|line| line.icon.is_some()), "pane {id}: every place of the list has a picture: {lines:?}");
    }
}

#[gpui_kit::test]
fn a_pane_that_can_never_float_has_no_float_line_and_the_line_that_starts_a_float_stays(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let has = |cx: &mut TestAppContext, id: PaneId, key: &str| menus_of(cx, &view, id).iter().any(|(_, line)| line.key == key);
    // The only pane of a tab is the split of its tab: it cannot pop out, and a line that cannot apply is left out. `New floating pane` starts a pane that was never in the split, so it is there.
    assert!(!has(cx, 4, "float") && has(cx, 4, "float-new"));
    assert!(has(cx, 1, "float") && has(cx, 1, "float-new"));
}

#[gpui_kit::test]
fn the_list_of_places_has_the_other_tabs_and_a_tab_of_its_own_only_for_a_pane_that_has_company(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let keys = |cx: &mut TestAppContext, id: PaneId| -> Vec<Vec<String>> {
        cx.update(|cx| view.read(cx).move_places(id, cx).into_iter().map(|group| group.into_iter().map(|line| line.key).collect()).collect())
    };
    // A pane with company: the other tab, then a line between it and the place that is new.
    assert_eq!(keys(cx, 1), [vec!["move-1".to_string()], vec!["break-out".to_string()]]);
    // The only pane of a tab is in a tab of its own already: only the other tab.
    assert_eq!(keys(cx, 4), [vec!["move-0".to_string()]]);
}
