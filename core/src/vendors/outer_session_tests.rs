//! The names of an outer session (b856, I05): the card that lists them, what is never taken out, and a program that really starts without them.
//! A test names variables and never prints a value; none changes the environment of the process that runs it (a program is given its own).

use super::outer_session::is_left_by_an_outer_session;
#[cfg(unix)]
use super::outer_session::forget_from;
use super::{VendorId, all};
#[cfg(unix)]
use std::ffi::OsString;
#[cfg(unix)]
use std::process::Command;

/// What a Claude Code session leaves, as the card has it: the pin of the list itself, so that a name taken out of it or put in is a decision.
const LEFT: [&str; 13] = [
    "CLAUDECODE",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_HOST_SESSION_ID",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_DESKTOP_APP_VERSION",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_EFFORT",
    "CLAUDE_PID",
    "CLAUDE_AGENT_SDK_VERSION",
];

/// What a Gemini CLI leaves for the commands of its shell tool, as its card has it. It is READ from the published source of 0.72.1 (`shellExecutionService.ts` sets it, `config.ts` refuses an
/// interactive session that starts with it) and was not seen on a run; 0.68.0 set only `GEMINI_CLI=1`, which refuses nothing.
const GEMINI_LEFT: [&str; 1] = ["GEMINI_CLI_IN_SHELL"];

/// Names of Gemini CLI that stay: the folder it reads for itself, a person's own key, the plain marker that tools read, the switch that the same guard reads and nothing in its source sets, and the two
/// that its first screen reads (`gemini::SPEC`).
const GEMINI_STAYS: [&str; 6] = ["GEMINI_CLI_HOME", "GEMINI_API_KEY", "GEMINI_CLI", "GEMINI_CLI_NESTED_SESSION", "GEMINI_CLI_TRUST_WORKSPACE", "GEMINI_CLI_NO_RELAUNCH"];

/// Names that belong to a person or to an agent, and stay.
const STAYS: [&str; 12] = [
    "CLAUDE_CONFIG_DIR",
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_MODEL",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_USE_BEDROCK",
    "CODEX_HOME",
    "OPENAI_API_KEY",
    "CURSOR_API_KEY",
    "SSH_AUTH_SOCK",
    "HOME",
];

/// The Gemini CLI card joined the Claude one on the word of its published source (0.72.1), which says what its shell tool sets and what its start refuses: no other card lists a name
/// that no session of its agent was seen to leave or that its source does not set.
#[test]
fn the_claude_and_gemini_cards_list_what_an_outer_session_leaves_and_no_other_card_lists_any() {
    let card = VendorId::Claude.spec().outer_session_env;
    assert_eq!(card, LEFT, "the list of the Claude card moved: say why in the test that pins it");
    assert_eq!(VendorId::Gemini.spec().outer_session_env, GEMINI_LEFT, "the list of the Gemini CLI card moved: say why in the test that pins it");
    for vendor in all() {
        if *vendor != VendorId::Claude && *vendor != VendorId::Gemini {
            assert!(vendor.spec().outer_session_env.is_empty(), "the card of {} lists names that no session of its agent was seen to leave", vendor.spec().key);
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for name in card.iter().chain(GEMINI_LEFT.iter()) {
        assert!(name.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_'), "{name} is not the spelling of a variable");
        assert!(seen.insert(*name), "{name} is listed twice");
    }
}

#[test]
fn every_listed_name_is_one_an_outer_session_leaves() {
    for name in LEFT {
        assert!(is_left_by_an_outer_session(name), "{name} is on the card and is not taken out");
    }
    for name in GEMINI_LEFT {
        assert!(is_left_by_an_outer_session(name), "{name} is on the card of Gemini CLI and is not taken out");
    }
}

#[test]
fn what_an_agent_reads_for_itself_and_what_a_person_sets_is_never_taken_out_and_no_card_lists_it() {
    for name in STAYS {
        assert!(!is_left_by_an_outer_session(name), "{name} is a person's or an agent's own and was taken out");
        assert!(!LEFT.contains(&name), "{name} is in the pinned list");
    }
    for name in GEMINI_STAYS {
        assert!(!is_left_by_an_outer_session(name), "{name} is a person's or Gemini CLI's own and was taken out");
        assert!(!GEMINI_LEFT.contains(&name) && !LEFT.contains(&name), "{name} is in a pinned list");
    }
    for vendor in all() {
        let spec = vendor.spec();
        for own in spec.config_env_vars {
            assert!(!is_left_by_an_outer_session(own), "the folder {own} that {} reads for itself is taken out", spec.key);
            assert!(!spec.outer_session_env.contains(own), "{} lists {own}, which it reads for itself", spec.key);
        }
        for listed in spec.outer_session_env {
            assert!(!listed.starts_with("ANTHROPIC_"), "{} lists {listed}: a person's own provider settings stay", spec.key);
        }
    }
}

#[test]
fn a_name_that_only_looks_like_one_stays_whole_spellings_only() {
    // A name of a later version, one that is made up, one that is a prefix of a listed name, one that continues a listed name, one in the wrong case.
    for name in [
        "CLAUDE_CODE_SOMETHING_NEW",
        "CLAUDE_CODE_MADE_UP_BY_THE_TEST",
        "CLAUDE_CODE_SESSION",
        "CLAUDE_CODE_SESSION_ID_2",
        "CLAUDECODE2",
        "CLAUDE",
        "CLAUDE_",
        "claudecode",
        "Claude_Pid",
        "",
        " CLAUDECODE",
        // Gemini CLI's: a name that continues the listed one, one that stops short of it, one in the wrong case, and the guard's other switch.
        "GEMINI_CLI_IN_SHELL_2",
        "GEMINI_CLI_IN_SHEL",
        "gemini_cli_in_shell",
        "GEMINI_CLI_NESTED_SESSION",
    ] {
        assert!(!is_left_by_an_outer_session(name), "{name:?} is not on a card and was taken out");
    }
}

/// The names that `command` runs a program with, and nothing else of it: the program is `sh`, which prints the names of its environment through
/// `cut` and not a value; the command is given an environment of its own first, so nothing of the process that runs this test is in it.
#[cfg(unix)]
fn names_it_runs_with(command: &mut Command) -> Vec<String> {
    let out = command
        .args(["-c", "env | cut -d= -f1"])
        .output()
        .expect("sh runs");
    assert!(out.status.success(), "sh did not end well");
    String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect()
}

#[cfg(unix)]
#[test]
fn a_program_that_is_started_after_the_forgetting_has_none_of_the_names_and_keeps_every_other_one() {
    let mut command = Command::new("/bin/sh");
    command.env_clear().env("PATH", "/usr/bin:/bin");
    let mut given: Vec<OsString> = Vec::new();
    for name in LEFT.iter().chain(STAYS.iter()).chain(["CLAUDE_CODE_MADE_UP_BY_THE_TEST", "CLAUDE_CODE_SESSION_ID_2"].iter()) {
        command.env(name, "a-value-of-the-test");
        given.push(OsString::from(name));
    }
    forget_from(&mut command, given);
    let names = names_it_runs_with(&mut command);
    for name in LEFT {
        assert!(!names.iter().any(|seen| seen == name), "the program still has {name}");
    }
    for name in STAYS.iter().chain(["CLAUDE_CODE_MADE_UP_BY_THE_TEST", "CLAUDE_CODE_SESSION_ID_2"].iter()) {
        assert!(names.iter().any(|seen| seen == name), "the program lost {name}, which is not an outer session's");
    }
}

#[cfg(unix)]
#[test]
fn only_the_names_that_are_given_are_looked_at_and_one_that_is_not_text_does_not_stop_the_others() {
    // A program is made to forget the names it is told of: a name that was not given stays, and a name that is not text (no card names one) is passed over.
    let mut command = Command::new("/bin/sh");
    command.env_clear().env("PATH", "/usr/bin:/bin").env("CLAUDECODE", "1").env("CLAUDE_PID", "1");
    let mut given = vec![OsString::from("CLAUDECODE")];
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;
        given.insert(0, OsString::from_vec(vec![0xff, 0xfe, b'X']));
    }
    forget_from(&mut command, given);
    let names = names_it_runs_with(&mut command);
    assert!(!names.iter().any(|seen| seen == "CLAUDECODE"), "{names:?}");
    assert!(names.iter().any(|seen| seen == "CLAUDE_PID"), "a name that was not given is not forgotten: {names:?}");
}

/// What the guard of Gemini CLI 0.72.1 (`config.ts`) does, as a program of its own: it ends with exit 1 at once when `GEMINI_CLI_IN_SHELL` is `1` and starts otherwise. It is a stand-in
/// for that one check, so that no real agent is started.
#[cfg(unix)]
fn the_guard_lets_it_start(command: &mut Command) -> bool {
    command.args(["-c", "test \"${GEMINI_CLI_IN_SHELL-}\" != 1"]).status().expect("sh runs").success()
}

#[cfg(unix)]
#[test]
fn a_gemini_cli_started_under_a_command_of_another_one_is_refused_and_starts_after_the_forgetting() {
    // The new shape: 0.72.1 gives the commands of its shell tool the name with the value 1, and a program that starts with it is ended by the guard.
    let mut refused = Command::new("/bin/sh");
    refused.env_clear().env("PATH", "/usr/bin:/bin").env("GEMINI_CLI_IN_SHELL", "1");
    assert!(!the_guard_lets_it_start(&mut refused), "the stand-in must refuse the name with the value 1, or what follows proves nothing");
    // The same environment, given to a program that Cursio starts: the name is forgotten and the guard lets it start.
    let mut started = Command::new("/bin/sh");
    started.env_clear().env("PATH", "/usr/bin:/bin").env("GEMINI_CLI_IN_SHELL", "1");
    forget_from(&mut started, [OsString::from("GEMINI_CLI_IN_SHELL")]);
    assert!(the_guard_lets_it_start(&mut started), "a program that is started after the forgetting still has GEMINI_CLI_IN_SHELL");
    // The old shape: the commands of 0.68.0 had only the plain marker, which the guard does not read, and a person's own shell has neither: both start, with the forgetting and without it.
    let mut old = Command::new("/bin/sh");
    old.env_clear().env("PATH", "/usr/bin:/bin").env("GEMINI_CLI", "1");
    assert!(the_guard_lets_it_start(&mut old), "the plain marker is no reason to refuse");
    forget_from(&mut old, [OsString::from("GEMINI_CLI")]);
    assert!(the_guard_lets_it_start(&mut old));
}

#[cfg(unix)]
#[test]
fn a_program_started_after_the_forgetting_has_not_the_name_of_a_gemini_cli_shell_and_keeps_every_other_one() {
    let mut command = Command::new("/bin/sh");
    command.env_clear().env("PATH", "/usr/bin:/bin");
    let mut given: Vec<OsString> = Vec::new();
    for name in GEMINI_LEFT.iter().chain(GEMINI_STAYS.iter()).chain(LEFT.iter()) {
        command.env(name, "a-value-of-the-test");
        given.push(OsString::from(name));
    }
    forget_from(&mut command, given);
    let names = names_it_runs_with(&mut command);
    for name in GEMINI_LEFT.iter().chain(LEFT.iter()) {
        assert!(!names.iter().any(|seen| seen == name), "the program still has {name}");
    }
    for name in GEMINI_STAYS {
        assert!(names.iter().any(|seen| seen == name), "the program lost {name}, which is not a Gemini CLI shell's");
    }
}
