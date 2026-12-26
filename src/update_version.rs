//! Which of two versions is the newer, and what version a release's tag names.
//!
//! The one question of the update notice (`update_check.rs` asks GitHub for a tag, the window shows a mark when the tag is newer than the
//! app that runs), answered without the network and without a window, so that every rule of it has a literal test. It is
//! not a crate: the words that Cursio's own versions use (`0.1.0-alpha.1`) are few, and so are the ones that agents' tags will bring.
//!
//! The order is semver's: the numbers of the core one by one, as numbers (`0.9.0 < 0.10.0`); a version with a pre-release part is lower
//! than the same core without it (`0.1.0-beta.1 < 0.1.0`); two pre-release parts are compared piece by piece, a number as a number
//! (`alpha.2 < alpha.10`), a number lower than a word, two words by their letters (`alpha < beta`), and with all else equal the one
//! with fewer pieces is the lower. A build label after a plus takes no part. What is not a version at all (`""`, `latest`, `1..2`, a
//! text of thousands of characters) is never newer than anything and nothing is newer than it: it is not read, it is not an error, and
//! nothing in here can panic on it.

use std::cmp::Ordering;

/// The most characters a text may have to be read as a version or as a tag. A real one is under twenty; a hostile answer is cut
/// off here, before a single character of it is looked at.
const MOST_CHARS: usize = 64;

/// The most numbers in the core (`1.2.3.4`) and the most pieces after the hyphen.
const MOST_CORE: usize = 4;
const MOST_PRE: usize = 8;

/// The most digits of a number that is read as one: 18 always fit a `u64`; a longer one is not a version.
const MOST_DIGITS: usize = 18;

/// One piece of a pre-release part. A number is lower than any word, which is the order that derive gives to the variants.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Piece {
    Number(u64),
    Word(String),
}

/// A version read: the numbers of its core and the pieces after the hyphen (none for a full release).
#[derive(Debug, PartialEq, Eq)]
struct Version {
    core: Vec<u64>,
    pre: Vec<Piece>,
}

/// A whole number written in digits, and nothing else (no sign, no space, no digit of another script).
fn number(text: &str) -> Option<u64> {
    if text.is_empty() || text.len() > MOST_DIGITS || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The pieces of a pre-release part: letters, digits and hyphens between dots, none of them empty.
fn pieces(text: &str) -> Option<Vec<Piece>> {
    let mut out = Vec::new();
    for piece in text.split('.') {
        if piece.is_empty() || !piece.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-') {
            return None;
        }
        out.push(if piece.bytes().all(|byte| byte.is_ascii_digit()) {
            Piece::Number(number(piece)?)
        } else {
            Piece::Word(piece.to_ascii_lowercase())
        });
        if out.len() > MOST_PRE {
            return None;
        }
    }
    Some(out)
}

/// `text` as a version, or nothing when it is not one.
fn read(text: &str) -> Option<Version> {
    let text = text.trim();
    if text.is_empty() || text.len() > MOST_CHARS {
        return None;
    }
    let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
    // A build label (`1.0.0+abc`) is not part of the order. It is part of the text that a card shows and that the page of a release is made
    // of, so it has to be a label as semver has it (pieces of letters, digits and hyphens between dots), and not up to sixty letters of
    // anything that a feed chose: a line turned round, a `/../` to another repository.
    let (text, label) = match text.split_once('+') {
        Some((core, label)) => (core, Some(label)),
        None => (text, None),
    };
    if label.is_some_and(|label| !label.split('.').all(|piece| !piece.is_empty() && piece.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))) {
        return None;
    }
    let (core, pre) = match text.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (text, None),
    };
    let mut numbers = Vec::new();
    for part in core.split('.') {
        numbers.push(number(part)?);
        if numbers.len() > MOST_CORE {
            return None;
        }
    }
    let pre = match pre {
        Some(pre) => pieces(pre)?,
        None => Vec::new(),
    };
    Some(Version { core: numbers, pre })
}

/// How `a` and `b` stand, the numbers of the core with the shorter one filled out with zeros (`1.0` is `1.0.0`).
fn order(a: &Version, b: &Version) -> Ordering {
    for at in 0..a.core.len().max(b.core.len()) {
        let (left, right) = (a.core.get(at).copied().unwrap_or(0), b.core.get(at).copied().unwrap_or(0));
        if left != right {
            return left.cmp(&right);
        }
    }
    match (a.pre.is_empty(), b.pre.is_empty()) {
        (true, true) => Ordering::Equal,
        // A release is higher than its own pre-releases.
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        // Piece by piece, and with every piece equal the shorter list is the lower: `Vec` compares so.
        (false, false) => a.pre.cmp(&b.pre),
    }
}

/// The day of a build that is named by its day and the start of its commit (`2026.11.13-eacade1`, which is how Cursor Agent names its builds):
/// year, month and day as three numbers, and nothing else. A year is four digits, a month 1 to 12 and a day 1 to 31 (what the calendar has
/// of a day is not asked), the hash is 6 to 40 hexadecimal digits, and nothing may stand before, after or between them: `0.1.0-alpha.2`,
/// `2.1.9`, `2026.11.13` with no hash and `2026.11.13-eacade1 ` with a space are not builds of this kind.
fn dated(text: &str) -> Option<(u64, u64, u64)> {
    let (day, hash) = text.split_once('-')?;
    if !(6..=40).contains(&hash.len()) || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut parts = day.split('.');
    let (year, month, of_month) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || year.len() != 4 {
        return None;
    }
    let (year, month, of_month) = (number(year)?, number(month)?, number(of_month)?);
    ((1..=12).contains(&month) && (1..=31).contains(&of_month)).then_some((year, month, of_month))
}

/// Whether `text` is a build named by its day and the start of its commit, in the strict shape `dated` reads. It is what a feed that
/// reads a script (`update_check::agents::read_script`) lets through as a version: nothing that has a letter, a space or a quote in it.
pub fn is_dated_build(text: &str) -> bool {
    dated(text).is_some()
}

/// A version in the room of a line of words: a build named by its day keeps the day (`2026.11.13-eacade1` is `2026.11.13`), because the
/// hash says nothing a person can compare, and any other version is itself.
pub fn short(text: &str) -> &str {
    match dated(text) {
        Some(_) => text.split_once('-').map_or(text, |(day, _)| day),
        None => text,
    }
}

/// Is `newest` a higher version than `installed`? Equal is not newer. A text that is not a version, on either side, is never newer
/// and has nothing newer than it. Two builds that are named by their day (`dated`) are told by their day alone: the same day with another
/// hash is one day's second build and not a newer one, and a hash is never read as a pre-release that sorts higher. A build named by its day
/// and a version that is not are the versions of two programs and have no order between them: the unified program that `cursor-agent` can be
/// says `2.0.9` where the script of Cursor's own program names a day, and by the numbers of the core 2 is before 2026, which told every computer
/// with the unified program for ever that a newer build was out.
pub fn is_newer(installed: &str, newest: &str) -> bool {
    match (dated(installed.trim()), dated(newest.trim())) {
        (Some(installed), Some(newest)) => return installed < newest,
        (None, None) => {}
        _ => return false,
    }
    match (read(installed), read(newest)) {
        (Some(installed), Some(newest)) => order(&installed, &newest) == Ordering::Less,
        _ => false,
    }
}

/// Is `newest` a release of a later MAJOR line than `installed` (`1.19.6` and `2.4.4`)? The first number of the core is the line. A build named by its day has no line (a new year is
/// not a new major), and a text that is not a version, on either side, is never one.
pub fn is_newer_major(installed: &str, newest: &str) -> bool {
    if dated(installed.trim()).is_some() || dated(newest.trim()).is_some() {
        return false;
    }
    match (read(installed), read(newest)) {
        (Some(installed), Some(newest)) => matches!((installed.core.first(), newest.core.first()), (Some(old), Some(new)) if new > old),
        _ => false,
    }
}

/// Does `text` read as a version at all (`0.2.0`, `v1.2`, `0.1.0-alpha.4`)? What a manifest's `engines.cursio` is asked before it is compared.
pub fn is_version(text: &str) -> bool {
    read(text).is_some()
}

/// Cursio publishes three numeric components and numbered prereleases. Vendor tag prefixes,
/// development revisions and build stamps cannot identify an app download.
pub(crate) fn app_release(text: &str) -> bool {
    let Some(version) = read(text) else { return false };
    let mut parts = text.split(['.', '-']);
    let canonical = |part: &str| part == "0" || !part.starts_with('0');
    version.core.len() == 3 && text.starts_with(|c: char| c.is_ascii_digit())
        && text.trim() == text && !text.contains('+')
        && parts.by_ref().take(3).all(canonical)
        && (version.pre.is_empty() || matches!((parts.next(), parts.next(), parts.next()),
            (Some("alpha" | "beta" | "rc"), Some(n), None) if canonical(n) && number(n).is_some()))
}

pub(crate) fn app_tag(tag: &str) -> Option<String> {
    let version = tag.strip_prefix('v')?;
    app_release(version).then(|| version.to_owned())
}

pub(crate) fn app_upgrade(installed: &str, offered: &str) -> bool {
    app_release(installed) && app_release(offered) && is_newer(installed, offered)
}

/// The tag that a release of this version is published under: `v` and the version (`0.1.0-alpha.2` is `v0.1.0-alpha.2`). The one place that
/// builds a tag from a version; `from_tag` is the way back.
pub fn tag_of(version: &str) -> String {
    format!("v{}", version.trim().trim_start_matches(['v', 'V']))
}

/// The version that a release's tag names: the tag without what stands before its first digit when that is only words and dashes
/// (`v0.1.0-alpha.2` is `0.1.0-alpha.2`, `rust-v0.164.0` is `0.164.0`). A tag that does not read as a version after that is
/// nothing: `latest`, `nightly`, a tag that has a path in it.
pub fn from_tag(tag: &str) -> Option<String> {
    let tag = tag.trim();
    if tag.is_empty() || tag.len() > MOST_CHARS {
        return None;
    }
    let first = tag.find(|c: char| c.is_ascii_digit())?;
    if !tag[..first].chars().all(|c| c.is_ascii_alphabetic() || c == '-' || c == '_') {
        return None;
    }
    let version = &tag[first..];
    read(version)?;
    Some(version.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ladder of the task, lowest first: every version is newer than every one before it and than none after it.
    const LADDER: [&str; 6] = ["0.1.0-alpha.1", "0.1.0-alpha.2", "0.1.0-alpha.10", "0.1.0-beta.1", "0.1.0", "0.1.1"];

    #[test]
    fn the_ladder_of_the_first_versions_goes_up_in_every_pair() {
        for (low, lower) in LADDER.iter().enumerate() {
            for higher in &LADDER[low + 1..] {
                assert!(is_newer(lower, higher), "{higher} is newer than {lower}");
                assert!(!is_newer(higher, lower), "{lower} is not newer than {higher}");
            }
        }
    }

    #[test]
    fn a_version_is_not_newer_than_itself() {
        for version in LADDER {
            assert!(!is_newer(version, version), "{version} against itself");
        }
        assert!(!is_newer("1.0.0+one", "1.0.0+two"), "a build label takes no part in the order");
        assert!(!is_newer("v0.1.0", "0.1.0"), "a v in front is not a difference");
        assert!(!is_newer("0.1", "0.1.0"), "a core that is shorter is filled out with zeros");
        assert!(!is_newer("0.1.0-ALPHA.1", "0.1.0-alpha.1"), "the letters of a word are not told by their case");
    }

    #[test]
    fn the_numbers_of_the_core_are_numbers_and_not_letters() {
        assert!(is_newer("0.9.0", "0.10.0"));
        assert!(is_newer("0.9.9", "1.0.0"));
        assert!(is_newer("1.0", "1.0.1"));
        assert!(is_newer("1.2.3", "1.2.3.1"), "a fourth number counts");
        assert!(!is_newer("0.10.0", "0.9.0"));
        assert!(is_newer("999999999999999999.0.0", "999999999999999999.0.1"), "eighteen digits fit");
    }

    #[test]
    fn a_major_line_is_the_first_number_and_only_a_higher_one_is_newer() {
        assert!(is_newer_major("1.19.6", "2.4.4"), "OpenCode 1 and the newest of its 2 line");
        assert!(is_newer_major("v1.19.6", "v2.0.0-rc.1"), "a v in front and a pre-release are not a difference of line");
        assert!(is_newer_major("0.9.0", "1.0.0"));
        assert!(!is_newer_major("2.3.0", "2.4.4"), "the same line");
        assert!(!is_newer_major("1.2.3", "1.10.0"), "a number of the core other than the first is not a line");
        assert!(!is_newer_major("2.4.4", "1.19.6"), "a lower line is not newer");
        assert!(!is_newer_major("2.4.4", "2.4.4"));
        assert!(!is_newer_major("2026.11.05-86047df", "2027.01.02-eacade1"), "a build named by its day has no line, and a new year is not one");
        assert!(!is_newer_major("1.19.6", "2027.01.02-eacade1"), "nor does a build of a day stand against a line");
        for junk in ["", "latest", "1..2", "v", "x.y.z"] {
            assert!(!is_newer_major(junk, "9.0.0"), "{junk:?} as the installed one");
            assert!(!is_newer_major("0.0.1", junk), "{junk:?} as the newest");
        }
    }

    #[test]
    fn the_pieces_after_the_hyphen_are_told_one_by_one() {
        assert!(is_newer("1.0.0-alpha.2", "1.0.0-alpha.10"), "a number is a number, not a text: 2 is lower than 10");
        assert!(is_newer("1.0.0-1", "1.0.0-alpha"), "a number is lower than a word");
        assert!(is_newer("1.0.0-alpha", "1.0.0-beta"), "two words by their letters");
        assert!(is_newer("1.0.0-alpha", "1.0.0-alpha.1"), "with the rest equal, fewer pieces is lower");
        assert!(is_newer("1.0.0-alpha.1", "1.0.0-alpha.1.1"));
        assert!(is_newer("1.0.0-rc.1", "1.0.0"), "a pre-release is lower than the release");
        assert!(!is_newer("1.0.0", "1.0.0-rc.1"));
        assert!(is_newer("1.0.0-rc.1", "1.0.1-alpha.1"), "the core is told before the pre-release part");
    }

    #[test]
    fn what_is_not_a_version_is_never_newer_and_never_panics() {
        let junk = [
            "", " ", "latest", "nightly", "1..2", ".", "..", "-", "v", "V1..", "1.", ".1", "1.2.3.4.5", "1.x", "a.b.c", "1.0.0-", "1.0.0-.", "1.0.0-a..b",
            "1.0.0-a_b", "1 .0", "1.0.0 beta", "\0", "\n1.0\n2.0", "१.२.३", "１.２.３", "🙂", "1.🙂", "999999999999999999999.0.0", "-1.0.0", "+1",
            "1.0.0-alpha.99999999999999999999",
        ];
        for text in junk {
            assert!(!is_newer(text, "9.9.9"), "{text:?} as the installed one");
            assert!(!is_newer("0.0.1", text), "{text:?} as the newest");
            assert!(!is_newer(text, text), "{text:?} against itself");
        }
        // Nine pieces after the hyphen are one too many; eight are read.
        assert!(!is_newer("0.0.1", "1.0.0-a.b.c.d.e.f.g.h.i"));
        assert!(is_newer("0.0.1", "1.0.0-a.b.c.d.e.f.g.h"));
    }

    #[test]
    fn a_text_of_thousands_of_characters_is_answered_at_once_and_is_not_a_version() {
        let started = std::time::Instant::now();
        let long_number = "9".repeat(5_000);
        let long_core = "1.".repeat(2_500);
        let long_pre = format!("1.0.0-{}", "a.".repeat(2_500));
        let long_word = format!("1.0.0-{}", "a".repeat(5_000));
        let long_prefix = format!("{}1.0.0", "v".repeat(5_000));
        for text in [&long_number, &long_core, &long_pre, &long_word, &long_prefix] {
            assert!(!is_newer("0.1.0", text), "a text of {} characters is newer", text.len());
            assert!(!is_newer(text, "9.9.9"));
            assert_eq!(from_tag(text), None, "a tag of {} characters", text.len());
        }
        assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(1)), "it took {:?}", started.elapsed());
    }

    #[test]
    fn a_tag_gives_its_version_without_the_words_in_front_of_it() {
        assert_eq!(from_tag("v0.1.0-alpha.2").as_deref(), Some("0.1.0-alpha.2"));
        assert_eq!(from_tag("v1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(from_tag("V1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(from_tag("0.1.0").as_deref(), Some("0.1.0"));
        assert_eq!(from_tag("rust-v0.164.0").as_deref(), Some("0.164.0"), "the prefix of an agent's tag: words and dashes");
        assert_eq!(from_tag("release_2026.10.22").as_deref(), Some("2026.10.22"));
        assert_eq!(from_tag("  v2.0.0  ").as_deref(), Some("2.0.0"), "the line of a header has spaces at its ends");
    }

    #[test]
    fn a_tag_that_is_not_a_version_gives_nothing() {
        for tag in [
            "", " ", "v", "latest", "nightly", "rust-v", "v1..2", "release/1.0", "v1.0/extra", "1.0 beta", "x:1.0.0", "v1.2.3.4.5", "%2F1.0.0", "ver 1.0.0",
            "🙂1.0.0", "v1.0.0-",
        ] {
            assert_eq!(from_tag(tag), None, "{tag:?}");
        }
    }

    #[test]
    fn what_a_tag_gives_reads_back_as_the_version_it_names() {
        for tag in LADDER.map(|version| format!("v{version}")) {
            let version = from_tag(&tag).expect("a tag of the ladder");
            assert_eq!(format!("v{version}"), tag);
            assert!(!is_newer(&version, &version));
        }
    }

    #[test]
    fn what_reads_as_a_version_is_told_apart_from_what_does_not() {
        for good in LADDER.into_iter().chain(["1", "1.2", "v1.2.3", "1.0.0+abc"]) {
            assert!(is_version(good), "{good:?}");
        }
        for bad in ["", "soon", "latest", "1..2", "0.2.x", ">=0.2", "0.2.0 beta", "\u{1f642}"] {
            assert!(!is_version(bad), "{bad:?}");
        }
    }

    /// build285: Cursor Agent names a build by its day and the start of its commit, and the order of such builds is the day's.
    #[test]
    fn a_later_day_is_newer_and_the_same_day_with_another_hash_is_not() {
        assert!(is_newer("2026.11.05-86047df", "2026.11.13-eacade1"), "eight days behind: the case that was told nothing");
        assert!(is_newer("2026.10.22-27dcf5f", "2026.11.13-eacade1"), "a month, and a hash that is lower in the letters too");
        assert!(is_newer("2026.12.31-aaaaaaa", "2027.01.01-0000000"), "a year turns, and the hash is not looked at");
        assert!(is_newer("2026.9.30-86047df", "2026.10.1-eacade1"), "a month or a day of one digit is a number, not a text");
        // The same day: the hash that sorts higher in its letters is still one day's second build, in either direction.
        assert!(!is_newer("2026.11.13-86047df", "2026.11.13-eacade1"), "a hash that sorts higher is not a newer build");
        assert!(!is_newer("2026.11.13-eacade1", "2026.11.13-86047df"));
        assert!(!is_newer("2026.11.13-eacade1", "2026.11.13-eacade1"), "equal");
        // An older day is not newer, whatever its hash says.
        assert!(!is_newer("2026.11.13-eacade1", "2026.11.05-ffffff0"));
        assert!(!is_newer("2026.11.13-eacade1", "2026.11.12-ffffff0"));
        assert!(!is_newer(" 2026.11.13-86047df\n", "2026.11.13-eacade1"), "the ends of a line do not make the same day two days");
    }

    #[test]
    fn a_text_that_is_not_a_dated_build_in_the_strict_shape_is_told_as_it_always_was() {
        // Neither is dated: semver's order, as for every other agent (the stand-ins of the window tests are `2026.1.1` and `2026.2.2`).
        assert!(is_newer("2026.1.1", "2026.2.2") && !is_newer("2026.2.2", "2026.1.1"));
        // A day with no hash, or a pre-release word, is a version of semver and not a build of a day.
        assert!(!is_newer("2026.11.13", "2026.11.13-eacade1"), "a release is higher than its own pre-release");
        assert!(is_newer("0.1.0-alpha.2", "0.1.0-alpha.10"), "Cursio's own pre-releases keep their order");
        assert!(!is_newer("1.0.0-abcdef", "1.0.0-abcdef"));
        assert!(is_newer("1.0.0-abcdef", "1.0.0-fedcba"), "a six-letter pre-release of a core that is not a day: a word, as before");
        for not_a_day in [
            "2026.13.01-eacade1", "2026.00.01-eacade1", "2026.11.00-eacade1", "2026.11.32-eacade1", "26.11.13-eacade1", "02026.11.13-eacade1", "2026.11-eacade1",
            "2026.11.13.1-eacade1", "2026.11.13-eacad", "2026.11.13-eacadeg", "2026.11.13-", "2026.11.13-eacade1-x", "2026.11.13-eacade1.1", "2026.11.13+eacade1",
            "v2026.11.13-eacade1", "2026.11.13-eacade1 ", " 2026.11.13-eacade1", "2026.11.13-\"eacade1\"", "2026.11.13 eacade1", "latest", "",
        ] {
            assert!(!is_dated_build(not_a_day), "{not_a_day:?}");
        }
        assert!(!is_dated_build(&format!("2026.11.13-{}", "a".repeat(41))) && is_dated_build(&format!("2026.11.13-{}", "a".repeat(40))));
        assert!(is_dated_build("2026.11.13-eacade1") && is_dated_build("2026.1.3-ABCDEF0") && is_dated_build("2026.11.13-1234567"), "hex of either case, digits too");
        // A day that is not one has no day to tell by: the two are told by semver, and a core with a month of 13 is only a number to it.
        assert!(!is_newer("2026.13.01-eacade1", "2026.13.01-eacade1") && !is_newer("latest", "2026.11.13-eacade1"), "and junk is never newer");
    }

    /// The unified program that `cursor-agent` can be says `2.0.9` where the script of Cursor's own program names `2026.12.04-3564be9`: the two have no order, whichever is asked of which.
    #[test]
    fn a_build_of_a_day_and_a_version_that_is_not_one_have_no_order_between_them() {
        const DAY: &str = "2026.12.04-3564be9";
        for numbered in ["2.0.9", "2.0.13", "0.1.0-alpha.2", "1.19.6", "2026.1.1", "2026.12.04", "3000.16.16", "v2.0.9"] {
            assert!(!is_newer(numbered, DAY), "{DAY} is not newer than {numbered}");
            assert!(!is_newer(DAY, numbered), "{numbered} is not newer than {DAY}");
        }
        // Two of one kind are told as they were: two builds of a day by their day, any others by the numbers of their core.
        assert!(is_newer("2026.12.02-5c6ebdc", DAY) && !is_newer(DAY, "2026.12.02-5c6ebdc"));
        assert!(is_newer("2.0.9", "2.0.13") && !is_newer("2.0.13", "2.0.9"));
    }

    #[test]
    fn a_build_of_a_day_is_short_to_its_day_and_any_other_version_is_itself() {
        assert_eq!(short("2026.11.13-eacade1"), "2026.11.13");
        assert_eq!(short("2026.1.3-ABCDEF0"), "2026.1.3");
        for same in ["2.1.9", "0.1.0-alpha.2", "2026.11.13", "2026.11.13-eacad", "2026.11.13-eacade1 ", "latest", "", "v1.0.0"] {
            assert_eq!(short(same), same);
        }
    }

    /// The two versions of dsh that were seen on 2026-11-21: the one that ran (`0.1.5-rc.2`) and the registry's `latest` (`0.2.2-rc.5`), both release candidates. The core is told
    /// first, so a candidate of a later core is newer than a candidate of an earlier one, whatever the number after `rc`; and only then the pieces, a number as a number.
    #[test]
    fn a_release_candidate_of_dsh_is_older_than_the_one_that_followed_it_and_not_older_than_itself() {
        assert!(is_newer("0.1.5-rc.2", "0.2.2-rc.5"), "the one that ran is older than the one the registry names");
        assert!(!is_newer("0.2.2-rc.5", "0.1.5-rc.2"), "and not the other way");
        assert!(!is_newer("0.2.2-rc.5", "0.2.2-rc.5"), "the newest is not older than itself");
        assert!(!is_newer("0.1.5-rc.2", "0.1.5-rc.2"));
        // A later core wins over a higher piece: `0.1.5-rc.9` is still before `0.2.2-rc.1`.
        assert!(is_newer("0.1.5-rc.9", "0.2.2-rc.1"));
        // The same core: the piece after `rc` is a number (`rc.5` is before `rc.10`), and the release that the candidates lead to is after all of them.
        let ladder = ["0.1.5-rc.2", "0.1.5", "0.2.2-rc.2", "0.2.2-rc.5", "0.2.2-rc.10", "0.2.2", "0.2.3-rc.1"];
        for (low, lower) in ladder.iter().enumerate() {
            for higher in &ladder[low + 1..] {
                assert!(is_newer(lower, higher), "{higher} is newer than {lower}");
                assert!(!is_newer(higher, lower), "{lower} is not newer than {higher}");
            }
        }
        // `rc.N` is a pre-release and not a build of a day, and what the registry names and `--version` prints is read as it stands.
        for candidate in ["0.1.5-rc.2", "0.2.2-rc.5"] {
            assert!(!is_dated_build(candidate) && is_version(candidate), "{candidate}");
            assert_eq!(short(candidate), candidate);
            assert_eq!(from_tag(candidate).as_deref(), Some(candidate));
            assert_eq!(from_tag(&tag_of(candidate)).as_deref(), Some(candidate), "the tag of it reads back");
        }
    }
}
