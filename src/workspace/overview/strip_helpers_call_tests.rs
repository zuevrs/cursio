//! The chip at the end of a Manager's group in the strip stands for the helpers that are folded behind it (`strip_helpers.rs`). A conversation that stands still in the Thread of one of them
//! would be hidden by it, so the chip wears the mark of the tab (`tab_call.rs`), and a press on the mark goes to that Thread. The conversation is a stand-in: only what the window is told of it is real.

use super::strip_helpers_tests::strip_with;
use super::*;
use crate::config::TabsLayout;
use crate::wire::AgentState;
use crate::workspace::popover_kit::{click, drawn};
use crate::workspace::tab_call::Held;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_chip_that_hides_a_helper_whose_conversation_waits_says_so_and_a_press_goes_to_that_helper(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager: PaneId = 62300;
    let opened = strip_with(cx, manager, &[Waiting, Working, Done], TabsLayout::Horizontal);
    let (_, handle, workspace) = &opened;
    // The helper that only works stands behind the chip (the one that asks and the one that finished unseen keep their tabs), and the conversation waits in its Thread.
    let helper = manager + 2;
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            assert_eq!(ws.tab_of_pane(helper), Some(2));
            ws.call_held = Some(Held { pane: helper, agent: "Claude Code".into() });
            cx.notify();
        })
    });
    assert_eq!(drawn(cx, *handle, "tab-call-"), Vec::<String>::new(), "the helper has no tab in the strip to wear the mark");
    assert_eq!(drawn(cx, *handle, "strip-helpers-call-"), ["strip-helpers-call-0"], "the chip that stands for it does");
    click(cx, *handle, "strip-helpers-call-", "strip-helpers-call-0");
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(ws.active, 2, "the press went to the helper's tab");
        assert_eq!(ws.tabs[2].focused, helper);
    });
}
