//! A task's name made from what a person asked of its agent: the first five words of the prompt, slugified, and a number
//! after it when that name is taken. The window shows it in a line and the person may change it; what comes out of here is
//! always a name that `tidy_name` takes.

use super::{MOST_NAME, tidy_name};

/// How many words of the prompt the name is made of.
pub const NAME_WORDS: usize = 5;

/// The name used for a task that was started with no words at all.
pub const EMPTY_NAME: &str = "task";

/// The words of a text as a name has them: runs of letters and digits (of any script), lowercased. A quote inside a word is not
/// the end of it (`don't` is `dont`), and every other mark between words is where one ends.
fn words_of(text: &str) -> Vec<String> {
    // A letter written as a letter and its mark (`й` as `и` and a breve: the name of a file that a Mac or a zip gave, pasted into the prompt) is one letter of the word, as the
    // keyboard's own `й` is: the mark is no letter, so left apart it would end the word before it.
    let text = crate::fold::form(text);
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            word.extend(ch.to_lowercase());
        } else if matches!(ch, '\'' | '\u{2019}') && !word.is_empty() {
            // Kept out of the word, and the word goes on.
        } else if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// What a task is called from its prompt: the first `NAME_WORDS` words, lowercase, joined by dashes, and not longer than a name
/// may be (cut between words where it can, and in the middle of the first word when that one alone is too long). None when the
/// prompt has no word in it.
pub fn name_from_prompt(prompt: &str) -> Option<String> {
    let words = words_of(prompt);
    let mut name = String::new();
    for word in words.iter().take(NAME_WORDS) {
        let joined = if name.is_empty() { word.clone() } else { format!("{name}-{word}") };
        if joined.chars().count() > MOST_NAME {
            if name.is_empty() {
                name = crate::graphemes::head(word, MOST_NAME).to_string();
            }
            break;
        }
        name = joined;
    }
    // Whatever it is, it has to be a name that the backend takes: a cut can only leave letters and digits and dashes, which it does.
    tidy_name(&name).ok()
}

/// A name that is not taken: `name`, else `name-2`, `name-3` and on, with the base cut so that the number still fits. `taken` says
/// whether a name is in use (a branch of that name is there, or its folder is).
pub fn unique_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    for number in 2..10_000usize {
        let tail = format!("-{number}");
        let room = MOST_NAME.saturating_sub(tail.chars().count());
        let base = crate::graphemes::head(name, room).trim_end_matches('-');
        let candidate = format!("{base}{tail}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    // Ten thousand taken: past anything a person has; the number is made to differ by what it is, and the backend says if it is taken.
    format!("{}-{}", crate::graphemes::head(name, MOST_NAME - 12).trim_end_matches('-'), std::process::id())
}

/// The name for a prompt among the names that are taken: the name its words make, or `task` for no words, and a number after it
/// when that is in use.
pub fn name_for(prompt: &str, taken: impl Fn(&str) -> bool) -> String {
    let base = name_from_prompt(prompt).unwrap_or_else(|| EMPTY_NAME.to_string());
    unique_name(&base, taken)
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod cluster_tests;
#[cfg(test)]
mod form_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_five_words_make_the_name() {
        assert_eq!(name_from_prompt("fix the parser").as_deref(), Some("fix-the-parser"));
        assert_eq!(name_from_prompt("Fix the parser so it keeps going after an error").as_deref(), Some("fix-the-parser-so-it"));
        assert_eq!(name_from_prompt("  one\ttwo\nthree four five six ").as_deref(), Some("one-two-three-four-five"));
    }

    #[test]
    fn marks_end_a_word_and_a_quote_does_not() {
        assert_eq!(name_from_prompt("Don't crash on `src/parser.rs`!").as_deref(), Some("dont-crash-on-src-parser"));
        assert_eq!(name_from_prompt("it\u{2019}s fine").as_deref(), Some("its-fine"));
        assert_eq!(name_from_prompt("--force && rm -rf /").as_deref(), Some("force-rm-rf"));
        assert_eq!(name_from_prompt("a.lock").as_deref(), Some("a-lock"));
        assert_eq!(name_from_prompt("../../etc/passwd").as_deref(), Some("etc-passwd"));
    }

    #[test]
    fn letters_of_every_script_are_kept_and_lowercased() {
        assert_eq!(name_from_prompt("\u{41f}\u{43e}\u{447}\u{438}\u{43d}\u{438} \u{43f}\u{430}\u{440}\u{441}\u{435}\u{440}").as_deref(), Some("\u{43f}\u{43e}\u{447}\u{438}\u{43d}\u{438}-\u{43f}\u{430}\u{440}\u{441}\u{435}\u{440}"));
        assert_eq!(name_from_prompt("Stra\u{df}e \u{c9}COLE \u{4fee}\u{590d} bug").as_deref(), Some("stra\u{df}e-\u{e9}cole-\u{4fee}\u{590d}-bug"));
        // A dotted capital I lowercases to two characters; both are kept and the name is still one the backend takes.
        assert!(name_from_prompt("\u{130}stanbul").is_some());
    }

    #[test]
    fn nothing_to_name_is_none_and_a_name_for_it_is_task() {
        assert_eq!(name_from_prompt(""), None);
        assert_eq!(name_from_prompt("   \n\t "), None);
        assert_eq!(name_from_prompt("!!! ??? ---"), None);
        assert_eq!(name_for("", |_| false), "task");
        assert_eq!(name_for("?!", |name| name == "task"), "task-2");
    }

    #[test]
    fn a_long_prompt_is_cut_between_words_and_one_long_word_is_cut_in_the_middle() {
        let word = "x".repeat(40);
        let name = name_from_prompt(&format!("{word} {word} {word}")).unwrap();
        assert_eq!(name, word, "a second word that would not fit is left out");
        let huge = "y".repeat(500);
        let name = name_from_prompt(&huge).unwrap();
        assert_eq!(name.chars().count(), MOST_NAME);
        assert!(tidy_name(&name).is_ok());
        let many = name_from_prompt(&"abcdefghij ".repeat(10)).unwrap();
        assert!(many.chars().count() <= MOST_NAME);
        assert_eq!(many.split('-').count(), NAME_WORDS);
    }

    #[test]
    fn every_name_made_is_a_name_the_backend_takes() {
        for prompt in [
            "fix the parser",
            "Don't ..",
            "-rf",
            ".hidden file",
            "a/b/c",
            "x.lock",
            "\u{1f600} emoji only \u{1f600}",
            "tab\tseparated\nlines",
            "~tilde ^caret :colon",
            "\u{202e}bidi",
        ] {
            if let Some(name) = name_from_prompt(prompt) {
                assert_eq!(tidy_name(&name).as_deref(), Ok(name.as_str()), "{prompt:?} made {name:?}");
                assert!(!name.starts_with(['-', '.']), "{name:?}");
            }
        }
    }

    #[test]
    fn a_name_that_is_taken_gets_a_number_and_the_number_still_fits() {
        let taken = ["fix-the-parser", "fix-the-parser-2", "fix-the-parser-3"];
        assert_eq!(unique_name("fix-the-parser", |name| taken.contains(&name)), "fix-the-parser-4");
        assert_eq!(unique_name("free", |_| false), "free");
        let long = "z".repeat(MOST_NAME);
        let made = unique_name(&long, |name| name == long);
        assert_eq!(made.chars().count(), MOST_NAME);
        assert!(made.ends_with("-2"));
        assert!(tidy_name(&made).is_ok());
    }

    #[test]
    fn a_number_does_not_follow_a_dash_that_the_cut_left_at_the_end() {
        let mut name = "a".repeat(MOST_NAME - 3);
        name.push_str("-bb");
        let made = unique_name(&name, |taken| taken == name);
        assert!(!made.contains("--"), "{made}");
        assert!(made.chars().count() <= MOST_NAME);
    }

    #[test]
    fn the_same_prompt_twice_makes_two_names() {
        let mut taken: Vec<String> = Vec::new();
        for _ in 0..4 {
            let name = name_for("fix the parser", |name| taken.iter().any(|known| known == name));
            assert!(!taken.contains(&name));
            taken.push(name);
        }
        assert_eq!(taken, ["fix-the-parser", "fix-the-parser-2", "fix-the-parser-3", "fix-the-parser-4"]);
    }
}
