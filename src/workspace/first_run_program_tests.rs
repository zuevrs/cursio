//! The first run's own Thread (`Workspace::start_first_thread`) where the person has said where an agent's program is (`[agent_program]`, which Settings writes) and what a Thread of it starts with
//! (`[agent_start.KEY]`): the Thread is started by THAT program, with those words, and by no other file of the same name. A program of the line that no file answers to opens nothing and says so,
//! whatever else this computer has of the agent (the card looked at the program of the agent's own name, which is no stand-in for the one that was said), and once the path is mended the same
//! window starts the Thread by it. The files are stand-ins in a folder of the test's own: nothing is run, and no program is looked for on any path (`NoProgramsOnPath`).

use super::profile_tab::NoProgramsOnPath;
use super::start_in_folder_tests::{Cwd, a_folder, gone, scene, tabs};
use super::*;
use crate::welcome::Agent;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What the shell found when Codex and Gemini CLI are both here under their own names (and `npx`, for the adapter that Codex's Thread runs through).
const OWN_NAMES: &[&str] = &["codex", "gemini", "npx"];

fn here(cx: &mut TestAppContext, workspace: &Entity<Workspace>, programs: &[&str]) {
    let programs: Vec<String> = programs.iter().map(|program| program.to_string()).collect();
    workspace.update(cx, |ws, _| ws.found = programs.into_iter().collect());
}

fn first_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, agent: Agent, folder: &Path) {
    let folder = folder.to_path_buf();
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.start_first_thread(agent, Some(folder), window, cx))).expect("the window is open");
}

/// The line that the Thread in front was started with: none where the front is no Thread.
fn started_with(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let terminal = ws.panes.get(&ws.tabs[ws.active].focused)?.terminal.read(cx);
        terminal.chat()?;
        terminal.initial_command().map(str::to_string)
    })
}

fn note_of_front(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes.get(&ws.tabs[ws.active].focused).and_then(|pane| pane.note.as_ref().map(|note| note.text.clone()))
    })
}

/// A file that a program of the test's own is, in `dir`: executable, and never run.
#[cfg(unix)]
fn stand_in(dir: &Path, name: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let file = dir.join(name);
    std::fs::write(&file, "#!/bin/sh\n").expect("a file");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).expect("a mode");
    file
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_thread_starts_with_the_program_that_was_said_and_the_words_of_the_start_and_with_no_other_of_the_name(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("said-program");
    let roots = notes.parent().expect("a parent");
    let mine = stand_in(roots, "my-codex");
    let ((_guard, handle, workspace), told) = scene(cx, roots, Some("zsh"), Cwd::Home, 0);
    // Codex is known to the shell under its own name as well: that is not the program that was said.
    here(cx, &workspace, OWN_NAMES);
    workspace.update(cx, |ws, _| {
        ws.config.agent_program.insert("codex".to_string(), format!("{} --stand-in-flag", mine.display()));
        ws.config.agent_start.insert("codex".to_string(), crate::config::AgentStart { model: Some("stand-in-model".to_string()), ..Default::default() });
    });
    first_thread(cx, handle, &workspace, Agent::Codex, &notes);
    let line = started_with(&workspace, cx).expect("the Thread of Codex is in front");
    let (flags, program) = line.split_once(" -- ").expect("a Thread's line has its program after the dashes");
    assert!(program.starts_with(&mine.display().to_string()) && program.ends_with(" --stand-in-flag"), "the program that was said, and its words, are what the Thread runs: {line}");
    assert!(flags.contains("--model stand-in-model"), "and what the start says goes along with it, in front of the program: {line}");
    assert!(!program.contains("npx") && !program.starts_with("codex"), "the program of the agent's own name is not what is run: {line}");
    assert!(told.borrow().is_empty() && note_of_front(&workspace, cx).is_none(), "nothing is said: {:?}", told.borrow());
    gone(&notes);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_program_that_was_said_and_that_no_file_answers_to_opens_nothing_whatever_else_this_computer_has_of_the_agent(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("wrong-program");
    let roots = notes.parent().expect("a parent");
    // Codex has no preset and Gemini CLI has one (its binary being here is what once made it here by any line): neither is here by a path that has no file.
    for (agent, key) in [(Agent::Codex, "codex"), (Agent::Gemini, "gemini")] {
        let name = agent.title();
        let ((_guard, handle, workspace), _told) = scene(cx, roots, Some("zsh"), Cwd::Home, 0);
        here(cx, &workspace, OWN_NAMES);
        let missing = roots.join("not-here").join(key);
        workspace.update(cx, |ws, _| {
            ws.config.agent_program.insert(key.to_string(), format!("{} --acp", missing.display()));
        });
        first_thread(cx, handle, &workspace, agent, &notes);
        assert_eq!(tabs(&workspace, cx), 1, "{name}: nothing opened, so nothing goes: a person is never left with no tab");
        assert!(started_with(&workspace, cx).is_none(), "{name}: no Thread, and none of another program of the name in its place");
        assert_eq!(note_of_front(&workspace, cx), Some(format!("{name} is not installed here")), "{name}");
    }
    gone(&notes);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_path_that_is_mended_is_the_program_that_the_same_window_starts_the_thread_with(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("mended-program");
    let roots = notes.parent().expect("a parent");
    let ((_guard, handle, workspace), _told) = scene(cx, roots, Some("zsh"), Cwd::Home, 0);
    // The shell knows Gemini CLI under its own name, and the line says a path where nothing is yet.
    here(cx, &workspace, OWN_NAMES);
    let way = roots.join("mine");
    std::fs::create_dir_all(&way).expect("a folder");
    let program = way.join("gemini");
    workspace.update(cx, |ws, _| {
        ws.config.agent_program.insert("gemini".to_string(), format!("{} --acp", program.display()));
    });
    first_thread(cx, handle, &workspace, Agent::Gemini, &notes);
    assert!(started_with(&workspace, cx).is_none(), "the path has no file: no Thread");
    // The file is put there (a corrected path, or the install that the path was waiting for): the next start is by it.
    stand_in(&way, "gemini");
    first_thread(cx, handle, &workspace, Agent::Gemini, &notes);
    let line = started_with(&workspace, cx).expect("the Thread of Gemini CLI is in front now");
    let (_, run) = line.split_once(" -- ").expect("a Thread's line has its program after the dashes");
    assert!(run.starts_with(&program.display().to_string()) && run.ends_with(" --acp"), "the mended path is what runs: {line}");
    gone(&notes);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_next_thread_follows_a_line_that_is_changed_to_another_file_or_to_none_whatever_the_shell_has_under_the_name_of_the_agent(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("changed-program");
    let roots = notes.parent().expect("a parent");
    let (first, second) = (stand_in(roots, "first-codex"), stand_in(roots, "second-codex"));
    let ((_guard, handle, workspace), _told) = scene(cx, roots, Some("zsh"), Cwd::Home, 0);
    // Codex is on the shell's PATH under its own name all along: a valid file, and not the program that was said.
    here(cx, &workspace, OWN_NAMES);
    let say = |cx: &mut TestAppContext, program: &Path| {
        let line = format!("{} --acp", program.display());
        workspace.update(cx, |ws, _| {
            ws.config.agent_program.insert("codex".to_string(), line);
        });
    };
    let program_of_front = |cx: &mut TestAppContext| started_with(&workspace, cx).and_then(|line| line.split_once(" -- ").map(|(_, program)| program.to_string()));

    say(cx, &first);
    first_thread(cx, handle, &workspace, Agent::Codex, &notes);
    let program = program_of_front(cx).expect("the Thread of Codex is in front");
    assert!(program.starts_with(&first.display().to_string()), "the file that the line says: {program}");

    // The line is changed to another file that is there: the next Thread is started by that file, and the one that was said before is no more the program.
    say(cx, &second);
    first_thread(cx, handle, &workspace, Agent::Codex, &notes);
    let program = program_of_front(cx).expect("the next Thread of Codex is in front");
    assert!(program.starts_with(&second.display().to_string()), "the file that the line says now: {program}");

    // The line is changed to a file that is not there: nothing opens, though the file before it, the one before that and the shell's own name for Codex all are.
    let tabs_before = tabs(&workspace, cx);
    say(cx, &roots.join("no-such-codex"));
    first_thread(cx, handle, &workspace, Agent::Codex, &notes);
    assert_eq!(tabs(&workspace, cx), tabs_before, "no Thread was started");
    assert_eq!(note_of_front(&workspace, cx), Some("Codex is not installed here".to_string()));
    gone(&notes);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_of_your_own_that_goes_by_the_name_of_the_agent_is_no_stand_in_for_the_program_that_was_said(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("alias-program");
    let roots = notes.parent().expect("a parent");
    let (mine, alias) = (stand_in(roots, "my-codex"), stand_in(roots, "alias-codex"));
    let ((_guard, handle, workspace), _told) = scene(cx, roots, Some("zsh"), Cwd::Home, 0);
    here(cx, &workspace, OWN_NAMES);
    workspace.update(cx, |ws, _| {
        ws.config.agent_program.insert("codex".to_string(), mine.display().to_string());
        // The first word of this name is the agent's, so it is Codex too for the window, and it comes before the agent that Cursio knows in the list.
        ws.config.own_acp = vec![crate::config::AcpAgentConfig { name: "Codex (work)".to_string(), command: alias.display().to_string(), ..Default::default() }];
    });
    first_thread(cx, handle, &workspace, Agent::Codex, &notes);
    let line = started_with(&workspace, cx).expect("the Thread of Codex is in front");
    let (_, program) = line.split_once(" -- ").expect("a Thread's line has its program after the dashes");
    assert!(program.starts_with(&mine.display().to_string()), "the program that was said is what runs: {line}");
    assert!(!line.contains("alias-codex"), "and no agent of your own that goes by the name of the agent runs in its place: {line}");
    gone(&notes);
}
