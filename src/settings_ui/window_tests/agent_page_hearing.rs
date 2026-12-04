//! The page of one agent says one thing of how Cursio hears it (`agent_page::hearing`). Where the hooks stand in the settings file of the project and not in the person's own, the head no
//! longer says `Cursio cannot hear it yet` (with `Set up` beside it) while the line of hooks says that a pane of the agent was just heard: both say that Cursio hears it, and the line says
//! through which file. Each window has the files of the agents in a home of the test's own.

use super::agent_page::{pick, the_page};
use super::agents_health::{fine, told};
use super::*;
use crate::agents_health::Found;
use crate::welcome::{Agent, Standing as Hooks};

/// The words of the head of the page that is open, as the dump reads them: the middle of its line `picked: <agent> | <words> | <button>`.
fn head_sentence(seen: &str, agent: &str) -> String {
    let start = format!("picked: {agent} | ");
    let line = seen.lines().map(str::trim).find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("the dump has no head for {agent}: {seen}"));
    line[start.len()..].split(" | ").next().unwrap_or_default().to_string()
}

/// The line of the dump that begins with these words, without its indent.
fn line_of(seen: &str, start: &str) -> String {
    seen.lines().map(str::trim).find(|line| line.starts_with(start)).unwrap_or_default().to_string()
}

/// The look at the computer found Claude Code and Gemini CLI here with none of Cursio's hooks in their own settings, and every other agent as it stands.
fn with_no_hooks_of_their_own(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    let found = Agent::all()
        .iter()
        .map(|agent| (agent.id(), if matches!(agent.spec().key, "claude" | "gemini") { Found { hooks: Some(Hooks::Open), ..fine("/stand-in") } } else { fine("/stand-in") }))
        .collect();
    told(cx, view, found);
}

/// A file of the project with Cursio's hooks in it, as a person's copy of them would be, and the page read again.
fn put_in_the_project(cx: &mut TestAppContext, view: &Entity<SettingsView>, home: &std::path::Path, file: &str, text: &str) {
    let path = home.join("project").join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.agent_page_ask(cx)));
}

#[gpui_kit::test]
fn an_agent_whose_hooks_are_in_the_file_of_the_project_is_heard_and_the_head_and_the_line_of_hooks_say_so(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-hearing-project", &[]);
    with_no_hooks_of_their_own(cx, &view);
    pick(cx, handle, "gemini");
    let seen = said(cx, &view);
    assert_eq!(head_sentence(&seen, "gemini"), "Cursio cannot hear it yet", "no file has the hooks: {seen}");
    assert_eq!(line_of(&seen, "cursio hooks:"), "cursio hooks: Not set up | Set up", "{seen}");
    assert!(!seen.contains("cursio hears:"), "{seen}");

    let hook = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook gemini"#;
    let theirs = serde_json::json!({"hooks": {"AfterAgent": [{"hooks": [{"type": "command", "command": hook}]}]}}).to_string();
    put_in_the_project(cx, &view, &home, ".gemini/settings.json", &theirs);
    let seen = said(cx, &view);
    assert_ne!(head_sentence(&seen, "gemini"), "Cursio cannot hear it yet", "the project's file has the hooks: {seen}");
    assert_eq!(line_of(&seen, "cursio hooks:"), "cursio hooks: Is set up | Take out", "{seen}");
    assert_eq!(line_of(&seen, "cursio hears:"), "cursio hears: In the settings of this project", "{seen}");
    assert!(!seen.contains("Not set up"), "the page does not say both: {seen}");
}

#[gpui_kit::test]
fn the_line_says_which_file_of_the_project_where_it_is_the_local_one(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-hearing-local", &[]);
    with_no_hooks_of_their_own(cx, &view);
    pick(cx, handle, "claude");
    assert_eq!(head_sentence(&said(cx, &view), "claude"), "Cursio cannot hear it yet", "{}", said(cx, &view));

    put_in_the_project(cx, &view, &home, ".claude/settings.local.json", &crate::testkit::vendors::claude::claude_add(None).unwrap().unwrap().0);
    let seen = said(cx, &view);
    assert_ne!(head_sentence(&seen, "claude"), "Cursio cannot hear it yet", "the local file of the project has the hooks: {seen}");
    assert_eq!(line_of(&seen, "cursio hears:"), "cursio hears: In the local settings of this project", "{seen}");
    // Claude Code's skill is a step of its own that the hooks of the project do not take: it is the one that is left, and the line says so beside the file.
    assert!(line_of(&seen, "cursio hooks:").starts_with("cursio hooks: Partly set up | "), "{seen}");
}
