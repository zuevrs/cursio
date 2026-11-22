//! The feeds that were read on real pages and programs on 2026-11-21 (Droid's page, Hermes Agent's repository and dsh's npm package; then Devin's and Antigravity's
//! manifests): each is asked as its kind asks, is given the body that was seen, and says what the version that runs is compared with. The programs and `curl` are
//! stand-ins of the test's own (`agents_tests.rs`): no real agent, no real network.

#[cfg(unix)]
use super::agents::*;
#[cfg(unix)]
use super::agents_tests::{agent, bin, curl, folder, runs, says};
#[cfg(unix)]
use super::{latest_url, Record, DAY};
#[cfg(unix)]
use crate::vendors::update_feed::{platform_here, platform_word, Feed};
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
pub(crate) const DSH_BODY: &str = r#"{"name":"@deepseek-ai/dsh","version":"0.2.2-rc.5","license":"MIT","bin":{"dsh":"bin/dsh.js"},"dependencies":{"commander":"^12.0.0"}}"#;

#[cfg(unix)]
fn found(key: &str, installed: &str, newest: &str) -> AgentLook {
    AgentLook { key: key.into(), installed: installed.into(), newest: newest.into() }
}

/// Devin's file (SEEN, 2026-11-21: 200, about 2 KB, `{"version":"3000.14.30821","platforms":{...}}`). The body is a fixture in that shape, with the files of two platforms under
/// `platforms` that nothing reads: only the top-level `version` is.
#[cfg(unix)]
const DEVIN_FILE: &str = "https://static.devin.ai/cli/current/manifest.json";
#[cfg(unix)]
pub(crate) const DEVIN_BODY: &str = r#"{"version":"3000.14.30821","platforms":{"darwin-arm64":{"url":"https://example.invalid/devin-darwin-arm64.tgz","sha256":"00"},"linux-x64":{"url":"https://example.invalid/devin-linux-x64.tgz","sha256":"00"}}}"#;

/// Antigravity's file for the kind of computer whose word is `word` (SEEN: `darwin_arm64`, `darwin_amd64` and `linux_amd64` each answered 200 with `"version": "1.5.14"`).
#[cfg(unix)]
fn agy_file(word: &str) -> String {
    format!("https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests/{word}.json")
}
#[cfg(unix)]
const AGY_BODY: &str = "{\n  \"version\": \"1.5.14\",\n  \"files\": {}\n}\n";

/// What GitHub says to a HEAD of `releases/latest`: a redirect to the page of the tag.
#[cfg(unix)]
pub(crate) fn tag_head(repo: &str, tag: &str) -> String {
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

#[cfg(unix)]
#[test]
fn devin_and_antigravity_have_their_newest_read_from_the_manifests_that_were_seen_and_a_newer_one_is_a_row_with_its_line() {
    let dir = folder("real-two");
    let program = curl(&dir);
    // What the two programs printed for `--version` (SEEN): Devin was the newest already, and Antigravity was three builds behind the file of its platform.
    agent(&dir, "devin", "devin 3000.14.30821 (a09cd7f323ee)");
    agent(&dir, "agy", "1.5.11");
    says(&dir, DEVIN_FILE, DEVIN_BODY);
    // A computer of a kind that Antigravity has no file for is not asked about it, and has no row (the Agents page shows what is there).
    let agy_here = platform_here().map(agy_file);
    if let Some(address) = &agy_here {
        says(&dir, address, AGY_BODY);
    }
    let path = dir.join("update.json");
    let first = run(program.as_os_str(), &bin(&dir), &path, NOW);
    let mut expected = Vec::new();
    let mut requests = Vec::new();
    if let Some(address) = &agy_here {
        expected.push(found("antigravity", "1.5.11", "1.5.14"));
        requests.push(address.clone());
    }
    expected.push(found("devin", "3000.14.30821", "3000.14.30821"));
    requests.push(DEVIN_FILE.to_string());
    assert_eq!(first.agents, expected, "Antigravity stands before Devin, as the cards do");
    assert_eq!(asked(&dir), requests, "one request each, to the place that the card names");
    assert_eq!(runs(&dir), requests.len());
    // Devin that is as new as its file is no row; Antigravity that is older is a row with its line.
    let rows = |record: &Record| newer(record).iter().map(|row| (row.vendor, row.installed.clone(), row.newest.clone(), row.vendor.spec().update_line)).collect::<Vec<_>>();
    let agy_row = (VendorId::Antigravity, "1.5.11".to_string(), "1.5.14".to_string(), Some("agy update"));
    assert_eq!(rows(&first), if agy_here.is_some() { vec![agy_row.clone()] } else { Vec::new() });
    // A day later the file of Devin names a build after it, and it is a row too, under Antigravity's.
    says(&dir, DEVIN_FILE, &DEVIN_BODY.replace("3000.14.30821", "3000.14.31002"));
    let next = run(program.as_os_str(), &bin(&dir), &path, NOW + DAY);
    let devin_row = (VendorId::Devin, "3000.14.30821".to_string(), "3000.14.31002".to_string(), Some("devin update"));
    assert_eq!(rows(&next), if agy_here.is_some() { vec![agy_row, devin_row] } else { vec![devin_row] });
}

#[cfg(unix)]
#[test]
fn antigravity_asks_the_file_of_the_kind_of_computer_it_is_and_a_kind_that_has_no_word_is_asked_nothing() {
    let dir = folder("real-agy-platforms");
    let program = curl(&dir);
    let feed = VendorId::Antigravity.spec().update_feed;
    // Each file names another version, so that a request to the wrong one is seen.
    let kinds = [("macos", "aarch64", false, "1.5.14"), ("macos", "x86_64", false, "1.5.13"), ("linux", "x86_64", false, "1.5.12"), ("linux", "x86_64", true, "1.5.10")];
    for (os, arch, musl, version) in kinds {
        says(&dir, &agy_file(platform_word(os, arch, musl).unwrap()), &format!("{{\"version\": \"{version}\"}}"));
    }
    for (os, arch, musl, version) in kinds {
        let word = platform_word(os, arch, musl);
        assert_eq!(ask_feed_on(program.as_os_str(), feed, word).as_deref(), Some(version), "{os} {arch} musl {musl}");
        assert_eq!(asked(&dir).last().map(String::as_str), word.map(agy_file).as_deref(), "{os} {arch} musl {musl}");
    }
    let before = runs(&dir);
    // A kind of computer that has no word has nothing asked for it, and the file of another kind does not stand in for its own.
    for (os, arch, musl) in [("windows", "x86_64", false), ("windows", "aarch64", false), ("linux", "aarch64", false), ("freebsd", "x86_64", false)] {
        assert_eq!(ask_feed_on(program.as_os_str(), feed, platform_word(os, arch, musl)), None, "{os} {arch}");
    }
    assert_eq!(runs(&dir), before, "no request was made for a kind of computer that has no file");
    // Devin has one file for every computer, whichever word the computer has or whether it has one.
    says(&dir, DEVIN_FILE, DEVIN_BODY);
    for word in [None, Some("darwin_arm64"), Some("linux_amd64")] {
        assert_eq!(ask_feed_on(program.as_os_str(), VendorId::Devin.spec().update_feed, word).as_deref(), Some("3000.14.30821"), "{word:?}");
    }
}

/// A body of exactly `len` bytes that names `version`, the rest of it a field that nothing reads.
#[cfg(unix)]
fn manifest_of(version: &str, len: usize) -> String {
    let (head, tail) = (format!("{{\"version\":\"{version}\",\"pad\":\""), "\"}");
    format!("{head}{}{tail}", "x".repeat(len - head.len() - tail.len()))
}

#[cfg(unix)]
#[test]
fn a_body_of_another_shape_or_of_more_than_the_cap_from_either_manifest_is_no_version_and_no_guess() {
    let dir = folder("real-two-wrong");
    let program = curl(&dir);
    let (devin, agy) = (VendorId::Devin.spec().update_feed, VendorId::Antigravity.spec().update_feed);
    let word = Some("darwin_arm64");
    let ask = |feed: Feed, body: &str| {
        says(&dir, &if feed == devin { DEVIN_FILE.to_string() } else { agy_file("darwin_arm64") }, body);
        ask_feed_on(program.as_os_str(), feed, word)
    };
    // The bodies that were seen, and the same in other spacing.
    assert_eq!(ask(devin, DEVIN_BODY).as_deref(), Some("3000.14.30821"));
    assert_eq!(ask(agy, AGY_BODY).as_deref(), Some("1.5.14"));
    assert_eq!(ask(agy, r#"{"version":"1.5.14"}"#).as_deref(), Some("1.5.14"), "the spaces of the file are no part of it");
    // Any other shape is no version: not an object, no `version` at the top, a `version` that is not a string or not a version, and another file than a manifest.
    for body in [
        "",
        "{}",
        "[]",
        "null",
        "\"3000.14.30821\"",
        "3000.14.30821",
        "not json",
        "<html><body>Not Found</body></html>",
        r#"{"version":3000}"#,
        r#"{"version":null}"#,
        r#"{"version":["1.5.14"]}"#,
        r#"{"version":"latest"}"#,
        r#"{"version":"1.5.14 and more"}"#,
        r#"{"version":""}"#,
        r#"{"Version":"1.5.14"}"#,
        r#"{"platforms":{}}"#,
        r#"{"data":{"version":"1.5.14"}}"#,
        r#"[{"version":"1.5.14"}]"#,
    ] {
        assert_eq!(ask(devin, body), None, "Devin: {body:?}");
        assert_eq!(ask(agy, body), None, "Antigravity: {body:?}");
    }
    // The cap is the one of every manifest: a body of exactly that many bytes names its version, and one byte more is not read to the end and names none.
    let cap = MOST_MANIFEST_BYTES as usize;
    for (feed, version) in [(devin, "3000.14.30821"), (agy, "1.5.14")] {
        assert_eq!(ask(feed, &manifest_of(version, cap)).as_deref(), Some(version), "{cap} bytes");
        assert_eq!(ask(feed, &manifest_of(version, cap + 1)), None, "{} bytes", cap + 1);
        assert_eq!(ask(feed, &manifest_of(version, 3 * cap)), None, "three times the cap");
    }
}
