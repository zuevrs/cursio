use super::*;
use crate::text_find::{Hits, Line as Said};

fn hits(path: &str, lines: &[(usize, &str)], more: usize) -> Hits {
    Hits { path: path.to_string(), lines: lines.iter().map(|(number, text)| Said { number: *number, text: text.to_string() }).collect(), more, more_at: Vec::new() }
}

fn look(words: &str, files: Vec<Hits>, cut: bool) -> Look {
    Look { words: words.to_string(), outcome: Outcome::Found(Arc::new(Found { files, cut })), stop: Arc::new(AtomicBool::new(false)) }
}

fn here(root: &str) -> TextIn {
    TextIn { root: PathBuf::from(root), far: None }
}

fn two_files() -> Look {
    look(
        "needle",
        vec![hits("README.md", &[(1, "the needle is here")], 4), hits("src/a.rs", &[(3, "let needle = 1;"), (9, "// Needle")], 0)],
        false,
    )
}

#[test]
fn the_rows_of_a_look_are_each_file_and_then_its_lines() {
    let rows = rows(Some(&two_files()), Some(&here("/work/api")), " needle ");
    let titles: Vec<&str> = rows.iter().map(|row| row.entry.title.as_str()).collect();
    assert_eq!(titles, ["README.md", "the needle is here", "a.rs", "let needle = 1;", "// Needle"]);
    // The file is a row of its own that opens it at its first line; a line opens the file at the line.
    let at = |path: &str, line, head| Choice::Text { path: PathBuf::from(path), line, head };
    assert_eq!(rows[0].entry.choice, at("/work/api/README.md", 1, true));
    assert_eq!(rows[1].entry.choice, at("/work/api/README.md", 1, false));
    assert_eq!(rows[2].entry.choice, at("/work/api/src/a.rs", 3, true));
    assert_eq!(rows[4].entry.choice, at("/work/api/src/a.rs", 9, false));
    // The file says its folder, quietly, and how many of its lines say the words (those that are shown and those that are not); a line, its number.
    assert_eq!((rows[0].entry.detail.as_deref(), &rows[0].entry.show), (None, &Show::Value("5 lines".to_string())));
    assert_eq!((rows[2].entry.detail.as_deref(), &rows[2].entry.show), (Some("src"), &Show::Value("2 lines".to_string())));
    assert_eq!(rows[1].entry.show, Show::Value("1".to_string()));
    assert_eq!(rows[4].entry.show, Show::Value("9".to_string()));
    // The words are lit in each line, wherever they stand and in whichever case; the file's name is not lit.
    assert!(rows[0].matched.is_empty() && rows[2].matched.is_empty());
    assert_eq!(rows[3].matched, [4, 5, 6, 7, 8, 9]);
    assert_eq!(rows[4].matched, [3, 4, 5, 6, 7, 8]);
    // A list under one prefix is flat, and the lines are never what the list keeps for what was picked lately.
    assert!(rows.iter().all(|row| row.group.is_empty() && row.entry.choice.key().is_none() && row.entry.choice.kind().is_none()));
    // ⇧↵ copies what the row is: the path of a file, the text of a line.
    assert_eq!(rows[0].entry.copy.as_deref(), Some("/work/api/README.md"));
    assert_eq!(rows[3].entry.copy.as_deref(), Some("let needle = 1;"));
}

#[test]
fn the_lines_are_for_the_file_that_names_the_folder_of_the_project_as_that_computer_writes_it() {
    // A Computer of the other kind writes its folders its own way, and the names of the path are put in as it does (`far_path::join_git`: a `/` between
    // the names, which every system reads as the folder and the name).
    let on_a_pc = rows(Some(&two_files()), Some(&here(r"C:\work\api")), "needle");
    assert_eq!(on_a_pc[2].entry.choice, Choice::Text { path: PathBuf::from(r"C:\work\api/src/a.rs"), line: 3, head: true });
    // With no folder known the path is the one the look gave.
    let bare = rows(Some(&two_files()), None, "needle");
    assert_eq!(bare[0].entry.choice, Choice::Text { path: PathBuf::from("README.md"), line: 1, head: true });
}

#[test]
fn a_look_that_has_not_come_or_is_for_other_words_has_no_rows() {
    let place = here("/work/api");
    let reading = Look { words: "needle".into(), outcome: Outcome::Reading, stop: Arc::new(AtomicBool::new(false)) };
    assert!(rows(Some(&reading), Some(&place), "needle").is_empty());
    assert!(rows(Some(&two_files()), Some(&place), "needles").is_empty(), "the look is behind what is typed");
    assert!(rows(Some(&two_files()), Some(&place), "").is_empty());
    assert!(rows(None, Some(&place), "needle").is_empty());
    let failed = Look { words: "needle".into(), outcome: Outcome::Failed("no answer".into()), stop: Arc::new(AtomicBool::new(false)) };
    assert!(rows(Some(&failed), Some(&place), "needle").is_empty());
}

#[test]
fn a_file_with_no_line_is_not_a_row_and_the_rows_are_kept_to_what_a_list_holds() {
    let place = here("/work/api");
    let empty = look("needle", vec![hits("a.txt", &[], 0), hits("b.txt", &[(1, "needle")], 0)], false);
    let titles: Vec<String> = rows(Some(&empty), Some(&place), "needle").iter().map(|row| row.entry.title.clone()).collect();
    assert_eq!(titles, ["b.txt", "needle"]);
    // Whole files only: a file that would take the list past what a narrowed list holds is left out with the rest, and the list ends with the row that says so
    // (b2656), whether or not the look itself was cut: the files that were left out are files that say the words.
    let many: Vec<Hits> = (0..goto::NARROWED_MOST).map(|n| hits(&format!("f{n:03}.txt"), &[(1, "needle"), (2, "needle")], 0)).collect();
    let rows = rows(Some(&look("needle", many, false)), Some(&place), "needle");
    assert!(rows.len() <= goto::NARROWED_MOST, "{} rows", rows.len());
    let (last, files) = rows.split_last().expect("rows");
    assert!(matches!(last.entry.choice, Choice::More { narrow: Narrow::Text, .. }), "the files left out are said: {:?}", last.entry.choice);
    assert!(files.len().is_multiple_of(3), "{} rows before it, whole files of three rows each", files.len());
}

/// A list that was cut (thirty files, or four seconds) said nothing of it (b2656): the person read a list that looked whole. It ends with a row that says there may be
/// more, and which of the words to add to narrow it; a list that was not cut has no such row.
#[test]
fn a_look_that_was_cut_ends_its_rows_with_a_row_that_says_there_may_be_more_and_a_look_that_was_not_has_none() {
    let place = here("/work/api");
    let files = || vec![hits("a.txt", &[(1, "needle")], 0), hits("b.txt", &[(2, "needle"), (5, "a needle")], 0)];
    let cut = rows(Some(&look("needle", files(), true)), Some(&place), "needle");
    assert_eq!(cut.len(), 6, "the rows of the two files, and one row more");
    assert!(cut[..5].iter().all(|row| matches!(row.entry.choice, Choice::Text { .. })), "the rows of the files are what they were");
    let more = &cut[5];
    assert!(matches!(more.entry.choice, Choice::More { narrow: Narrow::Text, .. }), "{:?}", more.entry.choice);
    assert!(more.entry.title.contains('2') && more.entry.title.contains("so far"), "it says how many files there are so far, which is that there may be more: {}", more.entry.title);
    assert!(more.entry.detail.as_deref().is_some_and(|detail| detail.contains("narrow")), "and what to do: {:?}", more.entry.detail);
    assert!(more.group.is_empty() && more.entry.copy.is_none(), "a plain row, with nothing to copy");
    let whole = rows(Some(&look("needle", files(), false)), Some(&place), "needle");
    assert_eq!(whole.len(), 5);
    assert!(whole.iter().all(|row| matches!(row.entry.choice, Choice::Text { .. })), "a look that read every file says nothing of more");
}

#[test]
fn what_the_list_says_while_it_has_no_rows_is_how_the_look_stands() {
    let said = |outcome| Look { words: "x".into(), outcome, stop: Arc::new(AtomicBool::new(false)) }.said();
    assert_eq!(said(Outcome::Reading).0, "Looking through the files\u{2026}");
    assert_eq!(said(Outcome::Failed("no answer".into())).0, "The files could not be looked through: no answer");
    assert_eq!(said(Outcome::Found(Arc::new(Found::default()))).0, "No file says these words");
    let (title, hint) = said(Outcome::Found(Arc::new(Found { files: Vec::new(), cut: true })));
    assert!(title.contains("took too long") && hint.is_some(), "{title}");
}

#[test]
fn a_look_that_is_let_go_of_tells_its_thread_to_stop() {
    let stop = Arc::new(AtomicBool::new(false));
    let held = Look { words: "needle".into(), outcome: Outcome::Reading, stop: stop.clone() };
    assert!(!stop.load(Ordering::Relaxed));
    drop(held);
    assert!(stop.load(Ordering::Relaxed), "the files are not read on for words that nobody waits for");
}

/// F4 goes through every line that a file says the words in, and the list shows the first five (b3828): the lines that have no row are walked after the last listed line of their file.
#[test]
fn the_walk_of_f4_has_the_lines_with_no_row_after_the_last_listed_line_of_their_file_and_before_the_next_file() {
    let place = here("/work/api");
    let mut files = vec![hits("a.txt", &[(1, "needle"), (2, "needle")], 2), hits("b/c.txt", &[(7, "needle")], 0)];
    files[0].more_at = vec![5, 9];
    let one = look("needle", files, false);
    let listed: Vec<(PathBuf, usize)> = rows(Some(&one), Some(&place), "needle")
        .iter()
        .filter_map(|row| match &row.entry.choice {
            Choice::Text { path, line, head: false } => Some((path.clone(), *line)),
            _ => None,
        })
        .collect();
    let at = |path: &str, line| (PathBuf::from(path), line);
    assert_eq!(listed, [at("/work/api/a.txt", 1), at("/work/api/a.txt", 2), at("/work/api/b/c.txt", 7)], "the list has a row for the listed lines only");
    let walk = [at("/work/api/a.txt", 1), at("/work/api/a.txt", 2), at("/work/api/a.txt", 5), at("/work/api/a.txt", 9), at("/work/api/b/c.txt", 7)];
    assert_eq!(walked(listed.clone(), Some(&one), Some(&place)), walk);
    // With no look that came (it is being made, or it failed, or there is none) the walk is the listed lines as they were.
    let reading = Look { words: "needle".into(), outcome: Outcome::Reading, stop: Arc::new(AtomicBool::new(false)) };
    assert_eq!(walked(listed.clone(), Some(&reading), Some(&place)), listed);
    assert_eq!(walked(listed.clone(), None, Some(&place)), listed);
}
