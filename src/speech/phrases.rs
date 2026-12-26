//! The two phrases that `cursio --voice phrases` has the voice of this Mac say into memory, and what the answers of the recognizer to them come to. Nothing here asks the system anything: the run that
//! does is `system::proof`, and this is what it records of the run and how it reads it, so that the reading is tried on any computer. What a run says goes to the terminal as it comes (`print`), like
//! the rest of what a command line says, and is no text of the window.

use super::Heard;
use std::time::Duration;

/// Two phrases of a language, in its own words: a few common words each, the second beginning with a word that the first has none of, so that a word that is lost at the beginning of the second is
/// never found again in the first. None for a language that has no phrases here.
pub fn of(language: &str) -> Option<[&'static str; 2]> {
    let language = language.trim().to_lowercase();
    if language.starts_with("ru") {
        Some([
            "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{43a}\u{430}\u{43a} \u{434}\u{435}\u{43b}\u{430}",
            "\u{41f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{44f}\u{435}\u{43c} \u{441}\u{432}\u{44f}\u{437}\u{44c}",
        ])
    } else if language.starts_with("en") {
        Some(["hello how are you", "let us check the connection"])
    } else {
        None
    }
}

/// What came to one run of the two phrases, as the talk told it. Every time is from the first moment of the sound that was given.
pub struct Run {
    /// The silence between the two phrases.
    pub pause: Duration,
    /// Where the first phrase lies in the sound, from where it begins to where it ends.
    pub first: (Duration, Duration),
    /// The same for the second.
    pub second: (Duration, Duration),
    /// When each request was begun: the first when the talk began, and each after it where the recognizer ended one by itself.
    pub began: Vec<Duration>,
    /// What the talk told, and when: the words so far, its last words, or why there are none.
    pub told: Vec<(Duration, Heard)>,
}

impl Run {
    /// Whether the talk told its last words, or that it could not go on: after that it tells nothing more.
    pub fn ended(&self) -> bool {
        self.told.iter().any(|(_, heard)| matches!(heard, Heard::Said(_) | Heard::Failed(_)))
    }

    /// The words that the talk ended with; where it did not end, the last that it told so far. Empty where it told none.
    pub fn said(&self) -> String {
        let last = self.told.iter().rev().find_map(|(_, heard)| match heard {
            Heard::Said(words) | Heard::Words(words) => Some(words.clone()),
            _ => None,
        });
        last.unwrap_or_default()
    }

    /// Whether both phrases came out whole, word for word and in order.
    pub fn whole(&self, phrases: &[&str; 2]) -> bool {
        let Some((_, Heard::Said(said))) = self.told.last() else { return false };
        let [first, second] = phrases;
        if words_of(first).is_empty() || words_of(second).is_empty() {
            return false;
        }
        let (kept, total) = found(&format!("{first} {second}"), said);
        kept == total
    }
}

/// The words of a text, to be compared: in lower case, with the punctuation that a recognizer adds left out.
pub fn words_of(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

/// How many of the words of `phrase` the `said` text has, and how many the phrase has: the longest run of them that comes in the phrase's own order, with other words between them where there are. A
/// phrase that lost its first word has all the others, so that is what it is counted as.
pub fn found(phrase: &str, said: &str) -> (usize, usize) {
    let wanted = words_of(phrase);
    let heard = words_of(said);
    // The longest common subsequence, one row at a time: `row[j + 1]` is how long it is for the words so far of the phrase and the first `j + 1` of the text.
    let mut row = vec![0usize; heard.len() + 1];
    for want in &wanted {
        let mut diagonal = 0;
        for (at, word) in heard.iter().enumerate() {
            let above = row[at + 1];
            row[at + 1] = if want == word { diagonal + 1 } else { above.max(row[at]) };
            diagonal = above;
        }
    }
    (row[heard.len()], wanted.len())
}

/// Whether the first word of `phrase` is among those that `said` has: for the second phrase, whether its beginning was heard at all.
pub fn begins(phrase: &str, said: &str) -> bool {
    words_of(phrase).first().is_some_and(|first| words_of(said).contains(first))
}

/// A time in seconds, with one decimal.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn secs(at: Duration) -> String {
    format!("{:.1}", at.as_secs_f64())
}

/// Says what one run found, line by line: where the phrases lay in the sound, when each request was begun, what the talk told and when, and what that makes of the two phrases.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn print(run: &Run, phrases: &[&str; 2]) {
    println!(
        "pause of {} s: phrase 1 lies at {}-{} s of the sound, phrase 2 at {}-{} s",
        secs(run.pause),
        secs(run.first.0),
        secs(run.first.1),
        secs(run.second.0),
        secs(run.second.1)
    );
    let begun: Vec<String> = run.began.iter().map(|at| format!("+{}", secs(*at))).collect();
    println!("  requests begun: {} ({} s)", run.began.len(), begun.join(", "));
    for (at, heard) in &run.told {
        match heard {
            Heard::Words(words) => println!("  +{} s words so far: \"{words}\"", secs(*at)),
            Heard::Said(words) => println!("  +{} s last words: \"{words}\"", secs(*at)),
            Heard::Failed(why) => println!("  +{} s could not go on: {why}", secs(*at)),
            Heard::Level(_) | Heard::Access(_) => {}
        }
    }
    if !run.ended() {
        println!("  no last words came in time");
    }
    let said = run.said();
    let (first, second) = (found(phrases[0], &said), found(phrases[1], &said));
    println!("  heard: phrase 1 {} of {} words, phrase 2 {} of {} words", first.0, first.1, second.0, second.1);
    println!("  the first word of phrase 2 was heard: {}", begins(phrases[1], &said));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_with(told: Vec<Heard>) -> Run {
        Run {
            pause: Duration::from_millis(1800),
            first: (Duration::from_millis(300), Duration::from_millis(2200)),
            second: (Duration::from_millis(4000), Duration::from_millis(5600)),
            began: vec![Duration::ZERO],
            told: told.into_iter().enumerate().map(|(n, heard)| (Duration::from_millis(100 * n as u64), heard)).collect(),
        }
    }

    #[test]
    fn the_words_of_a_text_are_in_lower_case_in_any_script_and_have_no_punctuation() {
        assert_eq!(words_of("Hello, how are you?"), ["hello", "how", "are", "you"]);
        let russian = "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{43a}\u{430}\u{43a} \u{434}\u{435}\u{43b}\u{430}?";
        assert_eq!(words_of(russian), ["\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}", "\u{43a}\u{430}\u{43a}", "\u{434}\u{435}\u{43b}\u{430}"]);
        assert!(words_of(" ,. ").is_empty());
    }

    #[test]
    fn the_words_of_a_phrase_are_counted_in_its_own_order_with_other_words_allowed_between() {
        assert_eq!(found("hello how are you", "Hello, how are you."), (4, 4));
        assert_eq!(found("hello how are you", "well hello there how are you"), (4, 4));
        // A word that comes before the one that it should follow is not counted: the order is the phrase's.
        assert_eq!(found("hello how are you", "you are how hello"), (1, 4));
        assert_eq!(found("hello how are you", ""), (0, 4));
        // A word that is said twice is counted once.
        assert_eq!(found("hello how are you", "hello hello hello"), (1, 4));
    }

    #[test]
    fn a_second_phrase_that_lost_its_first_word_has_all_the_others_and_says_its_beginning_was_not_heard() {
        let phrase = "let us check the connection";
        let said = "hello how are you. us check the connection";
        assert_eq!(found(phrase, said), (4, 5));
        assert!(!begins(phrase, said));
        assert!(begins(phrase, "hello how are you. let us check the connection"));
        assert!(!begins("", "anything"));
    }

    #[test]
    fn the_phrases_of_a_language_have_no_word_in_common_and_a_language_without_phrases_has_none() {
        for language in ["ru-RU", "ru", "en-US", " en-GB "] {
            let [first, second] = of(language).unwrap_or_else(|| panic!("no phrases for {language}"));
            let (one, two) = (words_of(first), words_of(second));
            assert!(!one.is_empty() && !two.is_empty(), "{language}");
            assert!(one.iter().all(|word| !two.contains(word)), "{language}: the phrases share a word");
        }
        assert!(of("de-DE").is_none());
        assert!(of("").is_none());
    }

    #[test]
    fn a_run_is_whole_when_both_phrases_came_out_word_for_word_and_not_when_any_word_is_missing() {
        let phrases = ["hello how are you", "let us check the connection"];
        let whole = run_with(vec![Heard::Words("hello".into()), Heard::Said("Hello how are you. Let us check the connection.".into())]);
        assert!(whole.ended() && whole.whole(&phrases));
        for event in [Heard::Words(phrases.join(" ")), Heard::Said("let us check the connection hello how are you".into())] {
            assert!(!run_with(vec![event]).whole(&phrases));
        }
        let lost = run_with(vec![Heard::Said("Hello how are you. Us check the connection.".into())]);
        assert!(lost.ended() && !lost.whole(&phrases));
    }

    #[test]
    fn a_run_that_did_not_end_says_the_last_words_so_far_and_a_run_that_told_nothing_says_none() {
        let waiting = run_with(vec![Heard::Words("hello".into()), Heard::Level(0.4), Heard::Words("hello how".into())]);
        assert!(!waiting.ended());
        assert_eq!(waiting.said(), "hello how");
        let silent = run_with(vec![Heard::Failed("Heard nothing".into())]);
        assert!(silent.ended() && silent.said().is_empty() && !silent.whole(&["a", "b"]));
        assert!(!run_with(Vec::new()).ended());
    }
}
