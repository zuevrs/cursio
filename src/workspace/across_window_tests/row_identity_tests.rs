//! The pane of a Thread that went on with another agent in its own pane is told by THAT agent: the name its badge and the agent of the rail say, the picture and the colour of the badge,
//! and the first row of the vertical list (his A1062c, 2026-11-22: the row of a Grok Thread wore the asterisk of Claude Code while its chip said `Grok 4.7 Low` and it answered
//! `Это Grok`). The title stays the Thread's own, by design (`fix176`, t1: it is one conversation); what must not stay is the mark.
//!
//! The first test goes the road that a person goes (`pick_agent`, the row `Agent` of the model's menu) and reads what the three places say. The second puts the word of another agent
//! on the pane, as a hook does that runs under an agent which reads another agent's settings (a word that names Claude Code in a pane whose Thread is with Codex): the Thread says
//! who its agent is, and a word of another agent, which the pane holds from before or hears from a program under it, does not outrank that. Nothing here starts an agent.

use super::*;
use crate::wire::{AgentState, PaneStatus};

/// What the places that tell the agent of a pane say of it: the name that the rail lists it by, the picture and the colour of the badge that the head draws, the first row of the vertical
/// list, and the line that the badge carries.
#[derive(Debug)]
struct Told {
    name: String,
    badge: String,
    badge_tint: u32,
    row: String,
    row_tint: u32,
    said: String,
}

fn picture(face: &widgets::Face) -> String {
    match face {
        widgets::Face::Glyph(path) | widgets::Face::Logo(path) => path.to_string(),
        widgets::Face::Initials(letters) => format!("initials {letters}"),
    }
}

fn told_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Told {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let agents = ws.agents(cx);
        let name = agents.iter().find(|agent| agent.key.1 == pane).map(|agent| agent.name.clone()).expect("the pane runs an agent");
        let badge = ws.badges_told_by_program(&[pane], &agents, cx).remove(0);
        let row = ws.sidebar_rows(cx).remove(0);
        Told { name, badge: picture(&badge.face), badge_tint: badge.tint.rgb, row: picture(&row.face), row_tint: row.tint.rgb, said: badge.said }
    })
}

/// That every place tells the pane by `who`: its name, its logo and its colour, in the badge and in the first row of the list.
fn is_told_by(told: &Told, who: &str) {
    let logo = crate::mark::auto_logo(who).expect("the agent has a logo of its own");
    assert_eq!(told.name, who, "the name of the rail: {told:?}");
    assert_eq!(told.badge, logo, "the picture of the badge: {told:?}");
    assert_eq!(told.row, logo, "the picture of the row: {told:?}");
    assert_eq!(told.badge_tint, crate::mark::auto_rgb(who), "the colour of the badge: {told:?}");
    assert_eq!(told.row_tint, crate::mark::auto_rgb(who), "the colour of the row: {told:?}");
    assert!(told.said.starts_with(who), "the line of the badge: {told:?}");
}

/// A word of Claude Code's hooks, as a pane hears it from the server.
fn claude_says() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: Some("Running tests".to_string()),
        serial: 7,
        task: None,
        activity: None,
        agent: Some("Claude Code".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

#[gpui_kit::test]
fn a_thread_that_goes_on_with_another_agent_in_its_pane_is_told_by_that_agent_in_the_badge_and_the_first_row(cx: &mut TestAppContext) {
    let _store = no_accounts("row-identity-road");
    let scene = after_a_turn(cx, "row-identity-road", How::Fine, "Arithmetic");
    let before = told_of(cx, &scene, PANE);
    is_told_by(&before, "Claude Code");
    assert_ne!(crate::mark::auto_logo("Claude Code"), crate::mark::auto_logo("Codex"), "the two agents of the scene wear two pictures");
    let label = cx.update(|cx| scene.ws.read(cx).tab_label(0, cx).0);

    let pane = go_on_with(cx, &scene, "codex");
    comes_up(cx, &scene, pane, "Codex", "row-identity-road-codex");
    is_told_by(&told_of(cx, &scene, pane), "Codex");
    // The title is the Thread's, which is one conversation: it stays, and the tab says what it said.
    assert_eq!(title_of(cx, &scene, pane).as_deref(), Some("Arithmetic"));
    assert_eq!(cx.update(|cx| scene.ws.read(cx).tab_label(0, cx).0), label);
}

#[gpui_kit::test]
fn a_word_of_another_agent_in_the_pane_does_not_outrank_the_agent_that_its_thread_is_with(cx: &mut TestAppContext) {
    let _store = no_accounts("row-identity-word");
    let scene = after_a_turn(cx, "row-identity-word", How::Fine, "Arithmetic");
    let label = cx.update(|cx| scene.ws.read(cx).tab_label(0, cx).0);
    let pane = go_on_with(cx, &scene, "codex");
    comes_up(cx, &scene, pane, "Codex", "row-identity-word-codex");
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = Some(claude_says()));
    });
    settle(cx, scene.handle);
    let told = told_of(cx, &scene, pane);
    is_told_by(&told, "Codex");
    // The title is not touched by it either.
    assert_eq!(title_of(cx, &scene, pane).as_deref(), Some("Arithmetic"));
    assert_eq!(cx.update(|cx| scene.ws.read(cx).tab_label(0, cx).0), label);
}
