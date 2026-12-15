//! What an undo reads and says of the files that were not the agent's: what git brought in while the turn went, and, where another agent worked in the folder, the files that this agent did not
//! edit itself. The files are told by the checkpoints (`checkpoint/own_work_tests.rs` holds the repositories); here are the readings and the words.

use super::*;
use crate::checkpoint::{Kind, Skipped};

/// A checkpoint of the files as they stand in the tree `tree`.
fn at(tree: &str) -> Checkpoint {
    Checkpoint { scope: "chat-s".into(), n: 0, label: tree.into(), kind: Kind::Other, turn: None, commit: format!("c-{tree}"), tree: tree.into(), at: 0, head: None, left_out: vec![], notes: vec![] }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_reading_is_counted_from_the_start_of_its_turn_unless_git_moved_files_and_then_from_the_tree_that_says_so() {
    let start = at("start");
    let end = at("end");
    let plain = Reading::of(start.clone(), end.clone(), &Report::default());
    assert_eq!(plain.base_tree(), "start");
    assert_eq!(plain.who, Authorship::default());

    let moved = Reading::of(start, end, &Report { base: "overlaid".into(), brought_in: names(&["theirs.txt"]), ..Report::default() });
    assert_eq!(moved.base_tree(), "overlaid");
    assert_eq!(moved.who.brought_in, ["theirs.txt"]);
    assert!(moved.who.shared.is_empty() && moved.who.own.is_empty(), "who edited what is told by the window, which has the rows of the Thread");
}

#[test]
fn what_is_read_of_an_older_turn_is_compared_from_the_tree_that_git_moves_were_taken_out_of() {
    let turns: Vec<Turn> = [1, 2].iter().map(|&n| Turn { root: PathBuf::from("/p"), scope: "chat-s".into(), n }).collect();
    let mut asked: Vec<(String, String)> = Vec::new();
    let read = read_many_with(
        &turns,
        |turn| {
            let mut reading = Reading::of(at(&format!("t{}-start", turn.n)), at(&format!("t{}-end", turn.n)), &Report::default());
            if turn.n == 2 {
                // The newer turn put back a file, so the older one is read against what came after it.
                reading.put_back = names(&["x.txt"]);
            } else {
                reading.who.base = "t1-base".to_string();
            }
            Ok(reading)
        },
        |_root, from, to| {
            asked.push((from.to_string(), to.to_string()));
            Ok(vec![])
        },
    );
    assert_eq!(read.read.len(), 2);
    assert!(asked.contains(&("t1-base".to_string(), "t1-end".to_string())), "{asked:?}");
    assert!(!asked.iter().any(|(from, _)| from == "t1-start"), "the files that git brought in are not asked about as the turn's: {asked:?}");
}

#[test]
fn an_undo_that_left_files_that_git_brought_in_or_that_another_agent_may_have_made_says_so_in_one_line() {
    let report = |brought: usize, shared: usize| Report {
        restored: names(&["a.txt"]),
        brought_in: (0..brought).map(|n| format!("in{n}.txt")).collect(),
        skipped: (0..shared).map(|n| Skipped { path: format!("s{n}.txt"), why: Why::Shared }).collect(),
        ..Report::default()
    };
    let plain = restored_words(&report(0, 0));
    for (brought, shared) in [(2, 0), (0, 3), (2, 3)] {
        let said = restored_words(&report(brought, shared));
        assert!(!said.contains('\n'), "one line: {said}");
        assert!(said.starts_with(&plain), "what was put back is said first, as it was said before: {said}");
        assert_ne!(said, plain);
        for count in [brought, shared].into_iter().filter(|count| *count > 0) {
            assert!(said.contains(&count.to_string()), "the files that were left are counted ({count}): {said}");
        }
    }
    // A file that was left because somebody changed it since is not told as one that another agent made.
    let changed = Report { restored: names(&["a.txt"]), skipped: vec![Skipped { path: "c.txt".into(), why: Why::Changed }], ..Report::default() };
    assert_ne!(restored_words(&changed), restored_words(&report(0, 1)), "what is left because it was changed since and what is left because it is not this agent's are told apart");
}

#[test]
fn the_files_of_an_agent_that_shared_its_folder_are_told_from_what_it_edited_itself() {
    let root = Path::new("/p");
    let files = names(&["src/a.rs", "src/b.rs", "docs/c.md"]);
    // What its edit calls told: one whole, one from the folder of its Thread, and one that is not in the project at all.
    let edited = names(&["/p/src/a.rs", "docs/c.md", "/elsewhere/x.rs"]);
    let (own, shared) = split_own(&files, &edited, root, "/p");
    assert_eq!(own, ["src/a.rs", "docs/c.md"]);
    assert_eq!(shared, ["src/b.rs"]);

    // A Thread that was begun in a folder of the project tells its relative paths from there.
    let (own, shared) = split_own(&files, &names(&["a.rs"]), root, "/p/src");
    assert_eq!(own, ["src/a.rs"]);
    assert_eq!(shared, ["src/b.rs", "docs/c.md"]);

    // Where the folder of the Thread is not known, a relative path is read from the top of the project; and an agent that edited nothing with a call owns nothing.
    let (own, _) = split_own(&files, &names(&["docs/c.md"]), root, "");
    assert_eq!(own, ["docs/c.md"]);
    let (own, shared) = split_own(&files, &[], root, "/p");
    assert!(own.is_empty());
    assert_eq!(shared, files);
}

#[test]
fn the_question_that_names_the_files_of_another_agent_names_the_first_few_and_counts_the_rest() {
    let many: Vec<String> = (1..=5).map(|n| format!("f{n}.rs")).collect();
    let said = company_words(&many);
    assert!(said.contains("f1.rs, f2.rs, f3.rs"), "{said}");
    assert!(!said.contains("f4.rs") && !said.contains("f5.rs"), "{said}");
    assert!(said.contains('5') && said.contains('2'), "how many files, and how many are not named: {said}");
    let one = company_words(&many[..1]);
    assert!(one.contains("f1.rs"), "{one}");
    assert_ne!(company_line_words(), "");
}
