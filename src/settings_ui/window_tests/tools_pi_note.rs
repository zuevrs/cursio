//! What the Tools page says of pi, in one line (b2086). A Thread starts pi with the tools that the Thread's line gives it, and neither road of pi hands them to pi, so pi, asked, tells the
//! person that it has no Cursio tool; and the page, which lists pi with the agents that can have them, said nothing of it. The line is what is true and no more: that the tools are kept and
//! not handed on. Handing them to pi is another work, and nothing here starts or writes anything.

use super::tools_calm::{press_on, tools_window};
use super::*;
use crate::welcome::Agent;
use mcp_setup::Standing;

#[gpui_kit::test]
fn pi_says_in_one_line_under_its_row_that_its_tools_are_kept_and_not_handed_to_it_and_no_other_agent_says_it(cx: &mut TestAppContext) {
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

    // Shut, the row has nothing under it, and the page's readout has no line of it.
    let shut = drawn(cx, handle);
    assert!(!shut.has("tools-note-pi"), "a row that is shut draws what is behind it: {:?}", shut.0.keys().collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("tools note"), "{}", said(cx, &view));

    // Open, the panel has the line, in a box of its own that is inside the body and under the sentence of where pi stands.
    let open = press_on(cx, handle, &view, "tools-row-pi");
    assert!(open.has("tools-note-pi"), "pi's panel has no line of its tools: {:?}", open.0.keys().filter(|name| name.starts_with("tools-")).collect::<Vec<_>>());
    let (body, note) = (open.at("settings-body"), open.at("tools-note-pi"));
    assert!(note.x >= body.x && note.right() <= body.right() + 1.0, "the line is inside the body: {note:?} in {body:?}");
    assert!(note.h > 0.0 && note.h <= 2.0 * 17.0 + 1.0, "ONE line of the page's small text, wrapped at most once: {note:?}");
    let told = said(cx, &view);
    let line = told.lines().find(|line| line.trim_start().starts_with("tools note:")).unwrap_or_else(|| panic!("the readout has no line of it: {told}"));
    // The pin of the words themselves (that the line named `pi-acp` and said keeps and does not hand) is deleted with the road's change: a Thread of pi is no longer on that adapter by default, so the
    // line names no program, and a pin of a word is not kept. What stays is that no word of the code is in the line.
    assert!(!line.to_lowercase().contains("wire") && !line.to_lowercase().contains("adapter") && !line.contains("pi-acp"), "the words of the code are not for a person: {line}");

    // Another agent's panel has no such line: only the one that is open is drawn, and it is not pi.
    let other = press_on(cx, handle, &view, "tools-row-codex");
    assert!(!other.has("tools-note-pi") && !other.has("tools-note-codex"), "{:?}", other.0.keys().filter(|name| name.starts_with("tools-")).collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("tools note"), "{}", said(cx, &view));
}
