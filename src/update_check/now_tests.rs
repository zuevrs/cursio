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
    assert_eq!(said(&Answer::Nothing, Some("no answer in time"), INSTALLED), "Could not reach GitHub: no answer in time");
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
fn a_look_that_github_refused_is_not_offline_and_one_that_heard_nothing_of_github_is() {
    let told = |why: &str| said(&Answer::Nothing, Some(why), INSTALLED);
    // GitHub answered: a rate limit, a server that is down, no such page, and a refusal that curl itself ended on.
    for head in ["HTTP/2 403 \r\n\r\n", "HTTP/2 429 \r\n\r\n", "HTTP/2 503 \r\n\r\n", "HTTP/2 404 \r\n\r\n"] {
        let sentence = told(&head_words(head));
        assert!(now::github_answered(&sentence) && now::is_offline(&sentence), "{head:?} comes to {sentence:?}");
    }
    let sentence = told(&now::look_trouble(Some(22), &Route::Direct));
    assert!(now::github_answered(&sentence), "{sentence:?}");
    // Nothing was heard of GitHub, or what came is what a network that wants a sign-in sends: the computer's own trouble.
    let heard_nothing = [curl_words(Some(7)), curl_words(Some(28)), curl_words(Some(35)), curl_words(Some(56)), head_words("HTTP/2 301 \r\n\r\n"), head_words(""), now::look_trouble(Some(28), &Route::Direct)];
    for why in heard_nothing {
        let sentence = told(&why);
        assert!(now::is_offline(&sentence) && !now::github_answered(&sentence), "{why:?} comes to {sentence:?}");
    }
    assert!(!now::github_answered(&told(&curl_words(Some(6)))), "no address is no network");
    assert!(!now::github_answered(&said(&Answer::Nothing, None, INSTALLED)), "no reason is none");
    assert!(!now::github_answered("Cursio is up to date (0.1.0-alpha.3)") && !now::github_answered("0.1.0-alpha.4 is out"));
}

#[test]
fn what_curl_says_is_in_lower_case_words_with_no_number_where_it_has_a_name() {
    assert_eq!(curl_words(Some(6)), "the address of GitHub could not be found");
    assert_eq!(curl_words(Some(7)), "the connection was refused");
    // MENDED to the new fact: a request that ran out of time says that no answer came in it, which is what a person can do something about (the old words said that curl was slow).
    assert_eq!(curl_words(Some(28)), "no answer in time");
    // MENDED to the new fact: a certificate that was not accepted (curl's 60, and 51 in its older numbering) has words of its own, so that the sentence can send a person to the clock; a connection that failed otherwise keeps the old words.
    assert_eq!(curl_words(Some(60)), "the certificate was not accepted");
    assert_eq!(curl_words(Some(51)), curl_words(Some(60)));
    assert_eq!(curl_words(Some(35)), "the secure connection failed");
    assert_eq!(curl_words(Some(56)), "the connection was lost");
    // MENDED to the new fact: a request that was stopped says so and names no program.
    assert_eq!(curl_words(None), "the request was stopped");
    // MENDED to the new fact: a code that has no words says that the request failed and no number: the code is in the line of the log (`transport::failed_line`), not in the window.
    assert_eq!(curl_words(Some(99)), "the request failed", "a code that has no words says so, and its number is for the log");
    for code in 0..=100 {
        let words = curl_words(Some(code));
        assert!(!words.is_empty() && !words.contains("os error") && !words.ends_with('.'), "code {code}: {words:?}");
        assert!(words.chars().next().is_some_and(char::is_lowercase), "code {code}: {words:?} goes after a colon");
    }
}

#[test]
fn a_head_that_is_no_answer_says_what_github_did() {
    // MENDED to the new fact: a head with no status is an answer that could not be read (GitHub did answer: it was a proxy, or a page, that said nothing a head says).
    assert_eq!(head_words(""), "the answer from GitHub could not be read");
    assert_eq!(head_words("HTTP/2 404 \r\n\r\n"), "GitHub has no such page for it");
    assert_eq!(head_words("HTTP/2 503 \r\n\r\n"), "GitHub answered 503");
    assert_eq!(head_words("HTTP/2 302 \r\nlocation: https://example.org/\r\n\r\n"), "GitHub sent it somewhere else");
    assert_eq!(head_words("not a head at all"), "the answer from GitHub could not be read");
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
    // MENDED to the new fact: the words say which way the request went and what to do (`now::look_trouble`), and a failure of the road was asked twice more before it said so.
    for (code, words) in [(7, "the connection was refused"), (28, "no answer in time"), (6, "the address of GitHub could not be found")] {
        let program = curl(&dir, "", code);
        assert_eq!(ask_why(program.as_os_str(), REPO), (Answer::Nothing, Some(format!("{words} (direct). {}", now::TRY_AGAIN))), "exit {code}");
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
    // MENDED to the new fact: an answer that is too long says that, in words that name no page head.
    assert_eq!(why.as_deref(), Some("GitHub\u{2019}s answer was too long"));
}

#[test]
fn an_answer_that_a_person_asked_for_is_learned_as_the_daily_one_is_and_a_failure_is_not_counted() {
    let start = Record { answered: NOW - 90_000, newest: "0.1.0-alpha.2".into(), failed: vec![NOW - 100], ..Record::default() };
    let found = learn(start.clone(), &Answer::Newest("0.1.0-alpha.4".into()), NOW, false);
    assert_eq!((found.answered, found.newest.as_str(), found.failed.len()), (NOW, "0.1.0-alpha.4", 0));
    let none = learn(start.clone(), &Answer::NoRelease, NOW, false);
    assert_eq!((none.answered, none.newest.as_str(), none.failed.len()), (NOW, "", 0));
    let failed_by_a_press = learn(start.clone(), &Answer::Nothing, NOW, false);
    // A manual failure now survives restart independently of the daily budget.
    assert_eq!(failed_by_a_press, Record { retry_app_at: NOW, ..start.clone() });
    let failed_by_the_day = learn(start.clone(), &Answer::Nothing, NOW, true);
    assert_eq!(failed_by_the_day.failed, vec![NOW - 100, NOW], "the daily check counts its failure");
}

#[test]
fn the_sentences_that_the_row_of_cursio_says_again_are_known_and_the_others_are_not() {
    assert!(now::is_in_the_rows(&said(&Answer::Newest("0.1.0-alpha.9".into()), None, INSTALLED)), "a newer one is out: the row says `Update available`");
    assert!(now::is_in_the_rows(&said(&Answer::Newest(INSTALLED.into()), None, INSTALLED)), "nothing is newer: the row says `Up to date`");
    assert!(now::is_in_the_rows(&said(&Answer::Nothing, Some("no answer in time"), INSTALLED)), "no answer: the row says `Offline`");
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

/// Every reason that a look can give for reaching nothing: each exit code of curl and a program that a signal ended, each kind of head that is no answer, a flood, and a proxy whose name is not found.
fn every_reason() -> Vec<String> {
    let mut reasons: Vec<String> = (0..=255).map(|code| curl_words(Some(code))).collect();
    reasons.push(curl_words(None));
    for head in ["", "HTTP/2 200 \r\n\r\n", "HTTP/2 302 \r\n\r\n", "HTTP/2 404 \r\n\r\n", "HTTP/2 503 \r\n\r\n", "not a head at all"] {
        reasons.push(head_words(head));
    }
    reasons.push(now::TOO_MUCH.to_string());
    // MENDED to the new fact: a look that goes through a proxy whose own name is not found says so (`now::trouble`), which no code of `curl_words` does.
    reasons.push(now::NO_PROXY_ADDRESS.to_string());
    reasons.sort();
    reasons.dedup();
    reasons
}

#[test]
fn every_reason_that_a_look_gives_is_in_the_table_of_reasons_or_carries_a_number() {
    for why in every_reason() {
        assert!(
            // MENDED to the new fact: a code of curl that has no words says `the request failed`, which is in the table; only a status of GitHub carries a number.
            now::REASONS.contains(&why.as_str()) || why.starts_with("GitHub answered "),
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
    // MENDED to the new fact: the number of a status of GitHub is kept, and the code of curl is not in the window at all.
    assert!(!now::reason_shown(&curl_words(Some(99))).contains("99") && now::reason_shown(&head_words("HTTP/2 503 \r\n\r\n")).contains("503"));
    // MENDED to the new fact: code 6 is the sentence of no network, whole, and holds no reason; the refused connection is one that does.
    let offline = now::shown(&said(&Answer::Nothing, Some(&curl_words(Some(7))), INSTALLED));
    assert!(offline.contains(&now::reason_shown(&curl_words(Some(7)))), "the sentence holds the reason in the same words: {offline:?}");
    let no_network = now::shown(&said(&Answer::Nothing, Some(&curl_words(Some(6))), INSTALLED));
    assert!(in_russian(&no_network) && !no_network.contains("address"), "{no_network:?}");
}

// ---- which way a request went, and what to do (`route.rs`, `transport.rs`) ------------------------------------------------------------------------------

use super::route::{Proxy, Route};

fn through(proxy: &str) -> Route {
    Route::Via(Proxy::parse(proxy).expect("a proxy"))
}

#[test]
fn a_failure_of_the_road_says_what_went_wrong_then_which_way_it_went_and_a_look_then_says_what_to_do() {
    let proxy = through("http://127.0.0.1:7890");
    for code in [6, 7, 16, 18, 28, 35, 52, 55, 56, 92] {
        for route in [Route::Direct, proxy.clone()] {
            let cause = curl_words(Some(code));
            assert_eq!(now::trouble(Some(code), &route), format!("{cause} ({})", now::route_words(&route)), "code {code}");
            assert_eq!(now::look_trouble(Some(code), &route), format!("{cause} ({}). {}", now::route_words(&route), now::TRY_AGAIN), "code {code}");
        }
    }
    assert_ne!(now::route_words(&Route::Direct), now::route_words(&proxy));
    assert!(now::route_words(&proxy).ends_with("127.0.0.1:7890"), "a proxy is told by host and port");
    // A proxy whose own name was not found says that it is the proxy that was not found; with no proxy it is GitHub.
    assert!(now::trouble(Some(5), &proxy).starts_with("the address of the proxy"), "{}", now::trouble(Some(5), &proxy));
    assert!(now::trouble(Some(5), &Route::Direct).starts_with(&curl_words(Some(5))));
}

#[test]
fn the_window_never_says_a_code_of_curl_and_never_the_login_of_a_proxy() {
    let proxy = through("http://alice:s3cret@127.0.0.1:7890");
    for code in (0..=255).map(Some).chain([None]) {
        for route in [&Route::Direct, &proxy] {
            for text in [now::trouble(code, route), now::look_trouble(code, route), now::reason_shown(&now::look_trouble(code, route))] {
                assert!(!text.contains("s3cret") && !text.contains("alice"), "{text}");
                let rest = text.replace("127.0.0.1:7890", "");
                assert!(!rest.chars().any(|letter| letter.is_ascii_digit()), "no number but the port of the proxy: {text}");
            }
        }
    }
}

#[test]
fn a_look_that_fails_on_the_road_is_one_sentence_and_no_network_stays_no_network_on_the_direct_road() {
    let proxy = through("http://127.0.0.1:7890");
    let why = now::look_trouble(Some(28), &proxy);
    let sentence = said(&Answer::Nothing, Some(&why), INSTALLED);
    assert_eq!(sentence, format!("{}: {why}", now::NOT_REACHED));
    assert!(now::is_offline(&sentence) && now::is_in_the_rows(&sentence));
    // The direct road that finds no address is a computer with no network; through a proxy it is the way that is told.
    assert_eq!(said(&Answer::Nothing, Some(&now::look_trouble(Some(6), &Route::Direct)), INSTALLED), now::NO_NETWORK);
    let through_a_proxy = said(&Answer::Nothing, Some(&now::look_trouble(Some(6), &proxy)), INSTALLED);
    assert_ne!(through_a_proxy, now::NO_NETWORK);
    assert!(now::is_offline(&through_a_proxy) && through_a_proxy.contains("127.0.0.1:7890"), "{through_a_proxy}");
}

#[test]
fn a_certificate_that_was_not_accepted_sends_a_mac_to_its_clock_and_every_other_failure_to_a_new_try() {
    for code in (0..=255).map(Some).chain([None]) {
        let said = now::look_trouble(code, &Route::Direct);
        let certificate = matches!(code, Some(51 | 60));
        let step = if certificate && cfg!(target_os = "macos") { now::CHECK_THE_CLOCK } else { now::TRY_AGAIN };
        assert!(said.ends_with(&format!(". {step}")), "code {code:?}: {said:?}");
        // What came is not offline: a server answered, and the Updates page says that it did.
        let sentence = said_nothing(&said);
        assert_eq!(now::github_answered(&sentence), certificate || matches!(code, Some(22)), "code {code:?}: {sentence:?}");
    }
    // The failure of a download (`trouble`) is only the reason: the card puts the step after it, and finds the certificate by its words.
    let reason = now::reason_shown(&now::trouble(Some(60), &Route::Direct));
    assert_eq!(now::clock_step(&reason).is_some(), cfg!(target_os = "macos"));
    assert_eq!(now::clock_step(&now::reason_shown(&now::trouble(Some(35), &Route::Direct))), None);
    assert_eq!(now::clock_step(&now::reason_shown(&now::trouble(Some(28), &Route::Direct))), None);
}

fn said_nothing(why: &str) -> String {
    said(&Answer::Nothing, Some(why), INSTALLED)
}

#[test]
fn a_window_in_russian_says_the_certificate_and_the_clock_in_russian() {
    let _speaking = crate::i18n::forced::speak(crate::i18n::Lang::Ru);
    let sentence = said_nothing(&now::look_trouble(Some(60), &Route::Direct));
    let shown = now::shown(&sentence);
    for english in [curl_words(Some(60)), now::CHECK_THE_CLOCK.to_string()] {
        assert!(!shown.contains(&english), "{english:?} is still English in {shown:?}");
    }
    assert!(shown.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter)), "{shown:?}");
}

#[test]
fn a_window_in_english_says_a_failure_of_the_road_as_it_was_made_and_one_in_russian_says_every_part_in_russian() {
    let proxy = through("http://127.0.0.1:7890");
    let mut made = Vec::new();
    for route in [Route::Direct, proxy] {
        for code in [28, 7, 35, 52, 5] {
            made.push((code, route.clone(), said(&Answer::Nothing, Some(&now::look_trouble(Some(code), &route)), INSTALLED)));
        }
    }
    for (_, _, sentence) in &made {
        assert_eq!(now::shown(sentence), *sentence);
    }
    let _speaking = crate::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (code, route, sentence) in &made {
        let shown = now::shown(sentence);
        assert!(shown.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter)), "{shown:?}");
        // The cause, the way and the next step are each in the table of the other language: none is left in English.
        for english in [curl_words(Some(*code)), now::trouble(Some(*code), route), now::route_words(route), now::TRY_AGAIN.to_string()] {
            assert!(!shown.contains(&english), "{english:?} is still English in {shown:?} (code {code})");
        }
    }
}
