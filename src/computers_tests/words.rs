//! c4: two small words, found by the owner's real checks (F9 and F10). A command that cannot work on another computer says why before
//! anything is sent (`project` with no pane: the far command starts in the home of its login, which is never a project, and ended
//! with 1 and no word), and a wait that ran out of time on a pane with no agent says that there is none to wait for (it said
//! `it is -`). The words of an agent's state, and every other command, stay as they were.

#[cfg(unix)]
use super::*;
use crate::control::not_in_time_words;
use crate::wire::{AgentState, PaneInfo, PaneStatus};
use crate::testkit::wire::pane_info_for_test;

#[cfg(unix)]
const NO_PANE: &str = "cursio: on another computer a project is named by its pane: cursio project root --pane PANE --machine NAME\n";

/// An ssh that writes a line in a file of the test when it is run, and ends well: the way to it, and to the file.
#[cfg(unix)]
fn noting(stand: &Stand, name: &str) -> (String, String) {
    let ran = stand.file(&format!("{name}.ran"), "");
    let ssh = stand.ssh(name, &format!("echo ran >> '{ran}'; exit 0"));
    (ssh, ran)
}

#[cfg(unix)]
fn was_run(ran: &str) -> bool {
    !std::fs::read_to_string(ran).unwrap().is_empty()
}

#[cfg(unix)]
#[test]
fn a_project_asked_of_another_computer_with_no_pane_is_told_what_names_one_and_nothing_is_sent() {
    let stand = Stand::new("words-project-no-pane");
    for (at, args) in [
        &["root"][..],
        &["root", "--json"],
        &["files"],
        &["files", "src", "--find", "main"],
        &["read", "Cargo.toml", "--from", "3"],
        &["thread", "abc123", "--tail", "5"],
    ]
    .into_iter()
    .enumerate()
    {
        let (ssh, ran) = noting(&stand, &format!("ssh-{at}"));
        let (ended, err) = run_on(&ssh, computer(None), "project", args);
        assert_eq!(ended, Some(2), "{args:?}: a fault of the words typed ends with 2");
        assert_eq!(err, NO_PANE, "{args:?}");
        assert!(!was_run(&ran), "{args:?}: no connection is made for words that cannot work");
    }
}

#[cfg(unix)]
#[test]
fn a_word_after_the_two_dashes_that_looks_like_the_pane_is_text_and_names_none() {
    let stand = Stand::new("words-project-dashes");
    let (ssh, ran) = noting(&stand, "ssh");
    // The Computer is named before the dashes (after them `--machine` is text too, and the command would be this computer's own).
    let (ended, err) = run_words(&ssh, computer(None), "project", &["read", "--machine", "devbox", "--", "--pane"]);
    assert_eq!(ended, Some(2), "a fault of the words typed ends with 2");
    assert_eq!(err, NO_PANE);
    assert!(!was_run(&ran), "no connection is made for words that cannot work");
    // The same words with the machine after them name no Computer at all: it is for this one, and nothing is sent.
    let (ended, err) = run_on(&ssh, computer(None), "project", &["read", "--", "--pane"]);
    assert_eq!((ended, err.as_str()), (None, ""), "after the dashes `--machine` is only text");
    assert!(!was_run(&ran));
}

#[cfg(unix)]
#[test]
fn a_project_that_names_its_pane_is_sent_as_before_in_either_way_of_saying_it() {
    let stand = Stand::new("words-project-pane");
    for (at, args) in [&["root", "--pane", "3"][..], &["root", "--pane=3"], &["--pane", "p1", "files"], &["read", "a.rs", "--pane=7", "--json"]]
        .into_iter()
        .enumerate()
    {
        let (ssh, ran) = noting(&stand, &format!("ssh-{at}"));
        let (ended, err) = run_on(&ssh, computer(None), "project", args);
        assert_eq!(ended, Some(0), "{args:?}");
        assert_eq!(err, "", "{args:?}");
        assert!(was_run(&ran), "{args:?}: the far end is asked");
    }
}

#[cfg(unix)]
#[test]
fn a_request_for_the_usage_is_not_refused_for_having_no_pane() {
    let stand = Stand::new("words-project-help");
    for (at, args) in [&["--help"][..], &["-h"], &["help"]].into_iter().enumerate() {
        let (ssh, ran) = noting(&stand, &format!("ssh-{at}"));
        let (ended, err) = run_on(&ssh, computer(None), "project", args);
        assert_eq!((ended, err.as_str()), (Some(0), ""), "{args:?}");
        assert!(was_run(&ran), "{args:?}");
    }
}

#[cfg(unix)]
#[test]
fn only_a_project_is_asked_for_a_pane_and_only_when_a_computer_is_named() {
    let stand = Stand::new("words-project-only");
    // Another command with no pane in its words is sent.
    let (ssh, ran) = noting(&stand, "ssh-git");
    let (ended, err) = run_on(&ssh, computer(None), "git", &["status"]);
    assert_eq!((ended, err.as_str()), (Some(0), ""));
    assert!(was_run(&ran));
    // A project of this computer is no business of `on_machine`: it says so by answering with nothing, and reads no config.
    let words: Vec<String> = vec!["root".to_string()];
    let mut err = Vec::new();
    let ended = crate::on_machine_with(&ssh, &|| panic!("a command that names no computer reads no config"), "project", &words, &mut err);
    assert_eq!(ended, None);
    assert!(err.is_empty());
}

/// A pane with an agent that has said `state` and, with it, `message`.
fn with_agent(state: AgentState, message: Option<&str>) -> PaneInfo {
    let status = PaneStatus {
        state,
        message: message.map(str::to_string),
        serial: 1,
        task: None,
        activity: None,
        agent: None,
        subagents: Vec::new(),
        session: None,
        doing: None,
    };
    PaneInfo { process: "claude".into(), status: Some(status), ..pane_info_for_test(7) }
}

#[test]
fn a_wait_that_ran_out_of_time_on_a_plain_shell_says_there_is_no_agent_to_wait_for() {
    for shell in ["zsh", "-zsh", "bash", "fish", "sh"] {
        let pane = PaneInfo { process: shell.into(), ..pane_info_for_test(7) };
        assert_eq!(
            not_in_time_words(&pane),
            "cursio: not in time; the pane has no agent to wait for (it is a plain shell)",
            "{shell}"
        );
    }
}

#[test]
fn a_wait_on_a_pane_with_a_program_that_is_no_shell_and_no_agent_names_the_program() {
    let pane = PaneInfo { process: "vim".into(), ..pane_info_for_test(7) };
    assert_eq!(not_in_time_words(&pane), "cursio: not in time; the pane has no agent to wait for (it runs vim)");
    // A name that is long or has odd white space in it is cut by whole characters and in one line.
    let long = PaneInfo { process: format!("{}\n{}", "a".repeat(30), "b".repeat(30)), ..pane_info_for_test(7) };
    let words = not_in_time_words(&long);
    assert!(words.starts_with("cursio: not in time; the pane has no agent to wait for (it runs a"), "{words}");
    assert_eq!(words.lines().count(), 1, "{words}");
    // A pane that says nothing of what is in it is not given a name that it does not have.
    let unknown = PaneInfo { process: String::new(), ..pane_info_for_test(7) };
    assert_eq!(not_in_time_words(&unknown), "cursio: not in time; the pane has no agent to wait for");
}

#[test]
fn the_words_of_an_agents_state_stay_as_they_were_when_the_time_runs_out() {
    assert_eq!(not_in_time_words(&with_agent(AgentState::Working, None)), "cursio: not in time; it is working");
    assert_eq!(
        not_in_time_words(&with_agent(AgentState::Waiting, Some("may I run the tests?"))),
        "cursio: not in time; it is waiting: may I run the tests?"
    );
    // A program that ended is told as it was too: it is a state, whatever was in the pane.
    let ended = PaneInfo { exited: Some(3), ..pane_info_for_test(7) };
    assert_eq!(not_in_time_words(&ended), "cursio: not in time; it is exited 3");
}
