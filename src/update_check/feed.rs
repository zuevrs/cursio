//! The second channel (`update_channel = "preview"`, `build135_updates_download` t5): the list of a repository's releases, `releases.atom`, in place of the
//! one page that GitHub calls the latest release.
//!
//! `stable` (the default, never written) is what the check always was: one request for the head of `releases/latest`, which never names a pre-release.
//! `preview` asks for the feed of the releases of the SAME repository instead (one request, the same place, the same `Cursio` user agent, no version number
//! of ours, no account) and takes the newest tag that is a version, whether or not the release is marked as a pre-release. The feed does not say which
//! releases are marked, so a preview is simply "the newest of them all". No build of every commit exists, so there is no third channel.
//!
//! The feed is read as text and never as XML: only its first `MOST_FEED_BYTES` are taken (its head and its first entries, the newest come first), at the
//! most `MOST_ENTRIES` entries are looked at, and from each entry ONLY the address of its link to `releases/tag/TAG` of this repository is read, never its
//! title or its notes, whatever markup they carry. A tag that is not a version (`update_version::from_tag`) is passed over. `read_feed` is pure and has
//! literal tests; `ask_why` is what runs `curl`, and is tested with a stand-in.
//!
//! `check_updates = false` asks nothing, on either channel; the window decides that before anything here is called.

use super::{Answer, USER_AGENT, now};
use crate::update_version;
use std::ffi::OsStr;
use std::io::Read as _;
use std::process::{Command, Stdio};

/// How much of the feed is read: its head and its first entries. A feed that is longer is cut here, and the entries that were whole are read.
pub const MOST_FEED_BYTES: u64 = 192 * 1024;

/// How many entries are looked at; the newest are first, so the rest could not change what is newest in a feed that is in order.
pub const MOST_ENTRIES: usize = 30;

/// The longest address of a link that is read.
const MOST_LINK: usize = 512;

/// The command line of the question: `curl` is the only client, `-q` first so that a `.curlrc` is not read, https only, a failure status is an error (`--fail`),
/// ten seconds at the most. It is the check's own line (`CURL_WORDS`) except that the body of one page is asked for and not the head of the latest release.
pub const CURL_WORDS: [&str; 10] = ["-q", "--silent", "--fail", "--max-time", "10", "--proto", "=https", "--user-agent", USER_AGENT, "--"];

/// The address of the feed of the releases of `repo`.
pub fn feed_url(repo: &str) -> String {
    format!("https://github.com/{repo}/releases.atom")
}

/// The tag in the address of a link of this repository's releases, when the link is one: `https://github.com/OWNER/NAME/releases/tag/TAG` and nothing
/// after the tag but a query or a fragment. Another repository, another host, a path that goes on, a very long address are none.
fn tag_of_link<'a>(link: &'a str, repo: &str) -> Option<&'a str> {
    if link.len() > MOST_LINK {
        return None;
    }
    let prefix = format!("https://github.com/{repo}/releases/tag/");
    let head = link.get(..prefix.len())?;
    if !head.eq_ignore_ascii_case(&prefix) {
        return None;
    }
    let tag = link[prefix.len()..].split(['?', '#']).next()?;
    (!tag.is_empty() && !tag.contains('/')).then_some(tag)
}

/// The answer in a feed: the newest version among the tags of its first entries. A feed with entries and no tag that is a version, or that is not a feed at
/// all, says nothing; a feed that is a feed and has no entry says that the repository has no release yet.
pub fn read_feed(feed: &str, repo: &str) -> Answer {
    let mut entries = 0;
    let mut newest: Option<String> = None;
    // Each `<entry` that is the element (`<entry>` or `<entry ...`) and not another that begins with the same letters; what comes before the first is the head.
    for chunk in feed.split("<entry").skip(1).filter(|chunk| chunk.starts_with(['>', ' ', '\n', '\r', '\t'])).take(MOST_ENTRIES) {
        entries += 1;
        let version = chunk
            .split("href=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .filter_map(|link| tag_of_link(link, repo))
            .find_map(update_version::from_tag);
        if let Some(version) = version
            && newest.as_deref().is_none_or(|have| update_version::is_newer(have, &version))
        {
            newest = Some(version);
        }
    }
    match newest {
        Some(version) => Answer::Newest(version),
        None if entries == 0 && feed.contains("<feed") => Answer::NoRelease,
        None => Answer::Nothing,
    }
}

/// Asks `program` (`curl`) for the feed of the releases of `repo` and reads what comes back, with what to say when there was no answer. A program that
/// cannot be started, that ends in an error or that writes what is not a feed says nothing; more than `MOST_FEED_BYTES` is cut and what was whole is read.
pub fn ask_why(program: &OsStr, repo: &str) -> (Answer, Option<String>) {
    let spawned = Command::new(program).args(CURL_WORDS).arg(feed_url(repo)).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => return (Answer::Nothing, Some(crate::io_words::not_started("curl", &error))),
    };
    let mut body = Vec::new();
    if let Some(out) = child.stdout.take() {
        let _ = out.take(MOST_FEED_BYTES + 1).read_to_end(&mut body);
    }
    let cut = body.len() as u64 > MOST_FEED_BYTES;
    if cut {
        body.truncate(MOST_FEED_BYTES as usize);
        let _ = child.kill();
    }
    match child.wait() {
        Ok(status) if status.success() || cut => {}
        Ok(status) => return (Answer::Nothing, Some(now::curl_words(status.code()))),
        Err(error) => return (Answer::Nothing, Some(crate::io_words::why(&error))),
    }
    let answer = read_feed(&String::from_utf8_lossy(&body), repo);
    let why = (answer == Answer::Nothing).then(|| "GitHub's list of releases could not be read".to_string());
    (answer, why)
}
