//! What the card of a Thread that did not open says for Cursor Agent when the program behind the name is Grok Build and wants the sign-in of Grok (`vendors::cursor::kind`): one sentence that names
//! the program and says what to press, in the failure card that was there, with its buttons. Every other agent, every other failure and the program that was there before are told as ever.
//! Logic only: the program is what a test says it is (`forced`), and the words are those of the English the code is written in and of the Russian that `i18n/ru.tsv` has.

use super::ended::{DeadEnd, DeadEndButton, dead_end_buttons};
use super::*;
use crate::i18n::Lang;
use crate::testkit::vendors::cursor::kind::forced;
use crate::vendors::cursor::kind::ProgramKind;

/// What the engine says when `session/new` was refused with `Authentication required` and the program listed no way to sign in.
const SAID: &str = "no session: Authentication required; Cursor Agent wants you signed in and offers no way: start it by hand";

const SENTENCE: &str = "Cursor Agent now runs Grok Build, so it needs your Grok sign-in. Press Open in Terminal and sign in there.";

#[test]
fn a_cursor_agent_that_is_grok_build_is_told_to_sign_in_to_grok_in_one_sentence() {
    let _is = forced(ProgramKind::Unified);
    assert_eq!(reason_line("Cursor Agent", SAID), SENTENCE);
    // The name is the one the card shows, so a start line that says more of it is no other agent.
    assert_eq!(reason_line("Cursor Agent ", SAID), SENTENCE);
}

#[test]
fn the_program_that_names_its_own_login_is_told_so_before_its_version_has_been_read() {
    // A program whose version was not read yet (`Unknown`) that says `grok login` in what it refused with is Grok Build all the same.
    let said = "no session: Authentication required; Not signed in. Run `grok login --device-code` to sign in";
    assert_eq!(reason_line("Cursor Agent", said), SENTENCE);
}

#[test]
fn the_program_that_was_there_before_and_every_other_agent_and_failure_are_told_as_ever() {
    let ever = plain_error(SAID).line;
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _is = forced(kind);
        assert_eq!(reason_line("Cursor Agent", SAID), ever, "{kind:?}");
    }
    let _is = forced(ProgramKind::Unified);
    // The sentence is for Cursor Agent only: the others have their own programs and their own sign-ins.
    for who in ["Claude Code", "Codex", "Grok", "Gemini CLI", "OpenCode", "Droid", ""] {
        assert_eq!(reason_line(who, SAID), ever, "{who:?}");
        assert!(!reason_line(who, SAID).contains("Grok Build"), "{who:?}");
    }
    // And it is for a missing sign-in only: a failure of another kind of the same agent keeps its own line.
    // MENDED to the new fact: a failure of the road to the servers of an agent that has servers of its own is told with them named (`thread_states::reach`), and that is the line that such a
    // failure keeps; every other failure keeps the line of the table as it was.
    for said in ["no session: Cursor Agent exited with code 1", "no session: rate limit exceeded", "no session: connection refused", ""] {
        assert!(!reason_line("Cursor Agent", said).contains("Grok Build"), "{said:?}");
        let own = crate::thread_states::reach::named_plain(plain_error(said), "Cursor Agent").line;
        assert_eq!(reason_line("Cursor Agent", said), own, "{said:?}");
    }
    assert_eq!(reason_line("Cursor Agent", "no session: connection refused"), "Cursio cannot reach Cursor\u{2019}s servers from this network");
    assert_eq!(reason_line("Cursor Agent", "no session: rate limit exceeded"), plain_error("no session: rate limit exceeded").line, "no road to the servers is in it");
}

#[test]
fn the_sentence_has_its_russian_and_the_name_of_the_agent_in_its_place() {
    let _is = forced(ProgramKind::Unified);
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let said = reason_line("Cursor Agent", SAID);
    assert!(said.contains("Cursor Agent") && said.contains("Grok Build") && said.contains("Открыть в Терминале"), "{said}");
    assert!(!said.contains("{agent}"), "{said}");
}

#[test]
fn the_card_of_that_failure_is_never_a_dead_end() {
    // Where the Thread did not open, the card offers the retry, the agent's own screen (which asks for the sign-in itself), and the way out.
    assert_eq!(
        dead_end_buttons(DeadEnd::DidNotOpen, "Cursor Agent", SAID, false, false, false, true),
        vec![DeadEndButton::TryAgain, DeadEndButton::OpenInTerminal, DeadEndButton::CloseTab]
    );
    // The sentence says to press `Open in Terminal`, so a program that is missing, which is told by its own card, does not carry the sentence's promise: the button is not offered then.
    let buttons = dead_end_buttons(DeadEnd::DidNotOpen, "Cursor Agent", SAID, false, true, false, true);
    assert!(!buttons.contains(&DeadEndButton::OpenInTerminal) && buttons.last() == Some(&DeadEndButton::CloseTab), "{buttons:?}");
}
