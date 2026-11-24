//! What the window tests of a process share of Cursio's state folder (`config::data_dir`, one folder for the whole process): the marks of the Sessions panel are a file in it, and a window test that names a session, pins one or
//! makes a group leaves them to the window test after it, where a group is a head in the list of every window that is drawn. Each window test begins with none (`probe::lock_window`).

use super::*;

#[test]
fn a_window_test_begins_with_none_of_the_marks_that_the_one_before_it_left() {
    // The test before: it names a session and makes a group, in the file that every window of the process shares.
    {
        let _before = crate::probe::lock_window();
        let groups = [GroupEdit::Make { id: "left".to_string(), name: "Left behind".to_string() }];
        let edits = [("claude:left-behind".to_string(), Edit::Name(Some("Left behind".to_string())))];
        let (marks, saved) = session_marks::edit_all(&session_marks::path(), &groups, &edits, session_marks::now_ms());
        assert!(saved.is_ok() && marks.is_some(), "the marks were written: {saved:?}");
        assert_eq!(session_marks::load(&session_marks::path()).name("claude:left-behind"), Some("Left behind"));
    }
    // The test after it takes the window lock as every window test does, and its window reads the file.
    let _after = crate::probe::lock_window();
    assert_eq!(session_marks::load(&session_marks::path()), Marks::default(), "the second test found what the first one left");
}
