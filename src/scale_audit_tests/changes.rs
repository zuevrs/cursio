//! The rows of the Changes panel and of the diff: what git says about a folder with 20,000 files that changed and one file of 50,000 lines whose
//! whole text changed, put through the parsers that the panel and the commands read it with. (`parse_numstat` and `parse_log` were measured by the
//! first run of this audit, exponents 1.04 and 1.14, and are not rows.)

use super::input;
use crate::testkit::mutate::Rng;
use crate::testkit::scale::{Grown, fixed, once};

/// What `git status --porcelain=v2 --branch -z` says of `files` files: most are modified, some are untracked, a few were renamed or are in
/// conflict, in the order git has them (the order of the paths).
fn porcelain(rng: &mut Rng, files: usize) -> Vec<u8> {
    let mut text = String::from("# branch.oid 0123456789abcdef0123456789abcdef01234567\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\0");
    for number in 0..files {
        let path = input::path(rng, number);
        let hash = format!("{:040x}", rng.word());
        match number % 10 {
            0..=5 => text.push_str(&format!("1 .M N... 100644 100644 100644 {hash} {hash} {path}\0")),
            6 | 7 => text.push_str(&format!("? {path}\0")),
            8 => text.push_str(&format!("2 R. N... 100644 100644 100644 {hash} {hash} R100 {path}\0old_{path}\0")),
            _ => text.push_str(&format!("u UU N... 100644 100644 100644 100644 {hash} {hash} {hash} {path}\0")),
        }
    }
    text.into_bytes()
}

/// The status of a folder, as the Changes panel gets it: the text is cut into entries, each is a file, the files are put in order and the
/// most of them that the panel keeps are kept (the others are counted). Real: 20,000 files.
fn status_work(files: usize) -> impl FnOnce() -> crate::gitops::Status {
    let said = porcelain(&mut Rng::new(41), files);
    move || crate::gitops::parse_status(&said)
}

pub(super) fn parse_status() -> Grown {
    fixed("changes/parse_status", 20_000).grow(status_work)
}

/// One file's diff of `hunks` hunks: three lines of what stays on each side of a few lines that went and a few that came.
fn unified_diff(rng: &mut Rng, hunks: usize) -> String {
    let mut text = String::from("diff --git a/src/big.rs b/src/big.rs\nindex 1234567..89abcde 100644\n--- a/src/big.rs\n+++ b/src/big.rs\n");
    let (mut old, mut new) = (1, 1);
    for number in 0..hunks {
        let (gone, came) = (1 + rng.below(4), 1 + rng.below(4));
        let (before, after) = (6 + gone, 6 + came);
        text.push_str(&format!("@@ -{old},{before} +{new},{after} @@ fn {}_{number}() {{\n", input::words(rng, 1)));
        for line in 0..3 {
            text.push_str(&format!(" {}\n", input::code_line(rng, line)));
        }
        for line in 0..gone {
            text.push_str(&format!("-{}\n", input::code_line(rng, line)));
        }
        for line in 0..came {
            text.push_str(&format!("+{}\n", input::code_line(rng, line)));
        }
        for line in 0..3 {
            text.push_str(&format!(" {}\n", input::code_line(rng, line)));
        }
        old += before + 40;
        new += after + 40;
    }
    text
}

/// The diff of one big file: its hunks, each with its lines and the places they have in the old text and in the new. Real: 3,500 hunks, which is
/// a file of 50,000 lines that was changed all through.
fn diff_work(hunks: usize) -> impl FnOnce() -> crate::diff::Diff {
    let text = unified_diff(&mut Rng::new(42), hunks);
    move || crate::diff::parse(&text)
}

pub(super) fn diff_parse() -> Grown {
    fixed("changes/diff_parse", 250).grow(diff_work)
}

#[test]
#[ignore = "the sizes of a real folder; the orchestrator runs it alone on a quiet mini with CURSIO_FULL_OPT=1 (`.par/runs/night_scaling_not_quadratic/real_sizes.md`)"]
fn the_changes_rows_at_the_sizes_of_a_person() {
    once("changes/parse_status", 20_000, status_work);
    once("changes/diff_parse", 3_500, diff_work);
}
