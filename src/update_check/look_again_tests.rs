//! A look that got no answer is never the last word (`look_again_after`, `failed_lately`): how long the window waits before it looks again by itself, which record it looks again for, and the whole turn of
//! a network that is down at the first ask and up at the second, against a stand-in for GitHub that the real `curl` asks (`testkit::release_server`).

use super::{Answer, DAY, LOOK_AGAIN, Record, due, failed_lately, feed, learn, look_again_after};
use crate::testkit::release_server::{ReleaseServer, Served, system_curl};
use std::time::Duration;

const REPO: &str = "cursio-dev/cursio";

#[test]
fn the_pauses_before_a_new_look_grow_and_the_last_one_goes_on_for_ever() {
    let pauses: Vec<Duration> = (0..LOOK_AGAIN.len() + 3).map(look_again_after).collect();
    assert!(pauses.windows(2).all(|pair| pair[0] <= pair[1]), "never shorter than the one before: {pauses:?}");
    assert_eq!(pauses.last(), LOOK_AGAIN.last(), "the last one is kept for every look after it");
    assert!(pauses[0] < Duration::from_secs(60), "the first is within the minute, for a computer that woke before its network did");
    assert!(pauses.last().is_some_and(|last| *last <= Duration::from_secs(3600)), "and none is longer than an hour: a network that came back is found");
}

#[test]
fn an_ask_of_the_day_that_failed_with_no_answer_since_is_what_the_window_looks_again_for() {
    let now = 10 * DAY;
    let failed = |at: u64| Record { failed: vec![at], ..Record::default() };
    assert!(failed_lately(&failed(now - 10), now), "an ask that failed a moment ago, and no answer ever");
    assert!(failed_lately(&Record { answered: now - 2 * DAY, ..failed(now - 10) }, now), "an answer that is more than a day old is none");
    assert!(!failed_lately(&Record { answered: now - 100, ..failed(now - 10) }, now), "a day that has its answer needs no look");
    assert!(!failed_lately(&failed(now - 2 * DAY), now), "a failure of another day is no failure of this one");
    assert!(!failed_lately(&Record::default(), now), "no ask was made that failed: nothing to make good");
    // The two failed asks of a day close the starts of the app (`due`), and that is the very record that the window looks again for.
    let closed = Record { failed: vec![now - 100, now - 50], ..Record::default() };
    assert!(!due(&closed, now) && failed_lately(&closed, now));
}

#[test]
fn a_network_that_is_down_at_the_first_ask_and_up_at_the_second_gives_the_version_at_the_second() {
    // The first ask is the request and its two more tries, each met by a connection that ends; the second ask meets GitHub.
    let release = format!("/{REPO}/releases/tag/v9.9.9");
    let ways = vec![Served::Closes, Served::Closes, Served::Closes, Served::Redirect(release)];
    let server = ReleaseServer::serving_every_request(vec![(format!("/{REPO}/releases/latest"), ways)]);
    let (curl, origin) = (system_curl(), server.origin());

    let first = super::ask_why_from(curl.as_os_str(), REPO, &origin);
    assert_eq!(first.0, Answer::Nothing);
    assert!(first.1.is_some(), "a look with no answer says why");
    let after = learn(Record::default(), &first.0, 1_000, true);
    assert_eq!((after.answered, after.newest.as_str(), after.failed.as_slice()), (0, "", &[1_000][..]), "the failure is counted and no answer is kept");
    assert!(due(&after, 1_001) && failed_lately(&after, 1_001), "the next ask is due, and the window looks again for it");

    let second = super::ask_why_from(curl.as_os_str(), REPO, &origin);
    assert_eq!(second, (Answer::Newest("9.9.9".to_string()), None));
    let after = learn(after, &second.0, 1_100, true);
    assert_eq!((after.answered, after.newest.as_str(), after.failed.is_empty()), (1_100, "9.9.9", true), "an answer replaces the failure");
    assert!(!failed_lately(&after, 1_101));
    assert_eq!(server.asked().len(), 4, "three requests for the first ask, and one for the second");
}

#[test]
fn a_feed_that_is_down_at_the_first_ask_and_up_at_the_second_gives_the_version_at_the_second() {
    // The preview channel reads the feed of the releases, and its way back is the page's: the same record, the same turn, a `GET` that is counted.
    let page = format!(
        "<?xml version=\"1.0\"?><feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><id>tag:github.com,2008:Repository/1/v9.9.9</id><link type=\"text/html\" rel=\"alternate\" href=\"https://github.com/{REPO}/releases/tag/v9.9.9\"/><title>v9.9.9</title></entry></feed>"
    );
    let ways = vec![Served::Closes, Served::Closes, Served::Closes, Served::Whole(page.into_bytes())];
    let server = ReleaseServer::serving(vec![(format!("/{REPO}/releases.atom"), ways)]);
    let (curl, origin) = (system_curl(), server.origin());

    let first = feed::ask_why_from(curl.as_os_str(), REPO, &origin);
    assert_eq!(first.0, Answer::Nothing);
    assert!(first.1.is_some(), "a look with no answer says why");
    let after = learn(Record::default(), &first.0, 1_000, true);
    assert!(due(&after, 1_001) && failed_lately(&after, 1_001), "the window looks again for it");

    let second = feed::ask_why_from(curl.as_os_str(), REPO, &origin);
    assert_eq!(second, (Answer::Newest("9.9.9".to_string()), None));
    assert!(!failed_lately(&learn(after, &second.0, 1_100, true), 1_101), "an answer ends it");
    assert_eq!(server.asked().len(), 4, "three requests for the first ask, and one for the second");
}
