use super::*;

#[test]
fn strip_and_sidebar_skip_building_when_not_on_screen() {
    assert!(strip_is_drawn(false, false));
    assert!(!strip_is_drawn(true, false));
    assert!(!strip_is_drawn(false, true));
    assert!(!strip_is_drawn(true, true));

    assert!(sidebar_rows_drawn(true, false, false));
    assert!(!sidebar_rows_drawn(false, false, false));
    assert!(!sidebar_rows_drawn(true, true, false));
    assert!(!sidebar_rows_drawn(true, false, true));
}

#[cfg(feature = "offscreen")]
mod window_tests {
    use super::*;
    use crate::workspace::popover_kit;
    use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

    type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

    fn shell(id: u32) -> PaneInfo {
        PaneInfo {
            id,
            pid: id + 100,
            cols: 80,
            rows: 24,
            scrollback: 100,
            process: "zsh".to_string(),
            cwd: Some("/tmp/project".to_string()),
            title: None,
            exited: None,
            status: None,
            name: None,
            ports: Vec::new(),
            parent: None,
            children: Vec::new(),
            manager: false,
            tab: None,
        }
    }

    fn window_of(cx: &mut TestAppContext, shells: u32, tabs_mode: crate::config::TabsLayout) -> Opened {
        let guard = crate::probe::lock_window();
        let options = gpui_kit::WindowOptions {
            window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
                gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
                gpui_kit::size(gpui_kit::px(1280.0), gpui_kit::px(800.0)),
            ))),
            ..Default::default()
        };
        let make = move |window: &mut Window, cx: &mut Context<Workspace>| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let config = Config {
                tabs: tabs_mode,
                ..Default::default()
            };
            let mut ws = Workspace::new(scheme, config, session, State::default(), None, machines, window, cx);
            ws._scan = None;
            ws._quiet = None;
            ws._news = None;
            ws.files.watch = None;
            ws.projects.watch = None;
            ws.browser = crate::workspace::browser_view::Browser::new(cx);
            ws.runs = crate::workspace::schedules::Runs::default();
            let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
            for id in ids {
                ws.session.unregister(id);
            }
            ws.tabs.clear();
            ws.panes.clear();
            for n in 1..=shells {
                let id = ws.attach_pane(&shell(n), window, cx);
                ws.session.unregister(id);
                let tab = ws.next_tab;
                ws.next_tab += 1;
                ws.tabs.push(Tab {
                    id: tab,
                    root: Node::Leaf(id),
                    focused: id,
                    name: Some(format!("shell {n}")),
                    kept_with: None,
                    pinned: false,
                    zoomed: None,
                });
            }
            ws.active = 0;
            ws
        };
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| make(window, cx))).expect("a window")
        });
        (guard, handle, view)
    }

    #[gpui_kit::test]
    fn a_vertical_tab_bar_builds_no_horizontal_chip(cx: &mut TestAppContext) {
        let (_guard, handle, workspace) = window_of(cx, 30, crate::config::TabsLayout::Vertical);
        let side_boxes = popover_kit::spots(cx, handle, "side-tab-");
        assert!(side_boxes.contains_key("side-tab-0"), "the sidebar draws the top rows");
        assert_eq!(strip_chips_built(), 0, "the horizontal strip builds no chips when tabs are vertical");
        let strip_boxes = popover_kit::spots(cx, handle, "tab-");
        assert!(!strip_boxes.contains_key("tab-0"), "no horizontal tab chip is drawn in vertical mode");

        // When the overview covers the window in vertical mode, the sidebar rows under it are not built either.
        handle
            .update(cx, |_, window, cx| {
                workspace.update(cx, |ws, cx| ws.open_overview_in(overview::ViewMode::Board, window, cx));
            })
            .expect("the window is open");
        let covered_side = popover_kit::spots(cx, handle, "side-tab-");
        assert!(covered_side.is_empty(), "the sidebar builds no tab rows while covered by the overview");
        assert_eq!(strip_chips_built(), 0, "still no horizontal chips built while overview is open");
    }
}
