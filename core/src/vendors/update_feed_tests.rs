//! The feed of every card (`update_feed.rs`, the slice that the update notices read): the table as it is, the shape of each kind of feed, and
//! the one rule that an agent cannot be added to the list without saying where its newest version is told, even if the word is `None`.
//! Pure: nothing here asks a network or starts a program (the check's side is `update_check/agents_tests.rs`).

use super::update_feed::{platform_here, platform_word, Feed, PLATFORM_HOLE};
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
            // Mended to the new fact (2026-12-02): its help names no command that updates it, so its row has the button of the card's own npm way of getting it, which fetches the newest from the package that the feed reads.
            ("gemini", Feed::Npm("@google/gemini-cli"), Some("npm install -g @google/gemini-cli")),
            // Mended to a deliberate change (2026-11-19): Grok's package is the one the ACP registry runs, and its CLI reference lists `grok update`; nothing was run.
            ("grok", Feed::Npm("@xai-official/grok"), Some("grok update")),
            // Mended to the new fact (the real look of 2026-11-21): dsh is the npm package `@deepseek-ai/dsh`, whose `latest` was `0.2.2-rc.5`; its `--help` names no command that updates it,
            // so (mended again, 2026-12-02) its row has the button of the card's own npm way of getting it, as Gemini CLI's has.
            ("dsh", Feed::Npm("@deepseek-ai/dsh"), Some("npm install -g @deepseek-ai/dsh")),
            // Mended to the new fact (the real look of 2026-11-21): a page whose body is the version (`1.17.1`), and `droid update` from its own `--help`; nothing was run.
            ("droid", Feed::Text("https://downloads.factory.ai/factory-cli/LATEST"), Some("droid update")),
            // Mended to the new fact (the real look of 2026-11-21): the latest release of its repository (a redirect to `.../tag/v0.23.3`), and `hermes update` from its own `--help`; nothing was run.
            ("hermes", Feed::GithubTag("NousResearch/hermes-agent"), Some("hermes update")),
            // Mended to the new fact (the real look of 2026-11-21): one JSON file for each kind of computer, `manifests/{platform}.json` (`darwin_arm64`, `darwin_amd64` and `linux_amd64` each answered with
            // `"version": "1.5.14"`), and `agy update` ("Update CLI") from its own `--help`; nothing was run.
            (
                "antigravity",
                Feed::Manifest("https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests/{platform}.json"),
                Some("agy update"),
            ),
            // Mended to the new fact (the real look of 2026-11-21): one JSON file, `cli/current/manifest.json`, whose top-level `version` was `3000.14.30821`, and `devin update` ("Check for updates and
            // optionally install them") from its own `--help`; nothing was run. The row had a line and no feed, so it had no row to stand under.
            ("devin", Feed::Manifest("https://static.devin.ai/cli/current/manifest.json"), Some("devin update")),
        ]
    );
}

/// The line is one line of plain words that starts with the agent's own program, or is the card's own npm way of getting it for the package that the feed reads (an agent whose help names no
/// command that updates it: `npm install -g @scope/name`), and has nothing in it that a shell would take for more than words (no Return, no `;`, no pipe, no quote, no substitution, no redirect).
/// The `@` and the `/` of a package's scope are the only signs that the second kind may have beyond the first's.
#[test]
fn an_update_line_is_one_line_of_plain_words_that_starts_with_the_agents_own_program_or_is_its_npm_way() {
    for vendor in VendorId::ALL {
        let spec = vendor.spec();
        let Some(line) = spec.update_line else { continue };
        let npm_way = spec.install.iter().any(|way| way.label == "npm" && way.line == line);
        if npm_way {
            let Feed::Npm(package) = spec.update_feed else { panic!("{}: an npm line gets what the feed of npm reads: {line}", spec.key) };
            assert_eq!(line, format!("npm install -g {package}"), "{}: the line gets the package that the feed reads", spec.key);
        } else {
            assert_eq!(line.split(' ').next(), Some(spec.tui_binary), "{}: the line runs the agent's own program: {line}", spec.key);
        }
        assert!(line.len() <= 40 && !line.starts_with(' ') && !line.ends_with(' ') && !line.contains("  "), "{}: {line:?}", spec.key);
        assert!(
            line.chars().all(|sign| sign.is_ascii_alphanumeric() || matches!(sign, ' ' | '-' | '_' | '.') || (npm_way && matches!(sign, '@' | '/'))),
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
            Feed::Manifest(url) => {
                assert!(url.starts_with("https://") && !url.contains(char::is_whitespace) && !url.contains(['\'', '"', '?', '#']), "{key}: {url}");
                if url.contains(PLATFORM_HOLE) {
                    // One file for each kind of computer: every word that a computer can have makes an address as plain as any other, and a computer with no word has none.
                    assert_eq!(url.matches(PLATFORM_HOLE).count(), 1, "{key}: one word of the platform");
                    for word in ["darwin_arm64", "darwin_amd64", "linux_amd64", "linux_amd64_musl"] {
                        let made = feed.body_url_on(Some(word)).unwrap_or_else(|| panic!("{key}: no address for {word}"));
                        assert!(made.starts_with("https://") && !made.contains(['{', '}', ' ']) && made.contains(word), "{key}: {made}");
                    }
                    assert_eq!(feed.body_url_on(None), None, "{key}: no word, no address");
                } else {
                    assert_eq!(feed.body_url_on(None).as_deref(), Some(url), "{key}: the file is asked as it is, whatever the computer");
                }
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
    // The words of the kind that was added with Devin and Antigravity are the window's own and are not pinned: only that it has some.
    assert!(!Feed::Manifest("https://example.org/manifest.json").place().is_empty());
    assert_eq!(Feed::Script { url: "https://example.org/install", marker: "https://example.org/lab/" }.place(), "the agent's install page");
    assert_eq!(Feed::None.place(), "nowhere");
    // No agent that is not told has a place to ask, and every one that is told has one.
    for vendor in VendorId::ALL {
        let feed = vendor.spec().update_feed;
        assert_eq!(feed.is_told(), feed != Feed::None, "{}", vendor.spec().key);
    }
}

/// The word that stands for a computer in the address of a manifest that has one file for each kind: the three that were seen to answer with a version (SEEN, 2026-11-21) and the form that the
/// agent's installer builds for musl, and no word for any other computer, which is then never asked and never guessed at.
#[test]
fn the_word_that_stands_for_a_computer_is_the_installers_and_a_computer_that_it_has_none_for_has_none() {
    assert_eq!(platform_word("macos", "aarch64", false), Some("darwin_arm64"));
    assert_eq!(platform_word("macos", "x86_64", false), Some("darwin_amd64"));
    assert_eq!(platform_word("linux", "x86_64", false), Some("linux_amd64"));
    assert_eq!(platform_word("linux", "x86_64", true), Some("linux_amd64_musl"));
    // The C library names a kind of Linux only: a Mac is the same with or without it.
    assert_eq!(platform_word("macos", "aarch64", true), Some("darwin_arm64"));
    // Any other computer has no word, and none is made from the pattern of the four.
    for (os, arch, musl) in [
        ("windows", "x86_64", false),
        ("windows", "aarch64", false),
        ("linux", "aarch64", false),
        ("linux", "aarch64", true),
        ("linux", "x86", false),
        ("freebsd", "x86_64", false),
        ("android", "aarch64", false),
        ("ios", "aarch64", false),
        ("macos", "arm64", false),
        ("macos", "", false),
        ("MacOS", "aarch64", false),
        ("", "", false),
    ] {
        assert_eq!(platform_word(os, arch, musl), None, "{os} {arch} {musl}");
    }
    // The computers that Cursio is built for and tested on say the word of their own.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    assert_eq!(platform_here(), Some("darwin_arm64"));
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    assert_eq!(platform_here(), Some("darwin_amd64"));
    #[cfg(all(target_os = "linux", target_arch = "x86_64", not(target_env = "musl")))]
    assert_eq!(platform_here(), Some("linux_amd64"));
    #[cfg(target_os = "windows")]
    assert_eq!(platform_here(), None);
}

#[test]
fn a_manifest_with_the_platform_in_its_address_is_asked_where_the_platform_has_a_word_and_nowhere_else() {
    let feed = Feed::Manifest("https://example.org/manifests/{platform}.json");
    assert_eq!(feed.body_url_on(Some("darwin_arm64")).as_deref(), Some("https://example.org/manifests/darwin_arm64.json"));
    assert_eq!(feed.body_url_on(None), None, "no word, no address, and no guess");
    assert!(feed.is_told() && feed.is_asked_on(Some("linux_amd64")) && !feed.is_asked_on(None), "told on every computer, asked on the ones that have a word");
    // A word that is not a plain one is never put into an address.
    for hostile in ["", "../x", "darwin arm64", "a/b", "DARWIN", "x?y", "x#y", "\u{e9}", "a{platform}"] {
        assert_eq!(feed.body_url_on(Some(hostile)), None, "{hostile:?}");
        assert!(!feed.is_asked_on(Some(hostile)), "{hostile:?}");
    }
    // A manifest with no word in its address is one address for every computer.
    let plain = Feed::Manifest("https://example.org/manifest.json");
    assert_eq!(plain.body_url_on(None).as_deref(), Some("https://example.org/manifest.json"));
    assert_eq!(plain.body_url_on(Some("darwin_arm64")), plain.body_url_on(None));
    assert!(plain.is_asked_on(None) && plain.is_asked_on(Some("linux_amd64")));
    // The other kinds are asked on every computer, and a card with no feed on none.
    for other in [Feed::Text("https://example.org/latest"), Feed::GithubTag("a/b"), Feed::Npm("x"), Feed::Script { url: "https://example.org/install", marker: "https://example.org/lab/" }] {
        assert!(other.is_asked_on(None) && other.is_asked_on(Some("linux_amd64")), "{other:?}");
    }
    assert!(!Feed::None.is_asked_on(None) && !Feed::None.is_asked_on(Some("darwin_arm64")));
    // Antigravity's card is the one that has a word in its address, and Devin's has none.
    let agy = VendorId::Antigravity.spec().update_feed;
    for word in ["darwin_arm64", "darwin_amd64", "linux_amd64", "linux_amd64_musl"] {
        let made = agy.body_url_on(Some(word)).unwrap();
        assert_eq!(made, format!("https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests/{word}.json"));
    }
    assert_eq!(agy.body_url_on(None), None);
    assert_eq!(VendorId::Devin.spec().update_feed.body_url_on(None).as_deref(), Some("https://static.devin.ai/cli/current/manifest.json"));
    // This computer is asked about Antigravity exactly when it has a word.
    assert_eq!(agy.is_asked_here(), platform_here().is_some());
}

/// A card's own way across to a newer MAJOR line (`update_major`) belongs to the one agent that has it, OpenCode, whose `upgrade` stays inside the line that runs: it is a plain line of the
/// agent's own program, the update line with a flag, that the window types for the person and never runs, and the agent's own words for what it does come with it.
#[test]
fn the_way_across_to_a_new_major_line_is_opencodes_alone_and_is_a_plain_line_of_its_own_program_that_is_not_the_update_line() {
    let with: Vec<&str> = VendorId::ALL.iter().filter(|vendor| vendor.spec().update_major.is_some()).map(|vendor| vendor.spec().key).collect();
    assert_eq!(with, ["opencode"], "a way across is a fact of one card, and a card that gets one gets its row here");
    let spec = VendorId::OpenCode.spec();
    let major = spec.update_major.expect("OpenCode's card has it");
    let update = spec.update_line.expect("OpenCode's card has a line that updates it");
    assert_eq!(major.line.split(' ').next(), Some(spec.tui_binary), "the line runs the agent's own program: {}", major.line);
    assert!(major.line.starts_with(update) && major.line != update, "it is the update line with a flag, which is not the line that runs in place: {}", major.line);
    assert!(
        major.line.len() <= 40 && major.line.chars().all(|sign| sign.is_ascii_alphanumeric() || matches!(sign, ' ' | '-' | '_' | '.')),
        "only words and dashes, nothing that a shell would act on: {:?}",
        major.line
    );
    assert!(!major.words.is_empty() && major.words.len() <= 80 && !major.words.ends_with('.'), "the agent's words end the row's sentence: {:?}", major.words);
}
