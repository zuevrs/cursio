//! Why a computer cannot be reached is ssh's own words, and they name the computer and the folder that a person typed: the line that the
//! rail says of it is cut where a whole cluster ends.

use super::*;
use crate::testkit::hostile;

/// The cut is `MOST_WHY` letters: 140, as the lines that `shell::watching` makes of what a computer said (b120: it was 120 here, and the line of a
/// failed `ps` that is made there to 140 with its exit at the end was cut a second time, which took the exit off). It is mended to that one number.
#[test]
fn why_a_computer_could_not_be_asked_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(MOST_WHY, "tail", |what, line, kept| {
        let now = std::time::Instant::now();
        let mut watch = Watch::new("devbox", now);
        watch.answered(Err(line.to_string()), now);
        assert_eq!(watch.why.as_deref(), Some(kept), "{what} at the cut");
    });
}

/// A first line that is no longer than the number is what was said and a longer one is cut to it and no further; of what ssh said, only the
/// first line that has words in it is kept.
#[test]
fn a_line_within_the_number_is_kept_whole_a_longer_one_is_cut_to_it_and_only_the_first_line_is_kept() {
    let now = std::time::Instant::now();
    let why_of = |said: &str| {
        let mut watch = Watch::new("devbox", now);
        watch.answered(Err(said.to_string()), now);
        watch.why
    };
    for (said, kept) in [(MOST_WHY - 1, MOST_WHY - 1), (MOST_WHY, MOST_WHY), (MOST_WHY + 1, MOST_WHY), (5 * MOST_WHY, MOST_WHY)] {
        assert_eq!(why_of(&format!("{}\nsecond line", "w".repeat(said))), Some("w".repeat(kept)), "{said} letters said");
    }
    assert_eq!(why_of("\n  \n  me@devbox: Permission denied (publickey).  \nWhat to do about it"), Some("me@devbox: Permission denied (publickey).".to_string()));
    assert_eq!(why_of(""), None);
    assert_eq!(why_of(" \n\t\n"), None);
}
