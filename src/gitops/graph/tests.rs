use super::*;
use crate::gitops::tests::Place;
use serde_json::Value;
use std::path::PathBuf;

// ---- a log that is written by hand ----------------------------------------------------

/// The hash of commit number `number`: forty letters, so that a canned log can name its commits by number.
fn oid(number: u32) -> String {
    format!("{number:040x}")
}

/// One commit as `git log` says it in the format that `graph` asks for. Its short hash is the last seven letters of its hash.
fn record(side: char, number: u32, parents: &[u32], committed: i64, subject: &str, names: &str) -> String {
    let parents: Vec<String> = parents.iter().map(|parent| oid(*parent)).collect();
    format!("{side}\x1f{}\x1f{}\x1f{}\x1fSam\x1f{committed}\x1f{committed}\x1f{subject}\x1f{names}\x1e\n", oid(number), &oid(number)[33..], parents.join(" "))
}

/// The numbers of the rows' commits.
fn numbers(found: &Graph) -> Vec<u32> {
    found.rows.iter().map(|row| u32::from_str_radix(&row.commit.oid[32..], 16).unwrap()).collect()
}

fn lanes(found: &Graph) -> Vec<Lane> {
    found.rows.iter().map(|row| row.lane).collect()
}

fn forks(found: &Graph) -> Vec<bool> {
    found.rows.iter().map(|row| row.fork).collect()
}

#[test]
fn a_branch_that_went_straight_on_is_its_own_commits_over_the_one_where_it_left_the_base() {
    let said = [
        record('>', 3, &[2], 300, "third", "HEAD -> feat, origin/feat"),
        record('>', 2, &[1], 200, "second", ""),
        record('-', 1, &[0], 100, "start", "origin/main, main"),
    ]
    .concat();
    let found = read(&said, "main", false);
    assert_eq!(found.branch.as_deref(), Some("feat"));
    assert_eq!(numbers(&found), [3, 2, 1]);
    assert_eq!(lanes(&found), [Lane::Branch, Lane::Branch, Lane::Base]);
    assert_eq!(forks(&found), [false, false, true]);
    assert_eq!(found.rows[0].refs, ["feat"]);
    assert!(found.rows[1].refs.is_empty());
    assert_eq!(found.rows[2].refs, ["main"]);
    assert_eq!(found.rows[0].parents, [oid(2)]);
    assert_eq!(found.rows[2].parents, [oid(0)], "the parents are told also where the parent is not a row");
    assert_eq!((found.earlier, found.capped), (0, false));
    assert_eq!(found.rows[0].commit.subject, "third");
    assert_eq!((found.rows[0].commit.author.as_str(), found.rows[0].commit.time, found.rows[0].commit.short.as_str()), ("Sam", 300, "0000003"));
}

#[test]
fn a_base_that_moved_on_has_a_lane_of_its_own_and_the_two_are_told_apart_by_time_not_by_the_order_of_the_log() {
    // The log in no order that means anything: the boundary first, the sides mixed.
    let said = [
        record('-', 1, &[0], 100, "start", "main"),
        record('>', 4, &[3], 400, "branch two", "HEAD -> feat"),
        record('<', 5, &[2], 500, "base two", "origin/main"),
        record('>', 3, &[1], 200, "branch one", ""),
        record('<', 2, &[1], 300, "base one", ""),
    ]
    .concat();
    let found = read(&said, "origin/main", false);
    assert_eq!(numbers(&found), [5, 4, 2, 3, 1]);
    assert_eq!(lanes(&found), [Lane::Base, Lane::Branch, Lane::Base, Lane::Branch, Lane::Base]);
    assert_eq!(forks(&found), [false, false, false, false, true]);
    assert_eq!(found.rows[0].refs, ["origin/main"], "the base is named as it was asked for");
    assert!(found.rows[4].refs.is_empty(), "main is not the base that was asked for here");
}

#[test]
fn a_merge_of_the_base_is_a_row_with_two_parents_and_the_fork_is_the_newest_commit_that_both_have() {
    // The base moved on once (commit 2), and the branch took it in with a merge (5). Both 2 and 1 are on the boundary, and the fork is
    // 2: the merge base of the two now. Commit 1 is under it.
    let said = [
        record('>', 5, &[4, 2], 500, "merge main", "HEAD -> feat"),
        record('>', 4, &[1], 400, "branch", ""),
        record('-', 2, &[1], 200, "base", "main"),
        record('-', 1, &[0], 100, "start", ""),
    ]
    .concat();
    let found = read(&said, "main", false);
    assert_eq!(numbers(&found), [5, 4, 2, 1]);
    assert_eq!(lanes(&found), [Lane::Branch, Lane::Branch, Lane::Base, Lane::Base]);
    assert_eq!(forks(&found), [false, false, true, false]);
    assert_eq!(found.rows[0].parents, [oid(4), oid(2)], "the second parent is the one that came in");
}

#[test]
fn a_clock_that_ran_fast_does_not_put_a_parent_over_its_child() {
    // Commit 1 says it is from the future, and commit 3 is a newer one of the base's: the child still comes before its parent.
    let said = [record('>', 2, &[1], 100, "child", "HEAD -> feat"), record('-', 1, &[0], 900, "parent", "main"), record('<', 3, &[1], 500, "base", "")].concat();
    let found = read(&said, "main", false);
    assert_eq!(numbers(&found), [3, 2, 1]);
    assert_eq!(forks(&found), [false, false, true]);
}

#[test]
fn a_tie_in_time_goes_to_the_commit_that_git_said_first() {
    let said = [record('<', 3, &[1], 100, "a", ""), record('>', 2, &[1], 100, "b", "HEAD -> feat"), record('-', 1, &[0], 50, "start", "")].concat();
    assert_eq!(numbers(&read(&said, "main", false)), [3, 2, 1]);
    let said = [record('>', 2, &[1], 100, "b", "HEAD -> feat"), record('<', 3, &[1], 100, "a", ""), record('-', 1, &[0], 50, "start", "")].concat();
    assert_eq!(numbers(&read(&said, "main", false)), [2, 3, 1]);
}

#[test]
fn six_rows_at_most_and_a_count_of_the_rest() {
    // Nine commits of the branch over the fork: ten in all.
    let mut said = String::new();
    for number in (1..=9).rev() {
        said.push_str(&record('>', number, &[number - 1], i64::from(number) * 100, "work", if number == 9 { "HEAD -> feat" } else { "" }));
    }
    said.push_str(&record('-', 0, &[], 0, "start", "main"));
    let found = read(&said, "main", false);
    assert_eq!(numbers(&found), [9, 8, 7, 6, 5, 4]);
    assert_eq!(found.earlier, 4, "3, 2, 1 and the fork are after the six");
    assert!(!found.capped);
    // Exactly six is six and nothing more.
    let mut said = String::new();
    for number in (1..=5).rev() {
        said.push_str(&record('>', number, &[number - 1], i64::from(number) * 100, "work", ""));
    }
    said.push_str(&record('-', 0, &[], 0, "start", "main"));
    let found = read(&said, "main", false);
    assert_eq!((found.rows.len(), found.earlier), (6, 0));
}

#[test]
fn a_log_that_hit_its_limit_has_no_boundary_rows_and_says_it_was_capped() {
    // `-n` stopped the walk after READ commits, and git calls the commit that it did not get to a boundary. It is not where the lanes parted.
    let mut said = String::new();
    for number in (1..=READ as u32).rev() {
        said.push_str(&record('>', number, &[number - 1], i64::from(number), "work", if number == READ as u32 { "HEAD -> feat" } else { "" }));
    }
    said.push_str(&record('-', 0, &[], 0, "cut", ""));
    let found = read(&said, "main", false);
    assert!(found.capped);
    assert!(forks(&found).iter().all(|fork| !fork));
    assert_eq!(found.rows.len(), MOST_ROWS);
    assert_eq!(found.earlier, READ - MOST_ROWS, "what was read, not what there is");
    assert_eq!(numbers(&found)[0], READ as u32);
    // One short of the limit is not capped, and the boundary is a row.
    let mut said = String::new();
    for number in (1..READ as u32).rev() {
        said.push_str(&record('>', number, &[number - 1], i64::from(number), "work", ""));
    }
    said.push_str(&record('-', 0, &[], 0, "start", ""));
    let found = read(&said, "main", false);
    assert!(!found.capped);
    assert_eq!(found.earlier, READ - MOST_ROWS);
    // Output that was cut short is capped too.
    let found = read(&[record('>', 2, &[1], 2, "work", ""), record('-', 1, &[0], 1, "start", "")].concat(), "main", true);
    assert!(found.capped);
    assert_eq!(numbers(&found), [2], "and no boundary");
}

#[test]
fn only_the_names_of_the_branch_and_of_the_base_are_kept_and_the_branch_comes_first() {
    let names = "HEAD -> feat, origin/feat, tag: v1, lena/work, main, origin/main, origin/HEAD";
    let said = [record('>', 2, &[1], 200, "work", names), record('-', 1, &[0], 100, "start", "main, origin/main, other")].concat();
    let found = read(&said, "main", false);
    assert_eq!(found.rows[0].refs, ["feat", "main"]);
    assert_eq!(found.rows[1].refs, ["main"]);
    let found = read(&said, "origin/main", false);
    assert_eq!(found.rows[0].refs, ["feat", "origin/main"]);
    assert_eq!(found.rows[1].refs, ["origin/main"]);
    // A name that is both is told once.
    let said = [record('>', 2, &[1], 200, "work", "HEAD -> main"), record('-', 1, &[0], 100, "start", "")].concat();
    assert_eq!(read(&said, "main", false).rows[0].refs, ["main"]);
}

#[test]
fn a_head_that_is_on_no_branch_has_no_branch_name() {
    let said = [record('>', 2, &[1], 200, "work", "HEAD, tag: v2"), record('-', 1, &[0], 100, "start", "main")].concat();
    let found = read(&said, "main", false);
    assert_eq!(found.branch, None);
    assert!(found.rows[0].refs.is_empty());
}

#[test]
fn what_is_not_a_commit_is_skipped_and_the_rest_is_read() {
    let good = record('>', 2, &[1], 200, "work", "HEAD -> feat");
    let said = format!(
        "\n\x1e\nnonsense\x1e\n>\x1f\x1e\n>\x1fnot-a-hash\x1f\x1f\x1f\x1fSam\x1f1\x1f1\x1fsubject\x1f\x1e\n?\x1f{}\x1fabc\x1f\x1fSam\x1f1\x1f1\x1fs\x1f\x1e\n{good}>\x1f{}\x1f",
        oid(7),
        oid(8)
    );
    let found = read(&said, "main", false);
    assert_eq!(numbers(&found), [2]);
    assert!(read("", "main", false).rows.is_empty());
    assert!(read("\x1e\x1e\x1e", "main", false).rows.is_empty());
}

#[test]
fn the_same_commit_twice_is_one_row() {
    let said = [record('>', 2, &[1], 200, "work", "HEAD -> feat"), record('>', 2, &[1], 200, "work", "HEAD -> feat"), record('-', 1, &[0], 100, "start", "")].concat();
    assert_eq!(numbers(&read(&said, "main", false)), [2, 1]);
}

#[test]
fn a_subject_with_the_field_separator_in_it_keeps_it() {
    let said = [record('>', 2, &[1], 200, "a\u{1f}b", "HEAD -> feat"), record('-', 1, &[0], 100, "start", "")].concat();
    let found = read(&said, "main", false);
    assert_eq!(found.rows[0].commit.subject, "a\u{1f}b");
    assert_eq!(found.branch.as_deref(), Some("feat"));
}

#[test]
fn a_time_that_cannot_be_read_is_zero_and_the_commit_is_still_a_row() {
    let said = format!(">\x1f{}\x1f0000003\x1f\x1fSam\x1fsoon\x1fwhen\x1fsubject\x1fHEAD -> feat\x1e\n", oid(3));
    let found = read(&said, "main", false);
    assert_eq!(numbers(&found), [3]);
    assert_eq!(found.rows[0].commit.time, 0);
}

#[test]
fn the_graph_is_json_with_the_commit_flat_in_its_row_and_no_flag_that_is_off() {
    let said = [record('>', 3, &[2], 300, "third", "HEAD -> feat"), record('>', 2, &[1], 200, "second", ""), record('-', 1, &[0], 100, "start", "main")].concat();
    let found = read(&said, "main", false);
    let json = serde_json::to_value(&found).unwrap();
    assert_eq!((json["base"].as_str(), json["branch"].as_str(), json["earlier"].as_u64()), (Some("main"), Some("feat"), Some(0)));
    assert!(json.get("capped").is_none(), "{json}");
    let top = &json["rows"][0];
    assert_eq!((top["oid"].as_str(), top["subject"].as_str(), top["author"].as_str(), top["time"].as_i64()), (Some(oid(3).as_str()), Some("third"), Some("Sam"), Some(300)));
    assert_eq!((top["lane"].as_str(), top["parents"][0].as_str(), top["refs"][0].as_str()), (Some("branch"), Some(oid(2).as_str()), Some("feat")));
    assert!(top.get("fork").is_none(), "{top}");
    assert_eq!((json["rows"][2]["fork"].as_bool(), json["rows"][2]["lane"].as_str()), (Some(true), Some("base")));
    let back: Graph = serde_json::from_value(json).unwrap();
    assert_eq!(back, found);
    let capped = read(&[record('>', 2, &[1], 200, "work", "")].concat(), "main", true);
    assert_eq!(serde_json::to_value(&capped).unwrap()["capped"], true);
}

// ---- real repositories ---------------------------------------------------------------

/// A commit of everything that changed, by a person, at a time: a test cannot wait for the clock to tell its commits apart.
fn save_at(place: &Place, repo: &Path, who: &str, when: i64, message: &str) -> Oid {
    place.git(repo, &["add", "-A"]);
    let program = disk::git().unwrap();
    let date = format!("@{when} +0000");
    let (name, email) = (format!("user.name={who}"), format!("user.email={who}@example.com"));
    let ran = run(&program, repo, &["-c", &name, "-c", &email, "commit", "-q", "-m", message], &[("GIT_AUTHOR_DATE", &date), ("GIT_COMMITTER_DATE", &date)], None, Duration::from_secs(180)).unwrap();
    assert!(ran.ok(), "{}", ran.said());
    place.git(repo, &["rev-parse", "HEAD"])
}

/// A merge, by a person, at a time.
fn merge_at(place: &Place, repo: &Path, who: &str, when: i64, other: &str) -> Oid {
    let program = disk::git().unwrap();
    let date = format!("@{when} +0000");
    let (name, email) = (format!("user.name={who}"), format!("user.email={who}@example.com"));
    let ran = run(&program, repo, &["-c", &name, "-c", &email, "merge", "--no-ff", "-q", "-m", "Bring in main", other], &[("GIT_AUTHOR_DATE", &date), ("GIT_COMMITTER_DATE", &date)], None, Duration::from_secs(180)).unwrap();
    assert!(ran.ok(), "{}", ran.said());
    place.git(repo, &["rev-parse", "HEAD"])
}

/// The hashes of the rows.
fn oids(found: &Graph) -> Vec<&str> {
    found.rows.iter().map(|row| row.commit.oid.as_str()).collect()
}

#[test]
fn a_branch_with_two_commits_over_the_base_is_two_rows_and_the_commit_where_it_left() {
    let Some(place) = Place::new("graph_straight") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let start = save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat/session"]);
    place.write(&repo, "a.txt", "one\ntwo\n");
    let first = save_at(&place, &repo, "Lena", 2_000, "Second line");
    place.write(&repo, "a.txt", "one\ntwo\nthree\n");
    let second = save_at(&place, &repo, "Lena", 3_000, "Third line");
    let found = graph(&repo, "main").unwrap();
    assert_eq!(found.branch.as_deref(), Some("feat/session"));
    assert_eq!(oids(&found), [second.as_str(), first.as_str(), start.as_str()]);
    assert_eq!(lanes(&found), [Lane::Branch, Lane::Branch, Lane::Base]);
    assert_eq!(forks(&found), [false, false, true]);
    assert_eq!(found.rows[0].refs, ["feat/session"]);
    assert_eq!(found.rows[2].refs, ["main"]);
    assert_eq!(found.rows[0].parents, std::slice::from_ref(&first));
    assert_eq!(found.rows[1].parents, std::slice::from_ref(&start));
    assert!(found.rows[2].parents.is_empty(), "the first commit has no parent");
    let top = &found.rows[0].commit;
    assert_eq!((top.author.as_str(), top.subject.as_str(), top.time), ("Lena", "Third line", 3_000));
    assert!(top.oid.starts_with(&top.short) && top.short.len() >= 7);
    assert_eq!((found.earlier, found.capped), (0, false));
    assert_eq!(found.base, "main");
}

#[test]
fn a_base_that_moved_on_is_a_lane_of_commits_between_the_branchs() {
    let Some(place) = Place::new("graph_moved") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let start = save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.write(&repo, "feat.txt", "1\n");
    let f1 = save_at(&place, &repo, "Lena", 2_000, "Feature one");
    place.git(&repo, &["checkout", "-q", "main"]);
    place.write(&repo, "m.txt", "1\n");
    let m1 = save_at(&place, &repo, "Sam", 3_000, "Base one");
    place.git(&repo, &["checkout", "-q", "feat"]);
    place.write(&repo, "feat.txt", "2\n");
    let f2 = save_at(&place, &repo, "Lena", 4_000, "Feature two");
    place.git(&repo, &["checkout", "-q", "main"]);
    place.write(&repo, "m.txt", "2\n");
    let m2 = save_at(&place, &repo, "Sam", 5_000, "Base two");
    place.git(&repo, &["checkout", "-q", "feat"]);
    let found = graph(&repo, "main").unwrap();
    assert_eq!(oids(&found), [m2.as_str(), f2.as_str(), m1.as_str(), f1.as_str(), start.as_str()]);
    assert_eq!(lanes(&found), [Lane::Base, Lane::Branch, Lane::Base, Lane::Branch, Lane::Base]);
    assert_eq!(forks(&found), [false, false, false, false, true]);
    assert_eq!(found.rows[0].refs, ["main"]);
    assert_eq!(found.rows[1].refs, ["feat"]);
}

#[test]
fn a_merge_of_the_base_into_the_branch_is_a_row_with_two_parents() {
    let Some(place) = Place::new("graph_merge") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let start = save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.write(&repo, "feat.txt", "1\n");
    let f1 = save_at(&place, &repo, "Lena", 2_000, "Feature one");
    place.git(&repo, &["checkout", "-q", "main"]);
    place.write(&repo, "m.txt", "1\n");
    let m1 = save_at(&place, &repo, "Sam", 3_000, "Base one");
    place.git(&repo, &["checkout", "-q", "feat"]);
    let merged = merge_at(&place, &repo, "Lena", 4_000, "main");
    let found = graph(&repo, "main").unwrap();
    assert_eq!(oids(&found), [merged.as_str(), m1.as_str(), f1.as_str(), start.as_str()]);
    assert_eq!(lanes(&found), [Lane::Branch, Lane::Base, Lane::Branch, Lane::Base]);
    assert_eq!(forks(&found), [false, true, false, false], "the fork is where `main` is now, and the first commit is under it");
    assert_eq!(found.rows[0].parents, [f1.clone(), m1.clone()], "the branch first, then what came in");
    assert_eq!(found.rows[0].commit.subject, "Bring in main");
    assert_eq!(found.rows[1].refs, ["main"]);
}

#[test]
fn no_other_persons_branch_or_tag_is_named() {
    let Some(place) = Place::new("graph_names") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let start = save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.write(&repo, "a.txt", "two\n");
    let f1 = save_at(&place, &repo, "Lena", 2_000, "Feature one");
    place.write(&repo, "a.txt", "three\n");
    let f2 = save_at(&place, &repo, "Lena", 3_000, "Feature two");
    place.git(&repo, &["branch", "lena/work", &f1]);
    place.git(&repo, &["branch", "sam/idea", &start]);
    place.git(&repo, &["tag", "v1", &f2]);
    place.git(&repo, &["update-ref", "refs/remotes/origin/teammate", &f2]);
    place.git(&repo, &["update-ref", "refs/remotes/origin/feat", &f2]);
    let found = graph(&repo, "main").unwrap();
    assert_eq!(found.rows[0].refs, ["feat"]);
    assert!(found.rows[1].refs.is_empty(), "{:?}", found.rows[1].refs);
    assert_eq!(found.rows[2].refs, ["main"]);
    let json = serde_json::to_string(&found).unwrap();
    for stranger in ["lena", "sam/idea", "teammate", "v1", "origin"] {
        assert!(!json.contains(stranger), "{stranger} is in {json}");
    }
}

#[test]
fn a_long_branch_shows_its_newest_six_and_counts_the_rest_with_the_fork_among_them() {
    let Some(place) = Place::new("graph_long") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "0\n");
    save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    let mut made = Vec::new();
    for step in 1..=8 {
        place.write(&repo, "a.txt", &format!("{step}\n"));
        made.push(save_at(&place, &repo, "Lena", 1_000 + step * 100, &format!("Step {step}")));
    }
    let found = graph(&repo, "main").unwrap();
    assert_eq!(found.rows.len(), 6);
    assert_eq!(found.earlier, 3, "two more of the branch and the fork");
    let newest: Vec<&str> = made.iter().rev().take(6).map(String::as_str).collect();
    assert_eq!(oids(&found), newest);
    assert!(forks(&found).iter().all(|fork| !fork));
    assert!(!found.capped);
}

#[test]
fn a_folder_on_the_very_commit_of_the_base_has_nothing_to_show() {
    let Some(place) = Place::new("graph_same") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    save_at(&place, &repo, "Sam", 1_000, "Start");
    let found = graph(&repo, "main").unwrap();
    assert_eq!((found.rows.len(), found.earlier, found.branch.clone(), found.capped), (0, 0, None, false));
    // A branch that has nothing of its own, with the base ahead: the base's commits and the commit the branch is on.
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.git(&repo, &["checkout", "-q", "main"]);
    place.write(&repo, "a.txt", "two\n");
    let ahead = save_at(&place, &repo, "Sam", 2_000, "Ahead");
    place.git(&repo, &["checkout", "-q", "feat"]);
    let found = graph(&repo, "main").unwrap();
    assert_eq!(found.rows.len(), 2);
    assert_eq!(found.rows[0].commit.oid, ahead);
    assert_eq!(lanes(&found), [Lane::Base, Lane::Base]);
    assert_eq!(forks(&found), [false, true]);
    assert_eq!(found.rows[0].refs, ["main"]);
    assert_eq!(found.rows[1].refs, ["feat"], "HEAD names its branch on the commit it is on");
    assert_eq!(found.branch.as_deref(), Some("feat"));
}

#[test]
fn a_head_on_no_branch_still_has_its_rows() {
    let Some(place) = Place::new("graph_detached") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.write(&repo, "a.txt", "two\n");
    let f1 = save_at(&place, &repo, "Lena", 2_000, "Feature");
    place.git(&repo, &["checkout", "-q", "--detach"]);
    let found = graph(&repo, "main").unwrap();
    assert_eq!(found.branch, None);
    assert_eq!(found.rows[0].commit.oid, f1);
    assert_eq!(found.rows.len(), 2);
}

#[test]
fn two_histories_with_nothing_in_common_are_two_lanes_and_no_fork() {
    let Some(place) = Place::new("graph_unrelated") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let start = save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "--orphan", "other"]);
    place.git(&repo, &["rm", "-q", "-rf", "."]);
    place.write(&repo, "b.txt", "other\n");
    let first = save_at(&place, &repo, "Lena", 2_000, "Other start");
    place.write(&repo, "b.txt", "other two\n");
    let second = save_at(&place, &repo, "Lena", 3_000, "Other two");
    let found = graph(&repo, "main").unwrap();
    assert_eq!(oids(&found), [second.as_str(), first.as_str(), start.as_str()]);
    assert_eq!(lanes(&found), [Lane::Branch, Lane::Branch, Lane::Base]);
    assert!(forks(&found).iter().all(|fork| !fork));
}

#[test]
fn a_question_that_is_wrong_is_an_error_and_not_a_graph() {
    let Some(place) = Place::new("graph_wrong") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    save_at(&place, &repo, "Sam", 1_000, "Start");
    for bad in ["", "--all", "-n1", "a b", "main..x", "x@{1}", "x/"] {
        assert!(matches!(graph(&repo, bad), Err(Error::BadName { .. })), "{bad:?}");
    }
    match graph(&repo, "nosuch") {
        Err(Error::Failed { output, .. }) => assert!(output.contains("bad revision") && output.contains("nosuch"), "{output}"),
        other => panic!("{other:?}"),
    }
    let plain = place.dir.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    assert_eq!(graph(&plain, "main"), Err(Error::NotARepo));
    assert_eq!(graph(&place.dir.join("missing"), "main"), Err(Error::NotARepo));
}

#[test]
fn a_project_with_no_commit_yet_is_an_error_that_says_so() {
    let Some(place) = Place::new("graph_unborn") else { return };
    let repo = place.repo("p");
    assert!(matches!(graph(&repo, "main"), Err(Error::Failed { .. })));
}

// ---- through the command line --------------------------------------------------------

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// Runs `cursio git` in a project: how it ended, what it said, and what it complained of.
fn cli(repo: &Path, words: &[&str]) -> (i32, String, String) {
    let root = repo.display().to_string();
    let mut all = vec!["--root", root.as_str()];
    all.extend_from_slice(words);
    super::super::cli::answer(&args(&all))
}

fn two_commits_on_a_branch(name: &str) -> Option<(Place, PathBuf)> {
    let place = Place::new(name)?;
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat/x"]);
    place.write(&repo, "a.txt", "two\n");
    save_at(&place, &repo, "Lena", 2_000, "Second line \u{1b}[31mred");
    place.write(&repo, "a.txt", "three\n");
    save_at(&place, &repo, "Lena", 3_000, "Third line");
    Some((place, repo))
}

#[test]
fn the_graph_is_said_as_json_to_a_program_and_as_lines_to_a_person() {
    let Some((_place, repo)) = two_commits_on_a_branch("graph_cli") else { return };
    let (code, out, err) = cli(&repo, &["graph", "--json"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out.lines().count(), 1, "{out:?}");
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(said["ok"], true);
    assert_eq!((said["graph"]["base"].as_str(), said["graph"]["branch"].as_str()), (Some("main"), Some("feat/x")));
    assert_eq!(said["graph"]["rows"].as_array().unwrap().len(), 3);
    let back: Graph = serde_json::from_value(said["graph"].clone()).unwrap();
    assert_eq!(back, graph(&repo, "main").unwrap(), "what a program is told comes back as the types of `gitops`");
    assert!(back.rows[1].commit.subject.contains('\u{1b}'), "the data is what the commit said, escape and all");
    // For a person: a star for each commit, the branch's in the first column and the base's in the second, and a stranger's words made safe.
    let (code, out, err) = cli(&repo, &["graph"]);
    assert_eq!((code, err.as_str()), (0, ""));
    let short = |row: usize| back.rows[row].commit.short.as_str();
    let expected = format!(
        "feat/x beside main\n* {} Third line (Lena) [feat/x]\n* {} Second line red (Lena)\n  * {} Start (Sam) [main] <- where feat/x left main\n",
        short(0),
        short(1),
        short(2)
    );
    assert_eq!(out, expected);
}

#[test]
fn the_graph_names_its_base_with_a_flag_or_finds_it_as_the_command_base_does() {
    let Some((place, repo)) = two_commits_on_a_branch("graph_cli_base") else { return };
    // Another base, by name.
    place.git(&repo, &["branch", "release", "main"]);
    let (code, out, _) = cli(&repo, &["graph", "--base", "release", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["graph"]["base"], "release");
    let (code, out, _) = cli(&repo, &["graph", "--base=release", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["graph"]["base"], "release");
    // No base to be told: a project whose branches are none of the usual names.
    place.git(&repo, &["branch", "-m", "main", "trunk"]);
    place.git(&repo, &["branch", "-D", "release"]);
    let (code, out, err) = cli(&repo, &["graph"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("graph: this branch has no base to tell"), "{err}");
}

#[test]
fn a_graph_that_cannot_be_asked_for_says_how_and_a_missing_base_is_a_failure() {
    let Some((_place, repo)) = two_commits_on_a_branch("graph_cli_wrong") else { return };
    let (code, out, err) = cli(&repo, &["graph", "a.txt"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("graph: it names no files"), "{err}");
    let (code, _, err) = cli(&repo, &["graph", "--wat"]);
    assert_eq!(code, 2, "{err}");
    let (code, _, err) = cli(&repo, &["graph", "--base"]);
    assert_eq!(code, 2, "{err}");
    let (code, out, err) = cli(&repo, &["graph", "--base", "nosuch", "--json"]);
    assert_eq!((code, err.as_str()), (1, ""));
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((said["ok"].as_bool(), said["error"]["kind"].as_str()), (Some(false), Some("failed")));
    let (code, _, err) = cli(&repo, &["graph", "--base", "a b"]);
    assert_eq!(code, 1);
    assert!(err.contains("not a branch name"), "{err}");
    let (code, out, _) = cli(&repo, &["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("graph [--base BRANCH]") && out.contains("probe [--base BRANCH]"), "{out}");
}

#[test]
fn a_folder_on_the_base_says_it_is_at_the_same_commit() {
    let Some(place) = Place::new("graph_cli_same") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    save_at(&place, &repo, "Sam", 1_000, "Start");
    let (code, out, err) = cli(&repo, &["graph", "--base", "main"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "this branch and main are at the same commit\n");
}

#[test]
fn a_long_graph_says_how_many_commits_are_after_its_rows_and_a_capped_one_says_or_more() {
    let mut found = read(&(1..=8).rev().map(|number| record('>', number, &[number - 1], i64::from(number), "work", "")).collect::<String>(), "main", false);
    let text = super::super::cli::graph_text(&found);
    assert!(text.ends_with("+2 earlier\n"), "{text}");
    found.capped = true;
    assert!(super::super::cli::graph_text(&found).ends_with("+2 or more earlier\n"));
}

// ---- how long ------------------------------------------------------------------------------

/// Not run with the others: how long the graph takes in a repository that `big_repo.py` made (a script of the study `research10_branch_card`).
/// `CURSIO_PROBE_REPO` is the folder, on the branch, and `CURSIO_PROBE_BASE` the base (`main`). Run with
/// `cargo test ... how_long_the_graph -- --ignored --nocapture`.
#[test]
#[ignore = "measures a repository that big_repo.py made: CURSIO_PROBE_REPO=DIR [CURSIO_PROBE_BASE=main]"]
fn how_long_the_graph_takes_in_a_big_repository() {
    let Ok(dir) = std::env::var("CURSIO_PROBE_REPO") else { return };
    let base = std::env::var("CURSIO_PROBE_BASE").unwrap_or_else(|_| "main".to_string());
    for _ in 0..2 {
        let began = Instant::now();
        let found = graph(Path::new(&dir), &base).unwrap();
        println!("GRAPH {} rows and {} earlier in {:?}", found.rows.len(), found.earlier, began.elapsed());
    }
}
