//! The feed of every card (`update_feed.rs`, the slice that the update notices read): the table as it is, the shape of each kind of feed, and
//! the one rule that an agent cannot be added to the list without saying where its newest version is told, even if the word is `None`.
//! Pure: nothing here asks a network or starts a program (the check's side is `update_check/agents_tests.rs`).

use super::update_feed::Feed;
use super::*;

/// The whole table, in the order of the cards. A fact about one more agent is a line in its card and a row here, over the line.
#[test]
fn every_card_says_where_its_newest_version_is_told() {
    let table: Vec<(&str, Feed)> = VendorId::ALL.iter().map(|vendor| (vendor.spec().key, vendor.spec().update_feed)).collect();
    assert_eq!(
        table,
        [
            ("claude", Feed::Text("https://downloads.claude.ai/claude-code-releases/latest")),
            ("codex", Feed::GithubTag("openai/codex")),
            ("omp", Feed::Npm("@oh-my-pi/pi-coding-agent")),
            ("pi", Feed::Npm("@earendil-works/pi-coding-agent")),
            ("cursor", Feed::None),
            ("opencode", Feed::Npm("opencode-ai")),
            ("gemini", Feed::Npm("@google/gemini-cli")),
            ("grok", Feed::None),
            ("dsh", Feed::None),
        ]
    );
}

#[test]
fn a_feed_of_each_kind_is_an_address_or_a_name_that_the_check_can_ask_for() {
    for vendor in VendorId::ALL {
        let (key, feed) = (vendor.spec().key, vendor.spec().update_feed);
        match feed {
            Feed::None => assert!(!feed.is_told() && feed.body_url().is_none(), "{key}: no feed has no address"),
            Feed::Text(url) => {
                assert!(url.starts_with("https://") && !url.contains(char::is_whitespace) && !url.contains(['\'', '"', '?', '#']), "{key}: {url}");
                assert_eq!(feed.body_url().as_deref(), Some(url), "{key}: the page is asked as it is");
            }
            Feed::GithubTag(repo) => {
                assert!(crate::update_check::valid_repo(repo), "{key}: {repo} is OWNER/NAME");
                assert_eq!(feed.body_url(), None, "{key}: the repository is read by its redirect and not by a body");
            }
            Feed::Npm(package) => {
                // `name` or `@scope/name`, in the lower case and the few signs that npm allows in a name.
                let name = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_' | b'.'));
                let shaped = match package.strip_prefix('@') {
                    Some(scoped) => scoped.split_once('/').is_some_and(|(scope, name_of)| name(scope) && name(name_of)),
                    None => name(package),
                };
                assert!(shaped, "{key}: {package} is a name of npm");
                assert_eq!(feed.body_url(), Some(format!("https://registry.npmjs.org/{package}/latest")), "{key}");
            }
        }
    }
}

#[test]
fn the_places_that_tell_are_named_in_words_the_notices_can_use() {
    assert_eq!(Feed::Npm("x").place(), "npm");
    assert_eq!(Feed::GithubTag("a/b").place(), "GitHub");
    assert_eq!(Feed::Text("https://example.org/latest").place(), "the agent's download page");
    assert_eq!(Feed::None.place(), "nowhere");
    // No agent that is not told has a place to ask, and every one that is told has one.
    for vendor in VendorId::ALL {
        let feed = vendor.spec().update_feed;
        assert_eq!(feed.is_told(), feed != Feed::None, "{}", vendor.spec().key);
    }
}
