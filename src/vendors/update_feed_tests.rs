//! The feed of every card (`update_feed.rs`, the slice that the update notices read): the table as it is, the shape of each kind of feed, and
//! the one rule that an agent cannot be added to the list without saying where its newest version is told, even if the word is `None`.
//! Pure: nothing here asks a network or starts a program (the check's side is `update_check/agents_tests.rs`).

use super::update_feed::Feed;
use super::*;

/// The whole table, in the order of the cards: where each agent's newest version is told, and the line that updates it. A fact about one
/// more agent is a line in its card and a row here, over the line.
#[test]
fn every_card_says_where_its_newest_version_is_told_and_what_line_updates_it() {
    let table: Vec<(&str, Feed, Option<&str>)> =
        VendorId::ALL.iter().map(|vendor| (vendor.spec().key, vendor.spec().update_feed, vendor.spec().update_line)).collect();
    assert_eq!(
        table,
        [
            ("claude", Feed::Text("https://downloads.claude.ai/claude-code-releases/latest"), Some("claude update")),
            ("codex", Feed::GithubTag("openai/codex"), Some("codex update")),
            ("omp", Feed::Npm("@oh-my-pi/pi-coding-agent"), Some("omp update")),
            ("pi", Feed::Npm("@earendil-works/pi-coding-agent"), Some("pi update --self")),
            // build285: the newest build is written into the address of the install script, which is read, never run; the row has the button.
            ("cursor", Feed::Script { url: "https://cursor.com/install", marker: "https://downloads.cursor.com/lab/" }, Some("cursor-agent update")),
            // The 2 line is released on GitHub and not under the npm name `opencode-ai`, whose `latest` stays on the 1 line: the feed is the repository's latest release.
            ("opencode", Feed::GithubTag("anomalyco/opencode"), Some("opencode upgrade")),
            // A feed and no verified line: its row is told and has no button.
            ("gemini", Feed::Npm("@google/gemini-cli"), None),
            // Mended to a deliberate change (2026-11-19): Grok's package is the one the ACP registry runs, and its CLI reference lists `grok update`; nothing was run.
            ("grok", Feed::Npm("@xai-official/grok"), Some("grok update")),
            // Mended to the new fact (the real look of 2026-11-21): dsh is the npm package `@deepseek-ai/dsh`, whose `latest` was `0.2.2-rc.5`; its `--help` names no command that updates it,
            // so it has a feed and no line, as Gemini CLI has: its row is told and has no button.
            ("dsh", Feed::Npm("@deepseek-ai/dsh"), None),
            // Mended to the new fact (the real look of 2026-11-21): a page whose body is the version (`1.17.1`), and `droid update` from its own `--help`; nothing was run.
            ("droid", Feed::Text("https://downloads.factory.ai/factory-cli/LATEST"), Some("droid update")),
            // Mended to the new fact (the real look of 2026-11-21): the latest release of its repository (a redirect to `.../tag/v0.23.3`), and `hermes update` from its own `--help`; nothing was run.
            ("hermes", Feed::GithubTag("NousResearch/hermes-agent"), Some("hermes update")),
            // Antigravity, the twelfth card: the pages that are kept name no place where its newest version is told and no line that updates it (one of them points to a page
            // on updating that is not kept), so no feed and no line, as for Grok and dsh.
            ("antigravity", Feed::None, None),
            // A line and no feed: its page says `devin update` checks for updates and installs them, and no page says where its newest version is told, so none is ever told and the line has no row to stand under yet.
            ("devin", Feed::None, Some("devin update")),
        ]
    );
}

/// The line is TYPED into a new tab and never run: it is one line of plain words that starts with the agent's own program, and has nothing
/// in it that a shell would take for more than words (no Return, no `;`, no pipe, no quote, no substitution, no redirect).
#[test]
fn an_update_line_is_one_line_of_plain_words_that_starts_with_the_agents_own_program() {
    for vendor in VendorId::ALL {
        let spec = vendor.spec();
        let Some(line) = spec.update_line else { continue };
        assert_eq!(line.split(' ').next(), Some(spec.tui_binary), "{}: the line runs the agent's own program: {line}", spec.key);
        assert!(line.len() <= 40 && !line.starts_with(' ') && !line.ends_with(' ') && !line.contains("  "), "{}: {line:?}", spec.key);
        assert!(
            line.chars().all(|sign| sign.is_ascii_alphanumeric() || matches!(sign, ' ' | '-' | '_' | '.')),
            "{}: only words and dashes, nothing that a shell would act on: {line:?}",
            spec.key
        );
    }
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
            Feed::Script { url, marker } => {
                assert!(url.starts_with("https://") && !url.contains(char::is_whitespace) && !url.contains(['\'', '"', '?', '#']), "{key}: {url}");
                assert_eq!(feed.body_url().as_deref(), Some(url), "{key}: the script is asked as it is");
                // The marker is looked for in a line of the page, as text, and is what stands in front of the version: it ends where the version begins.
                assert!(marker.starts_with("https://") && marker.ends_with('/') && !marker.contains(char::is_whitespace), "{key}: {marker}");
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
    assert_eq!(Feed::Script { url: "https://example.org/install", marker: "https://example.org/lab/" }.place(), "the agent's install page");
    assert_eq!(Feed::None.place(), "nowhere");
    // No agent that is not told has a place to ask, and every one that is told has one.
    for vendor in VendorId::ALL {
        let feed = vendor.spec().update_feed;
        assert_eq!(feed.is_told(), feed != Feed::None, "{}", vendor.spec().key);
    }
}
