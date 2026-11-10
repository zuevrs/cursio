//! What the kit's reader (`read`, the one `kit_sync` uses) is given when Cursio has cut a change short, or the change is of another shape (build110, t4):
//! a hunk that ends before its head says, a patch of megabytes, a file that is only a note about binary contents, a rename, a name with a family of
//! emoji in it. Before kit 0.8.1 the head of a cut hunk was written again with the counts of what was kept; the kit counts them from the lines that
//! are there now, and the head stays as git said it, which is how Cursio's own rows show it.

use super::*;
use crate::testkit::hostile;
use gpui_kit::component::diff::DiffFileStatus;

/// A new file of `total` lines of `width` letters each, as `peek` reads one that is new: kept only to `most` lines, with a head that says all of them.
fn new_file(total: usize, width: usize, most: usize) -> diff::Diff {
    let text: String = (1..=total).map(|n| format!("{n:0>width$}\n")).collect();
    diff::all_added(&text, most)
}

#[test]
fn a_patch_cut_in_the_middle_of_a_hunk_is_read_from_the_lines_that_are_there_and_the_strict_reader_still_refuses_it() {
    // A new file of ten lines of which four were kept: the head says ten.
    let shown = new_file(10, 3, 4);
    assert!(shown.hunks[0].head.starts_with("@@ -0,0 +1,10 @@"), "{}", shown.hunks[0].head);
    let patch = patch_of("new.txt", files::Mark::Untracked, &shown);
    assert!(patch.contains("@@ -0,0 +1,10 @@ new file\n"), "the head is the one git said, as Cursio's own rows show it:\n{patch}");
    assert!(DiffFile::parse(&patch).is_err(), "the strict reader wants the ten lines that the head says");
    let files = read(&patch).expect("the reader of `kit_sync` takes it");
    assert_eq!(files.len(), 1);
    assert!(files[0].is_truncated());
    assert_eq!((files[0].additions(), files[0].deletions()), (4, 0));
    // A change that ends in the middle of a hunk of a file that was there: one line out, one in, and the patch is over.
    let cut = diff::parse("@@ -1,9 +1,9 @@ fn f()\n keep\n-old\n+new\n");
    let patch = patch_of("src/lib.rs", files::Mark::Modified, &cut);
    assert!(DiffFile::parse(&patch).is_err());
    let files = read(&patch).expect("a hunk cut after its second line");
    assert!(files[0].is_truncated());
    assert_eq!((files[0].additions(), files[0].deletions()), (1, 1));
    // A change that is whole is whole: it is not called cut, and it is read as the strict reader reads it.
    let whole = shown_whole();
    let patch = patch_of("lib.txt", files::Mark::Modified, &whole);
    let (strict, relaxed) = (DiffFile::parse(&patch).expect("whole"), read(&patch).expect("whole"));
    assert!(!relaxed[0].is_truncated());
    assert_eq!((strict[0].additions(), strict[0].deletions()), (relaxed[0].additions(), relaxed[0].deletions()));
    assert_eq!((relaxed[0].additions(), relaxed[0].deletions()), (whole.counts().0, whole.counts().1));
}

/// A change of three hunks, each complete.
fn shown_whole() -> diff::Diff {
    diff::parse(
        "@@ -1,3 +1,3 @@\n a\n-b\n+c\n d\n@@ -20,3 +20,4 @@\n e\n+f\n g\n h\n@@ -40,2 +41,2 @@\n-i\n+j\n k\n",
    )
}

#[test]
fn a_patch_of_five_megabytes_is_read_by_both_the_cut_one_of_a_new_file_and_a_whole_one_of_many_hunks() {
    // A file that is new, of 3,100 lines of 1,700 letters: 5.3 MB. Cursio keeps `MOST_NEW` lines of it and the head says all 3,100.
    let shown = new_file(3_100, 1_700, diff::MOST_NEW);
    assert_eq!(shown.hunks[0].lines.len(), diff::MOST_NEW);
    let patch = patch_of("big.log", files::Mark::Untracked, &shown);
    assert!(patch.len() > 3_000_000, "{} bytes", patch.len());
    let files = read(&patch).expect("a cut patch of megabytes");
    assert!(files[0].is_truncated());
    assert_eq!((files[0].additions(), files[0].deletions()), (diff::MOST_NEW, 0));
    // A change of git's own of 5 MB: 500 hunks of 100 lines of 100 letters (a line out and a line in at the head of each).
    let line = "x".repeat(100);
    let mut text = String::from("diff --git a/many.txt b/many.txt\n--- a/many.txt\n+++ b/many.txt\n");
    for hunk in 0..500 {
        let start = 1 + hunk * 200;
        text.push_str(&format!("@@ -{start},99 +{start},99 @@\n-old {hunk}\n+new {hunk}\n"));
        for _ in 0..98 {
            text.push_str(&format!(" {line}\n"));
        }
    }
    assert!(text.len() > 5_000_000, "{} bytes", text.len());
    let ours = diff::parse(&text);
    assert_eq!(ours.counts(), (500, 500));
    let patch = patch_of("many.txt", files::Mark::Modified, &ours);
    let files = read(&patch).expect("a whole patch of megabytes");
    assert!(!files[0].is_truncated());
    assert_eq!((files[0].additions(), files[0].deletions()), (500, 500));
}

#[test]
fn a_change_that_git_says_is_binary_has_no_hunk_of_ours_and_the_kit_reads_it_as_binary() {
    let text = "diff --git a/logo.png b/logo.png\nindex 1111111..2222222 100644\nBinary files a/logo.png and b/logo.png differ\n";
    // What `peek` makes of it is a note and not a change (`Looked::Said`), so `kit_sync` is never given it.
    let ours = diff::parse(text);
    assert!(ours.binary && ours.hunks.is_empty());
    // If a patch like it ever reaches the kit it is a file with nothing to show, and it says so.
    let files = read(text).expect("the kit reads a note about binary contents");
    assert_eq!(files.len(), 1);
    assert!(files[0].is_binary() && !files[0].is_truncated());
    assert_eq!((files[0].additions(), files[0].deletions()), (0, 0));
}

#[test]
fn a_renamed_file_is_read_under_its_new_name_both_as_git_writes_it_and_as_the_change_is_written_back() {
    let git = "diff --git a/old name.md b/docs/new name.md\nsimilarity index 91%\nrename from old name.md\nrename to docs/new name.md\n\
        --- a/old name.md\n+++ b/docs/new name.md\n@@ -1,2 +1,2 @@\n title\n-one\n+two\n";
    let files = read(git).expect("git's own rename");
    assert_eq!(files[0].path().to_string(), "docs/new name.md");
    assert_eq!(files[0].status(), DiffFileStatus::Renamed);
    assert_eq!((files[0].additions(), files[0].deletions()), (1, 1));
    // Cursio keeps the hunks of the new path (the rename itself is the Changes list's row), and writes them back under that one path.
    let ours = diff::parse("@@ -1,2 +1,2 @@\n title\n-one\n+two\n");
    let written = read(&patch_of("docs/new name.md", files::Mark::Renamed, &ours)).expect("written back");
    assert_eq!(written[0].path().to_string(), "docs/new name.md");
    assert_eq!((written[0].additions(), written[0].deletions()), (1, 1));
}

#[test]
fn a_family_of_emoji_in_the_name_of_a_file_goes_through_the_patch_whole_and_is_cut_between_clusters_for_an_agent() {
    let name = "notes \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}.txt";
    let ours = diff::parse("@@ -1 +1 @@\n-a\n+b\n");
    let patch = patch_of(name, files::Mark::Modified, &ours);
    let files = read(&patch).expect("a name with a family in it");
    assert_eq!(files[0].path().to_string(), name);
    // What an agent is told of picked lines names the file whole while it is short...
    let told = selection_for_agent(name, &ours, &[(0, 0), (0, 1)]);
    assert!(told.contains(&format!("in `{name}`")), "{told}");
    // ... and when it is longer than `MOST_SENT_LINE` letters it is cut where a whole cluster ends, with a mark that says so: no family or flag is torn.
    hostile::each_cluster_at_the_cut(diff::MOST_SENT_LINE - 1, ".txt", |what, long, kept| {
        let told = selection_for_agent(long, &ours, &[(0, 0)]);
        assert!(told.contains(&format!("in `{kept}\u{2026}`")), "{what} at the cut:\n{}", crate::graphemes::head(&told, 160));
    });
}
