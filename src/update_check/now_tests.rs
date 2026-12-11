//! `Check for Updates` (`now.rs`): when a press asks and when it does not, the sentence of each way it ends, what curl's own exit codes say, and
//! what an answer leaves in the record. What runs is a stand-in for `curl`, a script of the test's own staged by `testkit::stage` (a batch file on Windows); no test
//! starts the real `curl` or reaches a network.

use super::now::{self, Press, curl_words, head_words, press, remembered, said};
use super::*;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(windows)]
use crate::testkit::stage_windows;

const REPO: &str = "cursio-dev/cursio";
const NOW: u64 = 1_800_000_000;
const INSTALLED: &str = "0.1.0-alpha.3";

fn folder(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("update-now-{name}"));
    assert!(!dir.to_string_lossy().contains('\''), "the script below quotes the folder in single quotes");
    dir
}

fn tag_head(tag: &str) -> String {
    format!("HTTP/2 302 \r\nserver: GitHub.com\r\nlocation: https://github.com/{REPO}/releases/tag/{tag}\r\ncontent-length: 0\r\n\r\n")
}

/// A `curl` that prints what `head.txt` holds and ends with `exit`.
#[cfg(unix)]
fn curl(dir: &Path, head: &str, exit: i32) -> PathBuf {
    std::fs::write(dir.join("head.txt"), head).unwrap();
    stage::executable(&dir.join("curl"), format!("#!/bin/sh\ncat '{}/head.txt'\nexit {exit}\n", dir.display()))
}

/// The same `curl` on Windows: a batch file.
#[cfg(windows)]
fn curl(dir: &Path, head: &str, exit: i32) -> PathBuf {
    std::fs::write(dir.join("head.txt"), head).unwrap();
    stage_windows::batch(dir, "curl", &format!("type \"{}\\head.txt\"\nexit /b {exit}", dir.display()))
}

#[test]
fn a_switch_that_is_off_asks_nothing_whatever_else_is_true() {
    for has_repo in [true, false] {
        for working in [true, false] {
            for last in [None, Some(NOW - 5), Some(NOW - 3600)] {
                assert_eq!(press(false, has_repo, working, last, NOW), Press::Off, "repo {has_repo}, working {working}, last {last:?}");
            }
        }
    }
}

#[test]
fn a_build_with_no_repository_asks_nothing_either() {
    for working in [true, false] {
        for last in [None, Some(NOW - 5), Some(NOW - 3600)] {
            assert_eq!(press(true, false, working, last, NOW), Press::NoRepo, "working {working}, last {last:?}");
        }
    }
}

#[test]
fn a_press_within_a_minute_of_the_last_ask_is_answered_from_memory() {
    assert_eq!(press(true, true, false, Some(NOW - 1), NOW), Press::Soon);
    assert_eq!(press(true, true, false, Some(NOW - 59), NOW), Press::Soon);
    assert_eq!(press(true, true, false, Some(NOW), NOW), Press::Soon, "the same second");
    assert_eq!(press(true, true, false, Some(NOW - 60), NOW), Press::Ask, "the minute is over");
    assert_eq!(press(true, true, false, Some(NOW - 86_400), NOW), Press::Ask, "whatever day the last answer came");
    assert_eq!(press(true, true, false, None, NOW), Press::Ask, "none asked yet");
}

#[test]
fn a_look_that_reached_nothing_is_not_kept_so_the_next_press_asks_again_at_once() {
    assert_eq!(remembered(&Answer::Nothing, Some(NOW - 5)), None);
    assert_eq!(press(true, true, false, remembered(&Answer::Nothing, Some(NOW - 5)), NOW), Press::Ask, "the network is back and the person presses again");
    assert_eq!(remembered(&Answer::Newest("0.2.0".to_string()), Some(NOW - 5)), Some(NOW - 5), "an answer is kept for its minute");
    assert_eq!(remembered(&Answer::NoRelease, Some(NOW - 5)), Some(NOW - 5));
    assert_eq!(press(true, true, false, remembered(&Answer::NoRelease, Some(NOW - 5)), NOW), Press::Soon);
}

#[test]
fn a_clock_that_went_back_does_not_hold_the_press_for_ever() {
    assert_eq!(press(true, true, false, Some(NOW + 100_000), NOW), Press::Ask);
}

#[test]
fn an_agent_at_work_is_told_and_nothing_is_asked() {
    assert_eq!(press(true, true, true, None, NOW), Press::Working);
    assert_eq!(press(true, true, true, Some(NOW - 600), NOW), Press::Working);
    assert_eq!(press(true, true, true, Some(NOW - 5), NOW), Press::Soon, "the minute comes first: the answer of five seconds ago is the one to hear");
    assert!(now::WORKING.starts_with("An agent is at work"), "it says why it did not look");
}

#[test]
fn each_answer_comes_to_one_sentence() {
    assert_eq!(said(&Answer::Newest("0.1.0-alpha.4".into()), None, INSTALLED), "0.1.0-alpha.4 is out");
    assert_eq!(said(&Answer::Newest("0.1.0-alpha.3".into()), None, INSTALLED), "Cursio is up to date (0.1.0-alpha.3)", "the version it asked about");
    assert_eq!(said(&Answer::Newest("0.1.0-alpha.2".into()), None, INSTALLED), "Cursio is up to date (0.1.0-alpha.3)", "a build that is ahead of the release is up to date");
    assert_eq!(said(&Answer::NoRelease, None, INSTALLED), "No release is out yet");
    assert_eq!(said(&Answer::Nothing, None, INSTALLED), "Could not reach GitHub");
    assert_eq!(said(&Answer::Nothing, Some("it took too long"), INSTALLED), "Could not reach GitHub: it took too long");
    assert_eq!(said(&Answer::Nothing, Some("  "), INSTALLED), "Could not reach GitHub", "a reason of nothing is none");
    // MENDED to the new fact: a name that does not resolve is a computer with no network, and the sentence says that whole (the old one read as if GitHub had no address).
    assert_eq!(said(&Answer::Nothing, Some("the address of GitHub could not be found"), INSTALLED), "No network: Cursio could not reach GitHub");
    assert_eq!(now::OFF, "Updates are off");
}

#[test]
fn a_name_that_does_not_resolve_is_no_network_and_every_other_reason_keeps_its_words() {
    for code in [5, 6] {
        let sentence = said(&Answer::Nothing, Some(&curl_words(Some(code))), INSTALLED);
        assert_eq!(sentence, now::NO_NETWORK, "curl code {code}");
        assert!(now::is_offline(&sentence) && now::is_in_the_rows(&sentence), "it is the sentence of a look that reached nothing: {sentence:?}");
        assert!(!sentence.contains("address"), "it does not say that GitHub has no address: {sentence:?}");
    }
    for code in [7, 28, 56, 60] {
        let sentence = said(&Answer::Nothing, Some(&curl_words(Some(code))), INSTALLED);
        assert_eq!(sentence, format!("{}: {}", now::NOT_REACHED, curl_words(Some(code))), "curl code {code}");
        assert!(now::is_offline(&sentence), "{sentence:?}");
    }
}

#[test]
fn what_curl_says_is_in_lower_case_words_with_no_number_where_it_has_a_name() {
    assert_eq!(curl_words(Some(6)), "the address of GitHub could not be found");
    assert_eq!(curl_words(Some(7)), "the connection was refused");
    assert_eq!(curl_words(Some(28)), "it took too long");
    assert_eq!(curl_words(Some(60)), "the secure connection failed");
    assert_eq!(curl_words(Some(56)), "the connection was lost");
    assert_eq!(curl_words(None), "curl was stopped");
    assert_eq!(curl_words(Some(99)), "curl ended with code 99", "a code that has no words is told by its number");
    for code in 0..=100 {
        let words = curl_words(Some(code));
        assert!(!words.is_empty() && !words.contains("os error") && !words.ends_with('.'), "code {code}: {words:?}");
        assert!(words.chars().next().is_some_and(char::is_lowercase), "code {code}: {words:?} goes after a colon");
    }
}

#[test]
fn a_head_that_is_no_answer_says_what_github_did() {
    assert_eq!(head_words(""), "GitHub did not answer");
    assert_eq!(head_words("HTTP/2 404 \r\n\r\n"), "GitHub has no such page for it");
    assert_eq!(head_words("HTTP/2 503 \r\n\r\n"), "GitHub answered 503");
    assert_eq!(head_words("HTTP/2 302 \r\nlocation: https://example.org/\r\n\r\n"), "GitHub sent it somewhere else");
    assert_eq!(head_words("not a head at all"), "GitHub did not answer");
}

#[test]
fn the_ask_that_says_why_reads_what_the_plain_ask_reads() {
    let dir = folder("why-ok");
    let program = curl(&dir, &tag_head("v0.1.0-alpha.4"), 0);
    assert_eq!(ask_why(program.as_os_str(), REPO), (Answer::Newest("0.1.0-alpha.4".into()), None));
    assert_eq!(ask(program.as_os_str(), REPO), Answer::Newest("0.1.0-alpha.4".into()));
}

#[test]
fn a_curl_that_ends_in_an_error_gives_its_words() {
    let dir = folder("why-exit");
    for (code, words) in [(7, "the connection was refused"), (28, "it took too long"), (6, "the address of GitHub could not be found")] {
        let program = curl(&dir, "", code);
        assert_eq!(ask_why(program.as_os_str(), REPO), (Answer::Nothing, Some(words.to_string())), "exit {code}");
    }
}

#[test]
fn a_page_that_is_not_there_says_so_and_a_repository_that_is_not_open_is_that_page() {
    let dir = folder("why-404");
    let program = curl(&dir, "HTTP/2 404 \r\nserver: GitHub.com\r\n\r\n", 0);
    assert_eq!(ask_why(program.as_os_str(), REPO), (Answer::Nothing, Some("GitHub has no such page for it".to_string())));
}

#[test]
fn a_program_that_is_not_there_says_it_was_not_found() {
    let dir = folder("why-missing");
    let (answer, why) = ask_why(dir.join("no-curl-here").as_os_str(), REPO);
    assert_eq!(answer, Answer::Nothing);
    assert_eq!(why.as_deref(), Some("curl was not found"));
}

#[test]
fn a_flood_is_no_answer_and_says_so() {
    let dir = folder("why-flood");
    #[cfg(unix)]
    let program = stage::executable(&dir.join("curl"), "#!/bin/sh\nhead -c 200000 /dev/zero | tr '\\0' 'a'\nexit 0\n");
    #[cfg(windows)]
    let program = stage_windows::flood(&dir, "curl", b'a', 200_000);
    let (answer, why) = ask_why(program.as_os_str(), REPO);
    assert_eq!(answer, Answer::Nothing);
    assert_eq!(why.as_deref(), Some("GitHub sent more than a page head is"));
}

#[test]
fn an_answer_that_a_person_asked_for_is_learned_as_the_daily_one_is_and_a_failure_is_not_counted() {
    let start = Record { answered: NOW - 90_000, newest: "0.1.0-alpha.2".into(), failed: vec![NOW - 100], ..Record::default() };
    let found = learn(start.clone(), &Answer::Newest("0.1.0-alpha.4".into()), NOW, false);
    assert_eq!((found.answered, found.newest.as_str(), found.failed.len()), (NOW, "0.1.0-alpha.4", 0));
    let none = learn(start.clone(), &Answer::NoRelease, NOW, false);
    assert_eq!((none.answered, none.newest.as_str(), none.failed.len()), (NOW, "", 0));
    let failed_by_a_press = learn(start.clone(), &Answer::Nothing, NOW, false);
    assert_eq!(failed_by_a_press, start, "a press that failed leaves the record as it was: the next start asks as it would have");
    let failed_by_the_day = learn(start.clone(), &Answer::Nothing, NOW, true);
    assert_eq!(failed_by_the_day.failed, vec![NOW - 100, NOW], "the daily check counts its failure");
}

#[test]
fn the_sentences_that_the_row_of_cursio_says_again_are_known_and_the_others_are_not() {
    assert!(now::is_in_the_rows(&said(&Answer::Newest("0.1.0-alpha.9".into()), None, INSTALLED)), "a newer one is out: the row says `Update available`");
    assert!(now::is_in_the_rows(&said(&Answer::Newest(INSTALLED.into()), None, INSTALLED)), "nothing is newer: the row says `Up to date`");
    assert!(now::is_in_the_rows(&said(&Answer::Nothing, Some("it took too long"), INSTALLED)), "no answer: the row says `Offline`");
    assert!(now::is_in_the_rows(&said(&Answer::Nothing, None, INSTALLED)));
    for other in [now::OFF, now::NO_REPO, now::WORKING, now::CHECKING, now::NO_RELEASE] {
        assert!(!now::is_in_the_rows(other), "no row says: {other}");
    }
}

/// Every sentence that a press can come to, each kind once, and each reason that a look can give.
fn every_sentence() -> Vec<String> {
    let mut sentences = vec![
        said(&Answer::Newest("0.1.0-alpha.4".into()), None, INSTALLED),
        said(&Answer::Newest(INSTALLED.into()), None, INSTALLED),
        said(&Answer::NoRelease, None, INSTALLED),
        said(&Answer::Nothing, None, INSTALLED),
    ];
    sentences.extend([now::OFF, now::NO_REPO, now::WORKING, now::CHECKING, now::NO_RELEASE].map(str::to_string));
    sentences.extend(every_reason().iter().map(|why| said(&Answer::Nothing, Some(why), INSTALLED)));
    sentences
}

/// Every reason that a look can give for reaching nothing: each exit code of curl and a program that a signal ended, each kind of head that is no answer, and a flood.
fn every_reason() -> Vec<String> {
    let mut reasons: Vec<String> = (0..=255).map(|code| curl_words(Some(code))).collect();
    reasons.push(curl_words(None));
    for head in ["", "HTTP/2 200 \r\n\r\n", "HTTP/2 302 \r\n\r\n", "HTTP/2 404 \r\n\r\n", "HTTP/2 503 \r\n\r\n", "not a head at all"] {
        reasons.push(head_words(head));
    }
    reasons.push(now::TOO_MUCH.to_string());
    reasons.sort();
    reasons.dedup();
    reasons
}

#[test]
fn every_reason_that_a_look_gives_is_in_the_table_of_reasons_or_carries_a_number() {
    for why in every_reason() {
        assert!(
            now::REASONS.contains(&why.as_str()) || why.starts_with("curl ended with code ") || why.starts_with("GitHub answered "),
            "{why:?} is a reason that the table of reasons does not know, so a window in another language would say it in English"
        );
    }
    for reason in now::REASONS {
        assert!(every_reason().iter().any(|why| why == reason), "{reason:?} is in the table and no look gives it");
    }
}

#[test]
fn a_window_in_english_says_each_sentence_and_each_reason_as_it_was_made() {
    for sentence in every_sentence() {
        assert_eq!(now::shown(&sentence), sentence);
    }
    for why in every_reason() {
        assert_eq!(now::reason_shown(&why), why);
    }
    // What the system said (`io_words`) is in the window's words already, and what is no sentence of this file is left as it is.
    assert_eq!(now::reason_shown("curl was not found"), "curl was not found");
    assert_eq!(now::shown("Could not reach GitHub (no network)"), "Could not reach GitHub (no network)");
    assert_eq!(now::shown("something else"), "something else");
}

#[test]
fn a_window_in_russian_says_each_sentence_of_a_press_and_each_reason_in_russian() {
    let _speaking = crate::i18n::forced::speak(crate::i18n::Lang::Ru);
    let in_russian = |text: &str| text.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter));
    for sentence in every_sentence() {
        let shown = now::shown(&sentence);
        assert!(in_russian(&shown), "{sentence:?} is shown as {shown:?}");
    }
    // The reason is told apart from the sentence that holds it: the words that follow the colon are Russian too, and the number of a code that has no words is kept.
    for why in every_reason() {
        let shown = now::reason_shown(&why);
        assert!(in_russian(&shown), "{why:?} is shown as {shown:?}");
        assert!(!shown.starts_with("curl ended") && !shown.starts_with("GitHub answered"), "{why:?} is shown as {shown:?}");
    }
    assert!(now::reason_shown(&curl_words(Some(99))).contains("99") && now::reason_shown(&head_words("HTTP/2 503 \r\n\r\n")).contains("503"));
    // MENDED to the new fact: code 6 is the sentence of no network, whole, and holds no reason; the refused connection is one that does.
    let offline = now::shown(&said(&Answer::Nothing, Some(&curl_words(Some(7))), INSTALLED));
    assert!(offline.contains(&now::reason_shown(&curl_words(Some(7)))), "the sentence holds the reason in the same words: {offline:?}");
    let no_network = now::shown(&said(&Answer::Nothing, Some(&curl_words(Some(6))), INSTALLED));
    assert!(in_russian(&no_network) && !no_network.contains("address"), "{no_network:?}");
}
