//! A command-line parser's words for a word of the line that it does not know. A program that is older than the line a Thread starts it with ends at once and says so in the words of its argument
//! parser. Two readers share this: the engine, which starts a program once more without a flag that its card says an older program lacks (`Engine::unknown_flag_of`), and the window's account of a
//! start that ended, which says that the program is too old (`thread_states::ended`). It lives here and not in the window's part because the session server, which has no window, reads it too.

/// Whether `lower`, a line in lower case, says in the words of one of the usual command-line parsers that a word of the line is not one that it knows: clap (`unrecognized subcommand 'acp'`,
/// `unexpected argument '--acp' found`), commander (`unknown option '--acp'`, `unknown command 'acp'`), argparse (`invalid choice: 'acp'`), yargs (`Unknown arguments: acp`), cobra (`unknown
/// command "acp"`, `unknown flag: --acp`) and Go's `flag` (`flag provided but not defined: -acp`). They are a parser's and no agent's, so a line that has one of them says nothing until it also
/// names a word of the start line (`names_an_unknown_word`).
fn says_unknown_word(lower: &str) -> bool {
    lower.contains("unexpected argument")
        || lower.contains("invalid choice")
        || lower.contains("no such option")
        || lower.contains("no such command")
        || lower.contains("flag provided but not defined")
        || ["unknown", "unrecognized"].iter().any(|how| ["option", "argument", "command", "subcommand", "flag"].iter().any(|what| lower.contains(&format!("{how} {what}"))))
}

/// Whether `line` says in a parser's words (`says_unknown_word`) that it does not know one of `words`, the words of a start line with their dashes off, as a whole word and not a piece of another.
pub(crate) fn names_an_unknown_word(line: &str, words: &[String]) -> bool {
    let lower = line.to_lowercase();
    says_unknown_word(&lower) && lower.split(|ch: char| !(ch.is_alphanumeric() || ch == '-')).any(|token| words.iter().any(|word| token.trim_start_matches('-') == word))
}

/// Whether `line` says in a parser's words that the program does not know the flag `flag` (`--no-leader`): the flag is named whole, with its dashes or without, and a flag that only begins like
/// it (`--no-leader-mode`) is another word.
pub(crate) fn names_an_unknown_flag(line: &str, flag: &str) -> bool {
    names_an_unknown_word(line, &[flag.trim_start_matches('-').to_lowercase()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flag_is_unknown_where_a_parser_says_so_of_that_whole_flag() {
        for line in [
            "error: unexpected argument '--no-leader' found",
            "Error: unknown option '--no-leader'",
            "flag provided but not defined: -no-leader",
            "unknown flag: --no-leader",
            "main.py: error: unrecognized arguments: --no-leader",
        ] {
            assert!(names_an_unknown_flag(line, "--no-leader"), "{line}");
        }
    }

    #[test]
    fn a_line_that_is_no_parsers_or_names_another_word_says_nothing_of_the_flag() {
        for line in [
            "error: unexpected argument '--no-leader-mode' found",
            "error: unexpected argument '--leader' found",
            "the leader said: no-leader is not a word I know",
            "starting grok agent --no-leader stdio",
            "error: unrecognized subcommand 'agent'",
            "",
        ] {
            assert!(!names_an_unknown_flag(line, "--no-leader"), "{line:?}");
        }
    }
}
