//! The second channel's reader (`feed.rs`, `build135_updates_download` t5): what a feed of releases says, on literal feeds, and what a hostile one cannot make it
//! say. What runs `curl` is tried on a stand-in program of the test's own; no test reaches a network.

use super::feed::{self, MOST_ENTRIES, read_feed};
use super::feed::MOST_FEED_BYTES;
use super::*;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(windows)]
use crate::testkit::stage_windows;

const REPO: &str = "cursio-dev/cursio";

fn entry(tag: &str) -> String {
    format!(
        "  <entry>\n    <id>tag:github.com,2008:Repository/1/{tag}</id>\n    <updated>2026-11-04T10:00:00Z</updated>\n    \
         <link rel=\"alternate\" type=\"text/html\" href=\"https://github.com/{REPO}/releases/tag/{tag}\"/>\n    <title>{tag}</title>\n    \
         <content type=\"html\">&lt;p&gt;notes&lt;/p&gt;</content>\n    <author><name>zuevrs</name></author>\n  </entry>\n"
    )
}

fn feed_of(entries: &[String]) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:lang=\"en-US\">\n  <id>tag:github.com,2008:https://github.com/{REPO}/releases</id>\n  \
         <link type=\"text/html\" rel=\"alternate\" href=\"https://github.com/{REPO}/releases\"/>\n  <title>Release notes from cursio</title>\n{}</feed>\n",
        entries.concat()
    )
}

fn newest(feed: &str) -> Answer {
    read_feed(feed, REPO)
}

#[test]
fn the_newest_tag_that_is_a_version_is_the_answer_whatever_marks_the_releases() {
    let feed = feed_of(&[entry("v0.1.0-alpha.4"), entry("v0.1.0-alpha.3"), entry("v0.1.0-alpha.2")]);
    assert_eq!(newest(&feed), Answer::Newest("0.1.0-alpha.4".to_string()), "the first entry is the newest in a feed in order");
    // A feed whose newest entry is not the highest version (a fix to an older line): the highest version is the answer, as `latest` would not say it.
    let fixed = feed_of(&[entry("v0.1.1"), entry("v0.2.0-beta.1"), entry("v0.1.0")]);
    assert_eq!(newest(&fixed), Answer::Newest("0.2.0-beta.1".to_string()));
    // A release without its pre-release part is newer than the same version with it.
    assert_eq!(newest(&feed_of(&[entry("v0.2.0-rc.1"), entry("v0.2.0")])), Answer::Newest("0.2.0".to_string()));
}

#[test]
fn a_feed_with_no_entry_says_there_is_no_release_and_a_page_that_is_no_feed_says_nothing() {
    assert_eq!(newest(&feed_of(&[])), Answer::NoRelease);
    for not_a_feed in ["", "<html><body>Not Found</body></html>", "HTTP/2 302", "\u{0}\u{1}\u{2}", "<entry>"] {
        assert_eq!(newest(not_a_feed), Answer::Nothing, "{not_a_feed:?}");
    }
    // An entry is read where it stands, whatever is around it: a link that is whole is a link.
    let bare = "<entry><link href=\"https://github.com/cursio-dev/cursio/releases/tag/v1.0.0\"/>";
    assert_eq!(newest(bare), Answer::Newest("1.0.0".to_string()));
    assert_eq!(newest(""), Answer::Nothing);
    assert_eq!(newest("<html><body>Not Found</body></html>"), Answer::Nothing, "a page that is no feed says nothing, not that there is no release");
}

#[test]
fn a_tag_that_is_not_a_version_is_passed_over() {
    let feed = feed_of(&[entry("nightly"), entry("latest"), entry("v1..2"), entry("preview-build"), entry("v0.1.0-alpha.3")]);
    assert_eq!(newest(&feed), Answer::Newest("0.1.0-alpha.3".to_string()));
    assert_eq!(newest(&feed_of(&[entry("nightly"), entry("edge")])), Answer::Nothing, "entries and none a version: nothing that can be read");
}

#[test]
fn only_the_link_of_this_repository_is_read_never_the_title_or_the_notes() {
    let hostile_title = "  <entry>\n    <link rel=\"alternate\" href=\"https://github.com/cursio-dev/cursio/releases/tag/v0.1.0-alpha.4\"/>\n    \
        <title>v9.9.9<script>alert(1)</script></title>\n    <content type=\"html\">v8.8.8 releases/tag/v7.7.7</content>\n  </entry>\n";
    assert_eq!(newest(&feed_of(&[hostile_title.to_string()])), Answer::Newest("0.1.0-alpha.4".to_string()), "the title and the notes name versions that are not read");
    // Links of another repository, another host, a longer path, another scheme.
    for link in [
        "https://github.com/other/other/releases/tag/v9.9.9",
        "https://github.com/cursio-dev/cursio-evil/releases/tag/v9.9.9",
        "https://github.com.example.org/cursio-dev/cursio/releases/tag/v9.9.9",
        "https://example.org/cursio-dev/cursio/releases/tag/v9.9.9",
        "http://github.com/cursio-dev/cursio/releases/tag/v9.9.9",
        "https://github.com/cursio-dev/cursio/releases/tag/v9.9.9/extra",
        "https://github.com/cursio-dev/cursio/releases/tag/",
        "https://github.com/cursio-dev/cursio/releases/download/v9.9.9/x.dmg",
        "/cursio-dev/cursio/releases/tag/v9.9.9",
    ] {
        let feed = feed_of(&[format!("  <entry>\n    <link rel=\"alternate\" href=\"{link}\"/>\n  </entry>\n")]);
        assert_eq!(newest(&feed), Answer::Nothing, "{link}");
    }
    // The repository's name is compared as GitHub does: without the case.
    let cased = feed_of(&[entry("v0.1.0-alpha.4").replace(REPO, "Cursio-Dev/Cursio")]);
    assert_eq!(newest(&cased), Answer::Newest("0.1.0-alpha.4".to_string()));
    // A query or a fragment after the tag is not part of it.
    let query = feed_of(&[entry("v0.1.0-alpha.4").replace("alpha.4\"/>", "alpha.4?x=1#y\"/>")]);
    assert_eq!(newest(&query), Answer::Newest("0.1.0-alpha.4".to_string()));
}

#[test]
fn a_thousand_entries_are_not_all_read_and_a_huge_link_is_none() {
    let many: Vec<String> = (0..1000).map(|number| entry(&format!("v0.1.0-alpha.{number}"))).collect();
    // Only the first entries count: the newest come first, so the 31st and the ones after it could not change the answer of a feed in order. The first one is `alpha.0`
    // here, so the answer is the highest of the first MOST_ENTRIES, and not of the thousand.
    assert_eq!(newest(&feed_of(&many)), Answer::Newest(format!("0.1.0-alpha.{}", MOST_ENTRIES - 1)));
    let long = format!("v{}", "9".repeat(2000));
    assert_eq!(newest(&feed_of(&[entry(&long)])), Answer::Nothing, "a link of thousands of characters is none");
    let deep = feed_of(&[format!("  <entry>\n    <link href=\"https://github.com/{REPO}/releases/tag/v1.0.0\"/>\n  </entry>\n")]);
    assert_eq!(newest(&deep), Answer::Newest("1.0.0".to_string()));
}

#[test]
fn an_element_that_only_begins_like_an_entry_is_not_one() {
    let feed = "<feed><entryfoo><link href=\"https://github.com/cursio-dev/cursio/releases/tag/v5.0.0\"/></entryfoo></feed>";
    assert_eq!(newest(feed), Answer::NoRelease, "no entry: the repository has no release yet");
}

#[test]
fn the_question_is_one_request_for_one_page_with_the_checks_own_words() {
    assert_eq!(feed::feed_url(REPO), "https://github.com/cursio-dev/cursio/releases.atom");
    // MENDED to the new fact: the feed is asked in the words that every request of the updater is made of (`transport::words`, pinned in `transport_tests`): a page, https only for the address and for
    // a redirect, none followed, fifteen seconds to connect and forty-five in all (it had ten).
    let url = feed::feed_url(REPO);
    let request = transport::Request::new(&url, transport::Ask::Page, transport::FEED);
    let words: Vec<String> = transport::words(&request, false).iter().map(|word| word.to_string_lossy().into_owned()).collect();
    assert_eq!(
        words,
        ["-q", "--silent", "--fail", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "0", "--connect-timeout", "15", "--max-time", "45", "--user-agent", "Cursio", "--"]
    );
    assert!(!words.iter().any(|word| word.contains("cookie") || word.contains("--header") || word.starts_with("-L") || word.contains("location")), "no cookie, no header, no redirect");
}

/// A `curl` of the test's own that writes down how it was asked and writes `body` (what a feed is), or ends in this code.
#[cfg(unix)]
fn curl(dir: &Path, body: &str, exit: i32) -> PathBuf {
    std::fs::write(dir.join("body"), body).unwrap();
    let here = dir.display();
    stage::executable(&dir.join("curl"), format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{here}/calls'\ncat '{here}/body'\nexit {exit}\n"))
}

/// The same `curl` on Windows: a program of the test's own, built once by the compiler that builds the tests, for a batch file is given each word in quotes and this one writes
/// the words as they were given, a line for each start.
#[cfg(windows)]
fn curl(dir: &Path, body: &str, exit: i32) -> PathBuf {
    std::fs::write(dir.join("body"), body).unwrap();
    std::fs::write(dir.join("exit"), exit.to_string()).unwrap();
    stage_windows::built(dir, "curl.exe", "update-feed-curl", CURL_SOURCE).expect("a compiler to build the stand-in with")
}

/// What `curl` is built from on Windows: it writes the words it was given on a line of `calls`, says what `body` beside it holds and ends with what `exit` holds.
#[cfg(windows)]
const CURL_SOURCE: &str = r#"
use std::io::Write as _;

fn main() {
    let here = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut calls = std::fs::OpenOptions::new().create(true).append(true).open(here.join("calls")).unwrap();
    writeln!(calls, "{}", args.join(" ")).unwrap();
    drop(calls);
    let body = std::fs::read(here.join("body")).unwrap_or_default();
    std::io::stdout().write_all(&body).unwrap();
    let code = std::fs::read_to_string(here.join("exit")).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0);
    std::process::exit(code);
}
"#;

fn world(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("update-feed-{name}"));
    assert!(!dir.to_string_lossy().contains('\''));
    dir
}

#[test]
fn the_program_is_asked_once_and_what_it_writes_is_read() {
    let dir = world("ask");
    let program = curl(&dir, &feed_of(&[entry("v0.1.0-alpha.4"), entry("v0.1.0-alpha.3")]), 0);
    let (answer, why) = feed::ask_why(program.as_os_str(), REPO);
    assert_eq!((answer, why), (Answer::Newest("0.1.0-alpha.4".to_string()), None));
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
    assert_eq!(calls.lines().count(), 1, "one request");
    assert_eq!(
        calls.trim(),
        "-q --silent --fail --proto =https --proto-redir =https --max-redirs 0 --connect-timeout 15 --max-time 45 --user-agent Cursio -- https://github.com/cursio-dev/cursio/releases.atom",
        "MENDED to the new fact: the words of every request of the updater"
    );
    assert!(!calls.contains(env!("CARGO_PKG_VERSION")), "no version of ours is in it");
}

#[test]
fn a_program_that_ends_in_an_error_or_is_not_there_or_writes_a_flood_says_why() {
    let dir = world("trouble");
    let program = curl(&dir, "", 22);
    let (answer, why) = feed::ask_why(program.as_os_str(), REPO);
    assert_eq!(answer, Answer::Nothing);
    assert!(why.is_some_and(|words| !words.is_empty() && !words.contains("os error")));
    let (answer, why) = feed::ask_why(dir.join("no-such-curl").as_os_str(), REPO);
    assert_eq!(answer, Answer::Nothing);
    assert!(why.is_some_and(|words| !words.contains("os error")));
    // More than the cap: cut, and the entries that were whole are read.
    let mut flood = feed_of(&[entry("v0.1.0-alpha.4")]);
    flood.push_str(&"x".repeat(MOST_FEED_BYTES as usize + 10));
    let program = curl(&dir, &flood, 0);
    let (answer, _) = feed::ask_why(program.as_os_str(), REPO);
    assert_eq!(answer, Answer::Newest("0.1.0-alpha.4".to_string()), "the head and the first entries are all that is read");
}

#[test]
fn the_look_asks_the_channel_the_config_names() {
    let dir = world("channel");
    let program = curl(&dir, &feed_of(&[entry("v0.1.0-alpha.4")]), 0);
    let (answer, _) = crate::update_check::ask_on(crate::config::UpdateChannel::Preview, program.as_os_str(), REPO);
    assert_eq!(answer, Answer::Newest("0.1.0-alpha.4".to_string()));
    assert!(std::fs::read_to_string(dir.join("calls")).unwrap().contains("releases.atom"));
    // The stable channel asks for the head of the latest release, as it always did: this stand-in writes no head, so it says nothing.
    let (answer, _) = crate::update_check::ask_on(crate::config::UpdateChannel::Stable, program.as_os_str(), REPO);
    assert_eq!(answer, Answer::Nothing);
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
    assert!(calls.lines().last().unwrap().contains("--head") && calls.contains("releases/latest"), "{calls}");
}
