//! The rule that picks the copy of a card's program (`agents/copies.rs`): the one that the person's shell said it runs, where the folders have it, and the order of the folders in every other case, so that
//! what the shell lacks is still found, behind. What each part of Cursio takes is in `copies_tests.rs`; here are the edges of the rule itself, with programs that the test makes and a shell's answer that the test gives.
#![cfg(unix)]

use super::copies::{pick, said_after, say};
use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage;

/// A program called `name` in `dir` (made if it is not there) that does nothing.
fn program(dir: &Path, name: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    stage::executable(&dir.join(name), "#!/bin/sh\nexit 0\n")
}

/// What a shell that was asked about `asked` answered: `ways` by name, and whether it ended by its own word (`unanswered` is then none).
fn answered(ways: &[(&str, &Path)], unanswered: Option<Why>) -> ShellHas {
    ShellHas { found: HashSet::new(), ways: ways.iter().map(|(name, way)| (name.to_string(), way.to_path_buf())).collect(), unanswered }
}

#[test]
fn the_copy_the_shell_runs_is_taken_where_the_folders_have_it_and_the_first_of_the_folders_where_the_shell_has_not_said() {
    let scratch = Scratch::new("copy-rule-picks");
    let dir = scratch.create().to_path_buf();
    let (one, two) = (dir.join("one"), dir.join("two"));
    let (first, second) = (program(&one, "opencode"), program(&two, "opencode"));
    let dirs = vec![one.clone(), two.clone()];
    assert_eq!(find("opencode", &dirs), Some(first.clone()), "nothing said: the first copy of the folders");
    {
        let _said = say(&[("opencode", second.as_path())]);
        assert_eq!(find("opencode", &dirs), Some(second.clone()), "the shell runs the second: it is the one that is taken");
        assert_eq!(find_all("opencode", &dirs), vec![second.clone(), first.clone()], "and it stands first in the list of the copies, so that the first is what `find` says");
        assert_eq!(pick("opencode", &dirs), Some(second.clone()));
        // A caller that gave only the folder of the first copy has no second one to take, whatever the shell said.
        assert_eq!(find("opencode", &dirs[..1]), Some(first.clone()), "a copy in a folder that the caller did not give is not taken");
        // The same file under another name in the list is not a second copy.
        assert_eq!(find_all("opencode", &[two.clone(), two.clone(), one.clone()]), vec![second.clone(), first.clone()]);
    }
    {
        let _said = say(&[("opencode", first.as_path())]);
        assert_eq!(find("opencode", &dirs), Some(first.clone()), "the shell runs the first: nothing moves");
        assert_eq!(find_all("opencode", &dirs), vec![first.clone(), second.clone()]);
    }
    assert_eq!(find("opencode", &dirs), Some(first.clone()), "what a test said is taken back with its guard");
}

/// What the table that the window reads (`kept_programs::asked_in`) says is the program `opencode` for the folders `dirs`, from the folders themselves: the answer that `kept_find` hands the window.
fn table_says(dirs: &[PathBuf]) -> Option<Seen> {
    use super::kept_programs::{asked_in, look_in, Wanted};
    let wanted = [(Wanted::Name("opencode".to_string()), None)];
    asked_in(dirs, Duration::from_secs(20), &wanted, look_in).remove(0)
}

#[test]
fn the_table_that_the_window_reads_takes_the_copy_the_shell_runs_where_the_folders_have_it() {
    let scratch = Scratch::new("copy-rule-table");
    let dir = scratch.create().to_path_buf();
    let (one, two, outside) = (dir.join("one"), dir.join("two"), dir.join("outside"));
    let (first, second, elsewhere) = (program(&one, "opencode"), program(&two, "opencode"), program(&outside, "opencode"));
    let dirs = vec![one.clone(), two.clone()];
    assert_eq!(table_says(&dirs), Some(Seen::At(first.clone())), "nothing said: the first copy of the folders");
    {
        let _said = say(&[("opencode", second.as_path())]);
        assert_eq!(table_says(&dirs), Some(Seen::At(second.clone())), "the shell runs the second, and the window is told that one, as every other part is");
        assert_eq!(table_says(&dirs[..1]), Some(Seen::At(first.clone())), "a copy in a folder that was not asked is not taken");
    }
    {
        let _said = say(&[("opencode", elsewhere.as_path())]);
        assert_eq!(table_says(&dirs), Some(Seen::At(first.clone())), "a copy that none of the asked folders has is not taken");
    }
    assert_eq!(table_says(std::slice::from_ref(&outside)), Some(Seen::At(elsewhere)), "one folder, one copy");
    assert_eq!(table_says(&[dir.join("nothing")]), Some(Seen::Missing), "every folder that answered and none has it");
}

#[test]
fn a_way_the_shell_gave_that_is_gone_or_stands_outside_the_folders_is_no_copy_to_take() {
    let scratch = Scratch::new("copy-rule-gone");
    let dir = scratch.create().to_path_buf();
    let (one, two, outside) = (dir.join("one"), dir.join("two"), dir.join("outside"));
    let first = program(&one, "opencode");
    let second = program(&two, "opencode");
    let elsewhere = program(&outside, "opencode");
    let dirs = vec![one.clone(), two.clone()];
    {
        let _said = say(&[("opencode", elsewhere.as_path())]);
        assert_eq!(find("opencode", &dirs), Some(first.clone()), "a way in a folder that the caller did not give is not taken");
    }
    std::fs::remove_file(&second).unwrap();
    {
        let _said = say(&[("opencode", second.as_path())]);
        assert_eq!(find("opencode", &dirs), Some(first.clone()), "a way whose file has gone is not taken: the order of the folders stands");
    }
    {
        let _said = say(&[("opencode", Path::new("opencode"))]);
        assert_eq!(find("opencode", &dirs), Some(first.clone()), "a way that is not named from the root is no way");
    }
}

#[test]
fn only_the_program_of_a_card_is_taken_by_the_shells_word_and_every_other_program_keeps_the_order_of_the_folders() {
    let scratch = Scratch::new("copy-rule-names");
    let dir = scratch.create().to_path_buf();
    let (one, two) = (dir.join("one"), dir.join("two"));
    let dirs = vec![one.clone(), two.clone()];
    // Programs that no card runs as its own (git, ssh, node) and the adapter of a card: the first copy, whatever the shell said.
    for name in ["git", "ssh", "node", "claude-agent-acp"] {
        let (first, second) = (program(&one, name), program(&two, name));
        let _said = say(&[(name, second.as_path())]);
        assert_eq!(find(name, &dirs), Some(first), "{name}: the shell's word is taken for a card's program and for no other");
        assert_eq!(find_all(name, &dirs)[1..], [second], "{name}");
    }
    // The program of a card, in the same folders, is the shell's.
    let (first, second) = (program(&one, "claude"), program(&two, "claude"));
    let _said = say(&[("claude", second.as_path())]);
    assert_eq!(find("claude", &dirs), Some(second));
    assert_ne!(find("claude", &dirs), Some(first));
}

#[test]
fn what_the_shell_said_is_kept_by_the_name_of_a_cards_program_and_a_shell_that_did_not_end_takes_nothing_back() {
    let (near, far) = (PathBuf::from("/near/bin/opencode"), PathBuf::from("/far/bin/opencode"));
    let asked: Vec<String> = ["opencode", "git"].iter().map(|name| name.to_string()).collect();
    let mut said = Vec::new();
    assert!(said_after(&mut said, &asked, &answered(&[("opencode", near.as_path()), ("git", near.as_path())], None)));
    assert_eq!(said, vec![("opencode".to_string(), near.clone())], "the card's program is kept and git is not");
    assert!(!said_after(&mut said, &asked, &answered(&[("opencode", near.as_path())], None)), "the same word again moves nothing");
    assert!(said_after(&mut said, &asked, &answered(&[("opencode", far.as_path())], None)));
    assert_eq!(said, vec![("opencode".to_string(), far.clone())], "the shell's latest word stands");
    assert!(!said_after(&mut said, &asked, &answered(&[], Some(Why::TimedOut))), "a shell that was not done says nothing new, and what was known stays");
    assert_eq!(said, vec![("opencode".to_string(), far.clone())]);
    let mismatch = answered(&[("opencode", Path::new("/other/bin/claude"))], Some(Why::TimedOut));
    assert!(!said_after(&mut said, &asked, &mismatch));
    assert_eq!(said[0].1, far);
    let not_asked: Vec<String> = vec!["git".to_string()];
    assert!(!said_after(&mut said, &not_asked, &answered(&[], None)), "a program that was not asked about is not taken back by an answer that does not name it");
    assert_eq!(said.len(), 1);
    assert!(said_after(&mut said, &asked, &answered(&[], None)), "a shell that ended and gave no way has none: the copy is let go");
    assert!(said.is_empty());
}

#[test]
fn a_shell_directory_alias_tracks_replacements_only_inside_the_search() {
    use std::os::unix::fs::symlink;
    let scratch = Scratch::new("shell-directory-alias");
    let root = scratch.create();
    let fallback = program(&root.join("fallback"), "opencode");
    let current = program(&root.join("release a"), "opencode");
    let next = program(&root.join("release b"), "opencode");
    let alias = root.join("active");
    let dirs = [root.join("fallback"), root.join("release a"), root.join("release b")];
    let _shell = say(&[("opencode", &alias.join("opencode"))]);
    let check = |expected: &Path| {
        assert_eq!(find("opencode", &dirs).as_deref(), Some(expected));
        assert_eq!(table_says(&dirs), Some(Seen::At(expected.to_owned())));
    };
    symlink(&dirs[1], &alias).unwrap();
    check(&current);
    assert_eq!(find_all("opencode", &dirs)[0], current);
    assert_eq!(find("opencode", &[dirs[0].clone(), alias.clone()]), Some(alias.join("opencode")));
    std::fs::remove_file(&alias).unwrap();
    symlink(&alias, &alias).unwrap();
    check(&fallback);
    std::fs::remove_file(&alias).unwrap();
    symlink(&dirs[2], &alias).unwrap();
    check(&next);
    let other = program(&dirs[0], "claude");
    program(&dirs[2], "claude");
    assert_eq!(find("claude", &dirs), Some(other));
    // A link to the same executable from a different folder is not a directory alias.
    std::fs::remove_file(&alias).unwrap();
    std::fs::create_dir(&alias).unwrap();
    symlink(&next, alias.join("opencode")).unwrap();
    check(&fallback);
    let _wrong = say(&[("opencode", &dirs[2].join("claude"))]);
    check(&fallback);
}

#[test]
fn a_silent_selected_folder_does_not_replace_a_known_launcher_with_another_copy() {
    use super::kept_programs::{Wanted, asked_in, look_in};
    let scratch = Scratch::new("copy-retry");
    let root = scratch.create();
    let dirs = [root.join("other"), root.join("selected")];
    let other = program(&dirs[0], "opencode");
    let selected = program(&dirs[1], "opencode");
    let _shell = say(&[("opencode", &selected)]);
    let wanted = [(Wanted::Name("opencode".into()), Some(Seen::At(selected.clone())))];
    let held = dirs[1].clone();
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let wait = std::sync::Mutex::new(wait);
    let answers = asked_in(&dirs, crate::testkit::slack_for(Duration::from_millis(250)), &wanted, move |dir, in_path, words| {
        if dir == held {
            let _ = wait.lock().unwrap().recv();
        }
        look_in(dir, in_path, words)
    });
    drop(release);
    assert_eq!(answers, vec![None]);
    std::fs::remove_file(&selected).unwrap();
    assert_eq!(table_says(&dirs), Some(Seen::At(other)));
    program(&dirs[1], "opencode");
    assert_eq!(table_says(&dirs), Some(Seen::At(selected)));
}

#[test]
fn different_native_paths_cannot_share_a_launcher_answer_when_displayed_alike() {
    use super::kept_programs::group_of;
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let left = OsStr::from_bytes(b"/bin/\xfe/tools");
    let right = OsStr::from_bytes(b"/bin/\xff/tools");
    assert_eq!(left.to_string_lossy(), right.to_string_lossy());
    assert_ne!(group_of(Some(left), false), group_of(Some(right), false));
}
