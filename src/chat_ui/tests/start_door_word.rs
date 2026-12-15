//! The word of the door that gives a start up, in both languages of the window: one act has one word wherever its door stands (`wait_ladder::Way::StopWaiting`, the constant `words::STOP_WAITING`), and `Stop`
//! stays the word of what ends a turn that runs. The data is the ladder's and the line's own (`Live`, which is told the time and reads no clock); the words are the table's of each language. No test here pins
//! a size or a gap, and none pins what a word is made of: what is pinned is which door says which of the two words, and that both are told in both languages and are not the same.

use crate::chat::{ChatLog, Event, Retrying};
use crate::chat_ui::live_line::{Facts, Live, facts_for_frame, stop_word};
use crate::i18n::{Lang, text};
use crate::testkit::i18n::forced::speak;
use crate::thread_states::words::STOP_WAITING;
use crate::wait_ladder::{DOOR_AT, Wait, Way, wait_ladder};
use std::time::{Duration, Instant};

/// The facts of a Thread whose agent is on its way up and whose start is `age` old.
fn starting_for(age: Duration) -> Option<Facts> {
    let mut log = ChatLog::default();
    log.apply(Event::Reset);
    log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None });
    facts_for_frame(&log, false, false, None).map(|facts| facts.began_ago(age))
}

/// The facts of a turn whose row is at work and whose agent has said nothing for two minutes.
fn at_work() -> Facts {
    Facts { doing: Some("Running cargo test".to_string()), silent: Some(125), ..Facts::default() }.carried(true)
}

/// Giving a start up and ending a turn are two acts, and each has a word of its own in each language: neither is left in English in the window of the other language, and the two never say the same.
#[test]
fn giving_a_start_up_and_ending_a_turn_are_two_words_in_both_languages() {
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = speak(lang);
        let (start, turn) = (text(STOP_WAITING), text("Stop"));
        assert!(!start.trim().is_empty() && !turn.trim().is_empty(), "{lang:?}: a door says nothing");
        assert_ne!(start, turn, "{lang:?}: two acts, one word");
        if lang == Lang::Ru {
            assert_ne!(start, STOP_WAITING, "the door of a start is left in English in the Russian window");
            assert_ne!(turn, "Stop", "the Stop of a turn is left in English in the Russian window");
        }
    }
}

/// Every door of a start that the ladder gives is the way that gives a start up, and the word that the line over the rows puts on it is the start's one word, in each language; the doors of the waits that
/// are not a start say `Stop`. The `match` has an arm for each wait, so a wait that is added has to say which it is.
#[test]
fn the_door_of_the_line_over_the_rows_says_the_start_word_for_a_start_and_stop_for_a_turn_in_both_languages() {
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = speak(lang);
        let (start, turn) = (text(STOP_WAITING), text("Stop"));
        let t0 = Instant::now();

        // A start that has gone on to its door: the line is the ladder's own and its door is the way that gives the start up.
        let shown = Live::default().lay(starting_for(DOOR_AT).as_ref(), t0, true).line.expect("a start that has gone on has its line");
        assert_eq!(shown.line.ways, wait_ladder(Wait::Starting, DOOR_AT).ways, "{lang:?}: {shown:?}");
        assert!(shown.line.stop && shown.line.ways.contains(&Way::StopWaiting), "{lang:?}: the line of a start has its door: {shown:?}");
        assert_eq!(stop_word(&shown.line), start, "{lang:?}: the start is given up with the word that every door of a start has");

        // A silent agent: the door is the Stop of a turn, and the ladder has no `StopWaiting` for it.
        let (mut live, silent) = (Live::default(), at_work());
        live.lay(Some(&silent), t0, true);
        let shown = live.lay(Some(&silent), t0 + Duration::from_millis(300), true).line.expect("a silence is no row's words, so the line says it");
        assert!(shown.line.stop && !shown.line.ways.contains(&Way::StopWaiting), "{lang:?}: {shown:?}");
        assert_eq!(stop_word(&shown.line), turn, "{lang:?}: the door of a silent agent ends a turn");

        // A turn that is sent again by itself: the Stop ends the wait and the turn with it.
        let mut live = Live::default();
        let retry = Retrying { attempt: 1, of: 3, left: Some(8) };
        let shown = live.lay_with(Some(&at_work()), Some(retry), t0, true).line.expect("a retry is told as it is");
        assert!(shown.line.stop, "{lang:?}: {shown:?}");
        assert_eq!(stop_word(&shown.line), turn, "{lang:?}: the door of a turn that is sent again ends a turn");
    }
    for wait in Wait::ALL {
        let is_a_start = match wait {
            Wait::Starting | Wait::Loading | Wait::SigningIn => true,
            Wait::Reconnecting | Wait::Silent | Wait::Making => false,
        };
        assert_eq!(wait.ways().contains(&Way::StopWaiting), is_a_start, "{wait:?}");
    }
}
