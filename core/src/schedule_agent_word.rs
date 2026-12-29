//! What Cursio says of the agent word of a schedule (`agent = "claude"` in a `[[schedule]]`): whether a card of Cursio names it. It has no window code, so
//! the form of an Automation and `cursio schedule list` say the same thing in the same words; `schedule_words` is the window's other words for schedules.

/// What the form of an Automation and `cursio schedule list` say of an agent word that no card names. The word is typed into a pane's shell as it
/// stands (`scheduler::job_for`), so a word that is none of the agents is a command, and a name that is spelled wrong is a program that is not found.
pub const AGENT_UNKNOWN: &str = "This word is no agent that Cursio knows: it runs as a command";

/// Whether a card of Cursio names the word: a key, a name, an alias or a program (`vendors::by_name`), by its first word where there are flags
/// after it (`claude --model opus`).
pub fn agent_known(word: &str) -> bool {
    crate::vendors::by_name(word).is_some()
}

/// What is said under the field of the agent: `AGENT_UNKNOWN` for a word that no card names, and nothing for a word that one does and for no
/// word at all (the form asks for one in its own words).
pub fn agent_note(word: &str) -> Option<&'static str> {
    let word = word.trim();
    (!word.is_empty() && !agent_known(word)).then_some(AGENT_UNKNOWN)
}

/// The same for the listing of the command line, where the line has to say whose word it is: `nightly: agent "claudee": This word is …`. The word
/// is quoted as Rust quotes it, so that a control character in a config file is never printed raw into a person's terminal.
pub fn agent_listing_note(name: &str, word: &str) -> Option<String> {
    agent_note(word).map(|note| format!("{name}: agent {:?}: {note}", word.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_that_a_card_names_is_an_agent_and_any_other_word_is_a_command() {
        for known in ["claude", "Claude Code", "claude-code", "codex", "CODEX", "omp", "pi", "cursor-agent", "Cursor Agent", "opencode", "gemini", "grok", "dsh"] {
            assert!(agent_known(known), "{known}");
            assert_eq!(agent_note(known), None, "{known}");
        }
        // What the shell would run is read by its first word, and a path by its file's name; the spaces round a word are not part of it.
        for known in ["  claude  ", "/usr/local/bin/claude", "claude --model opus", "codex exec 'tidy up'"] {
            assert!(agent_known(known), "{known}");
        }
        for unknown in ["claud", "claudee", "make", "cargo test", "aider", "bash -lc claude", "my-agent --acp", "git status -sb"] {
            assert!(!agent_known(unknown), "{unknown}");
            assert_eq!(agent_note(unknown), Some(AGENT_UNKNOWN), "{unknown}");
        }
        assert_eq!(AGENT_UNKNOWN, "This word is no agent that Cursio knows: it runs as a command", "the words of the form and of the command line are one");
    }

    #[test]
    fn no_word_at_all_is_not_told_as_an_unknown_one_because_the_form_asks_for_a_word_in_its_own_words() {
        for blank in ["", " ", "\t", "\n", "  \t \n "] {
            assert_eq!(agent_note(blank), None, "{blank:?}");
            assert_eq!(agent_listing_note("nightly", blank), None, "{blank:?}");
        }
    }

    #[test]
    fn a_hostile_word_is_a_command_that_is_told_and_never_a_panic_or_a_slow_look() {
        let long = "claude".repeat(20_000);
        let spaced = format!("claude {}", "x ".repeat(50_000));
        let words = ["\u{0}", "claude\u{0}", "\u{202e}edualc", "クロード", "😀", "claude;", "a\u{1b}[31mb", long.as_str(), spaced.as_str()];
        let began = std::time::Instant::now();
        for word in words {
            // The question and the sentence agree: a word that is not known has the line, and one that is known has none.
            assert_eq!(agent_note(word).is_some(), !agent_known(word) && !word.trim().is_empty());
        }
        assert!(agent_known(&spaced), "the first word of a long line is the word");
        assert!(!agent_known(&long), "one long word that is no name is no agent");
        assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(2)), "a long word is read in a moment");
    }

    #[test]
    fn the_listing_of_the_command_line_names_the_schedule_and_the_word_in_the_same_sentence() {
        assert_eq!(
            agent_listing_note("nightly", "claudee").as_deref(),
            Some("nightly: agent \"claudee\": This word is no agent that Cursio knows: it runs as a command")
        );
        assert_eq!(agent_listing_note("nightly", " claudee ").as_deref(), agent_listing_note("nightly", "claudee").as_deref(), "the spaces are not the word");
        assert_eq!(agent_listing_note("nightly", "claude"), None);
        // A word with a control character is shown as a program writes it, and is never sent to the terminal as it is.
        let said = agent_listing_note("x", "a\u{1b}[31mb").expect("an unknown word");
        assert!(!said.contains('\u{1b}'), "{said:?}");
    }
}
