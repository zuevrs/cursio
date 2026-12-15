//! The reason that a stalled turn is not offered `Stop and send again` (`live_line::stall_for`), in both languages of the window: it is said in the words of a person (a tool that is still running, a turn
//! that has changed files) and not in the engine's (a call that is open), the two reasons are not the same words, and the screen reader says the reason as the line does. No test here pins a size or a
//! gap, and none pins a phrase: what is pinned is which facts a reason is told of, that it is told in each language, and that no reason names the engine's word.

use crate::chat_ui::live_line::{STALL_FROM, stall_for, words};
use crate::chat_ui::screen_reader::status_words;
use crate::i18n::Lang;
use crate::testkit::i18n::forced::speak;

/// Whether `said` names a tool that runs by the engine's word for it, as a word of its own: `call` or `calls` in English, and in Russian the stem of the word for a call (spelled out, so that no letter of
/// another alphabet is in the code), which every form of it begins with. A person says that a tool is running; a call is what the engine calls it.
fn says_the_engines_word(said: &str, lang: Lang) -> bool {
    let said = said.to_lowercase();
    match lang {
        Lang::En => said.split(|ch: char| !ch.is_alphabetic()).any(|word| matches!(word, "call" | "calls")),
        Lang::Ru => said.contains("\u{432}\u{44b}\u{437}\u{43e}\u{432}"),
    }
}

/// The two reasons that the line gives, as the window says them now: why there is no press while a tool is still running, and why there is none once the turn has changed files.
fn reasons() -> (String, String) {
    let running = stall_for(STALL_FROM, true, &["execute"], "").and_then(|stall| stall.why).expect("a tool that is still running is the reason of a stall that is old enough");
    let changed = stall_for(STALL_FROM, false, &["edit"], "").and_then(|stall| stall.why).expect("a turn that has changed files is the reason of a stall that is old enough");
    (running, changed)
}

#[test]
fn the_reasons_are_told_in_a_persons_words_in_both_languages_and_each_has_words_of_its_own() {
    let english = {
        let _speaking = speak(Lang::En);
        reasons()
    };
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = speak(lang);
        let (running, changed) = reasons();
        for (what, said) in [("a tool that is still running", &running), ("a turn that has changed files", &changed)] {
            assert!(!said.trim().is_empty(), "{lang:?}: {what} is said in no words");
            assert!(!says_the_engines_word(said, lang), "{lang:?}: {what} is said in the engine's word: {said:?}");
        }
        assert_ne!(running, changed, "{lang:?}: two reasons, one sentence");
        if lang == Lang::Ru {
            assert_ne!(running, english.0, "the reason of a tool that is still running is left in English in the Russian window");
            assert_ne!(changed, english.1, "the reason of a turn that has changed files is left in English in the Russian window");
        }
    }
}

#[test]
fn the_screen_reader_says_the_reason_as_the_line_does_in_both_languages_and_not_in_the_name() {
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = speak(lang);
        let (running, changed) = reasons();
        let mut line = words(true, Some("Running cargo build --release"), 0).expect("an agent at work has its line");
        line.why = Some(running.clone());
        let (name, description) = status_words(&line);
        assert!(description.ends_with(&running), "{lang:?}: the reader is told {description:?}, and the line says {running:?}");
        assert!(!says_the_engines_word(&description, lang), "{lang:?}: {description:?}");
        assert!(!says_the_engines_word(&name, lang), "{lang:?}: the reason is no part of the name that is announced: {name:?}");
        line.why = Some(changed.clone());
        assert!(status_words(&line).1.ends_with(&changed), "{lang:?}: the other reason is in the description as well");
    }
}
