//! A file as a revision has it (`build100_g3`, t5, `show.rs`): what `git show REV:path` gives, what the revision holds at a path when it is not a file
//! (nothing, a folder, a submodule, a file of more than 5 MB, no such revision), a path with spaces, accents or the look of a pattern, a revision
//! that is an option or a path and is never given to git, and the revisions that a file is offered at. A throwaway repository, as the tests of
//! `gitops` use; nothing here reaches a network.

use super::show::{MOST_REVISIONS, revision_word};
use super::tests::Place;
use super::*;
use std::fs;
use std::path::PathBuf;

/// What the revision held, or a panic that says what it did hold instead.
fn text_at(root: &Path, rev: &str, path: &str) -> String {
    match file_at(root, rev, path).unwrap().held {
        Held::File { bytes, .. } => String::from_utf8_lossy(&bytes).into_owned(),
        other => panic!("{path} at {rev} is {other:?}"),
    }
}

fn held(root: &Path, rev: &str, path: &str) -> Held {
    file_at(root, rev, path).unwrap().held
}

#[test]
fn a_file_is_read_as_the_revision_has_it_and_not_as_the_folder_has_it_now() {
    let Some(place) = Place::new("show_text") else { return };
    let repo = place.repo("r");
    place.write(&repo, "a.txt", "one\n");
    let first = place.save(&repo, "first");
    place.write(&repo, "a.txt", "two\n");
    let second = place.save(&repo, "second");
    // What is in the folder is neither of them, and is not what is read.
    place.write(&repo, "a.txt", "three, not committed\n");

    assert_eq!(text_at(&repo, "HEAD", "a.txt"), "two\n");
    assert_eq!(text_at(&repo, &first, "a.txt"), "one\n");
    assert_eq!(text_at(&repo, "main", "a.txt"), "two\n");
    assert_eq!(text_at(&repo, "HEAD~1", "a.txt"), "one\n");
    let at = file_at(&repo, "HEAD", "a.txt").unwrap();
    assert_eq!(at.oid, second);
    assert_eq!(at.short, second[..7]);
    assert_eq!(at.held, Held::File { size: 4, bytes: b"two\n".to_vec() });
    // A file that is empty is a file with nothing in it.
    place.write(&repo, "empty.txt", "");
    place.save(&repo, "empty");
    assert_eq!(held(&repo, "HEAD", "empty.txt"), Held::File { size: 0, bytes: Vec::new() });
}

#[test]
fn a_file_that_was_not_there_yet_or_is_gone_is_missing_and_a_part_of_a_name_is_not_the_file() {
    let Some(place) = Place::new("show_missing") else { return };
    let repo = place.repo("r");
    place.write(&repo, "gone.txt", "was here\n");
    place.write(&repo, "src/main.rs", "fn main() {}\n");
    let first = place.save(&repo, "first");
    fs::remove_file(repo.join("gone.txt")).unwrap();
    place.write(&repo, "later.txt", "new\n");
    place.save(&repo, "second");

    assert_eq!(held(&repo, "HEAD", "gone.txt"), Held::Missing);
    assert!(matches!(held(&repo, &first, "gone.txt"), Held::File { .. }));
    assert_eq!(held(&repo, &first, "later.txt"), Held::Missing);
    // A part of a name, and a file under a folder that has the name of a file, are no file.
    assert_eq!(held(&repo, "HEAD", "src/mai"), Held::Missing);
    assert_eq!(held(&repo, "HEAD", "sr"), Held::Missing);
    assert_eq!(held(&repo, "HEAD", "src/main.rs/deeper"), Held::Missing);
    // A folder is a folder, with or without its slash.
    assert_eq!(held(&repo, "HEAD", "src"), Held::Folder);
    assert_eq!(held(&repo, "HEAD", "src/"), Held::Folder);
}

#[test]
fn a_path_with_spaces_accents_or_the_look_of_a_pattern_is_the_one_file_it_names() {
    let Some(place) = Place::new("show_names") else { return };
    let repo = place.repo("r");
    place.write(&repo, "a b.txt", "space\n");
    place.write(&repo, "d\u{fc}n\u{ef}.txt", "accents\n");
    place.write(&repo, "x.rs", "plain\n");
    // A name with a star in it is one that Windows does not allow, so the file is made where the system lets it be.
    if cfg!(unix) {
        place.write(&repo, "*.rs", "a star\n");
    }
    place.write(&repo, "-dash.txt", "a dash\n");
    place.write(&repo, "\u{1f1f7}\u{1f1fa} flag.txt", "a flag\n");
    place.write(&repo, "\u{5d0}\u{5d1}\u{5d2}.txt", "right to left\n");
    place.save(&repo, "names");

    assert_eq!(text_at(&repo, "HEAD", "a b.txt"), "space\n");
    assert_eq!(text_at(&repo, "HEAD", "d\u{fc}n\u{ef}.txt"), "accents\n");
    if cfg!(unix) {
        assert_eq!(text_at(&repo, "HEAD", "*.rs"), "a star\n", "a file called `*.rs` is not every Rust file");
    }
    assert_eq!(text_at(&repo, "HEAD", "x.rs"), "plain\n");
    assert_eq!(text_at(&repo, "HEAD", "\u{1f1f7}\u{1f1fa} flag.txt"), "a flag\n");
    assert_eq!(text_at(&repo, "HEAD", "\u{5d0}\u{5d1}\u{5d2}.txt"), "right to left\n");
    // A name that begins with a dash is named `./-dash.txt`, as everywhere in this module, and is not read as an option.
    assert!(matches!(file_at(&repo, "HEAD", "-dash.txt"), Err(Error::BadPath { .. })));
    assert_eq!(text_at(&repo, "HEAD", "./-dash.txt"), "a dash\n");
    // And a pattern that matches files but is no name matches none.
    assert_eq!(held(&repo, "HEAD", "*.txt"), Held::Missing);
    assert_eq!(held(&repo, "HEAD", "?.rs"), Held::Missing);
}

#[test]
fn a_file_that_is_not_text_is_given_as_its_bytes_and_one_of_more_than_five_megabytes_is_not_read() {
    let Some(place) = Place::new("show_big") else { return };
    let repo = place.repo("r");
    fs::write(repo.join("logo.bin"), [0u8, 1, 2, 255, 0]).unwrap();
    fs::write(repo.join("just_fits.dat"), vec![b'x'; MOST_SHOWN as usize]).unwrap();
    fs::write(repo.join("too_big.dat"), vec![b'x'; MOST_SHOWN as usize + 1]).unwrap();
    place.save(&repo, "binary and big");

    assert_eq!(held(&repo, "HEAD", "logo.bin"), Held::File { size: 5, bytes: vec![0, 1, 2, 255, 0] });
    match held(&repo, "HEAD", "just_fits.dat") {
        Held::File { size, bytes } => {
            assert_eq!(size, MOST_SHOWN);
            assert!(!bytes.is_empty() && bytes.len() as u64 <= MOST_SHOWN, "what is kept is bounded: {}", bytes.len());
        }
        other => panic!("a file of exactly the most is read: {other:?}"),
    }
    assert_eq!(held(&repo, "HEAD", "too_big.dat"), Held::TooBig { size: MOST_SHOWN + 1 });
}

#[test]
fn a_submodule_is_a_commit_of_another_repository_and_no_file() {
    let Some(place) = Place::new("show_submodule") else { return };
    let repo = place.repo("r");
    place.write(&repo, "a.txt", "one\n");
    let head = place.save(&repo, "first");
    // A link to a commit of another repository, as `git submodule add` makes it: no clone is needed to have one in a tree.
    place.git(&repo, &["update-index", "--add", "--cacheinfo", &format!("160000,{head},sub")]);
    place.git(&repo, &["commit", "-q", "-m", "a submodule"]);

    assert_eq!(held(&repo, "HEAD", "sub"), Held::Submodule);
    assert_eq!(held(&repo, "HEAD~1", "sub"), Held::Missing);
}

#[test]
fn a_revision_that_is_not_there_is_no_revision_and_one_that_is_an_option_or_a_path_is_never_given_to_git() {
    let Some(place) = Place::new("show_norev") else { return };
    let repo = place.repo("r");
    // No commit yet: there is nothing to be at.
    assert_eq!(held(&repo, "HEAD", "a.txt"), Held::NoRevision);
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "first");

    let made = place.dir.join("made-by-an-option");
    for rev in [
        "nonesuch",
        "",
        "HEAD:a.txt",
        "HEAD..HEAD",
        "HEAD a.txt",
        "-p",
        &format!("--output={}", made.display()),
        "--upload-pack=touch x",
        "HEAD\n--stat",
        "refs/heads/*",
        "a".repeat(300).as_str(),
    ] {
        assert_eq!(held(&repo, rev, "a.txt"), Held::NoRevision, "{rev:?}");
    }
    assert!(!made.exists(), "an option was handed to git");
    // The path is checked first and is never a way out of the project.
    for path in ["", "../x", "/etc/passwd", "a/../../x", "-p", "a\0b"] {
        assert!(matches!(file_at(&repo, "HEAD", path), Err(Error::BadPath { .. })), "{path:?}");
    }
    assert!(matches!(held(&repo, "HEAD", "a.txt"), Held::File { .. }));
}

#[test]
fn a_folder_that_is_no_repository_says_so_and_does_not_look_at_another_one() {
    let Some(place) = Place::new("show_norepo") else { return };
    let plain = place.dir.join("plain");
    fs::create_dir_all(&plain).unwrap();
    assert!(matches!(file_at(&plain, "HEAD", "a.txt"), Err(Error::NotARepo)));
    assert!(matches!(revisions_of(&plain, "a.txt"), Err(Error::NotARepo)));
    assert!(matches!(file_at(&place.dir.join("not-there"), "HEAD", "a.txt"), Err(Error::NotARepo)));
}

#[test]
fn the_names_that_may_be_given_to_git_are_the_usual_ones_and_nothing_with_a_space_a_dash_in_front_or_a_range() {
    for fine in ["HEAD", "main", "feature/x-1", "v1.2.3", "HEAD~3", "main^", "HEAD@{1}", "refs/heads/main", "0123456789abcdef0123456789abcdef01234567"] {
        assert!(revision_word(fine), "{fine}");
    }
    for bad in ["", "-x", "--help", "a b", "a:b", "a..b", "a...b", "a\tb", "a\0b", "a*", "a?", "a[0]", "a\\b", "\u{1f1f7}\u{1f1fa}", "caf\u{e9}"] {
        assert!(!revision_word(bad), "{bad:?}");
    }
    assert!(!revision_word(&"a".repeat(256)) && revision_word(&"a".repeat(255)));
}

/// A repository whose `a.txt` was touched by `count` commits, each of which also names itself, and one that touched only `b.txt`.
fn busy(place: &Place, count: usize) -> PathBuf {
    let repo = place.repo("r");
    for number in 1..=count {
        place.write(&repo, "a.txt", &format!("version {number}\n"));
        place.save(&repo, &format!("change {number} of a"));
        if number == 3 {
            place.write(&repo, "b.txt", "not a\n");
            place.save(&repo, "only b");
        }
    }
    repo
}

#[test]
fn a_file_is_offered_at_head_and_at_its_last_ten_commits_the_newest_first_and_a_commit_that_left_it_alone_is_not_one() {
    let Some(place) = Place::new("show_list") else { return };
    let repo = busy(&place, 12);

    let found = revisions_of(&repo, "a.txt").unwrap();

    assert_eq!(found.len(), 1 + MOST_REVISIONS, "{found:?}");
    assert_eq!((found[0].rev.as_str(), found[0].name.as_str()), ("HEAD", "HEAD"));
    let details: Vec<&str> = found[1..].iter().map(|revision| revision.detail.as_str()).collect();
    assert_eq!(details[0], "change 12 of a");
    assert_eq!(details[9], "change 3 of a");
    assert!(!details.contains(&"only b"));
    // Each is a commit that holds what it was named for, and the name is the first seven characters of its hash.
    for (ix, revision) in found[1..].iter().enumerate() {
        assert_eq!(revision.name, revision.rev[..7]);
        assert_eq!(text_at(&repo, &revision.rev, "a.txt"), format!("version {}\n", 12 - ix));
    }
    // A file that is in none of them has HEAD and nothing else.
    let none = revisions_of(&repo, "nope.txt").unwrap();
    assert_eq!(none.iter().map(|revision| revision.name.as_str()).collect::<Vec<_>>(), ["HEAD"]);
    // A project with no commit has nothing to be at.
    let fresh = place.repo("fresh");
    assert!(revisions_of(&fresh, "a.txt").unwrap().is_empty());
}

#[test]
fn a_commit_whose_subject_holds_a_mark_of_the_log_is_offered_with_its_subject_whole() {
    let Some(place) = Place::new("show_marks") else { return };
    let repo = place.repo("p");
    for (number, subject) in ["Fix\u{1f}the parser", "Fix\u{1e}the loader", "Plain"].iter().enumerate() {
        place.write(&repo, "a.txt", &format!("version {number}\n"));
        place.save(&repo, subject);
    }
    let found = revisions_of(&repo, "a.txt").unwrap();
    let details: Vec<&str> = found[1..].iter().map(|revision| revision.detail.as_str()).collect();
    assert_eq!(details, ["Plain", "Fix\u{1e}the loader", "Fix\u{1f}the parser"], "{found:?}");
    for (ix, revision) in found[1..].iter().enumerate() {
        assert_eq!(text_at(&repo, &revision.rev, "a.txt"), format!("version {}\n", 2 - ix));
    }
}

#[test]
fn the_branch_a_project_grows_from_is_offered_when_it_is_not_where_the_project_is() {
    let Some(place) = Place::new("show_base") else { return };
    let repo = busy(&place, 2);
    place.git(&repo, &["checkout", "-q", "-b", "feature"]);
    place.write(&repo, "a.txt", "feature work\n");
    place.save(&repo, "on the feature");

    let found = revisions_of(&repo, "a.txt").unwrap();

    let names: Vec<&str> = found.iter().take(3).map(|revision| revision.name.as_str()).collect();
    assert_eq!(names, ["HEAD", "main", &found[2].rev[..7]]);
    assert_eq!(found[1].detail, "the branch this one grows from");
    // It is given to git whole, so that a tag of the same name would not be read first, and it holds what the base holds.
    assert_eq!(found[1].rev, "refs/heads/main");
    assert_eq!(text_at(&repo, &found[1].rev, "a.txt"), "version 2\n");
    assert_eq!(text_at(&repo, "HEAD", "a.txt"), "feature work\n");
    // On the base itself it would be HEAD twice, so it is not there.
    place.git(&repo, &["checkout", "-q", "main"]);
    let on_base = revisions_of(&repo, "a.txt").unwrap();
    assert!(on_base.iter().all(|revision| revision.name != "main"), "{on_base:?}");
}
