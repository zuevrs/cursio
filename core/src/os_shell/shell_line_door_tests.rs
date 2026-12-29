//! The one door by which a line is handed to a shell that is started with it (`os_shell::push_line`). What a shell reads of its command line is its own: `cmd` reads quotes by rules of its own, and a Git Bash halves each run of
//! backslashes (`git_bash_line_tests`), so a file of the program that put a line after `command_args` with `Command::arg` would be right for the shells that read as the C runtime does, and wrong for those two.

use crate::testkit::{rs_files, test_files::is_test_file, tree};

#[test]
fn every_file_that_asks_for_the_words_of_a_shell_to_run_a_line_hands_the_line_over_with_push_line() {
    let src = tree::root().join("src");
    let mut files = Vec::new();
    rs_files::walk(&src, &mut files);
    let core = crate::testkit::tree::root().join("core/src");
    rs_files::walk(&core, &mut files);
    assert!(files.len() > 500, "the walk of src finds the program's files; it found {}", files.len());
    let (mut asking, mut wrong) = (Vec::new(), Vec::new());
    for file in files {
        let path = file.to_string_lossy().replace('\\', "/");
        // The file that makes the door, and its tests, and the tests of every other file, say the words as they like.
        if is_test_file(&path) || path.ends_with("/src/os_shell.rs") || path.contains("/src/os_shell/") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        if !text.contains("os_shell::command_args(") {
            continue;
        }
        asking.push(path.clone());
        if !text.contains("os_shell::push_line(") {
            wrong.push(path);
        }
    }
    assert!(asking.iter().any(|path| path.ends_with("/src/limits.rs")), "the walk found the file that runs the status line of an agent: {asking:?}");
    assert!(asking.len() >= 5, "the walk found the files that start a shell with a line: {asking:?}");
    assert!(wrong.is_empty(), "these files ask for the words of a shell to run a line and do not hand the line over with `os_shell::push_line`, which writes it for the shell that is asked: {wrong:?}");
}
