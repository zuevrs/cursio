//! The window's door as it is listened at (`serve_at`, build84): a question may be as long as a path is, a question that was cut at the limit
//! is not answered as if it were whole, and the command's side (`open_door`) and the window's side use one path.

use super::*;

#[test]
fn the_command_and_the_window_use_one_path_for_the_door() {
    assert_eq!(socket_path(), crate::open_door::door_path());
}

#[test]
fn a_question_that_was_cut_at_the_limit_is_not_answered_for_a_path_cut_short_is_another_path() {
    let reply = |question: &str| format!("you asked: {question}\n");
    assert_eq!(answer_to("status\n", reply), "you asked: status\n");
    // The end of the connection with no line end is the end of a question as well.
    assert_eq!(answer_to("status", reply), "you asked: status\n");
    let cut = "x".repeat(QUESTION_MOST as usize);
    assert_eq!(answer_to(&cut, reply), "cursio: that question is too long\n");
    let whole = format!("{}\n", "x".repeat(QUESTION_MOST as usize - 1));
    assert!(answer_to(&whole, reply).starts_with("you asked: xxx"));
}

#[test]
fn a_question_as_long_as_a_path_reaches_the_window_whole() {
    let dir = std::env::temp_dir().join(format!("cursio-wl{}", std::process::id()));
    let path = dir.join("w.sock");
    serve_at(&path, |question| format!("{}\n", question.len())).unwrap();
    let question = crate::open_door::question(&crate::open_door::Asked::Open(PathBuf::from(format!("/tmp/{}", "folder/".repeat(600)))));
    assert!(question.len() > 4000, "{}", question.len());
    assert_eq!(ask_at(&path, &question).unwrap(), format!("{}\n", question.len()));
    let _ = std::fs::remove_dir_all(&dir);
}
