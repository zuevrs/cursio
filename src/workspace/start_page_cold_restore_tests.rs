//! A page that has no Thread of an agent under it (the cold page of a new tab whose agent opens in its own screen, the page of a split of a Terminal) is kept by the layout and comes back
//! as that page over a plain shell, and never as a shell with the page forgotten or as an agent that is not installed. Windows of stand-in panes; no agent runs.

use super::*;

/// What `alpha_has_a_screen` and `alpha_opens_in_its_screen` do, for a window that is not built yet (the window that reads the layout).
fn alpha_in_its_screen(ws: &mut Workspace) {
    let program = crate::testkit::PROGRAM_HERE;
    ws.candidates = vec![Agent { name: "Alpha".to_string(), command: program.to_string(), listed: true, twin: Some(format!("\"$CURSIO_BIN\" acp --name \"Alpha\" -- {program}")) }];
    ws.start_kept.borrow_mut().age(Duration::from_secs(2));
    ws.config.own_screen_agents = vec!["Alpha".to_string()];
}

/// The layout that a window writes, kept for the one tab that holds `page`, as a window that was closed would leave it for a server that is not the one that held the panes.
fn layout_of_the_tab_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, page: PaneId) -> State {
    let mut layout = cx.update(|cx| ws.read(cx).state(cx));
    layout.tabs.retain(|tab| tab.agents.contains_key(&page));
    layout.active = 0;
    layout.server_id = 999_999;
    layout
}

/// A window that reads `layout` as one that is opened again does: the panes are made again, since the server that held them is not there.
fn reopened(cx: &mut TestAppContext, layout: State, cold_agent: bool) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        own_catalogue(&mut ws);
        if cold_agent {
            alpha_in_its_screen(&mut ws);
        }
        ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
        ws.persist = true;
        ws.restore(&layout, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    })
}

#[gpui_kit::test]
fn a_cold_page_is_kept_as_a_page_with_no_line_and_comes_back_cold_over_a_shell_with_no_agent_started(cx: &mut TestAppContext) {
    let home = TestHome::new("cold-restore");
    let (guard, handle, ws) = opened(cx, &home);
    alpha_opens_in_its_screen(cx, &ws);
    let page = new_tab(cx, handle, &ws);
    assert!(is_page(cx, &ws, page) && cx.update(|cx| ws.read(cx).panes[&page].cold_page), "the page is cold");
    let layout = layout_of_the_tab_of(cx, &ws, page);
    let kept = layout.tabs[0].agents[&page].clone();
    assert!(kept.is_bare_page() && kept.cold, "the layout keeps it as a cold page with no line of an agent to begin again: {kept:?}");
    drop(guard);

    let (_second, handle_back, back) = reopened(cx, layout, true);
    frames(cx, handle_back);
    let (leaves, tabs_back) = cx.update(|cx| (back.read(cx).tabs[0].root.leaves(), back.read(cx).tabs.len()));
    assert_eq!((tabs_back, leaves.len()), (1, 1), "the tab is back, with its one pane");
    let again = leaves[0];
    assert!(is_page(cx, &back, again), "the page is the page again, and no shell with the page forgotten");
    assert!(cx.update(|cx| back.read(cx).panes[&again].cold_page), "and it is cold, as it was");
    assert_eq!(line_of(cx, &back, again), "", "no agent was started for it, and no card says that one is not installed");
    assert!(page_of(cx, &back, again).is_some_and(|said| said.contains("alpha lit")), "the tile that is lit is the agent that a new tab takes");
    assert!(cx.update(|cx| back.read(cx).pending_pages.is_empty()), "and nothing waits for it any more");
}

#[gpui_kit::test]
fn the_page_of_a_split_of_a_terminal_comes_back_as_that_page_with_the_terminal_lit(cx: &mut TestAppContext) {
    let home = TestHome::new("split-terminal-restore");
    let (guard, handle, ws) = opened_on_a_shell(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    let layout = {
        let mut layout = cx.update(|cx| ws.read(cx).state(cx));
        layout.active = 0;
        layout.server_id = 999_999;
        layout
    };
    let kept = layout.tabs[0].agents[&page].clone();
    assert!(kept.is_bare_page() && !kept.cold, "the page of a split of a Terminal is kept as a page that is not cold: {kept:?}");
    drop(guard);

    let (_second, handle_back, back) = reopened(cx, layout, false);
    frames(cx, handle_back);
    let leaves = cx.update(|cx| back.read(cx).tabs[0].root.leaves());
    assert_eq!(leaves.len(), 2, "both panes are back");
    let again = *leaves.last().expect("the page stands beside the Terminal");
    assert!(is_page(cx, &back, again) && !cx.update(|cx| back.read(cx).panes[&again].cold_page), "the page is back, and it is the page of a Terminal");
    assert_eq!(line_of(cx, &back, again), "", "over a shell with no agent started");
    assert!(page_of(cx, &back, again).is_some_and(|said| said.contains("terminal lit")), "the Terminal is the tile that is lit");
}

#[gpui_kit::test]
fn a_page_saved_by_a_build_that_wrote_it_as_an_agent_with_no_line_comes_back_as_the_page(cx: &mut TestAppContext) {
    use crate::config::SavedAgent;
    let home = TestHome::new("old-bare-restore");
    let (guard, handle, ws) = opened_on_a_shell(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    let mut layout = layout_of_the_tab_of(cx, &ws, page);
    // What a build before this one wrote for such a page: the name that a pane with no agent is given, and no line.
    layout.tabs[0].agents.insert(page, SavedAgent { agent: "Agent".to_string(), chat: true, page: true, ..SavedAgent::default() });
    drop(guard);

    let (_second, handle_back, back) = reopened(cx, layout, false);
    frames(cx, handle_back);
    let leaves = cx.update(|cx| back.read(cx).tabs[0].root.leaves());
    let again = *leaves.last().expect("a pane");
    assert!(is_page(cx, &back, again), "the page is the page again, and not the card of an agent that is not installed");
}
