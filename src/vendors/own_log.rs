//! The agent's own log, for the errors that its protocol does not carry (`fix182_threads_real_runs`, t1, b721).
//!
//! OpenCode's free model was at its usage limit on 2026-11-03: the request that the agent makes to its provider failed at once, the agent
//! wrote that to its own log (`ERROR ... session.id=ses_x error.error=AI_APICallError: Free usage limit reached ...`) and told its client
//! nothing, neither an update, nor an error, nor the end of the turn (a probe on the wire: 50 s of silence), so the Thread said `Working` for
//! minutes. What is known of such a file is a fact of the agent and lives on its card, as the other facts of an agent do: where the file is,
//! which lines are errors of the provider, how a line names its session and where the agent's own words begin in it. The one reader that
//! uses the facts is `acp::engine::own_log`; the words that a Thread is ended with, and that the window knows it by, are here too, so that
//! the engine (which is in every build) and the window (which is not) say the same.
//!
//! A fact about an agent's own FILE is copied from a real file or it says `from memory` (`fix192`, b813): the first reader of this was
//! written from the card and from memory, and the real OpenCode 1.19.0 wrote its log another way, so that it read none of its lines and the
//! Thread stood at `Working` for 240 s three times. Each shape below says where it was seen.
//!
//! Nothing here reads a file: the facts are plain data and the two functions at the end are text.

/// One way that a version of an agent writes a line of its log. A line is read by the first shape of the card that it fits.
#[derive(Debug, Clone, Copy)]
pub enum Shape {
    /// `ERROR 2026-11-03T14:17:05 +12ms service=llm session.id=ses_x stream error error.error=AI_APICallError: the words`: the level is the
    /// first word and the time is the word at `time_word` (counted from 0), the parts after them are `key=value`, and the agent's own words
    /// are bare: they go on to the next `key=` of the line, or to its end. The time is UTC, to the second.
    Bare { time_word: usize },
    /// `timestamp=2026-11-04T05:13:43.396Z level=ERROR run=x message="stream error" session.id=ses_x error.error="the words"`: every part
    /// is `key=value`, the level and the time are the values of the keys `level` and `time` named here, and a value that has a space in it
    /// stands in double quotes (a `\"` in it is a quote), so the agent's own words are what the quotes hold. The time has its fraction and a `Z`.
    Keyed { level: &'static str, time: &'static str },
}

/// Where one agent writes the errors of its provider, and how a line of that file is read.
#[derive(Debug)]
pub struct OwnLog {
    /// The folder of the agent's log files, from the person's home (`.local/share/opencode/log`).
    pub folder: &'static str,
    /// The variable that moves the agent's data folder, where the agent follows one, and the part of the folder that stands under it
    /// (`XDG_DATA_HOME` and `opencode/log`): the folder is then that, and `folder` is not used.
    pub moved_by: Option<(&'static str, &'static str)>,
    /// What the name of a log file ends with (`.log`): the agent keeps one file for each run, or one that it rotates, and the newest are read.
    pub ends: &'static str,
    /// The ways that a line of the file is written, each seen in some version of the agent: the engine reads a line by the first that fits it.
    pub shapes: &'static [Shape],
    /// The versions of the agent that the shapes were seen in, in words, for the line that says no line is of a shape that is known (the agent
    /// was updated, and what was copied from a file of an older one has rotted).
    pub read_from: &'static str,
    /// What the level of a line that tells of an error is (`ERROR`; the others are `INFO`, `WARN`, `DEBUG`).
    pub level: &'static str,
    /// The words that a line has when it is the failure of a request to the provider, all of them (`stream error`): an error of the agent
    /// that is not that (a tool that failed, a file that was not there) is the agent's own business, and the agent says it on the wire.
    pub says: &'static [&'static str],
    /// The `key=value` words that a line must not have to be the turn's: a failure of the small model that the agent asks for a title is not
    /// the failure of the request that the person made (`small=true`), and a title that failed does not hold a turn up.
    pub not_this: &'static [&'static str],
    /// The keys whose value is the id of the session that the line is about (`session.id`, `sessionID`), each written `key=value`.
    pub session_keys: &'static [&'static str],
    /// The keys after which the agent's own words stand, the first that the line has (`error.error=`): the words go on to the next
    /// `key=` of the line, or to its end, or, where the line is of a shape that quotes its values, to the closing quote.
    pub words_keys: &'static [&'static str],
}

/// What a Thread is ended with where the agent's own log said what went wrong: after the agent's name and what it is that refused. The window
/// knows the failure by it (`words_of`) and gives the agent's own sentence for the line of the card, with the two ways out.
const REFUSED: &str = "provider refused it: ";

/// The failure that ends a turn for the words that an agent's own log has (`OpenCode's provider refused it: Free usage limit reached`). The
/// agent's name is its card's, and none where the engine does not know it.
pub fn told(who: &str, words: &str) -> String {
    let who = who.trim();
    if who.is_empty() { format!("the {REFUSED}{words}") } else { format!("{who}'s {REFUSED}{words}") }
}

/// The agent's own words, when `said` is a failure that `told` made (after the `it failed:` that the engine puts in front is taken off):
/// none for any other failure. The mark stands near the front; a failure that has the same words further in is another one.
pub fn words_of(said: &str) -> Option<&str> {
    let said = said.trim();
    let at = said.find(REFUSED).filter(|&at| at <= 48)?;
    let words = said[at + REFUSED.len()..].trim();
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_failure_is_told_with_the_agents_name_and_read_back_whole() {
        let words = "Free usage limit reached. Free models work in OpenCode (https://opencode.ai); subscribe to OpenCode Go to keep going: https://opencode.ai/go";
        let said = told("OpenCode", words);
        assert_eq!(said, format!("OpenCode's provider refused it: {words}"));
        assert_eq!(words_of(&said), Some(words));
        // The engine puts `it failed: ` in front of what a failed turn says: it is read through, with a long name too.
        assert_eq!(words_of(&format!("it failed: {said}")), Some(words));
        assert_eq!(words_of(&format!("it failed: {}", told("Cursor Agent", words))), Some(words));
        // An agent with no name says `the provider`, and is read back the same.
        assert_eq!(told("  ", "No credit"), "the provider refused it: No credit");
        assert_eq!(words_of(&told("", "No credit")), Some("No credit"));
    }

    #[test]
    fn a_failure_that_only_has_the_same_words_further_in_is_not_this_one() {
        assert_eq!(words_of("the agent said: the provider refused it: no"), Some("no"));
        let far = format!("{} the provider refused it: no", "x".repeat(60));
        assert_eq!(words_of(&far), None);
        assert_eq!(words_of("Free usage limit reached"), None);
        assert_eq!(words_of("OpenCode's provider refused it: "), None, "no words are no failure to read");
    }
}
