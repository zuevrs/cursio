use super::*;

#[test]
fn row_in_view_includes_only_visible_span_and_overscan() {
    assert!(row_in_view(0.0, 36.0, 0.0, 700.0));
    assert!(row_in_view(700.0 + SIDE_OVERSCAN - 1.0, 36.0, 0.0, 700.0));
    assert!(!row_in_view(700.0 + SIDE_OVERSCAN + 10.0, 36.0, 0.0, 700.0));
    assert!(!row_in_view(0.0, 36.0, 1000.0, 700.0));
    assert!(row_in_view(1000.0 - SIDE_OVERSCAN - 10.0, 36.0, 1000.0, 700.0));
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

    fn window_of(cx: &mut TestAppContext, shells: u32) -> Opened {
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
                tabs: crate::config::TabsLayout::Vertical,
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
    fn the_sidebar_draws_only_the_rows_in_view(cx: &mut TestAppContext) {
        let (_guard, handle, workspace) = window_of(cx, 100);
        let at_top = popover_kit::spots(cx, handle, "side-tab-");
        assert!(at_top.contains_key("side-tab-0"), "the first tab is drawn at the top");
        assert!(!at_top.contains_key("side-tab-99"), "the last tab is not drawn while at the top");
        assert!(at_top.len() <= 30, "only the visible slice is built at the top, got {}", at_top.len());

        // Scroll to the bottom of the 100-tab sidebar list.
        handle
            .update(cx, |_, _, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.sidebar.scroll.set_offset(point(px(0.0), px(-4000.0)));
                    cx.notify();
                });
            })
            .expect("the window is open");
        let at_bottom = popover_kit::spots(cx, handle, "side-tab-");
        assert!(at_bottom.contains_key("side-tab-99"), "the last tab is drawn at the bottom");
        assert!(!at_bottom.contains_key("side-tab-0"), "the first tab is not drawn while at the bottom");
        assert!(at_bottom.len() <= 30, "only the visible slice is built at the bottom, got {}", at_bottom.len());

        // Selecting a tab in the middle scrolls it into view and draws it on that frame.
        handle
            .update(cx, |_, window, cx| {
                workspace.update(cx, |ws, cx| ws.select_tab_at(50, window, cx));
            })
            .expect("the window is open");
        let at_mid = popover_kit::spots(cx, handle, "side-tab-");
        assert!(at_mid.contains_key("side-tab-50"), "the newly selected middle tab is drawn");
        assert!(at_mid.len() <= 30, "only the visible slice is built in the middle, got {}", at_mid.len());
    }
}
