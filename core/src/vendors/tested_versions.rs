//! The versions of an agent that Cursio has really seen work, and where the one on a person's disk stands against them.
//!
//! The agents change every week and Cursio reads each one through facts that were looked at on one version or another: a screen it drew, the words of
//! its handshake, a Thread that ran on it. A card says which (`VendorSpec::tested_versions`): the OLDEST and the NEWEST version of the agent's own
//! program that a real recording or a real run was made on. What counts:
//! - a real recording is a screen or a wire that the agent itself drew or said and that a test of this crate still reads (the table of real screens, the
//!   real wires of the trace corpus, the fixtures of a real `session/new`); a file written by hand in the shape of one does not count, and neither does the
//!   number of an adapter (`claude-agent-acp`, `codex-acp`, `pi-acp`), which is another program than the agent;
//! - a real run is one in which the agent's own program answered the cells of a Thread in a window of this app (start, a message, a stop, a command, a
//!   file edited, a message sent into a turn that runs), even where only a few of the cells were run on that version.
//!
//! So the newest says what was run, and not what was published: a version above it is one that nobody has looked at yet. `TestedVersions::standing`
//! tells where one installed version stands, so that the Agents page of Settings can say, quietly, that an agent is newer than what was tried. It is
//! pure: no program is started and nothing is read from the disk, so it is the same call for a version read off a `--version` line, a manifest or a
//! package file. A card that has no range gives no word: `spec.tested_versions.map_or(Standing::Unknown, |range| range.standing(installed))`.
//!
//! The order is `update_version`'s (semver's; a build named by its day is told by its day). A build named by its day and a numbered version are
//! the versions of two programs and have no order between them (the unified program that Cursor's `cursor-agent` can be prints `2.0.9`, where the
//! old one prints `2026.11.05-86047df`), so the range of a card is of the kind of version its program prints, and a version of the other kind has
//! no standing: it is `Unknown`, which is no word at all.

use crate::update_version::{is_dated_build, is_newer, is_version};

/// The range of versions of one agent that Cursio has really seen (`VendorSpec::tested_versions`). Both ends are versions as the agent prints them, of
/// one kind, and the oldest is not above the newest; `is_sound` says so, and a test holds every card to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TestedVersions {
    /// The oldest version that a real recording or a real run was made on and that a test here still holds.
    pub oldest: &'static str,
    /// The newest version that a real recording or a real run was made on.
    pub newest: &'static str,
}

/// Where an installed version stands against the range of its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Between the oldest and the newest, either end included.
    Inside,
    /// Above the newest: nothing here was run on it.
    Newer,
    /// Below the oldest: nothing here still holds a recording or a run of it.
    Older,
    /// No order can be told: the text is not a version, it is of the other kind than the range (a build named by its day against a numbered version), or the card
    /// has no range, or its range is not sound. It is never a reason to say anything to a person.
    Unknown,
}

/// Whether two texts are versions of one kind, which is what has an order: both read as versions, and both are builds named by their day or neither is.
fn comparable(left: &str, right: &str) -> bool {
    is_version(left) && is_version(right) && is_dated_build(left.trim()) == is_dated_build(right.trim())
}

impl TestedVersions {
    /// A range from its two ends (a card's own, so a `const`).
    pub const fn between(oldest: &'static str, newest: &'static str) -> Self {
        Self { oldest, newest }
    }

    /// Whether the range can be used: both ends are versions of one kind and the oldest is not above the newest.
    pub fn is_sound(&self) -> bool {
        comparable(self.oldest, self.newest) && !is_newer(self.newest, self.oldest)
    }

    /// Where `installed` (a version as the agent prints it, with no words round it) stands against the range. Text that is not a version, a version of the
    /// other kind than the range's and a range that is not sound are all `Unknown`; nothing here can panic on any text.
    pub fn standing(&self, installed: &str) -> Standing {
        if !self.is_sound() || !comparable(installed, self.newest) {
            return Standing::Unknown;
        }
        let installed = installed.trim();
        if is_newer(self.newest, installed) {
            Standing::Newer
        } else if is_newer(installed, self.oldest) {
            Standing::Older
        } else {
            Standing::Inside
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing(oldest: &'static str, newest: &'static str, installed: &str) -> Standing {
        TestedVersions::between(oldest, newest).standing(installed)
    }

    /// Every text of `versions` against one range: what each is told, so that a failure names the text.
    fn all_are(oldest: &'static str, newest: &'static str, versions: &[&str], expected: Standing) {
        for version in versions {
            assert_eq!(standing(oldest, newest, version), expected, "{version} against {oldest} to {newest}");
        }
    }

    #[test]
    fn numbers_are_told_as_numbers_and_both_ends_belong_to_the_range() {
        all_are("0.68.0", "0.73.0", &["0.68.0", "0.70.1", "0.73.0", "0.72.1"], Standing::Inside);
        all_are("0.68.0", "0.73.0", &["0.73.1", "0.74.0", "0.100.0", "1.0.0", "10.0.0"], Standing::Newer);
        // `0.9.0` is below `0.68.0` as numbers, and `0.100.0` is above `0.73.0`: they are not told as words.
        all_are("0.68.0", "0.73.0", &["0.67.9", "0.9.0", "0.1.0", "0.0.1"], Standing::Older);
        // A range of one version is that version and nothing else.
        all_are("3000.14.30821", "3000.14.30821", &["3000.14.30821"], Standing::Inside);
        all_are("3000.14.30821", "3000.14.30821", &["3000.16.16", "3000.14.30822"], Standing::Newer);
        all_are("3000.14.30821", "3000.14.30821", &["3000.14.9", "2999.99.99"], Standing::Older);
    }

    #[test]
    fn a_pre_release_is_told_piece_by_piece_and_a_release_is_above_its_own_pre_releases() {
        const OLDEST: &str = "0.1.5-rc.2";
        const NEWEST: &str = "0.2.2-rc.5";
        all_are(OLDEST, NEWEST, &["0.1.5-rc.2", "0.1.5", "0.2.0", "0.2.2-rc.4", "0.2.2-rc.5"], Standing::Inside);
        all_are(OLDEST, NEWEST, &["0.2.2-rc.6", "0.2.2-rc.10", "0.2.2", "0.2.3-rc.1", "0.3.0"], Standing::Newer);
        all_are(OLDEST, NEWEST, &["0.1.5-rc.1", "0.1.4", "0.1.0"], Standing::Older);
    }

    #[test]
    fn builds_named_by_their_day_are_told_by_their_day_and_a_second_build_of_a_day_is_not_newer() {
        const BUILD: &str = "2026.11.05-86047df";
        all_are(BUILD, BUILD, &[BUILD, "2026.11.05-abcdef0", "2026.11.05-0000000"], Standing::Inside);
        all_are(BUILD, BUILD, &["2026.11.06-abcdef0", "2026.12.02-5c6ebdc", "2027.01.01-1234567"], Standing::Newer);
        all_are(BUILD, BUILD, &["2026.11.04-abcdef0", "2026.10.22-0123456"], Standing::Older);
        all_are(
            "2026.10.22-aaaaaaa",
            "2026.11.13-eacade1",
            &["2026.11.01-bbbbbbb", "2026.10.22-ccccccc", "2026.11.13-ddddddd"],
            Standing::Inside,
        );
    }

    #[test]
    fn a_build_named_by_its_day_and_a_numbered_version_have_no_standing_either_way() {
        // The old Cursor Agent names its builds by a day and the unified program says `2.0.9`: they are two programs, and 2 is not before 2026.
        all_are(
            "2026.11.05-86047df",
            "2026.11.05-86047df",
            &["2.0.9", "2.0.13", "1.0.106", "3000.16.16", "2026.11.05", "2026.12.2"],
            Standing::Unknown,
        );
        all_are("1.0.89", "1.0.106", &["2026.12.02-5c6ebdc", "2026.11.05-86047df"], Standing::Unknown);
        // Under the card of the numbered line the unified program is simply a higher number.
        all_are("1.0.89", "1.0.106", &["2.0.9", "2.0.13"], Standing::Newer);
    }

    #[test]
    fn what_is_not_a_version_has_no_standing_and_nothing_panics() {
        let long = "9".repeat(100);
        let long_version = format!("1.{long}");
        let hostile = [
            "",
            " ",
            "\n",
            "latest",
            "dev",
            "x.y.z",
            "1..2",
            "v",
            "-",
            "+",
            "0.73.0 (build 5)",
            "codex-cli 0.73.0",
            "0.73.0\n0.74.0",
            "٠.٧٣.٠",
            "0.73.0\0",
            long.as_str(),
            long_version.as_str(),
        ];
        for text in hostile {
            assert_eq!(standing("0.68.0", "0.73.0", text), Standing::Unknown, "{text:?}");
            assert_eq!(standing("2026.11.05-86047df", "2026.11.05-86047df", text), Standing::Unknown, "{text:?}");
        }
    }

    #[test]
    fn a_version_with_a_space_or_a_v_round_it_is_read_as_the_version() {
        all_are("0.68.0", "0.73.0", &[" 0.70.0\n", "\t0.70.0", "v0.70.0", "V0.70.0"], Standing::Inside);
        all_are("0.68.0", "0.73.0", &["v0.74.0", " 0.74.0 "], Standing::Newer);
        // A label after a plus takes no part in the order.
        all_are("0.68.0", "0.73.0", &["0.73.0+abc", "0.70.0+build.5"], Standing::Inside);
    }

    #[test]
    fn a_range_that_is_not_sound_gives_no_standing_to_any_version() {
        let broken: [(&str, &str); 6] = [
            ("0.73.0", "0.68.0"),             // upside down
            ("2026.11.05-86047df", "0.73.0"), // two kinds of version in one range
            ("0.68.0", "2026.11.05-86047df"),
            ("", "0.73.0"), // an end that is not a version
            ("0.68.0", "latest"),
            ("", ""),
        ];
        for (oldest, newest) in broken {
            let range = TestedVersions::between(oldest, newest);
            assert!(!range.is_sound(), "{oldest} to {newest}");
            for installed in ["0.70.0", "0.5.0", "9.9.9", "2026.11.05-86047df", ""] {
                assert_eq!(range.standing(installed), Standing::Unknown, "{installed} against {oldest} to {newest}");
            }
        }
        assert!(TestedVersions::between("0.68.0", "0.68.0").is_sound() && TestedVersions::between("0.68.0", "0.73.0").is_sound());
        assert!(TestedVersions::between("2026.11.05-86047df", "2026.12.02-5c6ebdc").is_sound());
    }
}
