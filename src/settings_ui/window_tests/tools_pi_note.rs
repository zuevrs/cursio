//! What the Tools page says of pi, in one line (b2086). A Thread starts pi with the tools that the Thread's line gives it, and neither road of pi hands them to pi, so pi, asked, tells the
//! person that it has no Cursio tool; and the page, which lists pi with the agents that can have them, said nothing of it. The line is what is true and no more: that the tools are kept and
//! not handed on. Handing them to pi is another work, and nothing here starts or writes anything.

use super::tools_calm::{choose, tools_window};
use super::*;
use crate::welcome::Agent;
use mcp_setup::Standing;

#[gpui_kit::test]
fn pi_says_in_one_line_under_its_line_that_its_tools_are_kept_and_not_handed_to_it_and_no_other_agent_says_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    // pi is on this PC, with nothing of Cursio on its own list: the stand-in of the page has it away, as a PC without pi.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            for entry in view.tools.iter_mut().filter(|entry| entry.agent == Agent::Pi) {
                entry.here = true;
                entry.standing = Standing::Absent;
            }
            cx.notify();
        })
    })
    .expect("the window is open");

    // With another agent named at the top the page draws nothing of pi's tools, and the page's readout has no line of it.
    let shut = drawn(cx, handle);
    assert!(!shut.has("tools-note-pi"), "the line of another agent draws what is behind pi's: {:?}", shut.0.keys().collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("tools note"), "{}", said(cx, &view));

    // Named, its line has the sentence, in a box of its own that is inside the body.
    let open = choose(cx, handle, &view, Agent::Pi);
    assert!(open.has("tools-note-pi"), "pi's line has no sentence of its tools: {:?}", open.0.keys().filter(|name| name.starts_with("tools-")).collect::<Vec<_>>());
    let (body, note) = (open.at("settings-body"), open.at("tools-note-pi"));
    assert!(note.x >= body.x && note.right() <= body.right() + 1.0, "the line is inside the body: {note:?} in {body:?}");
    let told = said(cx, &view);
    let line = told.lines().find(|line| line.trim_start().starts_with("tools note:")).unwrap_or_else(|| panic!("the readout has no line of it: {told}"));
    // The pin of the words themselves (that the line named `pi-acp` and said keeps and does not hand) is deleted with the road's change: a Thread of pi is no longer on that adapter by default, so the
    // line names no program, and a pin of a word is not kept. What stays is that no word of the code is in the line.
    assert!(!line.to_lowercase().contains("wire") && !line.to_lowercase().contains("adapter") && !line.contains("pi-acp"), "the words of the code are not for a person: {line}");

    // Another agent's line has no such sentence: only the one that is named is drawn, and it is not pi.
    let other = choose(cx, handle, &view, Agent::Codex);
    assert!(!other.has("tools-note-pi") && !other.has("tools-note-codex"), "{:?}", other.0.keys().filter(|name| name.starts_with("tools-")).collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("tools note"), "{}", said(cx, &view));
}
