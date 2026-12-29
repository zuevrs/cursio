//! The stashes (`stash`): each test runs real git on a throwaway repository that the test makes, with a person of its own to commit as.

use super::tests::Place;
use super::*;
use std::path::PathBuf;

/// A project with `a.txt` committed, on `main`.
fn project(place: &Place) -> PathBuf {
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\ntwo\nthree\n");
    place.save(&repo, "Start");
    repo
}

fn files_of(repo: &Path) -> Vec<String> {
    let status = status(repo).unwrap();
    let mut names: Vec<String> = status.files.iter().map(|file| file.path.clone()).collect();
    names.sort();
    names
}

#[test]
fn changes_are_put_aside_with_the_new_files_and_come_back_as_they_were_and_the_stash_stays_until_it_is_dropped() {
    let Some(place) = Place::new("stash_round") else { return };
    let repo = project(&place);
    place.write(&repo, "a.txt", "one\ntwo changed\nthree\n");
    place.write(&repo, "new.txt", "a new file\n");
    place.git(&repo, &["add", "a.txt"]);
    assert_eq!(files_of(&repo), ["a.txt", "new.txt"]);

    let made = stash::save(&repo, Some("wip   on the\nlogin"), true).unwrap();
    assert_eq!((made.index, made.branch.as_deref()), (0, Some("main")));
    assert_eq!(made.message, "On main: wip on the login", "the words are one line");
    assert_eq!(made.title(), "wip on the login");
    assert_eq!(made.short, made.oid[..7]);
    assert!(made.time > 1_600_000_000, "{made:?}");
    // The folder is as the last commit has it: the changed file and the new one are both gone from it.
    assert_eq!(files_of(&repo), Vec::<String>::new());
    assert!(!repo.join("new.txt").exists());
    assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "one\ntwo\nthree\n");
    assert_eq!(stashes(&repo).unwrap(), std::slice::from_ref(&made));

    // Put back, by its hash: the change and the new file are there again, what was staged comes back unstaged, and the stash is still in the list.
    let applied = stash::apply(&repo, &made.oid).unwrap();
    assert_eq!(applied.oid, made.oid);
    assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "one\ntwo changed\nthree\n");
    assert_eq!(std::fs::read_to_string(repo.join("new.txt")).unwrap(), "a new file\n");
    assert_eq!(stashes(&repo).unwrap().len(), 1, "applying keeps the stash");

    // Thrown away only with a yes, and the hash it says is what brings it back.
    assert_eq!(stash::drop(&repo, &made.oid, false), Err(Error::NotConfirmed));
    assert_eq!(stashes(&repo).unwrap().len(), 1, "no yes, nothing done");
    let dropped = stash::drop(&repo, &made.oid, true).unwrap();
    assert_eq!(dropped.oid, made.oid);
    assert_eq!(stashes(&repo).unwrap(), []);
    // Git does not put back a new file over one that is there, so the folder is as the last commit has it first.
    std::fs::remove_file(repo.join("new.txt")).unwrap();
    place.git(&repo, &["checkout", "-q", "--", "a.txt"]);
    place.git(&repo, &["stash", "apply", "-q", &dropped.oid]);
    assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "one\ntwo changed\nthree\n", "a dropped stash is still there by its hash");
}

#[test]
fn a_stash_is_found_by_its_hash_so_that_a_place_that_moved_does_not_throw_another_away() {
    let Some(place) = Place::new("stash_by_hash") else { return };
    let repo = project(&place);
    for (text, words) in [("first", "first"), ("second", "second")] {
        place.write(&repo, "a.txt", &format!("{text}\n"));
        stash::save(&repo, Some(words), true).unwrap();
    }
    let both = stashes(&repo).unwrap();
    assert_eq!(both.iter().map(Stash::title).collect::<Vec<_>>(), ["second", "first"]);
    assert_eq!(both.iter().map(|stash| stash.index).collect::<Vec<_>>(), [0, 1]);
    let first = both[1].clone();

    // A third one is made after the list was read: the first is no more at place 1.
    place.write(&repo, "a.txt", "third\n");
    stash::save(&repo, Some("third"), true).unwrap();
    assert_eq!(stashes(&repo).unwrap().iter().position(|stash| stash.oid == first.oid), Some(2));
    stash::drop(&repo, &first.oid, true).unwrap();
    assert_eq!(stashes(&repo).unwrap().iter().map(Stash::title).collect::<Vec<_>>(), ["third", "second"], "the one that was looked at is the one that went");

    // A short hash of seven digits is the same stash; a place typed by a person is the place it has now.
    let second = stashes(&repo).unwrap()[1].clone();
    assert_eq!(stash::apply(&repo, &second.oid[..7]).unwrap().oid, second.oid);
    place.git(&repo, &["checkout", "-q", "--", "a.txt"]);
    assert_eq!(stash::drop(&repo, "0", true).unwrap().title(), "third");
    assert_eq!(stashes(&repo).unwrap().iter().map(Stash::title).collect::<Vec<_>>(), ["second"]);
}

#[test]
fn nothing_changed_is_nothing_to_stash_and_a_new_file_counts_only_when_it_is_taken() {
    let Some(place) = Place::new("stash_nothing") else { return };
    let repo = project(&place);
    assert_eq!(stash::save(&repo, None, true), Err(Error::NothingToStash));
    assert_eq!(stashes(&repo).unwrap(), [], "nothing was made");
    // A file that is ignored is left where it is, and is no change.
    place.write(&repo, ".gitignore", "*.log\n");
    place.save(&repo, "Ignore logs");
    place.write(&repo, "x.log", "noise\n");
    assert_eq!(stash::save(&repo, None, true), Err(Error::NothingToStash));
    // A new file is a change when new files are taken, and none when they are not.
    place.write(&repo, "new.txt", "new\n");
    assert_eq!(stash::save(&repo, None, false), Err(Error::NothingToStash));
    assert!(repo.join("new.txt").exists());
    let made = stash::save(&repo, None, true).unwrap();
    assert_eq!(made.title(), "Changes on main", "no words given: git's own, and the list says where it was made");
    assert!(made.message.starts_with("WIP on main: "), "{made:?}");
    assert!(!repo.join("new.txt").exists());
    assert!(repo.join("x.log").exists(), "an ignored file is not taken");
}

#[test]
fn a_stash_that_clashes_with_what_is_changed_now_is_told_as_a_conflict_and_is_kept() {
    let Some(place) = Place::new("stash_clash") else { return };
    let repo = project(&place);
    place.write(&repo, "a.txt", "one\ntwo from the stash\nthree\n");
    let made = stash::save(&repo, Some("clash"), true).unwrap();
    place.write(&repo, "a.txt", "one\ntwo from the branch\nthree\n");
    place.save(&repo, "Another change of the same line");
    assert_eq!(stash::apply(&repo, &made.oid), Err(Error::Conflicts));
    assert_eq!(stashes(&repo).unwrap().len(), 1, "a stash that clashed is kept");
    assert!(status(&repo).unwrap().conflicted().next().is_some(), "the clash is in the folder, to be settled as any other");

    // Changes that git will not write over are `Dirty`, and nothing is written.
    place.git(&repo, &["checkout", "-q", "HEAD", "--", "a.txt"]);
    place.git(&repo, &["reset", "-q", "--hard"]);
    place.write(&repo, "a.txt", "one\nsomething else\nthree\n");
    assert!(matches!(stash::apply(&repo, &made.oid), Err(Error::Dirty { .. }) | Err(Error::Conflicts)), "what is changed is not written over");
    assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "one\nsomething else\nthree\n");
}

#[test]
fn a_stash_that_is_not_in_the_list_is_told_and_no_odd_word_is_taken_for_one() {
    let Some(place) = Place::new("stash_missing") else { return };
    let repo = project(&place);
    place.write(&repo, "a.txt", "changed\n");
    let made = stash::save(&repo, None, true).unwrap();
    for word in ["", "  ", "1", "99", "abc", "abcdef", "-1", "--all", "stash@{0}", "stash@{0}; rm -rf", "0x", &"a".repeat(65), "HEAD", "main"] {
        assert!(matches!(stash::apply(&repo, word), Err(Error::NoSuchStash { .. })), "{word:?} is no stash");
        assert!(matches!(stash::drop(&repo, word, true), Err(Error::NoSuchStash { .. })), "{word:?} is no stash to drop");
    }
    // A hash that is not any stash's, in the words of the list that a person reads.
    let other = if made.oid.starts_with('0') { "1234567" } else { "0000000" };
    let told = stash::apply(&repo, other).unwrap_err().to_string();
    assert!(told.contains("no stash") && told.contains(other), "{told}");
    assert_eq!(stashes(&repo).unwrap().len(), 1, "nothing that was refused did anything");
}

#[test]
fn the_list_is_read_in_both_of_gits_words_for_a_stash_and_a_folder_with_none_has_an_empty_list() {
    let said = "aaaaaaaaaaaa1111\x1f1700000100\x1fOn feat/x: some words\x1e\nbbbbbbbbbbbb2222\x1f1700000000\x1fWIP on main: 1a2b3c4 Subject of the last commit\x1e\ncccccccccccc3333\x1f5\x1fa stash with a name that has no branch\x1e";
    let found = stash::stashes_in(said);
    assert_eq!(found.len(), 3);
    assert_eq!(found.iter().map(|stash| stash.index).collect::<Vec<_>>(), [0, 1, 2]);
    assert_eq!(found.iter().map(|stash| stash.branch.as_deref()).collect::<Vec<_>>(), [Some("feat/x"), Some("main"), None]);
    assert_eq!(found.iter().map(Stash::title).collect::<Vec<_>>(), ["some words", "Changes on main", "a stash with a name that has no branch"]);
    assert_eq!(found[0].time, 1_700_000_100);
    assert_eq!(found[0].short, "aaaaaaa");
    // `On main: ` with nothing after it is a stash that was given no words.
    let empty = stash::stashes_in("dddddddddddd4444\x1f1\x1fOn main: \x1e");
    assert_eq!(empty[0].title(), "Changes on main");

    let Some(place) = Place::new("stash_none") else { return };
    let repo = place.repo("empty");
    assert_eq!(stashes(&repo).unwrap(), [], "a project with no commit has none");
    assert_eq!(stashes(&place.dir.join("nowhere")), Err(Error::NotARepo));
}

/// The command line, in a project: `(how it ended, out, err)`.
fn git_in(root: &Path, words: &[&str]) -> (i32, String, String) {
    let mut all = vec!["--root".to_string(), root.display().to_string()];
    all.extend(words.iter().map(|word| word.to_string()));
    super::cli::answer(&all)
}

/// The same as one line of JSON.
fn json_in(root: &Path, words: &[&str]) -> (i32, serde_json::Value) {
    let mut all = vec!["--json"];
    all.extend_from_slice(words);
    let (code, out, err) = git_in(root, &all);
    assert!(err.is_empty(), "{err}");
    assert_eq!(out.lines().count(), 1, "one line of JSON: {out:?}");
    (code, serde_json::from_str(&out).unwrap())
}

#[test]
fn the_command_line_puts_changes_aside_lists_them_brings_them_back_and_drops_one_only_with_a_yes() {
    let Some(place) = Place::new("stash_cli") else { return };
    let repo = project(&place);
    place.write(&repo, "a.txt", "one\ntwo\nthree\nchanged\n");
    place.write(&repo, "new.txt", "new\n");

    let (code, said) = json_in(&repo, &["stash", "save", "-m", "half  done"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!((said["ok"].clone(), said["stash"]["index"].clone(), said["stash"]["branch"].clone()), (true.into(), 0.into(), "main".into()));
    assert_eq!(said["stash"]["message"], "On main: half done");
    assert_eq!(said["status"]["files"], serde_json::json!([]), "the folder is as the last commit has it, and the status that comes with it says so");
    let oid = said["stash"]["oid"].as_str().unwrap().to_string();

    let (_, said) = json_in(&repo, &["stash"]);
    assert_eq!(said["stashes"].as_array().unwrap().len(), 1);
    assert_eq!(said["stashes"][0]["oid"], oid.as_str());
    assert_eq!(git_in(&repo, &["stash", "list"]).1, format!("0 {} half done\n", &oid[..7]));
    assert_eq!(git_in(&repo, &["stash"]).1, git_in(&repo, &["stash", "list"]).1, "no word is the list");

    // Nothing changed is its own answer, in words and as a kind.
    let (code, said) = json_in(&repo, &["stash", "save"]);
    assert_eq!((code, said["error"]["kind"].as_str()), (1, Some("nothing_to_stash")));
    assert_eq!(git_in(&repo, &["stash", "save"]), (1, String::new(), "cursio git: nothing has changed, so there is nothing to stash\n".to_string()));

    let (code, said) = json_in(&repo, &["stash", "apply", &oid[..10]]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(said["stash"]["oid"], oid.as_str());
    assert_eq!(said["status"]["files"].as_array().unwrap().len(), 2, "the changed file and the new one are back");
    assert_eq!(stashes(&repo).unwrap().len(), 1, "applying keeps it");

    let (code, _, err) = git_in(&repo, &["stash", "drop", "0"]);
    assert_eq!((code, err.as_str()), (1, "cursio git: that cannot be taken back, and was not confirmed\n"));
    assert_eq!(stashes(&repo).unwrap().len(), 1);
    let (code, said) = json_in(&repo, &["stash", "drop", "--yes", "0"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(said["dropped"]["oid"], oid.as_str());
    assert_eq!(stashes(&repo).unwrap(), []);

    // A tracked-only stash leaves a new file where it is.
    let (code, said) = json_in(&repo, &["stash", "save", "--tracked"]);
    assert_eq!(code, 0, "{said}");
    assert!(repo.join("new.txt").exists(), "--tracked leaves the new file");
    assert_eq!(said["status"]["files"].as_array().unwrap().len(), 1, "only the new file is still there");

    for words in [
        &["stash", "frobnicate"][..],
        &["stash", "apply"],
        &["stash", "drop", "1", "2"],
        &["stash", "save", "words"],
        &["stash", "list", "x"],
        &["stash", "save", "--wat"],
        &["stash", "save", "-m"],
    ] {
        let (code, _, err) = git_in(&repo, words);
        assert_eq!(code, 2, "{words:?}: {err}");
    }
}
