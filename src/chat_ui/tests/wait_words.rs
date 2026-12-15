//! The words of the Thread's waits, walked by the ladder's seconds (`wait_ladder`) in both languages of the window: a wait that counts says the seconds that the ladder gives it as every clock of the window says
//! them, each wait has words of its own and none says another's, and every way out that a wait has is named in the window's language. No test here pins a word, a size or a gap: what is pinned is which
//! facts the words are made of, and that they are told once for each language.

use crate::chat_ui::ISOLATION_MAKING;
use crate::chat_ui::cards::{starting_words_for, starting_words_from};
use crate::chat_ui::isolation::making_words;
use crate::chat_ui::live_line::silent_words;
use crate::chat_ui::sign_in_way::signing_words;
use crate::chat_ui::view_strips::link_words;
use crate::elapsed::took_secs;
use crate::i18n::Lang;
use crate::testkit::i18n::forced::speak;
use crate::thread_states::opening_words;
use crate::wait_ladder::{COUNT_AT, STILL_AT, Wait, Way, wait_ladder};
use std::time::Duration;

const WHO: &str = "Claude Code";

/// The first words of every wait, as a person meets them. The `match` has an arm for each wait, so a wait that is added cannot be left without words of its own.
fn first_words(wait: Wait) -> String {
    match wait {
        Wait::Starting => starting_words_for(WHO, None),
        Wait::Loading => opening_words(WHO),
        Wait::Reconnecting => link_words(true, None),
        Wait::Silent => silent_words(130),
        Wait::SigningIn => signing_words(WHO),
        Wait::Making => making_words(&crate::i18n::text(ISOLATION_MAKING), Duration::ZERO),
    }
}

#[test]
fn each_wait_has_words_of_its_own_and_none_says_another_waits_words_in_either_language() {
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = speak(lang);
        let words: Vec<(Wait, String)> = Wait::ALL.iter().map(|&wait| (wait, first_words(wait))).collect();
        for (at, (wait, said)) in words.iter().enumerate() {
            assert!(!said.trim().is_empty(), "{lang:?}: {wait:?} says nothing");
            for (other, said_there) in &words[at + 1..] {
                assert_ne!(said, said_there, "{lang:?}: {wait:?} and {other:?} say the same words for different things");
            }
        }
    }
}

#[test]
fn the_words_of_every_wait_are_the_languages_and_not_the_english_left_in_it() {
    let english: Vec<String> = Wait::ALL.iter().map(|&wait| first_words(wait)).collect();
    let _speaking = speak(Lang::Ru);
    for (&wait, said_in_english) in Wait::ALL.iter().zip(&english) {
        assert_ne!(&first_words(wait), said_in_english, "{wait:?} says the same in Russian as in English");
    }
}

#[test]
fn a_wait_that_counts_says_the_seconds_that_the_ladder_gives_it_as_every_clock_of_the_window_does() {
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = speak(lang);
        for ms in [0u64, 399, 400, 3_000, 5_999, 6_000, 9_999, 10_000, 12_400, 30_000, 125_000, 3_600_000] {
            let age = Duration::from_millis(ms);
            let seconds = took_secs(age.as_secs());
            // A start counts from the second that the ladder gives the count of a start, and the page of a session that opens counts from the same one.
            let start = starting_words_from(WHO, None, age, COUNT_AT);
            assert_eq!(start.contains(&seconds), age >= COUNT_AT, "{lang:?}, a start {ms} ms old: {start}");
            // A link that is made again says how long it has been from the ladder's second line, and not before.
            let link = link_words(true, wait_ladder(Wait::Reconnecting, age).still);
            assert_eq!(link.contains(&seconds), age >= STILL_AT, "{lang:?}, a link lost {ms} ms ago: {link}");
            // A worktree in the making counts from the same second as a start.
            let making = making_words(&crate::i18n::text(ISOLATION_MAKING), age);
            assert_eq!(making.contains(&seconds), age >= COUNT_AT, "{lang:?}, a worktree {ms} ms in the making: {making}");
        }
    }
}

#[test]
fn every_way_out_that_a_wait_has_is_named_in_both_languages() {
    // What names each way where it is drawn. The `match` has an arm for each way, so a way that is added cannot be left without a name. Mended to the new fact: `Stop` and `Stop waiting` were the two names
    // of the one way, and are two ways now, a turn that is stopped and a start that is given up.
    let names = |way: Way| -> &'static [&'static str] {
        match way {
            Way::Stop => &["Stop"],
            Way::StopWaiting => &[crate::thread_states::words::STOP_WAITING],
            Way::KeepWaiting => &["Keep waiting"],
            Way::OpenInTerminal => &["Open in Terminal"],
            Way::ReconnectNow => &["Reconnect now"],
            Way::Cancel => &["Cancel"],
        }
    };
    let _speaking = speak(Lang::Ru);
    for wait in Wait::ALL {
        assert!(!wait.ways().is_empty(), "{wait:?} has no way out");
        for &way in wait.ways() {
            for name in names(way) {
                assert_ne!(crate::i18n::text(name), *name, "{wait:?}: the way {way:?} is named {name:?} in English only");
            }
        }
    }
}
