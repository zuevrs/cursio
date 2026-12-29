//! A Worktree whose folder is not text (a Folder that another program of the person's made): the answer of a start that is for a program
//! (`--json`) names it with the mark for what could not be read. `json!` unwraps what `serde` refuses, and `serde` refuses a path that is not
//! valid text, which would stop the command after the panes it asked for were made.

use super::*;
use crate::testkit::small::not_text;

#[test]
fn the_answer_for_a_program_names_a_worktree_whose_folder_is_not_text_and_does_not_stop() {
    let top = PathBuf::from("/work").join(not_text());
    let made = Made {
        name: "odd".into(),
        branch: "cursio/odd".into(),
        path: top.clone(),
        cwd: top.join("sub"),
        from: "main at abc123456".into(),
        commit: "abc123456".into(),
        base: format!("abc123456{}", "0".repeat(31)),
        left_behind: None,
        copied: Vec::new(),
        notes: Vec::new(),
    };
    let object = Placed::Own(made).json(4, "/work");
    let folder = object["folder"].as_str().expect("the folder is a word");
    assert!(folder.starts_with("/work/") && folder.contains('\u{fffd}') && folder.ends_with("/sub"), "{folder}");
    let path = object["worktree"]["path"].as_str().expect("the path of the Worktree is a word");
    assert!(path.starts_with("/work/") && path.contains('\u{fffd}'), "{path}");
}
