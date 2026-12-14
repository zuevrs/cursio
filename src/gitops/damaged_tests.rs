//! What `status` says of a folder that holds a repository that git cannot use, of an index that is broken, and of a git that could not be started: each is told as itself, and none as
//! a folder with nothing changed or with no repository (the edges that a hunt with a hostile world found: a worktree whose project was moved, a `HEAD` that is no reference, an
//! index cut short, a person whose limit of programs is spent). The states are made with the real `git` in a folder of the test's own (`Place`).

use super::tests::Place;
use super::*;
use std::fs;

/// A file in the place of an index that begins as one does (the header of a version 2 index that says nine entries) and goes on with words, three times over: what git 2.39 reads without a
/// word into entries with no names.
fn garbage_index() -> Vec<u8> {
    b"DIRC\x00\x00\x00\x02\x00\x00\x00\x09garbage".repeat(3)
}

#[test]
fn a_worktree_whose_repository_is_gone_is_a_damaged_repository_and_not_a_folder_with_none() {
    let Some(place) = Place::new("damaged-gone") else { return };
    let task = place.dir.join("task");
    fs::create_dir_all(&task).unwrap();
    fs::write(task.join(".git"), format!("gitdir: {}\n", place.dir.join("moved/.git/worktrees/task").display())).unwrap();
    match status(&task) {
        // Git words it by its version: `not a git repository: PATH` in 2.39, `gitfile does not point to a valid repository: PATH` in the newer one that a PC has.
        Err(Error::Damaged { part: Damage::Repository, said }) => assert!(said.contains("not a git repository") || said.contains("gitfile does not point to a valid repository"), "what git said is kept: {said}"),
        other => panic!("a folder whose .git leads nowhere is a damaged repository: {other:?}"),
    }
    // A folder with no sign of a repository in it is a folder with none, as it was.
    let plain = place.dir.join("plain");
    fs::create_dir_all(&plain).unwrap();
    assert_eq!(status(&plain).unwrap_err(), Error::NotARepo);
}

#[test]
fn a_head_that_is_no_reference_is_a_damaged_repository() {
    let Some(place) = Place::new("damaged-head") else { return };
    let repo = place.repo("project");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "first");
    assert!(status(&repo).is_ok(), "the repository works before it is damaged");
    fs::write(repo.join(".git/HEAD"), "this is not a reference\n").unwrap();
    match status(&repo) {
        Err(Error::Damaged { part: Damage::Repository, said }) => assert!(!said.trim().is_empty(), "git's line is there to be read"),
        other => panic!("a HEAD that is no reference is a damaged repository: {other:?}"),
    }
}

#[test]
fn an_index_that_is_cut_short_is_a_damaged_index_with_what_git_said() {
    let Some(place) = Place::new("damaged-cut") else { return };
    let repo = place.repo("project");
    place.write(&repo, "a.txt", "one\n");
    place.write(&repo, "b.txt", "two\n");
    place.save(&repo, "first");
    let index = fs::read(repo.join(".git/index")).unwrap();
    fs::write(repo.join(".git/index"), &index[..20]).unwrap();
    match status(&repo) {
        Err(Error::Damaged { part: Damage::Index, said }) => assert!(said.contains("index file smaller than expected"), "git's own line: {said}"),
        other => panic!("an index cut to twenty bytes is a damaged index: {other:?}"),
    }
}

#[test]
fn an_index_that_git_reads_into_files_with_no_names_is_a_damaged_index_and_lists_nothing() {
    let Some(place) = Place::new("damaged-nameless") else { return };
    let repo = place.repo("project");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "first");
    fs::write(repo.join(".git/index"), garbage_index()).unwrap();
    // Some git says nothing of such a file and lists entries with empty names, another refuses it: either way the folder is not given as a list of changes.
    match status(&repo) {
        Err(Error::Damaged { part: Damage::Index, said }) => assert!(!said.trim().is_empty(), "it says what is the matter"),
        other => panic!("an index of garbage is a damaged index: {other:?}"),
    }
}

#[test]
fn an_entry_with_no_path_in_what_git_listed_is_a_damaged_index_and_a_name_with_spaces_is_not() {
    let listed = b"# branch.oid abc\0# branch.head main\x001 A. N... 000000 100644 100644 0000000000000000000000000000000000000000 3e757656cf36eca53338e520d134963a44f793f8 \0";
    assert!(matches!(unnamed(&parse_status(listed)), Some(Error::Damaged { part: Damage::Index, .. })), "an entry with an empty path is no file of the folder");
    let untracked = parse_status(b"? \0");
    assert!(unnamed(&untracked).is_some(), "an untracked entry with no path too: {:?}", untracked.files);
    // A path with a space in it, or one that begins with one, is a name.
    let named = parse_status(b"1 A. N... 000000 100644 100644 0000000000000000000000000000000000000000 3e757656cf36eca53338e520d134963a44f793f8  two words\0? other file\0");
    assert_eq!(named.files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), [" two words", "other file"]);
    assert_eq!(unnamed(&named), None);
}

#[test]
fn the_words_git_has_for_a_broken_index_are_a_damaged_index() {
    for said in [
        "fatal: .git/index: index file smaller than expected",
        "error: bad signature 0x61726267\nfatal: index file corrupt",
        "error: bad index version 9\nfatal: index file corrupt",
        "error: bad index file sha1 signature\nfatal: index file corrupt",
        "fatal: unknown index entry format 0x61726267",
        "error: malformed name field in the index, near path 'src/lib.rs'",
    ] {
        match known(said, Some(128)) {
            Some(Error::Damaged { part: Damage::Index, said: line }) => assert!(!line.is_empty(), "{said}"),
            other => panic!("{said:?} is a damaged index: {other:?}"),
        }
    }
    // What the far end of a push said (`remote: ...`) is not git's word about this index, and a file that could not be mapped is a disk or a memory that failed.
    assert!(!matches!(known("remote: index file corrupt\nfatal: the remote end hung up", Some(128)), Some(Error::Damaged { .. })));
    assert!(!matches!(known("fatal: .git/index: unable to map index file: Cannot allocate memory", Some(128)), Some(Error::Damaged { .. })));
}

#[test]
fn a_damaged_repository_and_a_damaged_index_are_said_in_a_sentence_and_survive_json() {
    let repository = Error::Damaged { part: Damage::Repository, said: "not a git repository: /p/.git/worktrees/task".into() };
    let index = Error::Damaged { part: Damage::Index, said: "an entry of it has no name".into() };
    assert_eq!(repository.to_string(), "this folder's git repository is damaged: not a git repository: /p/.git/worktrees/task");
    assert_eq!(index.to_string(), "the index of this git repository is damaged: an entry of it has no name");
    for error in [repository, index, Error::NotStarted { why: "there are too many programs running".into() }] {
        let json = serde_json::to_string(&error).unwrap();
        assert_eq!(serde_json::from_str::<Error>(&json).unwrap(), error, "{json}");
    }
}

#[cfg(all(unix, feature = "offscreen"))]
#[test]
fn a_git_that_could_not_be_started_says_so_with_its_cause_and_not_that_git_said_it() {
    let Some(place) = Place::new("not-started") else { return };
    let repo = place.repo("project");
    crate::catalogue::refuse_programs_as(libc::EAGAIN);
    let said = status(&repo);
    crate::catalogue::refuse_programs(false);
    let error = said.unwrap_err();
    assert_eq!(error, Error::NotStarted { why: "there are too many programs running".into() });
    assert_eq!(error.to_string(), "git could not be started: there are too many programs running");
    assert_eq!(error.output(), None, "git said nothing: it did not run");
}

#[cfg(all(unix, feature = "offscreen"))]
#[test]
fn a_gh_that_could_not_be_started_is_not_told_as_a_git_that_could_not() {
    // The start of `gh` goes through the same refusal, and its error stays the one it had: only git's is the typed one.
    let trouble = trouble(Trouble::Io("there are too many programs running".into()), Duration::from_secs(1), Error::GhMissing);
    assert_eq!(trouble, Error::Failed { code: None, output: "there are too many programs running".into() });
}
