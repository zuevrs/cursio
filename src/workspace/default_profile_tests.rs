//! What a New Thread starts with when the settings name a default profile (`default_profile`): the profile's agent with its model, effort and mode on the start
//! line, as the `+` menu starts the same profile, in place of the agent that the last one used would be. A profile that cannot be started from (its agent is not
//! here) is told and the ordinary choice stands; a name that no profile has is the ordinary choice, silently, as the Settings row says. A window test: the press
//! goes through the real code of New Thread, and the line is read from the pane that was made, so nothing is run for real. No program is looked for on any path
//! (`NoProgramsOnPath`), so what is installed is what the test says, whatever the Mac under it has.

use super::plus_door_tests::two_tabs;
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::config::{NewTabOpens, TabsLayout};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A profile of Claude Code with all four words, one of Gemini CLI with none, one that names an agent that is none of the nine, and one of Codex with none.
const FILE: &str = "\
[[profile]]
name = \"Review\"
agent = \"claude\"
model = \"opus\"
effort = \"high\"
mode = \"plan\"
when_to_use = \"A second look at a change before it is merged\"

[[profile]]
name = \"Quick fix\"
agent = \"gemini\"

[[profile]]
name = \"Odd\"
agent = \"aider\"

[[profile]]
name = \"Second opinion\"
agent = \"codex\"
";

/// What the shell found when Claude Code is here (its own `claude`, and `npx` for the adapter that its Thread runs through) and Gemini CLI is not. MENDED to the new fact: the shell found
/// `npx` alone, which made Claude Code here, and an adapter is no sign of the agent.
const CLAUDE_ONLY: &[&str] = &["claude", "npx"];

/// The same where Codex is here too: its own `codex`, and the adapter that its Thread runs through is the `npx` that Claude Code's has. MENDED to the new fact: `npx` alone made both of them here.
const CLAUDE_AND_CODEX: &[&str] = &["claude", "codex", "npx"];

/// A window of two tabs with these profiles in its config, `default` as the one that New Thread starts with, and the programs that the shell found.
fn with_default(cx: &mut TestAppContext, default: Option<&str>, found: &[&str]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let made = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    let mut config = Config::parse(FILE).expect("the profiles are right");
    config.default_profile = default.map(str::to_string);
    made.2.update(cx, |ws, _| {
        ws.config.profiles = config.profiles;
        ws.config.default_profile = config.default_profile;
        ws.found = found.iter().map(|program| program.to_string()).collect();
    });
    made
}

/// What a press on New Thread does (the palette's row, the key, the plus in a window whose new tab is a Thread): the tab it opened, if it opened one.
fn new_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Option<PaneId> {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_thread_tab(false, window, cx))).expect("the window is open")
}

/// The line that the front pane was started with, as it was typed into its shell.
fn started_with(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    workspace.read_with(cx, |ws, cx| {
        let pane = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&pane)?.terminal.read(cx).initial_command().map(str::to_string)
    })
}

#[gpui_kit::test]
fn a_new_thread_starts_the_default_profile_with_its_model_effort_and_mode_on_the_line(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = with_default(cx, Some("Review"), CLAUDE_ONLY);
    let opened = new_thread(cx, handle, &workspace);
    assert!(opened.is_some(), "a Thread opened");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), 3, "in a tab of its own");
    let line = started_with(cx, &workspace).expect("the new pane was started with a line");
    let (own, agents) = line.split_once(" -- ").expect("the words of the agent follow Cursio's own");
    assert!(own.contains(" acp ") && own.contains("--name \"Claude Code\""), "it is the Thread of Claude Code: {line}");
    assert!(own.contains(" --name \"Claude Code\" --model opus --effort high --mode plan"), "the three words, as the profile in the menu of the plus has them: {own}");
    assert!(!agents.contains("--mode") && !agents.contains("--effort"), "and none of them is among the agent's own words: {agents}");
}

#[gpui_kit::test]
fn the_default_profile_is_the_same_line_that_the_menu_of_the_plus_starts_it_with(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, _handle, workspace) = with_default(cx, Some("review"), CLAUDE_ONLY);
    let (entry, line) = workspace.read_with(cx, |ws, _| ws.default_profile_start()).expect("it can be started").expect("it is named");
    assert_eq!(entry.name, "Claude Code");
    let menu = workspace.read_with(cx, |ws, _| ws.profile_start("Review")).expect("the menu starts it");
    assert_eq!(line, menu.1, "one line for both, and a name is told apart in any case, as the card keeps it");
}

#[gpui_kit::test]
fn no_default_profile_and_a_name_that_no_profile_has_leave_the_choice_as_it_was(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    for named in [None, Some(""), Some("   "), Some("Nobody")] {
        let (_guard, _handle, workspace) = with_default(cx, named, CLAUDE_ONLY);
        let said = workspace.read_with(cx, |ws, _| ws.default_profile_start());
        assert_eq!(said.map(|started| started.map(|(entry, _)| entry.name)), Ok(None), "{named:?}: the agent that the last one used, or the first that is ready, stands");
    }
}

#[gpui_kit::test]
fn a_default_profile_that_cannot_be_started_from_says_why_and_a_press_does_not_start_its_line(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = with_default(cx, Some("Quick fix"), CLAUDE_ONLY);
    let why = workspace.read_with(cx, |ws, _| ws.default_profile_start().err());
    assert_eq!(why.as_deref(), Some("Quick fix: Gemini CLI is not installed here"));
    // The press goes on with the ordinary choice: whatever that starts, it is not the line of a profile whose agent is not here.
    new_thread(cx, handle, &workspace);
    assert!(started_with(cx, &workspace).is_none_or(|line| !line.contains("Gemini CLI")), "the profile's agent was not started");
    // The same window, the default put on the profile that names an agent of none of the nine (a test holds one window at a time: a second one would wait for the lock of the first for ever).
    workspace.update(cx, |ws, _| ws.config.default_profile = Some("Odd".to_string()));
    let why = workspace.read_with(cx, |ws, _| ws.default_profile_start().err()).expect("a profile that names no agent of the nine is told");
    assert!(why.starts_with("Odd: ") && why.contains("aider"), "{why}");
}

#[gpui_kit::test]
fn the_window_of_another_computer_starts_no_profile_for_a_new_thread(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, _handle, workspace) = with_default(cx, Some("Review"), CLAUDE_ONLY);
    assert!(workspace.read_with(cx, |ws, _| ws.default_profile_start().is_ok_and(|started| started.is_some())), "here it is");
    workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string()));
    assert_eq!(workspace.read_with(cx, |ws, _| ws.default_profile_start().map(|started| started.is_some())), Ok(false), "what a Thread there is made of is not known from here");
}

#[gpui_kit::test]
fn the_agent_that_waits_before_the_press_is_the_default_profiles_agent(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, _handle, workspace) = with_default(cx, Some("Review"), CLAUDE_ONLY);
    let chosen = workspace.read_with(cx, |ws, cx| ws.agent_for_a_new_thread_in(None, cx));
    assert_eq!(chosen.map(|entry| entry.name).as_deref(), Some("Claude Code"), "`agent_for_a_new_thread_in` is the one place for the choice, asked by the press and by the adapter that is held before it");
}

#[gpui_kit::test]
fn a_default_profile_wins_over_the_agent_that_was_used_last(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = with_default(cx, None, CLAUDE_AND_CODEX);
    // Claude Code was the agent of the last Thread, anywhere.
    workspace.update(cx, |ws, _| {
        ws.projects.agents.note(std::path::Path::new("/tmp/cursio-default-profile-test"), "claude-code");
    });
    let before = workspace.read_with(cx, |ws, cx| ws.agent_for_a_new_thread_in(None, cx)).map(|entry| entry.name);
    assert_eq!(before.as_deref(), Some("Claude Code"), "with no profile named, the last agent stands");
    workspace.update(cx, |ws, _| ws.config.default_profile = Some("Second opinion".to_string()));
    let after = workspace.read_with(cx, |ws, cx| ws.agent_for_a_new_thread_in(None, cx)).map(|entry| entry.name);
    assert_eq!(after.as_deref(), Some("Codex"), "the profile's agent is the one that waits and the one that starts");
    new_thread(cx, handle, &workspace);
    let line = started_with(cx, &workspace).expect("the new pane was started with a line");
    assert!(line.contains("--name \"Codex\""), "{line}");
}
