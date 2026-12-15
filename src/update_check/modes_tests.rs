//! The check for a newer version and the download of it against a stand-in for GitHub that fails in every way a network does: a limit of requests, an error, a page that the network
//! puts in the place of the file, a connection that ends with nothing said, a file that is cut, wrong, empty or not there. The REAL `curl` of the system asks a server of the test's own on
//! this computer's address (`testkit::release_server`), so what is held here is what a person's computer does and not what a script that stands in for `curl` says it does: that no fault
//! is read as an answer, that what failed on the road is asked again and what a host answered is not, that no half made file is left, and that a file that stopped is gone on with.

use super::download::{Failure, Outcome, Tools, asset_name, fetch, file_url, updates_dir};
use super::route::Route;
use super::{Answer, feed, now};
use crate::testkit::release_server::{ReleaseServer, Served, system_curl};
use std::path::Path;
use std::time::Duration;

const REPO: &str = "cursio-dev/cursio";
const VERSION: &str = "9.9.9";
const TAG: &str = "v9.9.9";
/// The version that runs, in the tests that say what a person reads of an answer.
const INSTALLED: &str = "9.9.8";

fn latest() -> String {
    format!("/{REPO}/releases/latest")
}

fn tag_page(tag: &str) -> String {
    format!("/{REPO}/releases/tag/{tag}")
}

fn atom() -> String {
    format!("/{REPO}/releases.atom")
}

/// A page that a network puts in the place of what was asked for, with the status that says all is well.
const SIGN_IN: &[u8] = b"<!DOCTYPE html><html><head><title>Sign in</title></head><body>Sign in to this network to go on.</body></html>";

fn status(code: u16) -> Served {
    Served::Status(code, Vec::new())
}

/// A limit of requests as GitHub says it: `403`, with the headers that count what is left and when it comes back.
fn limited() -> Served {
    Served::Status(403, vec![("X-RateLimit-Limit", "60".into()), ("X-RateLimit-Remaining", "0".into()), ("Retry-After", "3600".into())])
}

// ---- the look at the newest version -------------------------------------------------------------------------------------------------------------

/// What the look at `releases/latest` makes of one way of answering: the answer, the words for no answer, and each request that the server had.
fn looked(served: Served) -> (Answer, Option<String>, Vec<String>) {
    let server = ReleaseServer::serving(vec![(latest(), vec![served])]);
    let origin = server.origin();
    let (answer, why) = super::ask_why_from(system_curl().as_os_str(), REPO, &origin);
    (answer, why, server.asked())
}

#[test]
fn the_look_reads_the_redirect_to_a_release_and_what_it_says_of_the_version_that_runs() {
    let (answer, why, asked) = looked(Served::Redirect(tag_page(TAG)));
    assert_eq!((&answer, &why), (&Answer::Newest(VERSION.to_string()), &None));
    assert_eq!(asked, [format!("HEAD {}", latest())], "one request, and for the head only");
    assert!(now::said(&answer, None, INSTALLED).contains(VERSION), "the sentence names the version that is out");

    // A release that is not newer than the one that runs is no update, and a repository with no release says so.
    let (older, _, _) = looked(Served::Redirect(tag_page("v0.0.1")));
    assert!(now::said(&older, None, INSTALLED).contains(INSTALLED), "an older one is told by the version that runs");
    let (none, _, _) = looked(Served::Redirect(format!("/{REPO}/releases")));
    assert_eq!(none, Answer::NoRelease);
}

#[test]
fn a_fault_of_the_network_is_never_read_as_an_answer_and_comes_back_as_one_line_asked_once() {
    let faults: Vec<(&str, Served)> = vec![
        ("no such page", status(404)),
        ("a limit of requests", limited()),
        ("too many requests", status(429)),
        ("an error of GitHub", status(500)),
        ("a page of the network that says all is well", Served::Page(SIGN_IN.to_vec())),
        ("no body at all", Served::Page(Vec::new())),
        ("a redirect to itself", Served::Redirect(latest())),
        ("a redirect that says no place", status(302)),
        ("a redirect to a tag that is no version", Served::Redirect(tag_page("nightly"))),
        ("a redirect to another repository", Served::Redirect("/someone/else/releases/tag/v9.9.9".to_string())),
        ("a redirect to another host", Served::Redirect(format!("https://example.invalid{}", tag_page(TAG)))),
    ];
    for (name, served) in faults {
        let (answer, why, asked) = looked(served);
        assert_eq!(answer, Answer::Nothing, "{name}");
        let why = why.unwrap_or_else(|| panic!("{name}: a look with no answer says why"));
        assert!(!why.trim().is_empty() && !why.contains('\n'), "{name}: one line: {why:?}");
        assert_eq!(asked.len(), 1, "{name}: what a host answered is the same the next time, so it is asked once");
    }
}

#[test]
fn a_page_that_is_not_there_says_so() {
    let (answer, why, _) = looked(status(404));
    assert_eq!((answer, why.clone()), (Answer::Nothing, Some(now::head_words("HTTP/1.1 404 Not Found\r\n"))));
    assert_ne!(why, Some(now::head_words("HTTP/1.1 500 Internal Server Error\r\n")), "a page that is not there has words of its own");
}

#[test]
fn a_connection_that_ends_with_nothing_said_is_asked_three_times_and_says_that_it_was_lost() {
    let (answer, why, asked) = looked(Served::Closes);
    assert_eq!(answer, Answer::Nothing);
    assert_eq!(asked.len(), 3, "the request and two more tries: {asked:?}");
    assert_eq!(why, Some(now::look_trouble(Some(52), &Route::Direct)));
}

#[cfg(unix)]
#[test]
fn a_look_that_used_up_its_time_is_not_asked_again_at_once_and_one_that_failed_at_once_is() {
    // A `curl` of the test's own that ends with the code it is told to and writes a line each time it is started. A run that used up its time (28) would take as long again, and the window looks
    // again by its own pauses (`look_again_after`), so the person who pressed `Check for Updates` is not kept behind both; a failure that came at once has its two more tries.
    let asks: [(&str, fn(&std::ffi::OsStr, &str, &str) -> (Answer, Option<String>)); 2] = [("page", super::ask_why_from), ("feed", feed::ask_why_from)];
    for (name, ask) in asks {
        for (code, runs_wanted) in [(28, 1), (7, 3)] {
            let dir = crate::testkit::scratch::fresh(&format!("update-hurry-{name}-{code}"));
            assert!(!dir.to_string_lossy().contains('\''), "the script quotes the folder in single quotes");
            let curl = crate::testkit::stage::executable(&dir.join("curl"), format!("#!/bin/sh\necho run >> '{}/calls'\nexit {code}\n", dir.display()));
            let (answer, why) = ask(curl.as_os_str(), REPO, "http://127.0.0.1:9");
            assert_eq!(answer, Answer::Nothing, "{name} exit {code}");
            assert_eq!(why, Some(now::look_trouble(Some(code), &Route::Direct)), "{name} exit {code}");
            let started = std::fs::read_to_string(dir.join("calls")).map_or(0, |calls| calls.lines().count());
            assert_eq!(started, runs_wanted, "{name} exit {code}");
        }
    }
}

// ---- the feed of the releases -------------------------------------------------------------------------------------------------------------------

/// A feed of releases the way GitHub writes it: an entry for each tag, whose link is the page of the release.
fn feed_of(tags: &[&str]) -> Vec<u8> {
    let entries: String = tags
        .iter()
        .map(|tag| format!("<entry><id>tag:github.com,2008:Repository/1/{tag}</id><link type=\"text/html\" rel=\"alternate\" href=\"https://github.com/{REPO}/releases/tag/{tag}\"/><title>{tag}</title></entry>"))
        .collect();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><feed xmlns=\"http://www.w3.org/2005/Atom\"><title>Release notes</title>{entries}</feed>").into_bytes()
}

/// What the look at the feed makes of one way of answering: the answer, the words for no answer, and each request that the server had.
fn fed(served: Served) -> (Answer, Option<String>, Vec<String>) {
    let server = ReleaseServer::serving(vec![(atom(), vec![served])]);
    let origin = server.origin();
    let (answer, why) = feed::ask_why_from(system_curl().as_os_str(), REPO, &origin);
    (answer, why, server.asked())
}

#[test]
fn the_feed_gives_its_newest_tag_whether_or_not_it_is_a_pre_release_and_a_feed_with_no_release_says_so() {
    let (answer, why, asked) = fed(Served::Whole(feed_of(&["v9.9.9", "v9.9.8"])));
    assert_eq!((&answer, &why), (&Answer::Newest(VERSION.to_string()), &None));
    assert_eq!(asked, [format!("GET {}", atom())]);
    assert_eq!(fed(Served::Whole(feed_of(&["v10.0.0-alpha.1", "v9.9.9"]))).0, Answer::Newest("10.0.0-alpha.1".to_string()));
    let (older, _, _) = fed(Served::Whole(feed_of(&["v0.0.1"])));
    assert!(now::said(&older, None, INSTALLED).contains(INSTALLED));
    assert_eq!(fed(Served::Whole(feed_of(&[]))).0, Answer::NoRelease);

    // Only the address of each link is read: an element that this reader does not know is passed over.
    let strange = String::from_utf8(feed_of(&[TAG])).unwrap().replace("<title>", "<unknown-element x=\"1\">?</unknown-element><title>");
    assert_eq!(fed(Served::Whole(strange.into_bytes())).0, Answer::Newest(VERSION.to_string()));
}

#[test]
fn a_feed_that_cannot_be_read_is_no_answer_and_says_that_the_answer_could_not_be_read() {
    let no_link = b"<?xml version=\"1.0\"?><feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><title>no link at all</title></entry></feed>".to_vec();
    for (name, served) in [("an entry with no link", Served::Whole(no_link)), ("a page of the network", Served::Page(SIGN_IN.to_vec())), ("no body at all", Served::Page(Vec::new()))] {
        let (answer, why, asked) = fed(served);
        assert_eq!((answer, why), (Answer::Nothing, Some(now::NO_ANSWER.to_string())), "{name}");
        assert_eq!(asked.len(), 1, "{name}");
    }
}

#[test]
fn a_feed_that_the_host_refuses_says_that_it_answered_with_an_error_and_is_asked_once() {
    for served in [status(404), limited(), status(429), status(500)] {
        let (answer, why, asked) = fed(served.clone());
        assert_eq!(answer, Answer::Nothing, "{served:?}");
        assert_eq!(why, Some(now::look_trouble(Some(22), &Route::Direct)), "{served:?}");
        assert_eq!(asked.len(), 1, "{served:?}: what a host answered is the same the next time");
    }
    let (answer, why, asked) = fed(Served::Closes);
    assert_eq!((answer, why), (Answer::Nothing, Some(now::look_trouble(Some(52), &Route::Direct))));
    assert_eq!(asked.len(), 3, "a connection that ended with nothing said is asked three times");
}

// ---- the download -----------------------------------------------------------------------------------------------------------------------------

/// A file of many pieces that is not one byte repeated, so that a sum of the wrong bytes cannot be the right one.
fn bytes_of(length: u32) -> Vec<u8> {
    (0..length).map(|at| (at.wrapping_mul(2_654_435_761) >> 24) as u8).collect()
}

/// A server of the release of `VERSION`: its file as `file` answers it (one way for each `GET`), and its `.sha256` as `sum` does.
fn release(file: Vec<Served>, sum: Vec<Served>) -> ReleaseServer {
    let name = asset_name(VERSION);
    ReleaseServer::serving(vec![(file_url("", REPO, TAG, &name), file), (file_url("", REPO, TAG, &format!("{name}.sha256")), sum)])
}

/// The line of a `.sha256` that says that the file is `body`.
fn sum_line(body: &[u8]) -> Vec<u8> {
    format!("{}  {}\n", crate::sha256::hex(body), asset_name(VERSION)).into_bytes()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

/// What a download of `VERSION` comes to against `server`, and what is left in the folder of the version.
fn downloaded(server: &ReleaseServer, scratch: &str) -> (Outcome, Vec<String>) {
    let curl = system_curl();
    let origin = server.origin();
    let root = crate::testkit::scratch::fresh(scratch);
    let outcome = fetch(&Tools::stand_in(curl.as_os_str(), &origin), REPO, VERSION, &root);
    (outcome, names(&updates_dir(&root).join(TAG)))
}

/// Whether the server was asked for the file itself (and not for its sum).
fn file_was_asked(server: &ReleaseServer) -> bool {
    let want = format!("GET {}", file_url("", REPO, TAG, &asset_name(VERSION)));
    server.asked().contains(&want)
}

#[test]
fn a_download_that_fails_in_any_way_ends_with_nothing_of_it_kept_and_the_big_file_is_not_asked_when_the_sum_failed() {
    let body = bytes_of(300_000);
    let good = sum_line(&body);
    // The sum is what fails: the file is not asked for.
    let sums: Vec<(&str, Served)> = vec![
        ("a sum that is not there", status(404)),
        ("a limit of requests", limited()),
        ("an error of GitHub", status(500)),
        ("a page of the network", Served::Page(SIGN_IN.to_vec())),
        ("a sum of no length", Served::Page(Vec::new())),
        ("a sum that is not a sum", Served::Page(b"not a sum\n".to_vec())),
    ];
    for (at, (name, sum)) in sums.into_iter().enumerate() {
        let server = release(vec![Served::Whole(body.clone())], vec![sum]);
        let (outcome, left) = downloaded(&server, &format!("modes-sum-{at}"));
        assert!(matches!(outcome, Outcome::Failed(_)), "{name}: {outcome:?}");
        assert!(left.is_empty(), "{name}: nothing is kept: {left:?}");
        assert!(!file_was_asked(&server), "{name}: a release whose sum is no good is not worth the file");
    }

    // The file is what fails: the sum had come, and goes with it.
    let files: Vec<(&str, Served)> = vec![
        ("a file that is not there", status(404)),
        ("a limit of requests", limited()),
        ("too many requests", status(429)),
        ("an error of GitHub", status(500)),
        ("a page of the network in its place", Served::Page(SIGN_IN.to_vec())),
        ("a file of no length", Served::Page(Vec::new())),
        ("a file that is half of it", Served::Whole(body[..body.len() / 2].to_vec())),
        ("a file that says it is shorter than it is", Served::Lies { says: body.len() - 100, body: body.clone() }),
        ("a file that is not the one of the sum", Served::Whole(bytes_of(299_999))),
    ];
    for (at, (name, file)) in files.into_iter().enumerate() {
        let server = release(vec![file], vec![Served::Whole(good.clone())]);
        let (outcome, left) = downloaded(&server, &format!("modes-file-{at}"));
        assert!(matches!(outcome, Outcome::Failed(_)), "{name}: {outcome:?}");
        assert!(left.is_empty(), "{name}: no half file and no sum stay: {left:?}");
    }
}

#[test]
fn what_is_wrong_with_the_file_itself_says_which_check_it_failed() {
    let body = bytes_of(300_000);
    let good = sum_line(&body);
    let cases = [
        (status(404), Failure::Gone),
        (Served::Page(Vec::new()), Failure::Short),
        (Served::Whole(body[..body.len() / 2].to_vec()), Failure::Sum),
        (Served::Lies { says: body.len() - 100, body: body.clone() }, Failure::Sum),
    ];
    for (at, (file, want)) in cases.into_iter().enumerate() {
        let server = release(vec![file], vec![Served::Whole(good.clone())]);
        assert_eq!(downloaded(&server, &format!("modes-which-{at}")).0, Outcome::Failed(want.clone()), "{want:?}");
    }
    let server = release(vec![Served::Whole(body.clone())], vec![Served::Whole(sum_line(b"another file"))]);
    assert_eq!(downloaded(&server, "modes-other-sum").0, Outcome::Failed(Failure::Sum));
}

#[test]
fn a_file_that_stalls_is_gone_on_with_from_where_its_part_ends_and_comes_whole() {
    let body = bytes_of(300_000);
    // The first try brings a third of the file and then nothing for longer than a stall is waited for (`transport::words` waits three seconds for a server of a test's own); the second asks for the rest.
    let stall = Served::Stalls { body: body.clone(), after: 100_000, stall: Duration::from_secs(10) };
    let server = release(vec![stall, Served::Whole(body.clone())], vec![Served::Whole(sum_line(&body))]);
    let (outcome, left) = downloaded(&server, "modes-stall");
    let name = asset_name(VERSION);
    assert!(matches!(outcome, Outcome::Whole(_)), "{outcome:?}");
    assert_eq!(left, [name.clone(), format!("{name}.sha256")], "the file and its sum, and no `.part`");
    let ranges = server.ranges();
    let from = ranges.first().map(|(_, from)| *from).unwrap_or(0);
    assert!(ranges.len() == 1 && from > 0 && from <= 100_000, "one request went on from the end of the part, not from the start: {ranges:?}");
}

#[test]
fn a_file_that_the_server_cut_off_is_gone_on_with_from_its_part_and_comes_whole() {
    let body = bytes_of(300_000);
    let name = asset_name(VERSION);
    // The connection ends with a third of the file sent and the rest still owed (curl exit 18); the next request is answered whole. Before exit 18 was a failure of the road the file was thrown away at once.
    let cut = Served::Drops { body: body.clone(), after: 100_000 };
    let server = release(vec![cut, Served::Whole(body.clone())], vec![Served::Whole(sum_line(&body))]);
    let (outcome, left) = downloaded(&server, "modes-cut");
    assert!(matches!(outcome, Outcome::Whole(_)), "{outcome:?}");
    assert_eq!(left, [name.clone(), format!("{name}.sha256")], "the file and its sum, and no `.part`");
    let ranges = server.ranges();
    assert!(ranges.len() == 1 && ranges[0].1 == 100_000, "the second request went on from where the first part ended: {ranges:?}");

    // The same for a head that promises more bytes than the body has: all that came is kept, and what is owed is asked for.
    let long = Served::Lies { says: body.len() + 100, body: body.clone() };
    let server = release(vec![long, Served::Whole(body.clone())], vec![Served::Whole(sum_line(&body))]);
    let (outcome, left) = downloaded(&server, "modes-long");
    assert!(matches!(outcome, Outcome::Whole(_)), "{outcome:?}");
    assert_eq!(left, [name.clone(), format!("{name}.sha256")]);
}

#[test]
fn a_file_that_is_always_cut_off_ends_after_the_resumes_and_leaves_nothing() {
    let body = bytes_of(300_000);
    // Each request brings the first 40 000 bytes of what is asked for and ends: the part grows by that much each time, which is three resumes and the first request, and the file is not whole.
    let server = release(vec![Served::Drops { body: body.clone(), after: 40_000 }], vec![Served::Whole(sum_line(&body))]);
    let (outcome, left) = downloaded(&server, "modes-always-cut");
    assert_eq!(outcome, Outcome::Failed(Failure::Net(now::trouble(Some(18), &Route::Direct))));
    assert!(left.is_empty(), "no half file stays: {left:?}");
    let ranges: Vec<u64> = server.ranges().iter().map(|(_, from)| *from).collect();
    assert_eq!(ranges, [40_000, 80_000, 120_000], "three resumes, each from where the part ended");
}

#[test]
fn a_small_file_that_is_cut_off_is_asked_for_again_and_then_says_that_the_connection_was_lost() {
    let body = bytes_of(1000);
    let sum = sum_line(&body);
    let cut = Served::Lies { says: sum.len() + 50, body: sum };
    let server = release(vec![Served::Whole(body)], vec![cut]);
    let (outcome, left) = downloaded(&server, "modes-cut-sum");
    assert_eq!(outcome, Outcome::Failed(Failure::Net(now::trouble(Some(18), &Route::Direct))));
    assert!(left.is_empty(), "{left:?}");
    let gets = server.asked().iter().filter(|line| line.starts_with("GET") && line.ends_with(".sha256")).count();
    assert_eq!(gets, 3, "the request and two more tries");
    assert!(!file_was_asked(&server), "the file is not asked for when its sum did not come");
}
