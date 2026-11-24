//! The pane that a card of the Board speaks for when nothing in its tab asks, fails or works (b1471). The stack of the card stands the pane that names the tab in front (`naming_pane`,
//! b1457), and so must every word and every button of the card: a Thread with a page beside it that has the keyboard is the Thread's card, but its foot, its state, its pane and the
//! pane that its Answer goes to were the page's, which has no agent of its own to speak of. The windows are of GPUI's test platform with plain panes that say how they stand.

use super::names_tests::{Opened, attach_seen_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

const THREAD: PaneId = 1;
const PAGE: PaneId = 2;

/// One tab: the Thread of an agent that finished its turn (pane 1, seen) and a page beside it (pane 2) that has the keyboard. The page is a pane that has said nothing, and the tab is called
/// by the Thread.
fn a_thread_with_a_page_that_has_the_keyboard(cx: &mut TestAppContext) -> Opened {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let done = pane_info(THREAD, "claude", Some(status_of(AgentState::Done, "Done", "fix the build", 1)));
        attach_seen_tab(&mut ws, &done, Some("fix the build"), window, cx);
        let page = ws.attach_pane(&pane_info(PAGE, "zsh", None), window, cx);
        ws.session.unregister(page);
        if let Some(held) = ws.panes.get_mut(&page) {
            held.attention = false;
            held.page = true;
        }
        let root = std::mem::replace(&mut ws.tabs[0].root, Node::Leaf(page));
        ws.tabs[0].root = Node::Split { axis: Axis::Columns, ratio: 0.5, placed: false, first: Box::new(root), second: Box::new(Node::Leaf(page)) };
        ws.tabs[0].focused = page;
        ws.active = 0;
        ws
    })
}

#[gpui_kit::test]
fn a_card_whose_tab_has_a_page_with_the_keyboard_speaks_for_the_thread_that_names_the_tab(cx: &mut TestAppContext) {
    let opened = a_thread_with_a_page_that_has_the_keyboard(cx);
    let (_, handle, workspace) = &opened;
    let (named, kept) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.naming_pane(&ws.tabs[0]), ws.tabs[0].focused)
    });
    assert_eq!((named, kept), (THREAD, PAGE), "the Thread names the tab and the keyboard is in the page");

    open(cx, &opened);
    let (pane, state, foot) = workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        let face = ws.inbox_face(0, &laid, &agents, &titles, overview, false, cx);
        (face.pane, face.state, face.foot.clone())
    });
    assert_eq!(pane, Some(THREAD), "nothing in the tab asks, fails or works: the card speaks for the pane in front of its stack, the Thread");
    assert_eq!(state, Some(rail::Look::Done), "its agent finished, as the Thread's agent did, and not as the page, which has none, says nothing");
    assert!(foot.starts_with("Done"), "the foot says how long the Thread has been done, as the card of a Thread alone does: {foot:?}");

    // The Answer of a card that nothing asks of any more goes to the pane in front of it, the Thread's, and not to the page that has the keyboard.
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.board_do(Act::Answer, 0, window, cx))).expect("the window is open");
    let kept = cx.update(|cx| workspace.read(cx).tabs[0].focused);
    assert_eq!(kept, THREAD, "the press brought the Thread, which the card stands for, to the keyboard");
}
