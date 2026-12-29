//! The key `new_tab` (`build77_thread_first`, t1): what the plus, the New Tab key and the button of the window with no tab open. A Thread unless
//! the file says `terminal`, and a Terminal in a window that a script drives, so that the 147 scripts and scenes that open a tab and expect a
//! shell stay as they were; the key is told in the template and in `docs/REFERENCE.md`.

use super::*;

#[test]
fn a_new_tab_is_a_thread_unless_the_file_says_terminal() {
    assert_eq!(NewTabOpens::unsaid(false), NewTabOpens::Thread);
    assert_eq!(Config::default().new_tab, None, "not said is not a choice");
    assert_eq!(Config::parse("").unwrap().new_tab, None);
    assert_eq!(Config::parse("new_tab = \"thread\"").unwrap().new_tab, Some(NewTabOpens::Thread));
    assert_eq!(Config::parse("new_tab = \"terminal\"").unwrap().new_tab, Some(NewTabOpens::Terminal));
    assert_eq!(Config::parse("new_tab = \"terminal\"").unwrap().new_tab(), NewTabOpens::Terminal, "what the file says is what is read");
    assert_eq!(Config::parse("new_tab = \"thread\"").unwrap().new_tab(), NewTabOpens::Thread);
}

#[test]
fn a_word_that_names_neither_is_an_error_of_the_file_as_for_the_other_choices() {
    for word in ["", "chat", "Thread", "TERMINAL", "shell", " thread", "thread ", "\u{1f9f5}", "thread\nterminal"] {
        let text = format!("new_tab = {word:?}");
        assert!(Config::parse(&text).is_err(), "{word:?} names no kind of tab");
    }
    assert!(Config::parse("new_tab = 1").is_err(), "a number is not a word");
    assert!(Config::parse("new_tab = true").is_err(), "nor a yes or a no");
}

#[test]
fn a_script_that_drives_the_window_gets_a_shell_where_the_file_says_nothing() {
    // The one place that asks the environment is `Config::new_tab`; what it asks is this function, so a test that does not touch the process's
    // environment (the tests of a window run side by side) can still pin the rule.
    assert_eq!(NewTabOpens::unsaid(true), NewTabOpens::Terminal);
    assert_eq!(NewTabOpens::unsaid(false), NewTabOpens::Thread);
    // A person's own word comes first in either case, so that a scripted window can be told to open Threads (the new scripts do).
    let thread = Config::parse("new_tab = \"thread\"").unwrap();
    assert_eq!(thread.new_tab, Some(NewTabOpens::Thread));
}

#[test]
fn the_template_names_the_key_at_its_default_beside_chat_tools_and_it_parses() {
    assert_eq!(TEMPLATE.lines().filter(|line| *line == "# new_tab = \"thread\"").count(), 1);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# chat_tools") < at("# new_tab"), "it is in the table of the agents, after the tools that a Thread is given");
    let line = TEMPLATE.lines().find(|line| line.starts_with("# new_tab = ")).map(|line| format!("{}\n", &line[2..])).unwrap();
    assert_eq!(Config::parse(&line).unwrap().new_tab, Some(NewTabOpens::Thread), "the line says what is already so");
}

#[test]
fn the_reference_says_what_the_key_does_and_what_its_default_is() {
    let row = crate::testkit::tree::read("docs/REFERENCE.md").lines().find(|line| line.starts_with("| `new_tab` |")).expect("REFERENCE.md has a row for new_tab");
    for word in ["| `\"thread\"` |", "`thread`", "`terminal`", "\u{2325}\u{2318}T", "\u{2325}\u{2318}N", "CURSIO_SCRIPT"] {
        assert!(row.contains(word), "the row of new_tab does not say {word}: {row}");
    }
    // Mended to the new fact: since the keys of bf1e15dc8 a new Thread has a second way, Command-N, and the table says it.
    for keys in ["| New Thread | \u{2325}\u{2318}N or \u{2318}N |", "| New Terminal | \u{2325}\u{2318}T |"] {
        assert!(crate::testkit::tree::read("docs/REFERENCE.md").lines().any(|line| line == keys), "the shortcuts table has no line {keys}");
    }
}

#[test]
fn the_agent_that_was_last_used_in_each_project_is_saved_and_read_back_and_an_old_file_has_none() {
    let state = State { project_agents: vec![("/work/a".to_string(), "codex".to_string())], ..State::default() };
    let text = serde_json::to_string(&state).unwrap();
    assert!(text.contains("project_agents"), "{text}");
    let back: State = serde_json::from_str(&text).unwrap();
    assert_eq!(back.project_agents, state.project_agents);
    let old: State = serde_json::from_str("{}").unwrap();
    assert!(old.project_agents.is_empty(), "a layout saved before this key has none");
    assert!(!serde_json::to_string(&State::default()).unwrap().contains("project_agents"), "and an empty list is not written");
}
