//! The session that a program names in its own words, read from the line it runs with (`Workspace::session_typed_by_hand`).
//!
//! An agent that a person typed by hand with its session in the line (`opencode --session ses_1a2b`, `codex resume 0199-...`) is a program that no hook reports a session for, so
//! a restart had nothing to go back to: the newest file of a folder is never taken for a session, and the pane came back as a shell. The words of the program say it, in the flag
//! or the subcommand that the card already names for going back to a session (`SessionFacts::resume_words`, its last word), so that is the only thing read, and it is kept only
//! where the line is plain about it:
//! - the word that follows is an id that `sessions::valid_session_id` takes, of a sensible length and with a digit in it (`latest`, `last` and a search term are no id);
//! - the line names ONE session: a second one, or a word that continues or forks another (`--continue`, `--fork-session`), leaves nothing to say which one the pane is in;
//! - the words stop at `--`, and a word that is not the card's own is never read for its value.
//!
//! Only the id is read out of the line and kept: no other word of it is logged, shown or saved here (what a person typed by hand that the card names is `restore_flags`'s).

use super::power;
use super::restart_words::Class;
use super::VendorId;
use crate::sessions::valid_session_id;

/// How many words after the program are read: a line is not read without end.
const READ: usize = 64;

/// The longest and the shortest word that is taken for an id: a session id is a UUID or a short key of the agent's own, and a word of one or two characters is a number of the
/// picker's list (`gemini --resume 5`).
const MOST: usize = 100;
const LEAST: usize = 6;

/// Whether `word` can be the id of a session: one that `valid_session_id` takes, not too short or too long, and with a digit in it (an id is made of the time or of random
/// characters, and a word of letters alone is `latest`, `last` or the name of something the person is searching for).
fn looks_like_an_id(word: &str) -> bool {
    (LEAST..=MOST).contains(&word.len()) && valid_session_id(word) && word.chars().any(|ch| ch.is_ascii_digit())
}

/// The session that the words of `argv` (the program, then what it was started with, as the process table has them) go back to, when they say so plainly. None where `argv` does not
/// name the agent of `vendor`, where its card names no way to go back, and wherever the line leaves a doubt.
pub fn session_named_by(vendor: VendorId, argv: &[String]) -> Option<String> {
    let at = argv.iter().position(|word| power::vendor_of(word) == Some(vendor))?;
    let card = vendor.spec();
    let bearer = *card.session.resume_words.last()?;
    // A flag is read anywhere in the line; a subcommand (`codex resume ID`) only where a subcommand stands, straight after the program.
    let is_flag = bearer.starts_with('-');
    let rest = &argv[at + 1..argv.len().min(at + 1 + READ)];
    let mut named: Option<&str> = None;
    let mut index = 0;
    while index < rest.len() {
        let word = rest[index].as_str();
        if word == "--" {
            break;
        }
        let (flag, inline) = match word.split_once('=') {
            Some((flag, value)) if flag.starts_with('-') => (flag, Some(value)),
            _ => (word, None),
        };
        if flag == bearer && (is_flag || index == 0) {
            let value = inline.or_else(|| rest.get(index + 1).map(String::as_str))?;
            if !looks_like_an_id(value) || named.is_some_and(|known| known != value) {
                return None;
            }
            named = Some(value);
            index += if inline.is_some() { 1 } else { 2 };
            continue;
        }
        // Any other word of the card that names a session (`--continue`, `--fork-session`, a short form of the flag): the session is not the one that the id names, or not known to be.
        if card.restart_words.iter().any(|row| row.class == Class::Session && row.flag == flag) {
            return None;
        }
        index += 1;
    }
    named.map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    fn named(vendor: VendorId, line: &str) -> Option<String> {
        session_named_by(vendor, &argv(line))
    }

    const OPENCODE_ID: &str = "ses_5a8e9d3b6ffeL0qB1ZXkzMDGpA";
    const UUID: &str = "0199c5f2-7a3e-7c1d-9b2e-4f6a8d1c3e5b";

    #[test]
    fn the_id_that_the_cards_own_flag_names_is_read() {
        assert_eq!(named(VendorId::OpenCode, &format!("opencode --session {OPENCODE_ID}")).as_deref(), Some(OPENCODE_ID));
        assert_eq!(named(VendorId::OpenCode, &format!("/usr/local/bin/opencode --model x/y --session={OPENCODE_ID}")).as_deref(), Some(OPENCODE_ID));
        assert_eq!(named(VendorId::Pi, &format!("pi --thinking low --session {UUID}")).as_deref(), Some(UUID));
        assert_eq!(named(VendorId::Claude, &format!("claude --resume {UUID} --model opus")).as_deref(), Some(UUID));
    }

    #[test]
    fn a_subcommand_that_the_card_names_is_read_only_straight_after_the_program() {
        assert_eq!(named(VendorId::Codex, &format!("codex resume {UUID}")).as_deref(), Some(UUID));
        assert_eq!(named(VendorId::Codex, &format!("codex --model gpt-5.5 resume {UUID}")), None);
        assert_eq!(named(VendorId::Codex, &format!("codex exec resume {UUID}")), None);
    }

    #[test]
    fn a_word_that_is_no_id_is_no_session() {
        for word in ["latest", "last", "5", "12", "fix-the-login-bug", "/work/a/session.jsonl", "ab12", "--model"] {
            assert_eq!(named(VendorId::OpenCode, &format!("opencode --session {word}")), None, "{word}");
        }
        assert_eq!(named(VendorId::OpenCode, "opencode --session"), None);
        assert_eq!(named(VendorId::OpenCode, &format!("opencode --session {}", "a1".repeat(60))), None);
    }

    #[test]
    fn a_line_that_leaves_a_doubt_names_no_session() {
        // Two ids, or a word that continues or forks another one.
        assert_eq!(named(VendorId::Claude, &format!("claude --resume {UUID} --resume {OPENCODE_ID}")), None);
        assert_eq!(named(VendorId::Claude, &format!("claude --resume {UUID} --fork-session")), None);
        assert_eq!(named(VendorId::Claude, &format!("claude --continue --resume {UUID}")), None);
        // The same id said twice is one session.
        assert_eq!(named(VendorId::Claude, &format!("claude --resume {UUID} --resume={UUID}")).as_deref(), Some(UUID));
    }

    #[test]
    fn a_line_with_no_session_in_it_names_none_and_what_is_after_the_double_dash_is_not_read() {
        assert_eq!(named(VendorId::OpenCode, "opencode --model x/y"), None);
        assert_eq!(named(VendorId::OpenCode, &format!("opencode -- --session {OPENCODE_ID}")), None);
        // A line that does not name the agent says nothing about its session.
        assert_eq!(named(VendorId::OpenCode, &format!("claude --session {OPENCODE_ID}")), None);
        assert_eq!(session_named_by(VendorId::OpenCode, &[]), None);
    }

    #[test]
    fn nothing_but_the_id_comes_out_of_a_line_that_holds_a_key_and_a_prompt() {
        let line = format!("opencode --api-key sk-SECRET-1 --session {OPENCODE_ID} explain-sk-SECRET-2");
        let got = named(VendorId::OpenCode, &line).expect("the id is read");
        assert_eq!(got, OPENCODE_ID);
        assert!(!got.contains("SECRET"));
    }
}
