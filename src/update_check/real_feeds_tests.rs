//! The feeds that were read on real pages and programs on 2026-11-21 (Droid's page, Hermes Agent's repository and dsh's npm package; then Devin's and Antigravity's
//! manifests): each is asked as its kind asks, is given the body that was seen, and says what the version that runs is compared with. The programs and `curl` are
//! stand-ins of the test's own (`agents_tests.rs`): no real agent, no real network.

#[cfg(unix)]
use super::agents::*;
#[cfg(unix)]
use super::agents_tests::{agent, bin, curl, folder, runs, says};
#[cfg(unix)]
use super::latest_url;
#[cfg(unix)]
use crate::vendors::VendorId;
#[cfg(unix)]
use std::path::Path;

#[cfg(unix)]
const NOW: u64 = 1_800_000_000;

/// The page of Droid's newest build (SEEN, 2026-11-21: 200, a body that is only `1.17.1`).
#[cfg(unix)]
const DROID_PAGE: &str = "https://downloads.factory.ai/factory-cli/LATEST";
/// The repository that Hermes Agent is released from (SEEN: `releases/latest` answered 302 to `.../releases/tag/v0.23.3`).
#[cfg(unix)]
const HERMES_REPO: &str = "NousResearch/hermes-agent";
/// The registry's `latest` of dsh (SEEN: `0.2.2-rc.5`). The body is a fixture in the shape of the registry's answer: only its `version` is read.
#[cfg(unix)]
const DSH_LATEST: &str = "https://registry.npmjs.org/@deepseek-ai/dsh/latest";
#[cfg(unix)]
const DSH_BODY: &str = r#"{"name":"@deepseek-ai/dsh","version":"0.2.2-rc.5","license":"MIT","bin":{"dsh":"bin/dsh.js"},"dependencies":{"commander":"^12.0.0"}}"#;

#[cfg(unix)]
fn found(key: &str, installed: &str, newest: &str) -> AgentLook {
    AgentLook { key: key.into(), installed: installed.into(), newest: newest.into() }
}

/// What GitHub says to a HEAD of `releases/latest`: a redirect to the page of the tag.
#[cfg(unix)]
fn tag_head(repo: &str, tag: &str) -> String {
    format!("HTTP/2 302 \r\nserver: GitHub.com\r\nlocation: https://github.com/{repo}/releases/tag/{tag}\r\ncontent-length: 0\r\n\r\n")
}

/// The address of each request that the stand-in `curl` was made, in order: the last word before each `--end`.
#[cfg(unix)]
fn asked(dir: &Path) -> Vec<String> {
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap_or_default();
    let words: Vec<&str> = calls.lines().collect();
    words.iter().enumerate().filter(|(_, word)| **word == "--end").filter_map(|(at, _)| at.checked_sub(1).map(|before| words[before].to_string())).collect()
}

#[cfg(unix)]
#[test]
fn droid_hermes_and_dsh_have_their_newest_read_from_the_bodies_that_were_seen_and_each_newer_one_is_a_row_with_its_line() {
    let dir = folder("real-three");
    let program = curl(&dir);
    // The lines that the programs print for `--version` are the ones that were seen (Hermes Agent prints its install folder on a second line, which the read never reaches).
    agent(&dir, "droid", "1.17.0");
    agent(&dir, "hermes", "Hermes Agent v0.23.2 (2026.9.24) \u{b7} upstream 27ea115f");
    agent(&dir, "dsh", "0.1.5-rc.2");
    says(&dir, DROID_PAGE, "1.17.1");
    says(&dir, &latest_url(HERMES_REPO), &tag_head(HERMES_REPO, "v0.23.3"));
    says(&dir, DSH_LATEST, DSH_BODY);
    let record = run(program.as_os_str(), &bin(&dir), &dir.join("update.json"), NOW);
    // The Agents page has dsh among the nine it named first, and Droid and Hermes Agent after them in the order of the cards.
    assert_eq!(record.agents, [found("dsh", "0.1.5-rc.2", "0.2.2-rc.5"), found("droid", "1.17.0", "1.17.1"), found("hermes", "0.23.2", "0.23.3")]);
    assert_eq!(asked(&dir), [DSH_LATEST.to_string(), DROID_PAGE.to_string(), latest_url(HERMES_REPO)], "one request each, to the place that the card names");
    assert_eq!(runs(&dir), 3);
    // Each is a row of the notice and of the Agents page; the row of a card that has a line has its button, and dsh's has none.
    let rows = newer(&record);
    let rows: Vec<(VendorId, &str, &str, Option<&str>)> =
        rows.iter().map(|row| (row.vendor, row.installed.as_str(), row.newest.as_str(), row.vendor.spec().update_line)).collect();
    assert_eq!(
        rows,
        [
            (VendorId::Dsh, "0.1.5-rc.2", "0.2.2-rc.5", None),
            (VendorId::Droid, "1.17.0", "1.17.1", Some("droid update")),
            (VendorId::Hermes, "0.23.2", "0.23.3", Some("hermes update")),
        ]
    );
}

#[cfg(unix)]
#[test]
fn a_body_of_another_shape_from_any_of_the_three_places_is_no_version_and_no_guess() {
    let dir = folder("real-three-wrong");
    let program = curl(&dir);
    let page = |body: &str| {
        says(&dir, DROID_PAGE, body);
        ask_feed(program.as_os_str(), VendorId::Droid.spec().update_feed)
    };
    assert_eq!(page("1.17.1\n").as_deref(), Some("1.17.1"), "the newline of a page is not part of the version");
    for body in ["", "<html><body>Not Found</body></html>", "latest", "1.17.1 and more", r#"{"version":"1.17.1"}"#] {
        assert_eq!(page(body), None, "{body:?}");
    }
    // A release whose tag names no version, a repository that has no release and an answer that is not a redirect.
    let github = |head: &str| {
        says(&dir, &latest_url(HERMES_REPO), head);
        ask_feed(program.as_os_str(), VendorId::Hermes.spec().update_feed)
    };
    assert_eq!(github(&tag_head(HERMES_REPO, "v0.23.3")).as_deref(), Some("0.23.3"));
    for head in [tag_head(HERMES_REPO, "nightly"), "HTTP/2 302 \r\nlocation: https://github.com/NousResearch/hermes-agent/releases\r\n\r\n".to_string(), "HTTP/2 404 \r\n\r\n".to_string()] {
        assert_eq!(github(&head), None, "{head:?}");
    }
    // The registry's answer that is not a manifest, or that names no version a person could compare.
    let npm = |body: &str| {
        says(&dir, DSH_LATEST, body);
        ask_feed(program.as_os_str(), VendorId::Dsh.spec().update_feed)
    };
    assert_eq!(npm(DSH_BODY).as_deref(), Some("0.2.2-rc.5"), "a release candidate is a version as it stands");
    for body in ["", "{}", "not json", r#"{"version":5}"#, r#"{"version":"latest"}"#, r#"{"name":"@deepseek-ai/dsh"}"#, "<html>"] {
        assert_eq!(npm(body), None, "{body:?}");
    }
}
