//! The tags (`tags`): each test runs real git on a throwaway repository that the test makes, with a person of its own to commit as.

use super::tests::Place;
use super::*;
use std::path::PathBuf;

/// A project with two commits on `main`.
fn project(place: &Place) -> (PathBuf, Oid, Oid) {
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let first = place.save(&repo, "First");
    place.write(&repo, "a.txt", "one\ntwo\n");
    let second = place.save(&repo, "Second");
    (repo, first, second)
}

fn names(all: &[Tag]) -> Vec<String> {
    let mut names: Vec<String> = all.iter().map(|tag| tag.name.clone()).collect();
    names.sort();
    names
}

#[test]
fn a_tag_is_made_at_the_commit_the_folder_is_on_listed_and_taken_away_and_the_commit_stays() {
    let Some(place) = Place::new("tags_round") else { return };
    let (repo, first, second) = project(&place);
    assert_eq!(tags(&repo).unwrap(), [], "a project with no tag has none");

    let made = tags::tag_new(&repo, "v1", None).unwrap();
    assert_eq!((made.name.as_str(), made.oid.as_str(), made.annotated, made.here), ("v1", second.as_str(), false, true));
    assert_eq!((made.short.as_str(), made.subject.as_str()), (&second[..7], "Second"), "a plain tag says what its commit says");
    assert!(made.time > 1_600_000_000, "{made:?}");
    assert_eq!(place.git(&repo, &["rev-parse", "refs/tags/v1"]), second);

    // An older tag of the person's own is told as being where it is, and not here.
    place.git(&repo, &["tag", "old", &first]);
    let all = tags(&repo).unwrap();
    assert_eq!(names(&all), ["old", "v1"]);
    let old = all.iter().find(|tag| tag.name == "old").unwrap();
    assert_eq!((old.oid.as_str(), old.here, old.subject.as_str()), (first.as_str(), false, "First"));

    // Taken away only with a yes; the commit stays, and what it was is said.
    assert_eq!(tags::tag_delete(&repo, "v1", false), Err(Error::NotConfirmed));
    assert_eq!(names(&tags(&repo).unwrap()), ["old", "v1"], "no yes, nothing done");
    let gone = tags::tag_delete(&repo, "v1", true).unwrap();
    assert_eq!((gone.name.as_str(), gone.oid.as_str()), ("v1", second.as_str()));
    assert_eq!(names(&tags(&repo).unwrap()), ["old"]);
    assert_eq!(place.git(&repo, &["rev-parse", "HEAD"]), second, "the commit is where it was");
    assert_eq!(tags::tag_delete(&repo, "v1", true), Err(Error::NoSuchTag { name: "v1".into() }));
}

#[test]
fn a_tag_with_words_is_an_annotated_one_and_is_told_by_its_own_words_and_its_commit() {
    let Some(place) = Place::new("tags_annotated") else { return };
    let (repo, _, second) = project(&place);
    let made = tags::tag_new(&repo, "release/2", Some("  Release   two\n\nwith notes ")).unwrap();
    assert_eq!((made.annotated, made.oid.as_str(), made.here), (true, second.as_str(), true), "the tag follows to its commit: {made:?}");
    assert_eq!(made.subject, "Release two with notes", "its own words, as one line");
    assert_eq!(place.git(&repo, &["cat-file", "-t", "refs/tags/release/2"]), "tag");
    // Words that are only spaces make a plain tag.
    let plain = tags::tag_new(&repo, "plain", Some(" \n ")).unwrap();
    assert!(!plain.annotated);
    assert_eq!(tags::tag_delete(&repo, "release/2", true).unwrap().name, "release/2");
    assert_eq!(names(&tags(&repo).unwrap()), ["plain"]);
}

#[test]
fn a_tag_that_is_there_is_not_moved_and_a_name_that_cannot_be_a_tag_is_refused_before_git_is_asked() {
    let Some(place) = Place::new("tags_names") else { return };
    let (repo, first, _) = project(&place);
    place.git(&repo, &["tag", "v1", &first]);
    // The name is taken: the tag stays on the commit it names, though the folder is on another now.
    assert_eq!(tags::tag_new(&repo, "v1", None), Err(Error::TagExists { name: "v1".into() }));
    assert_eq!(place.git(&repo, &["rev-parse", "refs/tags/v1"]), first);
    assert!(tags::tag_new(&repo, "v1", Some("again")).is_err(), "words do not make it another");

    for name in ["", "-x", "--force", "a b", "a..b", "a~1", "a^", "a:b", "a?", "a*", "a[", "a\\b", "HEAD", "v1.lock", "a//b", ".hidden", "a/.b", "a/", "end.", "x\ny", "a@{b"] {
        assert!(matches!(tags::tag_new(&repo, name, None), Err(Error::BadTag { .. })), "{name:?} is no tag name");
        assert!(matches!(tags::tag_delete(&repo, name, true), Err(Error::BadTag { .. })), "{name:?} is no tag name to take away");
    }
    assert_eq!(names(&tags(&repo).unwrap()), ["v1"], "nothing that was refused made or took away anything");
    // The words that say it: a tag, not a branch.
    let told = tags::tag_new(&repo, "a b", None).unwrap_err().to_string();
    assert_eq!(told, "not a tag name: a b");
    assert_eq!(Error::TagExists { name: "v1".into() }.to_string(), "there is a tag v1 already");
    // A folder of tags is no tag, and a name with a slash in it is one.
    place.git(&repo, &["tag", "rel/1", &first]);
    assert_eq!(tags::tag_delete(&repo, "rel", true), Err(Error::NoSuchTag { name: "rel".into() }));
    assert_eq!(tags::tag_delete(&repo, "rel/1", true).unwrap().name, "rel/1");
}

#[test]
fn a_project_with_no_commit_has_no_tags_and_cannot_be_given_one_and_a_folder_that_is_no_repository_says_so() {
    let Some(place) = Place::new("tags_empty") else { return };
    let repo = place.repo("empty");
    assert_eq!(tags(&repo).unwrap(), []);
    assert!(tags::tag_new(&repo, "v1", None).is_err(), "there is no commit to name");
    assert_eq!(tags(&repo).unwrap(), []);
    assert_eq!(tags(&place.dir.join("nowhere")), Err(Error::NotARepo));
}

#[test]
fn what_for_each_ref_says_is_read_into_tags_in_both_kinds_and_what_is_not_a_tag_is_left_out() {
    let said = concat!(
        "refs/tags/v2\x1ftag\x1faaaa0000aaaa0000\x1fcccc1111cccc1111\x1f1700000200\x1fRelease two\x1e\n",
        "refs/tags/v1\x1fcommit\x1fbbbb2222bbbb2222\x1f\x1f1700000100\x1fFirst\x1e\n",
        "refs/heads/not-a-tag\x1fcommit\x1fdddd3333dddd3333\x1f\x1f1\x1fx\x1e\n",
        "refs/tags/\x1fcommit\x1feeee4444eeee4444\x1f\x1f1\x1fnameless\x1e\n",
        "refs/tags/tree\x1ftag\x1fffff5555ffff5555\x1f\x1f1\x1fpoints at nothing we know\x1e"
    );
    let found = tags::tags_in(said, Some("cccc1111cccc1111"));
    assert_eq!(found.iter().map(|tag| tag.name.as_str()).collect::<Vec<_>>(), ["v2", "v1"], "in the order git said them");
    assert_eq!((found[0].annotated, found[0].oid.as_str(), found[0].short.as_str(), found[0].here), (true, "cccc1111cccc1111", "cccc111", true));
    assert_eq!((found[1].annotated, found[1].oid.as_str(), found[1].here, found[1].time), (false, "bbbb2222bbbb2222", false, 1_700_000_100));
    assert_eq!(found[0].subject, "Release two");
    // With no commit to be on, no tag is here.
    assert!(tags::tags_in(said, None).iter().all(|tag| !tag.here));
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
fn the_command_line_lists_tags_names_the_commit_and_takes_a_name_away_only_with_a_yes() {
    let Some(place) = Place::new("tag_cli") else { return };
    let (repo, _first, second) = project(&place);

    let (code, said) = json_in(&repo, &["tag", "new", "v1"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!((said["ok"].clone(), said["tag"]["name"].clone(), said["tag"]["here"].clone()), (true.into(), "v1".into(), true.into()));
    assert_eq!(said["tag"]["oid"], second.as_str());
    let (code, said) = json_in(&repo, &["tag", "new", "-m", "the  first   release", "v2"]);
    assert_eq!((code, said["tag"]["annotated"].clone(), said["tag"]["subject"].clone()), (0, true.into(), "the first release".into()));

    let (_, said) = json_in(&repo, &["tag"]);
    assert_eq!(said["tags"].as_array().unwrap().len(), 2);
    let text = git_in(&repo, &["tag", "list"]).1;
    assert_eq!(text.lines().count(), 2, "{text}");
    assert!(text.contains(&format!("{} v1 (here)", &second[..7])), "{text}");
    assert_eq!(git_in(&repo, &["tag"]).1, text, "no word is the list");

    // A name that is a tag already is not moved, and a name that is an option is no name.
    let (code, said) = json_in(&repo, &["tag", "new", "v1"]);
    assert_eq!((code, said["error"]["kind"].as_str()), (1, Some("tag_exists")));
    let (code, said) = json_in(&repo, &["tag", "new", "--", "-x"]);
    assert_eq!((code, said["error"]["kind"].as_str()), (1, Some("bad_tag")));
    assert_eq!(tags(&repo).unwrap().len(), 2);

    let (code, _, err) = git_in(&repo, &["tag", "delete", "v1"]);
    assert_eq!((code, err.as_str()), (1, "cursio git: that cannot be taken back, and was not confirmed\n"));
    assert_eq!(tags(&repo).unwrap().len(), 2);
    let (code, said) = json_in(&repo, &["tag", "delete", "--yes", "v1"]);
    assert_eq!((code, said["deleted"]["name"].clone()), (0, "v1".into()));
    assert_eq!(said["deleted"]["oid"], second.as_str());
    let (code, said) = json_in(&repo, &["tag", "delete", "--yes", "v1"]);
    assert_eq!((code, said["error"]["kind"].as_str()), (1, Some("no_such_tag")));

    for words in [
        &["tag", "frobnicate"][..],
        &["tag", "new"],
        &["tag", "new", "a", "b"],
        &["tag", "delete", "--yes"],
        &["tag", "list", "x"],
        &["tag", "new", "--wat", "x"],
        &["tag", "new", "-m"],
    ] {
        let (code, _, err) = git_in(&repo, words);
        assert_eq!(code, 2, "{words:?}: {err}");
    }
}
