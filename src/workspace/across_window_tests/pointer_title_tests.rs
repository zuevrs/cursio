//! A cut of the pointer is no name for a Thread in the places of the window that name one (`fix181_agents_by_hand`, t3, b715), through a switch that is made as
//! a person makes it. The tab, the list of tabs (`Go to a tab`), the window's title and the rail's line all read what `tab_label` and `Terminal::heading`
//! say, and `terminal_across_tests::pointer_title` holds the pane alone; this is the window: the one name that they share.

use super::*;

/// What the places of the window that name the Thread of `pane` say: the tab, the head, the cards of the overview and the rows of `Go to a tab`.
fn names_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> (String, String, Vec<String>, Vec<String>) {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let (tab, _) = ws.tab_label(0, cx);
        let head = ws.panes[&pane].terminal.read(cx).heading();
        let agents = ws.agents(cx);
        let cards = ws.tab_titles(&agents, cx);
        let rows = ws.tab_entries(cx).into_iter().map(|entry| entry.title).collect();
        (tab, head, cards, rows)
    })
}

#[gpui_kit::test]
fn a_cut_of_the_pointer_is_no_name_in_the_tab_the_list_of_tabs_the_window_or_the_head(cx: &mut TestAppContext) {
    let _store = no_accounts("across-pointer-title");
    let scene = after_a_turn(cx, "across-pointer-title", How::Fine, "");
    let codex = go_on_with(cx, &scene, "codex");
    comes_up(cx, &scene, codex, "Codex", "across-pointer-title-codex");
    let (prelude, _) = pointer_state(cx, &scene, codex);
    let prelude = prelude.expect("the pointer waits for the first words");
    let pointer = handoff::pointer_of_prelude(&prelude).expect("a pointer").to_string();
    // The person's first words go with the pointer, and then a second message of their own: the agent names the session after the first.
    let first = [
        Event::User { text: format!("{prelude}\n\nand 17 times 29?"), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "493".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    hear(cx, &scene, codex, &first);
    hear(cx, &scene, codex, &[Event::User { text: "and 17 times 31?".into(), queued: false, files: Vec::new() }, Event::Started]);
    // What every place says while nothing has named the session: the names that they must keep.
    let before = names_of(cx, &scene, codex);
    let cut: String = pointer.chars().take(77).collect();
    names_the_session(cx, &scene, codex, &format!("{}\u{2026}", cut.trim_end()));
    assert_eq!(title_of(cx, &scene, codex), None, "the pane has no title that the pointer made");
    let after = names_of(cx, &scene, codex);
    assert_eq!(after.0, before.0, "the tab, which is also the window's title, is called as it was");
    assert_eq!(after.1, before.1, "the head is too");
    assert_eq!(after.2, before.2, "the cards of the overview");
    assert_eq!(after.3, before.3, "the rows of the list of tabs");
    for name in [&after.0, &after.1].into_iter().chain(&after.2).chain(&after.3) {
        assert!(!name.starts_with("You are continuing"), "a place of the window is called by the pointer: {name:?} in {after:?}");
    }
    // The window's title is made of the tab's name (`sync_window_title` hands `tab_label` to `window_title`).
    assert_eq!(crate::workspace::window_title(None, Some(&after.0)), crate::workspace::window_title(None, Some(&before.0)));
}
