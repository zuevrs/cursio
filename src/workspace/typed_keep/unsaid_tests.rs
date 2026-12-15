//! The words that were typed for a comment on a line and not put down, in files (`save_unsaid`): a `Typed` that writes them, is dropped with no clean exit (a kill, a crash, a power cut leaves
//! the files as they stood), and another `Typed` that reads them back at the start. The folder of drafts is the test's own (`use_test_draft_dir`).

use super::*;
use crate::testkit::scrollsave::use_test_draft_dir;

/// A comment on the line `text` at `at` of `f.txt`, with `said` for its words.
fn words_for(text: &str, at: usize, said: &str) -> diff::Comment {
    let line = diff::Line { side: diff::Side::Added, text: text.to_string(), old: None, new: Some(at) };
    let mut comment = diff::Comment::on("f.txt", &line, said);
    comment.head = "@@ -1,3 +1,4 @@ fn main()".to_string();
    comment
}

fn unsaid_file(state: &Path, root: &Path) -> PathBuf {
    scrollsave::draft_path(state, &unsaid_key("", root))
}

#[test]
fn words_typed_for_a_line_and_not_put_down_are_there_after_a_kill() {
    let drafts = use_test_draft_dir("typed-unsaid-kill");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let held = vec![words_for("let a = 1;", 3, "why one, and not"), words_for("let c = 3;", 5, "three?")];

    let mut before = Typed::default();
    before.write_unsaid(state, "", root, &held);
    // No clean exit: nothing is told to the files, and the first one is dropped where it stands.
    drop(before);

    let back = Typed::default().take_back_unsaid(state, "", root, false).expect("the words are there");
    assert_eq!(back, held, "they come back whole: the line, what was around it and the words");
    assert!(back.iter().all(diff::Comment::is_ready), "and none of them is marked as handed over");
}

#[test]
fn the_file_goes_when_the_words_do_and_stays_for_a_project_that_is_not_shown() {
    let drafts = use_test_draft_dir("typed-unsaid-gone");
    let state = drafts.path();
    let (alpha, beta) = (Path::new("/work/alpha"), Path::new("/work/beta"));
    let mut typed = Typed::default();
    typed.write_unsaid(state, "", alpha, &[words_for("let a = 1;", 3, "for alpha")]);
    typed.write_unsaid(state, "", beta, &[words_for("let b = 2;", 4, "for beta")]);
    assert!(unsaid_file(state, alpha).exists() && unsaid_file(state, beta).exists(), "each project has a file of its own");

    // The words of beta were put down: its file goes, and the file of alpha, whose words are still in the window, stays.
    typed.write_unsaid(state, "", beta, &[]);
    assert!(!unsaid_file(state, beta).exists(), "no words, no file");
    assert!(unsaid_file(state, alpha).exists(), "the words of the other project are not taken away with them");
    assert_eq!(Typed::default().take_back_unsaid(state, "", alpha, false).map(|back| back.len()), Some(1));
}

#[test]
fn a_window_that_holds_words_of_its_own_takes_nothing_from_the_file_and_a_file_is_read_once() {
    let drafts = use_test_draft_dir("typed-unsaid-newer");
    let state = drafts.path();
    let root = Path::new("/work/project");
    Typed::default().write_unsaid(state, "", root, &[words_for("let a = 1;", 3, "older words")]);

    let mut typed = Typed::default();
    assert!(typed.take_back_unsaid(state, "", root, true).is_none(), "what the window holds is newer than any file");
    assert!(typed.take_back_unsaid(state, "", root, false).is_some(), "and the file is read at the first look that finds the window with none");
    assert!(typed.take_back_unsaid(state, "", root, false).is_none(), "once: what the person put down since is not read again");
}

#[test]
fn the_file_is_stale_when_the_window_holds_other_words_than_it_and_not_when_it_holds_the_same() {
    let drafts = use_test_draft_dir("typed-unsaid-stale");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let one = vec![words_for("let a = 1;", 3, "first")];
    let mut typed = Typed::default();
    assert!(!typed.unsaid_stale(root, &[]), "no words and no file: nothing to write");
    assert!(typed.unsaid_stale(root, &one), "words that no file holds");
    typed.write_unsaid(state, "", root, &one);
    assert!(!typed.unsaid_stale(root, &one), "the same words: a frame that finds them asks nothing of the disk");
    assert!(typed.unsaid_stale(root, &[words_for("let a = 1;", 3, "first, and more")]), "more words on the line");
    assert!(typed.unsaid_stale(root, &[]), "the words were put down or taken back: the file is to go");
    assert!(typed.unsaid_stale(Path::new("/work/other"), &one), "the same words of another project");
}
