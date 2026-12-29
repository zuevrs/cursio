//! More of what a person's own git configuration changes in what `gitops` writes and reads, each on a real repository whose home is the test's own: the words of a
//! commit (`commit.cleanup`, `i18n.commitEncoding`), the names that the graph reads (`log.decorate`), the files of a folder of a bigger repository (`diff.relative`), what a pull
//! says (`color.ui`), the first commit of a file (`log.showRoot`), and a branch that a tag has the name of.

use super::config_leak_tests::person_adds;
use super::tests::Place;
use super::*;

#[test]
fn the_words_of_a_commit_are_kept_as_they_were_given_whatever_cleanup_and_encoding_a_person_has_set() {
    let Some(place) = Place::new("leak_words") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "One");
    // `commit.cleanup = strip` cuts every line that begins with `#` out of a message, one that is given whole too, and `i18n.commitEncoding` has the words marked as another
    // encoding than the one they are written in: the heading and the issue are lost to the first, and the letters to the second, when the commit is read back.
    person_adds(&place, "[commit]\n\tcleanup = strip\n[i18n]\n\tcommitEncoding = ISO-8859-1\n");
    let message = "Add the thing\n\n# Why\n#42 asked for it\nBecause: caf\u{e9}, and \u{fc}n\u{ef}";
    place.write(&repo, "a.txt", "two\n");
    stage(&repo, &["a.txt".to_string()]).unwrap();
    commit(&repo, message, false).unwrap();
    assert_eq!(head_message(&repo).unwrap(), message);

    // An amend begins from those words and puts them back the same way.
    let amended = format!("{message}\nAnd more: na\u{ef}ve");
    commit(&repo, &amended, true).unwrap();
    assert_eq!(head_message(&repo).unwrap(), amended);

    // The commit of chosen paths says its words in the same way.
    place.write(&repo, "b.txt", "new\n");
    let by_path = "Only this one\n\n# Not the other\nBecause: r\u{e9}sum\u{e9}";
    commit_paths(&repo, by_path, &["b.txt".to_string()]).unwrap();
    assert_eq!(head_message(&repo).unwrap(), by_path);
}

#[test]
fn the_names_in_the_graph_are_the_short_ones_whatever_decoration_the_person_has_git_write() {
    let Some(place) = Place::new("leak_decorate") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.write(&repo, "a.txt", "one\ntwo\n");
    place.save(&repo, "Second line");
    // With `log.decorate` as `full` git writes `refs/heads/feat` where it writes `feat`.
    person_adds(&place, "[log]\n\tdecorate = full\n");
    let found = graph::graph(&repo, "main").unwrap();
    assert_eq!(found.branch.as_deref(), Some("feat"));
    assert_eq!(found.rows.first().map(|row| row.refs.clone()), Some(vec!["feat".to_string()]));
    assert_eq!(found.rows.last().map(|row| row.refs.clone()), Some(vec!["main".to_string()]));
}

#[test]
fn the_files_of_a_branch_in_a_folder_of_a_bigger_repository_are_named_from_the_top_whatever_diff_relative_says() {
    let Some(place) = Place::new("leak_relative") else { return };
    let repo = place.repo("big");
    place.write(&repo, "app/src/lib.rs", "one\n");
    place.write(&repo, "other/notes.txt", "notes\n");
    place.save(&repo, "First");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.write(&repo, "app/src/lib.rs", "one\ntwo\n");
    place.write(&repo, "other/notes.txt", "notes\nmore\n");
    place.save(&repo, "Second");
    // `diff.relative` has a diff name its files from the folder it is run in, and leave out the files that are outside it: the names of `status` are from the top.
    person_adds(&place, "[diff]\n\trelative = true\n");
    let found = branch_changes_against(&repo.join("app"), "main").unwrap();
    let mut names: Vec<&str> = found.files.iter().map(|file| file.path.as_str()).collect();
    names.sort();
    assert_eq!(names, ["app/src/lib.rs", "other/notes.txt"]);
}

#[test]
fn what_a_pull_says_has_no_colour_codes_whatever_colour_the_person_has_set() {
    let Some(place) = Place::new("leak_colour") else { return };
    let remote = place.bare("remote.git");
    let ann = place.repo("ann");
    place.git(&ann, &["remote", "add", "origin", &remote.display().to_string()]);
    place.write(&ann, "a.txt", "one\n");
    place.save(&ann, "one");
    push(&ann, true).unwrap();
    let bob = place.clone_of(&remote, "bob");
    place.write(&ann, "a.txt", "one\ntwo\n");
    place.save(&ann, "two");
    push(&ann, false).unwrap();
    // `color.ui` as `always` has git put escape codes into the lines of what a pull changed, where nobody looks at a terminal.
    person_adds(&place, "[color]\n\tui = always\n");
    let pulled = pull_ff_only(&bob).unwrap();
    assert!(!pulled.up_to_date && !pulled.output.contains('\u{1b}'), "{:?}", pulled.output);
}

#[test]
fn the_history_of_a_file_has_its_first_commit_whatever_show_root_a_person_has_set() {
    let Some(place) = Place::new("leak_show_root") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "First");
    place.write(&repo, "a.txt", "two\n");
    place.save(&repo, "Second");
    // `log.showRoot` as false has git leave the first commit of a project out of a log that names files.
    person_adds(&place, "[log]\n\tshowRoot = false\n");
    let found = history::file_log(&repo, "a.txt", 10).unwrap();
    let subjects: Vec<&str> = found.iter().map(|made| made.commit.subject.as_str()).collect();
    assert_eq!(subjects, ["Second", "First"]);
}

#[test]
fn a_branch_that_a_tag_has_the_name_of_is_listed_and_gone_to_by_its_own_name() {
    let Some(place) = Place::new("leak_branch_tag") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "One");
    // Where a tag has the name of a branch, git writes the branch as `heads/v1` when it shortens it, and `git checkout heads/v1` leaves HEAD on no branch.
    place.git(&repo, &["tag", "v1"]);
    place.git(&repo, &["branch", "v1"]);
    let names: Vec<String> = branches(&repo).unwrap().into_iter().map(|branch| branch.name).collect();
    assert!(names.iter().any(|name| name == "v1") && names.iter().all(|name| !name.starts_with("heads/")), "{names:?}");

    switch(&repo, "v1").unwrap();
    assert_eq!(place.git(&repo, &["symbolic-ref", "-q", "HEAD"]), "refs/heads/v1", "HEAD is on the branch, and not on the commit that it is at");
    assert_eq!(halfway::head_branch(&repo).as_deref(), Some("v1"));

    // A Task is made from the same names: the branch that the folder is on, and the branches that it can be made from.
    let project = crate::worktree::look(&repo).unwrap();
    assert_eq!(project.branch.as_deref(), Some("v1"));
    assert!(project.branches.iter().any(|name| name == "v1") && project.branches.iter().all(|name| !name.starts_with("heads/")), "{:?}", project.branches);
}
