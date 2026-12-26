//! Whether what the microphone heard is the speaker's own voice.
//!
//! The first guard against an echo is that the microphone is never open while a reply is said (half duplex). This is the second: words heard soon
//! after a reply that are nearly all of its words in the same order are the room giving it back, and no one's answer. It is meant to be hard to
//! trip: a person who answers a question by saying a few of its words ("run the tests") is not an echo, and only long, nearly whole copies are.
//!
//! It is the last guard and not a way of cutting in. A comparison of words can drop a phrase that was heard back, after the voice was already
//! in the recognizer; it cannot keep the voice out of the microphone, and a person who speaks over a voice that leaks gets neither. What lets a
//! person speak over the voice is a sound path that keeps the voice out (`barge`), and this check is not counted in it.
//!
//! The sentence that the person asked to hear the voice by is the other thing that a room gives back, and it is short: three or four words in most
//! languages, where a reply's comparison needs six. `is_sentence_echo` is for that one sentence alone. It is not a way of telling short echoes of
//! replies, which stay as they were, and the conversation asks it only soon after the sentence was said.

/// The fewest words that can be taken for an echo.
const LEAST_WORDS: usize = 6;
/// The fewest words in a run that counts as copied.
const LEAST_RUN: usize = 4;
/// The fewest words of a sentence of the voice that count as copied (all of it, where it has fewer).
const LEAST_COPY: usize = 3;

/// Button confirmations can be just two words. Require the whole confirmation so a
/// new order using the same button name is still heard.
pub fn is_press_echo(heard: &str, spoken: &str) -> bool {
    let heard = words(heard);
    !heard.is_empty() && heard == words(spoken)
}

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
    // Recognition may omit a short word every few syllables. Require an
    // ordered copy within a tight span. A novel word (especially a negation)
    // must not be dismissed on this evidence.
    if spoken.len() >= heard.len() {
        let span = heard.len() + heard.len() / 3;
        for start in 0..=spoken.len() - heard.len() {
            if spoken[start] == heard[0] {
                let mut playback = spoken[start..].iter().take(span);
                if heard.iter().all(|word| playback.any(|other| other == word)) {
                    return true;
                }
            }
        }
    }
    copied(&heard, &spoken, LEAST_RUN) * 100 >= heard.len() * 85
}

/// Whether `heard` is, nearly all of it, a copy of `sentence`, the one that the person asked to hear the voice by. What it takes is a run of the sentence's own words in their order, of
/// some length (`LEAST_COPY`, all of the sentence where it has fewer, and half of it where it has more than six), and nearly all of what was heard in such runs: one word or two that a
/// person may say on their own ("so", "how will it sound") are no copy, and a phrase that has more of the person's words than of the sentence's is theirs.
pub fn is_sentence_echo(heard: &str, sentence: &str) -> bool {
    let heard = words(heard);
    let sentence = words(sentence);
    let run = sentence.len().min(LEAST_COPY.max(sentence.len().div_ceil(2)));
    if run == 0 || heard.len() < run {
        return false;
    }
    copied(&heard, &sentence, run) * 100 >= heard.len() * 85
}

/// How many words of `heard` are in a run of at least `run` words that `spoken` has in the same order.
fn copied(heard: &[String], spoken: &[String], run: usize) -> usize {
    // `run[j]`: how long the common run ends at heard[i], spoken[j].
    let mut covered = vec![false; heard.len()];
    let mut before = vec![0usize; spoken.len() + 1];
    for (i, word) in heard.iter().enumerate() {
        let mut now = vec![0usize; spoken.len() + 1];
        for (j, other) in spoken.iter().enumerate() {
            if word == other {
                now[j + 1] = before[j] + 1;
                if now[j + 1] >= run {
                    // Earlier iterations already marked the rest of a longer match.
                    for back in 0..run {
                        covered[i - back] = true;
                    }
                }
            }
        }
        before = now;
    }
    covered.iter().filter(|covered| **covered).count()
}

/// An exact contiguous run in a watch transcript may be only part of playback.
pub(super) fn fragment(text: &str, reply: &str) -> bool {
    let heard = words(text);
    !heard.is_empty() && words(reply).windows(heard.len()).any(|run| run == heard)
}

/// Longer transcripts need two novel words to tolerate a recognition substitution.
pub(super) fn independent(heard: &str, spoken: &str) -> bool {
    if is_echo(heard, spoken) {
        return false;
    }
    let heard = words(heard);
    let spoken = words(spoken);
    // A duplicated substitution is still one recognition error.
    let mut novel = heard.iter().filter(|word| !spoken.contains(word));
    let Some(first) = novel.next() else { return false };
    heard.len() <= 2 || novel.any(|word| word != first)
}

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

    const SENTENCE: &str = "This is the voice.";

    #[test]
    fn a_short_sentence_that_comes_back_whole_is_an_echo_of_it() {
        assert!(!is_echo("this is the voice", SENTENCE), "four words are too few to say that a reply was heard back");
        assert!(is_sentence_echo("this is the voice", SENTENCE));
        assert!(is_sentence_echo("THIS, is the Voice!", SENTENCE), "case and marks make no difference");
        assert!(is_sentence_echo("so it sounds like this", "so it sounds like this"), "nor does the number of words");
    }

    #[test]
    fn a_sentence_that_comes_back_with_a_word_lost_at_either_end_is_still_an_echo_of_it() {
        assert!(is_sentence_echo("is the voice", SENTENCE));
        assert!(is_sentence_echo("this is the", SENTENCE));
        assert!(is_sentence_echo("is how replies will sound", "This is how replies will sound."));
    }

    #[test]
    fn two_words_of_a_sentence_are_no_copy_of_it() {
        assert!(!is_sentence_echo("the voice", SENTENCE));
        assert!(!is_sentence_echo("this is", SENTENCE));
        assert!(!is_sentence_echo("this", SENTENCE));
    }

    #[test]
    fn what_a_person_says_with_some_of_its_words_is_no_echo_of_it() {
        assert!(!is_sentence_echo("how is the voice", SENTENCE), "one word that differs in four is too many");
        assert!(!is_sentence_echo("voice the is this", SENTENCE), "the words are not in their order");
        assert!(!is_sentence_echo("this is the voice please run the tests", SENTENCE), "the person's own words are the rest of it");
        assert!(!is_sentence_echo("run the tests", SENTENCE));
        assert!(!is_sentence_echo("", SENTENCE));
        assert!(!is_sentence_echo("this is the voice", ""));
    }

    #[test]
    fn a_sentence_with_no_spaces_in_it_is_copied_by_that_one_word_and_by_no_other() {
        assert!(is_sentence_echo("unspaced.", "Unspaced."));
        assert!(!is_sentence_echo("unspaced and more", "Unspaced."));
        assert!(!is_sentence_echo("other", "Unspaced."));
    }

    #[test]
    fn a_sentence_of_more_than_six_words_has_to_be_copied_by_half_of_it() {
        const LONG: &str = "one two three four five six seven";
        assert!(!is_sentence_echo("one two three", LONG));
        assert!(is_sentence_echo("one two three four", LONG));
        assert!(is_sentence_echo("two three four five six seven", LONG));
    }
}

#[cfg(test)]
mod interruptions {
    use super::*;

    #[test]
    fn playback_with_dropped_syllables_does_not_trigger_a_new_turn() {
        let reply = "I can open the folder and then show you the changes";
        let leak = "I can open folder and then you the changes";
        assert!(!independent("I can load load the folder", reply));
        assert!(is_echo(leak, reply));
        assert!(!independent(leak, reply));
        assert!(!is_echo("I can open another folder and cancel the changes", reply));
        assert!(independent("stop stop now", reply));
    }

    #[test]
    fn short_interruptions_and_recognition_errors() {
        let reply = "The current build finished in five minutes";
        assert!(!independent("current build failed in five minutes", reply));
        assert!(!independent("wait", "Please wait here"));
        assert!(independent("Wait!", reply));
        assert!(fragment("Build finished!", reply));
        assert!(!fragment("build failed", reply));
        assert!(!independent("   ", reply));
        assert!(independent("How long?", reply));
        assert!(independent("yes", reply));
    }
}
