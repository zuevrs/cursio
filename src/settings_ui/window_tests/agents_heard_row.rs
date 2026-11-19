//! The page of each agent that is here says whether Cursio has heard a pane of it tell how it stands (`build195_customize_heard_and_read`, h4): one
//! quiet word, at the right of its line `Status` in the frame `Cursio in <Agent>`. An agent that has no pane the server knows of is `Not heard yet`, never a claim about the past;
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
    // It is drawn at the right of the line `Status`, on the line of its title, in the frame of Cursio's own part; the page of each agent has it.
    for key in ["claude", "codex"] {
        let boxes = scrolled_to(cx, handle, &view, "agent-page-status-value");
        let (status, value) = (boxes.at("agent-page-status"), boxes.at("agent-page-status-value"));
        assert!(value.right() <= status.right() + 0.5 && value.x > status.x + status.w / 2.0, "{key}: at the right of the line: {status:?} {value:?}");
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
