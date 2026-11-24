//! The page of each agent that is here says whether Cursio has heard a pane of it tell how it stands (`build195_customize_heard_and_read`, h4): one
//! quiet word, under the title of its line `Hooks and skill` in the frame `Cursio in <Agent>` (the hooks are what tells Cursio; at the right of `Status` it stood beside the words of how Cursio
//! stands, and an agent whose page has no line of hooks keeps it there). An agent that has no pane the server knows of is `Not heard yet`, never a claim about the past;
//! what the server says is asked when the page is opened (`SetUp::heard`), and a window test asks nothing: it says what the server would.

use super::agent_list::{entries_named, scrolled_to};
use super::agents_update::the_page;
use super::*;
use crate::vendors::VendorId;
use crate::welcome::stand::Stand;
use std::collections::HashMap;
use std::time::Duration;

#[gpui_kit::test]
fn an_agent_with_no_pane_says_not_heard_yet_and_one_that_was_heard_says_how_long_ago(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-heard", &["Claude Code", "Codex"], Vec::new());
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  heard claude-code: Not heard yet\n") && seen.contains("  heard codex: Not heard yet\n"), "{seen}");
    // Mended to the new fact (b3985): it was drawn at the right of the line `Status`, beside `Hooks are not installed`, and read as if it were about that. It is about the hooks, which are what tells
    // Cursio how the agent stands, so it is the first of the quiet words under the title of the line `Hooks and skill`, in the frame of Cursio's own part; the page of each agent has it there.
    for key in ["claude", "codex"] {
        let boxes = scrolled_to(cx, handle, &view, "agent-page-hooks-says");
        let (hooks, heard) = (boxes.at("agent-page-hooks"), boxes.at("agent-page-hooks-says"));
        assert!(heard.y >= hooks.y - 0.5 && heard.bottom() <= hooks.bottom() + 0.5, "{key}: in the line of the hooks: {hooks:?} {heard:?}");
        assert!(!boxes.has("agent-page-status-value"), "{key}: not at the right of the status, beside the words of how Cursio stands: {:?}", boxes.0.keys().collect::<Vec<_>>());
        super::agent_page::pick(cx, handle, if key == "claude" { "codex" } else { "claude" });
    }

    // The server says that a pane of Claude Code spoke 3 hours ago: its row says so, and Codex, with no pane, has still not been heard.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.heard_stand_in(HashMap::from([(VendorId::Claude, Duration::from_secs(3 * 3600))]));
            cx.notify();
        })
    });
    let seen = said(cx, &view);
    assert!(seen.contains("  heard claude-code: Heard 3h ago\n"), "{seen}");
    assert!(seen.contains("  heard codex: Not heard yet\n"), "{seen}");
}

#[gpui_kit::test]
fn nothing_is_said_of_an_agent_that_is_not_here_or_of_one_of_the_persons_own(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = the_page(cx, "agents-heard-silent", &["Claude Code"], Vec::new());
    let entry = entries_named(&["Claude Code"]).remove(0);
    let word = |cx: &mut TestAppContext, entry: &crate::catalogue::Entry, stand| cx.update(|cx| view.read(cx).agent_heard(entry, stand));
    assert_eq!(word(cx, &entry, Stand::Ready), Some("Not heard yet".to_string()));
    assert_eq!(word(cx, &entry, Stand::NotInstalled), None, "an agent that is not here has no pane to hear");
    // A program of the person's own that goes by the name of an agent is not that agent.
    let own = crate::catalogue::Entry { own: true, ..entry.clone() };
    assert_eq!(word(cx, &own, Stand::Ready), None);
}
