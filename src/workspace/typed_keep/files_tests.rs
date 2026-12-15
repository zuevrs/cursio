//! What `typed_keep` keeps of the Changes panel in files, tried with no window: a `Typed` that changes things, is dropped with no clean exit (a kill, a crash, a power cut leaves the files as
//! they stood), and another `Typed` that reads them back at the start. The folder of drafts is the test's own (`use_test_draft_dir`).

use super::*;
use crate::testkit::scrollsave::use_test_draft_dir;
use std::time::{Duration, SystemTime};

fn line(text: &str, at: usize) -> diff::Line {
    diff::Line { side: diff::Side::Added, text: text.to_string(), old: None, new: Some(at) }
}

/// A comment on `text` at line `at` of `f.txt`, with the lines around it as a change gives them.
fn comment(text: &str, at: usize, said: &str) -> diff::Comment {
    let mut comment = diff::Comment::on("f.txt", &line(text, at), said);
    comment.head = "@@ -1,3 +1,4 @@ fn main()".to_string();
    comment.before = vec![diff::Line { side: diff::Side::Context, text: "before".to_string(), old: Some(at - 1), new: Some(at - 1) }];
    comment.after = vec![diff::Line { side: diff::Side::Removed, text: "after".to_string(), old: Some(at), new: None }];
    comment
}

/// The review of a window as `Typed` is told of it.
fn held<'a>(root: &'a Path, comments: &'a [diff::Comment]) -> Held<'a> {
    Some((root, comments))
}

fn sent(mut comment: diff::Comment) -> diff::Comment {
    comment.hand_over("Claude", SystemTime::UNIX_EPOCH + Duration::from_secs(5));
    comment
}

fn file_of(state: &Path, key: &str) -> PathBuf {
    scrollsave::draft_path(state, key)
}

fn review_file(state: &Path, root: &Path) -> PathBuf {
    file_of(state, &review_key("", root))
}

fn commit_file(state: &Path, root: &Path) -> PathBuf {
    file_of(state, &commit_key("", root))
}

fn aside(file: &Path) -> PathBuf {
    let mut name = file.file_name().unwrap().to_os_string();
    name.push(".bad");
    file.with_file_name(name)
}

#[test]
fn comments_that_no_prompt_took_are_there_after_a_kill_and_the_ones_that_went_are_not() {
    let drafts = use_test_draft_dir("typed-kill");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let comments = vec![comment("let a = 1;", 3, "why one?"), sent(comment("let b = 2;", 4, "this went")), comment("let c = 3;", 5, "and three?")];

    let mut before = Typed::default();
    before.write_review(state, "", held(root, &comments));
    // No clean exit: nothing is told to the files, and the first one is dropped where it stands.
    drop(before);

    let mut after = Typed::default();
    let back = after.take_back_review(state, "", root, false).expect("the comments are there");
    let said: Vec<_> = back.iter().map(|comment| comment.said.as_str()).collect();
    assert_eq!(said, ["why one?", "and three?"], "the comment that went is not there");
    assert_eq!(back[0], comments[0], "a comment comes back whole: its line, what was around the line and its words");
    assert!(back.iter().all(diff::Comment::is_ready), "and none of them is marked as sent");
}

#[test]
fn a_comment_written_over_after_it_went_is_kept_as_written_over() {
    let drafts = use_test_draft_dir("typed-edited");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let mut comment = sent(comment("let a = 1;", 3, "first words"));
    comment.rewrite("second words".to_string());
    assert!(matches!(comment.sent, diff::Sent::Edited));

    Typed::default().write_review(state, "", held(root, &[comment.clone()]));

    let back = Typed::default().take_back_review(state, "", root, false).expect("it is there");
    assert_eq!(back, vec![comment], "the words written over a sent comment are kept, and it is ready to go again");
}

#[test]
fn comments_that_all_went_leave_no_file_and_take_the_old_one_away() {
    let drafts = use_test_draft_dir("typed-went");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let mut typed = Typed::default();
    let mut comments = vec![comment("let a = 1;", 3, "why one?")];
    typed.write_review(state, "", held(root, &comments));
    assert!(review_file(state, root).exists());

    comments[0] = sent(comments[0].clone());
    assert!(typed.review_stale(held(root, &comments)), "a comment that went changes what the file holds");
    typed.write_review(state, "", held(root, &comments));

    assert!(!review_file(state, root).exists(), "a comment that went is not kept");
    assert!(Typed::default().take_back_review(state, "", root, false).is_none());
    assert!(!typed.review_stale(held(root, &comments)), "and the next frame asks nothing of the disk");
}

#[test]
fn a_review_that_is_put_away_takes_its_file_with_it() {
    let drafts = use_test_draft_dir("typed-away");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let comments = vec![comment("let a = 1;", 3, "why one?")];
    let mut typed = Typed::default();
    typed.write_review(state, "", held(root, &comments));

    // The person took every comment back, or discarded the review: the window holds none.
    assert!(typed.review_stale(None));
    typed.write_review(state, "", None);

    assert!(!review_file(state, root).exists());
    assert!(!typed.review_stale(None));
}

#[test]
fn a_review_of_another_project_takes_the_file_of_the_one_it_put_away() {
    let drafts = use_test_draft_dir("typed-other");
    let state = drafts.path();
    let (one, other) = (Path::new("/work/one"), Path::new("/work/other"));
    let mut typed = Typed::default();
    typed.write_review(state, "", held(one, &[comment("let a = 1;", 3, "about one")]));
    let second = [comment("let z = 9;", 7, "about the other")];

    assert!(typed.review_stale(held(other, &second)));
    typed.write_review(state, "", held(other, &second));

    assert!(!review_file(state, one).exists(), "the first project's comments were put away by the person's yes");
    let back = Typed::default().take_back_review(state, "", other, false).expect("the second is kept");
    assert_eq!(back[0].said, "about the other");
}

#[test]
fn comments_that_were_given_up_are_gone_and_are_not_written_again_until_they_change() {
    let drafts = use_test_draft_dir("typed-giveup");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let mut comments = vec![comment("let a = 1;", 3, "why one?")];
    let mut typed = Typed::default();
    typed.write_review(state, "", held(root, &comments));

    typed.gave_up_review(state, "", held(root, &comments));

    assert!(!review_file(state, root).exists(), "the yes to the question took the file away");
    assert!(!typed.review_stale(held(root, &comments)), "and the end that the yes was said for does not write them again");
    // A comment written after that (the end did not come) is a new one, kept as any is.
    comments.push(comment("let b = 2;", 4, "and two?"));
    assert!(typed.review_stale(held(root, &comments)));
    typed.write_review(state, "", held(root, &comments));
    assert_eq!(Typed::default().take_back_review(state, "", root, false).expect("kept").len(), 2);
}

#[test]
fn a_file_that_cannot_be_read_is_set_aside_and_the_start_goes_on() {
    let drafts = use_test_draft_dir("typed-damaged");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let file = review_file(state, root);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let damaged = b"{\"v\":1,\"root\":\"/work/project\",\"comments\":[{\"path\":\"f.tx";
    std::fs::write(&file, damaged).unwrap();

    let mut typed = Typed::default();
    assert!(typed.take_back_review(state, "", root, false).is_none(), "nothing can be taken from it");
    assert!(!file.exists(), "the place is free for the next write");
    assert_eq!(std::fs::read(aside(&file)).unwrap(), damaged, "what was in it is kept as it was, beside the place");

    // The start goes on: the next comments are written, and read back, and the copy that was kept stays.
    let comments = vec![comment("let a = 1;", 3, "after the damage")];
    typed.write_review(state, "", held(root, &comments));
    assert_eq!(Typed::default().take_back_review(state, "", root, false).expect("kept")[0].said, "after the damage");
    assert_eq!(std::fs::read(aside(&file)).unwrap(), damaged);
}

#[test]
fn a_file_of_another_version_or_with_a_side_that_is_not_known_is_set_aside_like_a_damaged_one() {
    let drafts = use_test_draft_dir("typed-version");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let file = review_file(state, root);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();

    let newer = br#"{"v":2,"root":"/work/project","comments":[]}"#;
    std::fs::write(&file, newer).unwrap();
    assert!(Typed::default().take_back_review(state, "", root, false).is_none());
    assert!(!file.exists() && aside(&file).exists(), "a file of a version this one does not know is kept, not read");

    let strange = br#"{"v":1,"root":"/work/project","comments":[{"path":"f.txt","side":"sideways","line":"x","said":"words"}]}"#;
    std::fs::write(&file, strange).unwrap();
    assert!(Typed::default().take_back_review(state, "", root, false).is_none());
    assert!(!file.exists(), "a comment on a side that is not known cannot be put on a line");
    assert_eq!(std::fs::read(aside(&file)).unwrap(), strange);
}

#[test]
fn an_empty_file_that_a_power_cut_left_is_no_comments_and_is_not_kept() {
    let drafts = use_test_draft_dir("typed-empty");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let file = review_file(state, root);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "").unwrap();

    assert!(Typed::default().take_back_review(state, "", root, false).is_none());
    assert!(!file.exists(), "there was nothing in it to keep");
    assert!(!aside(&file).exists());
}

#[test]
fn a_file_that_another_project_s_name_hashed_to_is_not_taken_for_this_one() {
    let drafts = use_test_draft_dir("typed-collision");
    let state = drafts.path();
    let (root, other) = (Path::new("/work/project"), Path::new("/work/other"));
    let file = review_file(state, root);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let theirs = serde_json::to_vec(&Saved { v: VERSION, root: other.display().to_string(), comments: vec![SavedComment::of(&comment("x", 2, "theirs"))] }).unwrap();
    std::fs::write(&file, &theirs).unwrap();

    assert!(Typed::default().take_back_review(state, "", root, false).is_none());
    assert_eq!(std::fs::read(&file).unwrap(), theirs, "it is not this project's to read, set aside or take away");
}

#[test]
fn comments_are_taken_back_once_and_only_where_the_window_holds_none() {
    let drafts = use_test_draft_dir("typed-once");
    let state = drafts.path();
    let root = Path::new("/work/project");
    Typed::default().write_review(state, "", held(root, &[comment("let a = 1;", 3, "why one?")]));

    let mut typed = Typed::default();
    assert!(typed.take_back_review(state, "", root, true).is_none(), "words in the window are newer than any file");
    assert!(typed.take_back_review(state, "", root, false).is_some(), "and the look is not spent on a window that held some");
    assert!(typed.take_back_review(state, "", root, false).is_none(), "the file is read at the first look only");
    assert!(!typed.review_stale(held(root, &[comment("let a = 1;", 3, "why one?")])), "what was read is what the window holds the file to hold");
}

#[test]
fn two_computers_with_one_folder_name_keep_their_own_files() {
    let drafts = use_test_draft_dir("typed-machines");
    let state = drafts.path();
    let root = Path::new("/home/me/project");
    Typed::default().write_review(state, "", held(root, &[comment("let a = 1;", 3, "here")]));
    Typed::default().write_review(state, "work", held(root, &[comment("let a = 1;", 3, "there")]));

    assert_eq!(Typed::default().take_back_review(state, "", root, false).unwrap()[0].said, "here");
    assert_eq!(Typed::default().take_back_review(state, "work", root, false).unwrap()[0].said, "there");
}

#[test]
fn a_message_that_was_typed_is_there_after_a_kill_and_is_gone_when_the_box_is_emptied() {
    let drafts = use_test_draft_dir("typed-message");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let mut before = Typed::default();
    assert!(before.commit_stale(root, "Fix the first line"));
    before.write_commit(state, "", root, "Fix the first line\n\nIt was one too many.");
    assert!(!before.commit_stale(root, "Fix the first line\n\nIt was one too many."));
    drop(before);

    let mut after = Typed::default();
    assert_eq!(after.take_back_commit(state, "", root, true).as_deref(), Some("Fix the first line\n\nIt was one too many."));

    // The commit went (or the person emptied the box): the file goes with the words.
    assert!(after.commit_stale(root, ""));
    after.write_commit(state, "", root, "");
    assert!(!commit_file(state, root).exists());
    assert!(Typed::default().take_back_commit(state, "", root, true).is_none());
}

#[test]
fn a_message_of_blanks_is_no_message_and_leaves_no_file() {
    let drafts = use_test_draft_dir("typed-blank");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let mut typed = Typed::default();
    assert!(!typed.commit_stale(root, "  \n "), "blanks are what an empty box holds");
    typed.write_commit(state, "", root, "  \n ");
    assert!(!commit_file(state, root).exists());
}

#[test]
fn a_message_is_taken_back_once_and_only_into_an_empty_box() {
    let drafts = use_test_draft_dir("typed-message-once");
    let state = drafts.path();
    let root = Path::new("/work/project");
    Typed::default().write_commit(state, "", root, "Fix the first line");

    let mut typed = Typed::default();
    assert!(typed.take_back_commit(state, "", root, false).is_none(), "words in the box are newer than any file");
    assert!(typed.take_back_commit(state, "", root, true).is_none(), "the file is looked at the first time only, so words that were put away since do not come back");
    assert!(commit_file(state, root).exists(), "and what was looked at was not taken away");
}

#[test]
fn a_message_that_is_not_text_is_set_aside() {
    let drafts = use_test_draft_dir("typed-message-bad");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let file = commit_file(state, root);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, [0xff, 0xfe, 0x00, 0xc3]).unwrap();

    assert!(Typed::default().take_back_commit(state, "", root, true).is_none());
    assert!(!file.exists());
    assert!(aside(&file).exists(), "what was in it is kept beside the place");
}

#[test]
fn the_messages_of_two_projects_are_two_files() {
    let drafts = use_test_draft_dir("typed-messages");
    let state = drafts.path();
    let (one, other) = (Path::new("/work/one"), Path::new("/work/other"));
    let mut typed = Typed::default();
    typed.write_commit(state, "", one, "about one");
    typed.write_commit(state, "", other, "about the other");
    typed.write_commit(state, "", one, "");

    assert!(Typed::default().take_back_commit(state, "", one, true).is_none());
    assert_eq!(Typed::default().take_back_commit(state, "", other, true).as_deref(), Some("about the other"));
}
