use super::*;

#[test]
fn slice_spans_keeps_total_height_and_item_positions_exact() {
    for gap in [0.0, CARD_GAP_Y] {
        let heights: Vec<f32> = (0..100).map(|ix| if ix % 5 == 0 { KID_REST_H } else { REST_H }).collect();
        let full = heights.iter().sum::<f32>() + gap * (heights.len() - 1) as f32;
        for view_top in [0.0, 400.0, 1800.0, 6000.0, 15000.0] {
            let (first, last, before, after) = slice_spans(&heights, CARD_GAP_Y, gap, view_top, 700.0);
            if first >= last {
                assert!((before - full).abs() < 1e-2 && after == 0.0, "{view_top}: {before} vs {full}");
            } else {
                let mid = heights[first..last].iter().sum::<f32>() + gap * (last - first - 1) as f32;
                let total = (if before > 0.0 { before + gap } else { 0.0 })
                    + mid
                    + (if after > 0.0 { gap + after } else { 0.0 });
                assert!((total - full).abs() < 1e-2, "{view_top}: {total} vs {full}");
            }
        }
    }
}

#[cfg(feature = "offscreen")]
mod window_tests {
    use super::*;
    use crate::workspace::popover_kit;
    use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

    type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

    // An agent that has said nothing yet (the process poll says `claude`): a plain shell has no card on the Board or row in the List since
    // S3-12, and these tests are of how many rows and cards a window of many draws.
    fn agent(id: u32) -> PaneInfo {
        PaneInfo {
            id,
            pid: id + 100,
            cols: 80,
            rows: 24,
            scrollback: 100,
            process: "claude".to_string(),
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

    fn window_of(cx: &mut TestAppContext, agents: u32) -> Opened {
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
            let mut ws = Workspace::new(scheme, Config::default(), session, State::default(), None, machines, window, cx);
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
            for n in 1..=agents {
                let id = ws.attach_pane(&agent(n), window, cx);
                ws.session.unregister(id);
                let tab = ws.next_tab;
                ws.next_tab += 1;
                ws.tabs.push(Tab {
                    id: tab,
                    root: Node::Leaf(id),
                    focused: id,
                    name: Some(format!("agent {n}")),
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

    fn scroll_to(cx: &mut TestAppContext, (_, handle, workspace): &Opened, down: f32) {
        handle
            .update(cx, |_, _, cx| {
                workspace.update(cx, |ws, cx| {
                    let overview = ws.overview.as_ref().expect("the overview is open");
                    let to = gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-down));
                    // three lanes (build6_board_lanes): the page of the Board only goes sideways, its lanes scroll by themselves.
                    match overview.mode {
                        ViewMode::Board => overview.inbox.lanes.iter().for_each(|lane| lane.set_offset(to)),
                        _ => overview.scroll.set_offset(to),
                    }
                    cx.notify();
                });
            })
            .expect("the window is open");
    }

    #[gpui_kit::test]
    fn the_list_of_the_overview_draws_only_the_rows_in_view(cx: &mut TestAppContext) {
        let opened = window_of(cx, 100);
        let (_, handle, workspace) = &opened;
        handle
            .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_overview_in(ViewMode::List, window, cx)))
            .expect("the window is open");

        let at_top = popover_kit::spots(cx, *handle, "overview-card-");
        assert!(at_top.contains_key("overview-card-0"), "the first row of the List is drawn at the top");
        assert!(!at_top.contains_key("overview-card-99"), "the last row of the List is not drawn at the top");
        assert!(at_top.len() <= 40, "only the visible slice of the List is built, got {}", at_top.len());

        // the List in wide rows (build6_board_decide): a row is 72 points and not 36, so 100 of them are 7,200 long and the old 5,000 was no
        // longer the bottom; the page is taken past its end, as a wheel that goes on does, and stops where the layout says it ends.
        scroll_to(cx, &opened, 20_000.0);
        let at_bottom = popover_kit::spots(cx, *handle, "overview-card-");
        assert!(at_bottom.contains_key("overview-card-99"), "the last row of the List is drawn at the bottom");
        assert!(!at_bottom.contains_key("overview-card-0"), "the first row of the List is not drawn at the bottom");
        assert!(at_bottom.len() <= 40, "only the visible slice of the List is built at the bottom, got {}", at_bottom.len());

        // The Board also slices its cards to the visible viewport.
        handle
            .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_overview_mode(ViewMode::Board, window, cx)))
            .expect("the window is open");
        let board_top = popover_kit::spots(cx, *handle, "overview-card-");
        assert!(board_top.contains_key("overview-card-0"), "the first card of the Board is drawn at the top");
        assert!(!board_top.contains_key("overview-card-99"), "the last card of the Board is not drawn at the top");
        assert!(board_top.len() <= 25, "only the visible slice of the Board is built at the top, got {}", board_top.len());

        scroll_to(cx, &opened, 15000.0);
        let board_bottom = popover_kit::spots(cx, *handle, "overview-card-");
        assert!(board_bottom.contains_key("overview-card-99"), "the last card of the Board is drawn at the bottom");
        assert!(!board_bottom.contains_key("overview-card-0"), "the first card of the Board is not drawn at the bottom");
        assert!(board_bottom.len() <= 25, "only the visible slice of the Board is built at the bottom, got {}", board_bottom.len());
    }
}
