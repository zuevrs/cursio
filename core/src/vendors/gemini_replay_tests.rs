//! The words of Gemini CLI's replay of a saved session are its card's, and no other agent's (b4736). Loading a session, Gemini CLI tells the context that it writes at the head of its own sessions as a
//! message of the user, and the answer of a tool as a placeholder: `VendorAcpQuirks::is_replay_preamble` and `is_replay_tool_answer` say so for its card. They lived in the engine's transcript, which read
//! them for every agent, so that a person's own message that looked like them was cut out of any Thread. The Thread's side of this (that the messages typed come back whole) is `acp::tests::replay_context`
//! and `gemini_replay_wire`.

use super::{VendorAcpQuirks, VendorId};

fn gemini() -> &'static dyn VendorAcpQuirks {
    VendorId::Gemini.spec().acp_quirks
}

const PREAMBLE: &str = "<session_context>\nThis is the Gemini CLI. We are setting up the context for our chat.\nToday's date is Saturday, November 21, 2026.\n</session_context>";

#[test]
fn the_whole_context_that_gemini_writes_is_its_preamble_and_words_that_only_mention_it_are_not() {
    assert!(gemini().is_replay_preamble(PREAMBLE));
    assert!(gemini().is_replay_preamble(&format!("  \n{PREAMBLE}\n\n")), "the program's own blank space around it is nothing");
    for words in [
        "please explain the <session_context> block of this log",
        "the log ends with </session_context>",
        "<session_context>\nThis is the Gemini CLI.\n</project_context>\n</session_con",
        "<session_context>",
        "</session_context>",
        "",
        "   ",
    ] {
        assert!(!gemini().is_replay_preamble(words), "{words:?} is the person's");
    }
}

#[test]
fn a_run_of_placeholders_for_the_answers_of_tools_is_what_gemini_wrote_and_anything_else_is_the_persons() {
    for words in ["[Function Response: read_file]", "[Function Response: read_file][Function Response: run_shell_command]", "[Function Response: a.b-c_d:e]\n  [Function Response: x]", " [Function Response: x] "] {
        assert!(gemini().is_replay_tool_answer(words), "{words:?} is what the program wrote");
    }
    let longest = "n".repeat(128);
    assert!(gemini().is_replay_tool_answer(&format!("[Function Response: {longest}]")), "128 characters are a name");
    for words in [
        "what does [Function Response: read_file] mean in the log?",
        "[Function Response: read_file] came back empty, why?",
        "[Function Response: ]",
        "[Function Response: read_file",
        "Function Response: read_file",
        "[Function Response: read file]",
        "[Function Response: read_file]]",
        "",
        "   ",
    ] {
        assert!(!gemini().is_replay_tool_answer(words), "{words:?} is the person's");
    }
    let too_long = "n".repeat(129);
    assert!(!gemini().is_replay_tool_answer(&format!("[Function Response: {too_long}]")), "129 are not a name of a tool");
}

#[test]
fn no_other_card_says_either_of_them_of_the_very_same_words() {
    for id in VendorId::ALL.iter().filter(|id| **id != VendorId::Gemini) {
        let card = id.spec().acp_quirks;
        assert!(!card.is_replay_preamble(PREAMBLE), "{}: the context of Gemini CLI is no preamble of its", id.spec().display_name);
        assert!(!card.is_replay_tool_answer("[Function Response: read_file]"), "{}: the placeholder of Gemini CLI is no answer of a tool of its", id.spec().display_name);
    }
}
