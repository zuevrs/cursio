//! The card of a side whose launcher `npx` is not there says what the first screen says (b1905, the Windows PC): it is Node.js that was not found, and the agent may well be installed. A
//! side whose program is gone before it could say why has no note of the engine's, so the card took the Thread's own words for it (`ended_line`), which were `Claude is not installed`.

use super::*;
use crate::welcome::plan;

/// What a side of Claude Code is started with, as its pane keeps it: the adapter is a package that `npx` starts.
const SIDE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume s1 -- npx -y @agentclientprotocol/claude-agent-acp";

#[gpui_kit::test]
fn the_card_of_a_side_whose_npx_is_not_there_fails_with_the_sentence_of_the_first_screen_about_node_js(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    let side = standing.borrow().side.clone().expect("the side's pane was made");
    // The side's program never said a word, and its shell says 127: the command was not found.
    cx.update(|cx| {
        side.update(cx, |terminal, cx| {
            terminal.started_as(SIDE);
            terminal.command_over(Some(127), cx);
        })
    });
    cx.update(|cx| view.update(cx, |view, cx| view.side_hear_after(std::time::Duration::from_secs(1), cx)));
    // The card names the agent as the Thread does (`Hello`'s `who`, which is `Claude` in these tests).
    assert_eq!(phase(cx, &view), Some(("failed", Some(plan::node_words(&["Claude"])))));
}
