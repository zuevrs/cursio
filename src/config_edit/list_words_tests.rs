//! A word of a list in the file (a folder to look for projects in, a program, an agent, the id of a plugin) is found by the word that the window shows: the reader takes the blanks off a word and the
//! separator off the end of a folder, so what a hand wrote with them is the same word, and the window gives it back as it reads it. A word that was not found stayed in the file, a row that
//! could not be taken away and was there again each time.

use super::*;

#[test]
fn a_folder_that_the_window_shows_is_taken_out_whatever_blanks_and_separator_the_file_wrote_it_with() {
    for text in ["project_roots = [\"~/Projects/\"]\n", "project_roots = [\" ~/Projects \"]\n", "project_roots = [\"~/Projects\", \"~/Projects/\"]\n"] {
        let shown = Config::parse(text).unwrap().project_roots;
        assert_eq!(shown, ["~/Projects"], "{text}");
        let after = apply(text, &Pick::ForgetProjectRoot(shown[0].clone()).changes()).unwrap();
        assert_eq!(Config::parse(&after).unwrap().project_roots, Vec::<String>::new(), "{text} came to {after}");
    }
}

#[test]
fn a_folder_that_the_file_has_with_a_separator_at_the_end_is_not_put_in_again() {
    let text = "project_roots = [\"~/Projects/\"]\n";
    let after = apply(text, &Pick::AddProjectRoot("~/Projects".to_string()).changes()).unwrap();
    assert_eq!(after, text, "the folder is there, as the reader takes it: nothing is written");
}

/// A Windows path is copied with the backslash that ends a folder, and a string in single quotes keeps every one of them. A Unix reads neither as a folder (`windows_roots_tests`).
#[test]
#[cfg(windows)]
fn a_folder_of_windows_written_with_a_backslash_at_the_end_is_taken_out_on_windows() {
    let text = r"project_roots = ['D:\Code\', '~\Projects\']";
    let shown = Config::parse(text).unwrap().project_roots;
    assert_eq!(shown, [r"D:\Code", r"~\Projects"]);
    let mut now = text.to_string();
    for folder in shown {
        now = apply(&now, &Pick::ForgetProjectRoot(folder).changes()).unwrap();
    }
    assert_eq!(Config::parse(&now).unwrap().project_roots, Vec::<String>::new(), "{now}");
}

#[test]
fn a_program_and_an_agent_that_the_window_shows_are_taken_out_of_a_file_that_wrote_them_with_blanks() {
    let text = "agent_programs = [\" my-agent \"]\nacp_agents = [\" Cursor Agent \"]\n";
    let config = Config::parse(text).unwrap();
    assert_eq!((config.agent_programs, config.acp_agents), (vec!["my-agent".to_string()], vec!["Cursor Agent".to_string()]));
    let after = apply(text, &[Change::RemoveProgram("my-agent".to_string()), Change::RemoveAcp("Cursor Agent".to_string())]).unwrap();
    let read = Config::parse(&after).unwrap();
    assert!(read.agent_programs.is_empty() && read.acp_agents.is_empty(), "{after}");
}

#[test]
fn a_plugin_that_the_file_names_with_blanks_is_found_by_the_id_that_the_window_shows() {
    let text = "[plugins]\nenabled = [\" git-pulse \", \"ci-watch\"]\ndisabled = [\" git-pulse \"]\n";
    let config = Config::parse(text).unwrap();
    assert_eq!((config.plugins.enabled, config.plugins.disabled), (vec!["git-pulse".to_string(), "ci-watch".to_string()], vec!["git-pulse".to_string()]));
    // Turned on, it is on already: no second id is written under `enabled`. What did change since this was first written: a turn-on is the person's latest word, so it also takes the id out of
    // `disabled`, where an earlier no (here, one with blanks round it) would outweigh it (it was `assert_eq!(on, text)`). Turned off, it is out of the list that the reader reads it from.
    let on = apply(text, &[Change::SetPluginEnabled { id: "git-pulse".to_string(), enabled: true }]).unwrap();
    let read_on = Config::parse(&on).unwrap();
    assert_eq!(read_on.plugins.enabled, ["git-pulse", "ci-watch"], "the id is there, as the reader takes it: no second one is written: {on}");
    assert!(read_on.plugins.disabled.is_empty(), "the earlier no does not outweigh the yes: {on}");
    let off = apply(text, &[Change::SetPluginEnabled { id: "git-pulse".to_string(), enabled: false }]).unwrap();
    assert_eq!(Config::parse(&off).unwrap().plugins.enabled, ["ci-watch"], "{off}");
    let forgotten = apply(text, &[Change::ForgetPlugin("git-pulse".to_string())]).unwrap();
    let read = Config::parse(&forgotten).unwrap();
    assert!(read.plugins.enabled == ["ci-watch"] && read.plugins.disabled.is_empty(), "{forgotten}");
}