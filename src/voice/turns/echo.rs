//! Whether what the microphone heard is the speaker's own voice.
//!
//! The first guard against an echo is that the microphone is never open while a reply is said (half duplex). This is the second: words heard soon
//! after a reply that are nearly all of its words in the same order are the room giving it back, and no one's answer. It is meant to be hard to
//! trip: a person who answers a question by saying a few of its words ("run the tests") is not an echo, and only long, nearly whole copies are.
//!
//! It is the last guard and not a way of cutting in. A comparison of words can drop a phrase that was heard back, after the voice was already
//! in the recognizer; it cannot keep the voice out of the microphone, and a person who speaks over a voice that leaks gets neither. What lets a
//! person speak over the voice is a sound path that keeps the voice out (`barge`), and this check is not counted in it.

/// The fewest words that can be taken for an echo.
const LEAST_WORDS: usize = 6;
/// The fewest words in a run that counts as copied.
const LEAST_RUN: usize = 4;

/// Whether `heard` is, nearly all of it, a copy of `spoken`.
pub fn is_echo(heard: &str, spoken: &str) -> bool {
    let heard = words(heard);
    if heard.len() < LEAST_WORDS {
        return false;
    }
    let spoken = words(spoken);
    if spoken.len() < LEAST_RUN {
        return false;
    }
    // `run[j]`: how long the common run ends at heard[i], spoken[j].
    let mut covered = vec![false; heard.len()];
    let mut before = vec![0usize; spoken.len() + 1];
    for (i, word) in heard.iter().enumerate() {
        let mut now = vec![0usize; spoken.len() + 1];
        for (j, other) in spoken.iter().enumerate() {
            if word == other {
                now[j + 1] = before[j] + 1;
                if now[j + 1] >= LEAST_RUN {
                    // The whole run, back to its first word, is copied.
                    for back in 0..now[j + 1] {
                        covered[i - back] = true;
                    }
                }
            }
        }
        before = now;
    }
    let copied = covered.iter().filter(|covered| **covered).count();
    copied * 100 >= heard.len() * 85
}

/// The words of a text, as the recognizer and the voice would both have them: letters and digits, in lower case, nothing else.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPLY: &str = "The build is green. Two tests were slow, so I moved them to the nightly run and left a note in the readme.";

    #[test]
    fn a_whole_copy_is_an_echo() {
        assert!(is_echo("the build is green two tests were slow so I moved them to the nightly run", REPLY));
    }

    #[test]
    fn a_copy_with_a_word_the_recognizer_got_wrong_is_still_an_echo() {
        assert!(is_echo("the build is green two tests were slow so I moved them too the nightly run and left a note", REPLY));
    }

    #[test]
    fn an_answer_that_says_a_few_of_the_words_is_not() {
        assert!(!is_echo("run the nightly run", REPLY));
        assert!(!is_echo("the build is green", REPLY), "four words are too few to say that it was heard back");
        assert!(!is_echo("yes please move them to the nightly run and tell me", REPLY), "a request that quotes part of the reply");
    }

    #[test]
    fn words_that_have_nothing_to_do_with_the_reply_are_no_echo() {
        assert!(!is_echo("please open the settings and switch the theme to dark", REPLY));
        assert!(!is_echo("", REPLY));
        assert!(!is_echo("anything long enough to be a sentence of ours", ""));
    }

    #[test]
    fn case_and_marks_make_no_difference() {
        assert!(is_echo("THE BUILD, IS GREEN! Two tests; were slow. So I moved them to the nightly run", REPLY));
    }
}
