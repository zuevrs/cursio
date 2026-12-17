//! The profiles of the config in the menu of the `+` (build150 t2, research31d R10): a right press on the button lists them under the closed tabs, a press on
//! one opens a Thread tab whose agent starts with the profile's model, effort and mode on its line, and a profile whose agent is not here is a grey line that
//! does nothing. A window test: the press goes through the real input path. No program is looked for on any path (`NoProgramsOnPath`), so what is installed is
//! what the test says, whatever the Mac under it has, and the start line is read from the pane that was made: nothing is run for real here.

use super::plus_door_tests::{right_press, top_of, two_tabs};
use super::popover_kit::{click, drawn};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::config::{NewTabOpens, TabsLayout};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A profile of Claude Code with all four words, one of Gemini CLI with none, and one that names an agent that is none of the nine.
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
";

/// What the shell found when Claude Code is here and Gemini CLI is not: Claude Code is here where its own `claude` is, and its Thread runs through the adapter that `npx` starts, and
/// Gemini CLI runs its own `gemini`. MENDED to the new fact: the shell found `npx` alone, which made Claude Code here, and an adapter is no sign of the agent.
const CLAUDE_ONLY: &[&str] = &["claude", "npx"];

/// What the shell found when both are here.
const BOTH: &[&str] = &["claude", "npx", "gemini"];

/// A window of two tabs with these profiles in its config, and the programs that the person's shell found (whatever else is on the path is not looked at).
fn with_profiles(cx: &mut TestAppContext, text: &str, found: &[&str]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let made = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    let profiles = Config::parse(text).expect("the profiles are right").profiles;
    made.2.update(cx, |ws, _| {
        ws.config.profiles = profiles;
        ws.found = found.iter().map(|program| program.to_string()).collect();
    });
    made
}

/// The line that the front pane was started with, as it was typed into its shell.
fn started_with(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    workspace.read_with(cx, |ws, cx| {
        let pane = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&pane)?.terminal.read(cx).initial_command().map(str::to_string)
    })
}

#[gpui_kit::test]
fn the_profiles_stand_under_the_closed_tabs_and_over_the_other_kind_of_tab_in_the_order_of_the_file(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = with_profiles(cx, FILE, CLAUDE_ONLY);
    right_press(cx, handle, "new-tab");
    let lines = drawn(cx, handle, "closed-menu");
    assert_eq!(
        lines,
        ["closed-menu", "closed-menu-assistant", "closed-menu-customize", "closed-menu-join", "closed-menu-none", "closed-menu-profile-0", "closed-menu-profile-1", "closed-menu-terminal"],
        "Review and Quick fix; the profile that names no agent of the nine is not listed at all"
    );
    assert!(top_of("closed-menu-none") < top_of("closed-menu-profile-0"), "under the closed tabs");
    assert!(top_of("closed-menu-profile-0") < top_of("closed-menu-profile-1"), "in the order of the file");
    assert!(top_of("closed-menu-profile-1") < top_of("closed-menu-terminal"), "over the other kind of tab");
    assert!(top_of("closed-menu-terminal") < top_of("closed-menu-join"), "Join a session stands under the other kind of tab");
    assert!(top_of("closed-menu-join") < top_of("closed-menu-customize"), "and Customize view is still the foot");
    // What each line says under its name: what it starts, or why it cannot be started from here.
    let said: Vec<(String, String, bool)> = workspace.read_with(cx, |ws, _| ws.profile_lines().into_iter().map(|line| (line.name, line.detail, line.grey)).collect());
    assert_eq!(
        said,
        [
            ("Review".to_string(), "Claude Code \u{b7} opus \u{b7} high \u{b7} plan".to_string(), false),
            ("Quick fix".to_string(), "Gemini CLI is not installed here".to_string(), true),
        ]
    );
}

#[gpui_kit::test]
fn a_press_on_a_profile_opens_a_thread_tab_whose_line_has_its_model_effort_and_mode_before_the_agents_own_words(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = with_profiles(cx, FILE, CLAUDE_ONLY);
    right_press(cx, handle, "new-tab");
    click(cx, handle, "closed-menu", "closed-menu-profile-0");
    cx.run_until_parked();
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), 3, "the line opens a tab");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "and the menu is gone");
    let line = started_with(cx, &workspace).expect("the new pane was started with a line");
    assert!(line.ends_with('\r'), "typed as a person types it: {line:?}");
    let (own, agents) = line.split_once(" -- ").expect("the words of the agent follow Cursio's own");
    assert!(own.contains(" acp ") && own.contains("--name \"Claude Code\""), "it is the Thread of Claude Code: {line}");
    // The window puts its own word `--tools panes` after them, as it does on every Thread's line (`spawn_pane`), so the three are asked for as they stand together.
    assert!(own.contains(" --name \"Claude Code\" --model opus --effort high --mode plan"), "the three words, in the order that the rest of the window asks for them: {own}");
    assert!(!agents.contains("--mode") && !agents.contains("--effort"), "and none of them is among the agent's own words: {agents}");
}

#[gpui_kit::test]
fn a_profile_with_no_words_but_an_agent_starts_that_agent_as_the_plain_new_thread_would(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = with_profiles(cx, FILE, BOTH);
    right_press(cx, handle, "new-tab");
    click(cx, handle, "closed-menu", "closed-menu-profile-1");
    cx.run_until_parked();
    let line = started_with(cx, &workspace).expect("the new pane was started with a line");
    let plain = workspace.read_with(cx, |ws, _| {
        let merged = crate::catalogue::merged(&ws.config);
        merged.entries.iter().find(|entry| entry.name == "Gemini CLI").map(|entry| format!("{}\r", entry.start_line()))
    });
    // What the window adds to every Thread's line (`--tools panes`) is taken off both: what is compared is what the profile put on it.
    let own = |line: String| line.replacen(" --tools panes", "", 1);
    assert_eq!(Some(own(line)), plain.map(own), "no word of the profile is put on the line that it did not say");
}

#[gpui_kit::test]
fn a_profile_whose_agent_is_not_here_is_a_grey_line_that_says_so_and_a_press_opens_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = with_profiles(cx, FILE, CLAUDE_ONLY);
    right_press(cx, handle, "new-tab");
    click(cx, handle, "closed-menu", "closed-menu-profile-1");
    cx.run_until_parked();
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), 2, "no tab opened");
    let why = workspace.read_with(cx, |ws, _| ws.profile_start("Quick fix").err());
    assert_eq!(why.as_deref(), Some("Gemini CLI is not installed here"));
    // The way in that is not the menu says the same and opens nothing either.
    let opened = cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_profile_tab("Quick fix", window, cx))).unwrap();
    assert_eq!(opened, None);
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), 2, "still two");
}

#[gpui_kit::test]
fn a_name_that_no_profile_has_and_one_that_names_no_agent_are_told_and_start_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, _handle, workspace) = with_profiles(cx, FILE, BOTH);
    let told = |name: &str| workspace.read_with(cx, |ws, _| ws.profile_start(name).err());
    assert_eq!(told("Nobody").as_deref(), Some("no profile is called Nobody"));
    assert!(told("Odd").is_some_and(|why| why.contains("aider")), "a profile that names no agent of the nine is never started from: {:?}", told("Odd"));
    assert_eq!(told("review"), None, "a name is told apart in any case, as the card keeps it");
}

#[gpui_kit::test]
fn the_window_of_another_computer_lists_no_profile(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, _handle, workspace) = with_profiles(cx, FILE, BOTH);
    assert_eq!(workspace.read_with(cx, |ws, _| ws.profile_lines().len()), 2, "here the two that name an agent");
    workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string()));
    assert!(workspace.read_with(cx, |ws, _| ws.profile_lines().is_empty()), "what a Thread there is made of is not known from here");
}
