//! Window and unit tests for helpers started by an `omp --mode rpc` Manager Thread (and Claude Code / Codex Manager Threads)
//! joining the Manager's tab (`kids_beside`) across live appearance, `Reply::Panes` reconnect/watch lists, `Workspace::restore`
//! strays, late `News::Parent`, and `News::Named`.

use super::*;
use crate::config::{State, TabState};
use crate::workspace::door_tests::{pane_info, quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A helper pane started by `parent` (a launched pane id `>= wire::LAUNCHED_FROM`), running `process` and named `name`.
fn helper_of(parent: Option<PaneId>, id: PaneId, process: &str, name: &str) -> PaneInfo {
    PaneInfo {
        parent,
        process: process.to_string(),
        name: Some(name.to_string()),
        ..pane_info(id)
    }
}

/// Opens a window of `size` points with `tabs`, the first pane of `tabs[manager_tab]` running `process` as a Manager. The window follows the
/// rule these tests are about, `helpers_open = "beside"`: a helper joins its Manager's tab (the default is a tab of its own for each helper,
/// which `kids_beside`'s own tests pin).
fn open_manager(cx: &mut TestAppContext, size: (f32, f32), tabs: &[&[PaneId]], manager_tab: usize, process: &str) -> Opened {
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|ids| ids.to_vec()).collect();
    let lead = tabs[manager_tab][0];
    let proc_name = process.to_string();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.orchestration.helpers_open = crate::config::HelpersOpen::Beside;
        for (ix, ids) in tabs.iter().enumerate() {
            let title = if ix == manager_tab { proc_name.clone() } else { format!("tab {ix}") };
            tab_of(&mut ws, ids, &title, window, cx);
        }
        ws.active = manager_tab;
        ws
    });
    cx.update(|cx| {
        workspace.read(cx).panes[&lead]
            .terminal
            .clone()
            .update(cx, |terminal, _| terminal.process = Some(process.to_string()));
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(size.0), gpui_kit::px(size.1)));
        window.bounds_changed(cx);
        workspace.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    (guard, handle, workspace)
}

fn shape(node: &Node) -> String {
    match node {
        Node::Leaf(id) => id.to_string(),
        Node::Split { axis, first, second, .. } => {
            format!("({} {} {})", shape(first), if *axis == Axis::Columns { "|" } else { "/" }, shape(second))
        }
    }
}

fn has_the_keys(ws: &Workspace, id: PaneId, window: &Window, cx: &gpui_kit::App) -> bool {
    ws.panes[&id].focus_handle(cx).is_focused(window)
}

fn read<T>(cx: &mut TestAppContext, opened: &Opened, what: impl FnOnce(&Workspace, &Window, &gpui_kit::App) -> T) -> T {
    let (_, handle, workspace) = opened;
    let mut out = None;
    cx.update_window(*handle, |_, window, cx| {
        window.render_frame(cx);
        out = Some(what(workspace.read(cx), window, cx));
    })
    .unwrap();
    out.expect("read")
}

#[gpui_kit::test]
fn omp_manager_thread_puts_first_two_helpers_beside_it_and_third_in_a_tab_keeping_names_and_cards(cx: &mut TestAppContext) {
    // Matches the owner's 1710x1073 window with 3 tabs (`~` shell, Codex, `omp` Manager Thread in pane 4) when `omp-1`, `omp-2`,
    // and `omp-3` are started via omp's `xd://agent_start` host tool (`LAUNCHED_FROM + 0..2`).
    let opened = open_manager(cx, (1710.0, 1073.0), &[&[1], &[3], &[4]], 2, "omp");
    let k1 = crate::wire::LAUNCHED_FROM;
    let k2 = crate::wire::LAUNCHED_FROM + 1;
    let k3 = crate::wire::LAUNCHED_FROM + 2;

    // 1. First helper (`omp-1`) arrives via `News::Appeared` with `info.parent = Some(4)` (even before `parent_panes` was pre-seeded).
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| {
            ws.adopt(&helper_of(Some(4), k1, "omp", "omp-1"), window, cx);
            ws.session.unregister(k1);
        });
        window.render_frame(cx);
    })
    .unwrap();

    read(cx, &opened, |ws, window, cx| {
        assert_eq!(ws.tabs.len(), 3, "omp-1 joins the Manager's tab instead of opening a 4th tab");
        assert_eq!(shape(&ws.tabs[2].root), format!("(4 | {k1})"));
        assert_eq!((ws.active, ws.tabs[2].focused), (2, 4), "Manager keeps the active tab and focus");
        assert!(has_the_keys(ws, 4, window, cx) && !has_the_keys(ws, k1, window, cx));
        assert_eq!(ws.tabs[2].zoomed, None);
        assert!(ws.tab_pill.shown().is_none(), "no background tab pill for a helper beside its Manager");
        assert_eq!(ws.session.parent_pane(k1), Some(4), "attach_pane records the parent in session.parent_panes");
        assert_eq!(ws.own_name(k1), Some("omp-1"), "helper in a shared tab keeps its own_name");
        assert_eq!(ws.pane_name(k1, cx), "omp-1");
        assert_eq!(ws.pane_name(4, cx), "omp", "the Manager's tab keeps the Manager's name");
    });

    // 2. Second helper (`omp-2`) arrives: because `k1`'s parent was recorded in `session.parent_panes`, `beside` finds `k1` as the
    // first child of pane 4 and splits `k1` in `Axis::Rows` so the right half is a column `(k1 / k2)`.
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| {
            ws.adopt(&helper_of(Some(4), k2, "omp", "omp-2"), window, cx);
            ws.session.unregister(k2);
        });
        window.render_frame(cx);
    })
    .unwrap();

    read(cx, &opened, |ws, window, cx| {
        assert_eq!(ws.tabs.len(), 3, "omp-2 also stays inside the Manager's tab");
        assert_eq!(shape(&ws.tabs[2].root), format!("(4 | ({k1} / {k2}))"));
        let (m_rect, k1_rect, k2_rect) = (
            ws.layout.rect_of(4).expect("manager drawn"),
            ws.layout.rect_of(k1).expect("omp-1 drawn"),
            ws.layout.rect_of(k2).expect("omp-2 drawn"),
        );
        assert_eq!((k1_rect.x, k1_rect.w), (k2_rect.x, k2_rect.w), "omp-1 and omp-2 share the right column");
        assert!(k1_rect.bottom() < k2_rect.y, "omp-1 is above omp-2");
        assert_eq!(m_rect.h, k1_rect.h + GAP + k2_rect.h, "Manager spans the full height on the left");
        assert!(has_the_keys(ws, 4, window, cx));
        assert!(ws.tab_pill.shown().is_none());

        // Step 4 verification: family card (`chat_family`), rail rows (`agents`), and tab hover card (`program_lines`) all name
        // `omp-1` and `omp-2` distinctly while both share the Manager's tab.
        let bar = ws.chat_family(4, cx);
        let family_names: Vec<_> = bar.kids.iter().map(|kid| (kid.pane, kid.name.as_str())).collect();
        assert_eq!(family_names, vec![(k1, "omp-1"), (k2, "omp-2")], "chat_family lists both helpers by own_name");

        let agents = ws.agents(cx);
        let places: Vec<_> = agents
            .iter()
            .filter(|a| [4, k1, k2].contains(&a.key.1))
            .map(|a| (a.key.1, a.place.as_deref()))
            .collect();
        assert!(
            places.contains(&(4, Some("omp")))
                && places.contains(&(k1, Some("omp-1")))
                && places.contains(&(k2, Some("omp-2"))),
            "rail agents carry each helper's own_name: {places:?}"
        );

        let lines: Vec<_> = ws
            .program_lines(2, &agents, cx)
            .into_iter()
            .map(|line| (line.pane, line.called))
            .collect();
        assert!(
            lines.contains(&(4, None))
                && lines.contains(&(k1, Some("omp-1".to_string())))
                && lines.contains(&(k2, Some("omp-2".to_string()))),
            "tab hover card lists the Manager and both helpers with their names: {lines:?}"
        );
    });

    // 3. Third helper (`omp-3`) arrives: the tab already has `BESIDE_MOST` (3) panes, so `omp-3` opens as a new tab behind.
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| {
            ws.adopt(&helper_of(Some(4), k3, "omp", "omp-3"), window, cx);
            ws.session.unregister(k3);
        });
        window.render_frame(cx);
    })
    .unwrap();

    read(cx, &opened, |ws, window, cx| {
        assert_eq!(ws.tabs.len(), 4, "omp-3 opens as a 4th tab behind");
        assert_eq!(shape(&ws.tabs[2].root), format!("(4 | ({k1} / {k2}))"));
        assert_eq!(ws.tabs[3].root.leaves(), vec![k3]);
        assert_eq!((ws.active, ws.tabs[2].focused), (2, 4), "Manager keeps the active tab and focus");
        assert!(has_the_keys(ws, 4, window, cx));
        assert!(ws.tab_pill.shown().is_some(), "the 3rd helper's background tab is announced");
        assert_eq!(ws.tab_started_by(3, cx).as_deref(), Some("omp"));
    });
}

#[gpui_kit::test]
fn claude_and_codex_managers_place_helpers_beside_on_the_same_rule(cx: &mut TestAppContext) {
    for (idx, agent) in ["claude", "codex"].into_iter().enumerate() {
        let base = 8500 + (idx as u32) * 20;
        let lead = base + 1;
        let k1 = crate::wire::LAUNCHED_FROM + 10 + (idx as u32) * 10;
        let k2 = k1 + 1;
        let opened = open_manager(cx, (1440.0, 900.0), &[&[lead]], 0, agent);
        cx.update_window(opened.1, |_, window, cx| {
            opened.2.update(cx, |ws, cx| {
                ws.adopt(&helper_of(Some(lead), k1, agent, "helper-1"), window, cx);
                ws.session.unregister(k1);
                ws.adopt(&helper_of(Some(lead), k2, agent, "helper-2"), window, cx);
                ws.session.unregister(k2);
            });
            window.render_frame(cx);
        })
        .unwrap();
        read(cx, &opened, |ws, window, cx| {
            assert_eq!(ws.tabs.len(), 1, "{agent} keeps both helpers in its tab");
            assert_eq!(shape(&ws.tabs[0].root), format!("({lead} | ({k1} / {k2}))"));
            assert!(has_the_keys(ws, lead, window, cx));
            assert_eq!(ws.own_name(k1), Some("helper-1"));
            assert_eq!(ws.own_name(k2), Some("helper-2"));
        });
    }
}

#[gpui_kit::test]
fn late_parent_news_moves_a_launched_helper_from_its_standalone_tab_beside_its_manager(cx: &mut TestAppContext) {
    let opened = open_manager(cx, (1440.0, 900.0), &[&[4]], 0, "omp");
    let k1 = crate::wire::LAUNCHED_FROM + 50;

    // Suppose `News::Appeared` arrived before `parent` was known (so `k1` initially became a standalone tab behind), and then
    // `News::Parent(k1)` arrives once the server records `(k1, 4)`.
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| {
            ws.adopt(&helper_of(None, k1, "omp", "omp-1"), window, cx);
            ws.session.unregister(k1);
        });
        window.render_frame(cx);
    })
    .unwrap();
    read(cx, &opened, |ws, _, _| {
        assert_eq!(ws.tabs.len(), 2, "without a parent, k1 starts in a second tab");
    });

    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| {
            ws.session.note_parent_pane(k1, 4);
            ws.parent_heard(k1, window, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();

    read(cx, &opened, |ws, window, cx| {
        assert_eq!(ws.tabs.len(), 1, "once News::Parent arrives, the standalone tab collapses into the Manager's tab");
        assert_eq!(shape(&ws.tabs[0].root), format!("(4 | {k1})"));
        assert_eq!((ws.active, ws.tabs[0].focused), (0, 4), "Manager keeps focus");
        assert!(has_the_keys(ws, 4, window, cx));
        assert_eq!(ws.own_name(k1), Some("omp-1"));
    });
}

#[gpui_kit::test]
fn renaming_a_helper_in_a_shared_tab_updates_its_own_name_without_renaming_the_managers_tab(cx: &mut TestAppContext) {
    let opened = open_manager(cx, (1440.0, 900.0), &[&[4]], 0, "omp");
    let k1 = crate::wire::LAUNCHED_FROM + 60;
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| {
            ws.adopt(&helper_of(Some(4), k1, "omp", "omp-1"), window, cx);
            ws.session.unregister(k1);
            ws.on_news(
                News::Named {
                    pane: k1,
                    name: Some("omp-worker-a".to_string()),
                },
                window,
                cx,
            );
        });
        window.render_frame(cx);
    })
    .unwrap();
    read(cx, &opened, |ws, _, cx| {
        assert_eq!(ws.tabs[0].name.as_deref(), Some("omp"), "Manager's tab name is untouched");
        assert_eq!(ws.own_name(k1), Some("omp-worker-a"), "helper's own_name reflects News::Named");
        assert_eq!(ws.pane_name(k1, cx), "omp-worker-a");
    });
}

#[gpui_kit::test]
fn restore_places_stray_helpers_on_the_same_server_beside_their_manager_instead_of_making_tabs(cx: &mut TestAppContext) {
    // Simulates a window opening/restoring against a live server (`same_server = true`) where `state.tabs` only knew about the
    // Manager (`pane 4`) and two helpers (`k1`, `k2`) were started on the server while no window had saved them yet.
    let k1 = crate::wire::LAUNCHED_FROM + 70;
    let k2 = crate::wire::LAUNCHED_FROM + 71;
    let live = vec![
        PaneInfo {
            process: "omp".to_string(),
            name: Some("omp".to_string()),
            ..pane_info(4)
        },
        helper_of(Some(4), k1, "omp", "omp-1"),
        helper_of(Some(4), k2, "omp", "omp-2"),
    ];
    let session = Session::from_panes_for_test(42, live);
    let state = State {
        server_id: 42,
        tabs: vec![TabState {
            root: Node::Leaf(4).to_state(&|_| None),
            focused: 4,
            name: Some("omp".to_string()),
            kept_with: None,
            pinned: false,
            marks: Default::default(),
            zoomed: None,
            managers: vec![4],
            agents: Default::default(),
            floats: Vec::new(),
            panel: None,
        }],
        active: 0,
        ..State::default()
    };
    let (_guard, handle, workspace) = window(cx, move |window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1440.0), gpui_kit::px(900.0)));
        window.bounds_changed(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.orchestration.helpers_open = crate::config::HelpersOpen::Beside;
        ws.session = session;
        ws.restore(&state, window, cx);
        ws.session.unregister(4);
        ws.session.unregister(k1);
        ws.session.unregister(k2);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let ws = workspace.read(cx);
        assert_eq!(ws.tabs.len(), 1, "stray helpers join the Manager's tab on restore instead of opening standalone tabs");
        assert_eq!(shape(&ws.tabs[0].root), format!("(4 | ({k1} / {k2}))"));
        assert_eq!(ws.own_name(k1), Some("omp-1"));
        assert_eq!(ws.own_name(k2), Some("omp-2"));
    })
    .unwrap();
}
