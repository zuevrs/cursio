//! What is a name and what is not, in the title that an agent says of its session (build225 item 3, his hand check C123: a session read `π > zuevrs` on the
//! agent's own screen and `omp` in the Thread, and changed at every switch). A title that is only the agent's mark or a spinner, the agent's own name and the
//! folder it is in says what every session of that agent says, so it is no name, and a tab that wore a name keeps it (`Terminal::heading`).
//!
//! The shapes are the ones that `vendors/real_screens` recorded from the real agents (the folder there is the name of the folder of the recording):
//! omp 18.16.0 `π >`, `π > FOLDER` and `π ⠋ FOLDER` while it works; Claude Code 2.1.295 `✳ Claude Code`, `◐ Claude Code` and `◑ Claude Code` while it works, and
//! `✳ PONG reply test` once the session has a name; Codex 0.166.0 the folder alone, and `⠸ FOLDER` while it works; OpenCode 1.19.0 `OpenCode`, and
//! `OC | PONG reply test` once the session has a name. Codex's own name as a title (`codex`) is not a recorded title: it is the agent's name, which the rule
//! reads as no name for any agent. Cursor Agent's recorded title is `Cursor Agent - ✅ Ready`: a name and a state in one, which this rule calls a name, since
//! the other states of its title were not recorded.

use super::*;

const OMP_FOLDER: &str = "work-c103-omp-110";
const CODEX_FOLDER: &str = "work-c103-codex-110";

#[test]
fn what_omp_says_of_every_session_is_no_name_and_what_a_session_is_called_is() {
    for title in ["π >", "π > work-c103-omp-110", "π ⠋ work-c103-omp-110", "π ⠹ work-c103-omp-110", "π > zuevrs"] {
        let folder = if title.ends_with("zuevrs") { "zuevrs" } else { OMP_FOLDER };
        assert!(is_default_title(title, Some(folder)), "{title:?} is the mark, the spinner and the folder");
    }
    assert!(is_default_title("π >", None), "before omp knows the folder it says its mark alone");
    assert!(is_default_title("omp", Some("zuevrs")), "the agent's own name is no name either");
    // The title of a session, as omp's screen would carry it after its mark (constructed: the recorded session had none yet).
    assert!(!is_default_title("π > Printed: OAK-79", Some("zuevrs")));
    assert!(!is_default_title("π > Fix the login form", Some("zuevrs")));
}

#[test]
fn what_claude_code_says_of_every_session_is_no_name_and_what_a_session_is_called_is() {
    for title in ["✳ Claude Code", "◐ Claude Code", "◑ Claude Code", "claude", "Claude Code", "claude-code"] {
        assert!(is_default_title(title, Some("zuevrs")), "{title:?} is the agent's mark or spinner and its name");
    }
    for title in ["✳ PONG reply test", "✳ PONG reply", "◑ PONG reply test", "✳ Fix the login form"] {
        assert!(!is_default_title(title, Some("zuevrs")), "{title:?} names the session");
    }
}

#[test]
fn what_codex_says_of_every_session_is_no_name_and_what_a_session_is_called_is() {
    for title in ["work-c103-codex-110", "⠸ work-c103-codex-110", "⠋ work-c103-codex-110", "codex", "Codex", "⠇ codex"] {
        assert!(is_default_title(title, Some(CODEX_FOLDER)), "{title:?} is the folder, the agent's name and a spinner");
    }
    assert!(!is_default_title("Reply with PONG | work-c103-codex-110", Some(CODEX_FOLDER)), "the name of the session before the folder");
    assert!(!is_default_title("work-c103-codex-110", Some("another-folder")), "a folder that is not this pane's is a word like another");
}

#[test]
fn what_opencode_says_of_every_session_is_no_name_and_what_a_session_is_called_is() {
    for title in ["OpenCode", "opencode", "open-code", "OpenCode "] {
        assert!(is_default_title(title, Some("zuevrs")), "{title:?} is the agent's name");
    }
    assert!(!is_default_title("OC | PONG reply test", Some("zuevrs")), "the mark of OpenCode and the name of the session");
}

#[test]
fn a_title_that_says_nothing_is_no_name_and_a_program_word_is_one() {
    // Nothing, blanks and signs alone.
    for title in ["", "   ", "\u{200b}", ">", "π", "\u{2733}", "⠋ >", "- | -"] {
        assert!(is_default_title(title, Some("zuevrs")), "{title:?} says nothing");
    }
    // A shell's own word is its program's, and a title that has a word of its own in it is a name, whatever else it holds.
    for title in ["zuevrs@mac: ~/proj", "~/proj", "zsh", "vim notes.md", "x", "7", "π > zuevrs > notes"] {
        assert!(!is_default_title(title, Some("zuevrs")), "{title:?} is somebody's word");
    }
    // The case of a letter is not a difference, in the folder's name or in the agent's.
    assert!(is_default_title("ZUEVRS", Some("zuevrs")) && is_default_title("CLAUDE CODE", None));
    // The home folder is a sign, and a mark in front of it is nothing more.
    assert!(is_default_title("π > ~", Some("~")));
}
