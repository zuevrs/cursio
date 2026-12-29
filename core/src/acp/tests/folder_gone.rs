//! `cursio acp --cwd DIR` where DIR is gone (b438, `fix146`). It said `DIR: No such file or directory (os error 2)` and then the whole usage of the
//! command, as for a line that was not understood: the line is right and the folder is what is wrong, so the folder is told in the words of every
//! start in a folder (`start_folder`: `DIR is not a folder: it is not there`), alone on one line, and the usage is for a line that is wrong.
//! `parse_args` reads the line and leaves the world to `command` (`folder_line`, which is the line it says).

use super::*;
use crate::testkit::scratch::Scratch;

const GONE: &str = "/nonexistent/cursio-b438/work";

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// The words of `--cwd PATH -- agent --acp`, where the path is ONE word whatever its name holds (the temporary folder has a space in its name on some computers).
fn words_in(path: &Path) -> Vec<String> {
    let mut line = words("--cwd");
    line.push(path.display().to_string());
    line.extend(words("-- agent --acp"));
    line
}

#[test]
fn a_folder_that_is_gone_is_no_mistake_of_the_line() {
    let parsed = parse_args(&words(&format!("--cwd {GONE} -- agent --acp")), false, false, 80);
    assert!(parsed.is_ok(), "the line is right, and the folder is for the command to look at: {:?}", parsed.err());
}

#[test]
fn a_folder_that_is_gone_is_told_in_the_words_of_every_start_in_a_folder_on_one_line() {
    // A path from the root, whole for the system that runs the test (a Windows path with no drive is not whole there).
    let gone = crate::testkit::whole(GONE);
    let options = parse_args(&words(&format!("--cwd {gone} -- agent --acp")), false, false, 80).unwrap();
    assert_eq!(options.cwd, PathBuf::from(&gone), "the folder is the one that was given, whole");
    let said = folder_line(&options.cwd).expect("a folder that is not there is something to say");
    assert_eq!(said, format!("cursio: acp: {gone} is not a folder: it is not there"));
    assert!(!said.contains("os error") && !said.contains("No such file") && !said.contains('\n') && !said.contains("usage"), "{said}");
}

#[test]
fn a_folder_that_is_given_as_a_path_from_here_and_is_gone_is_named_whole() {
    let options = parse_args(&words("--cwd no/such/folder -- agent --acp"), false, false, 80).unwrap();
    // Joined name by name: the folder is spelled with the system's own separator, as the line says it.
    let gone = std::env::current_dir().unwrap().join("no").join("such").join("folder");
    assert_eq!(options.cwd, gone);
    let said = folder_line(&options.cwd).unwrap();
    assert_eq!(said, format!("cursio: acp: {} is not a folder: it is not there", gone.display()));
}

#[test]
fn a_folder_that_is_there_is_made_whole_as_it_was_and_is_nothing_to_say() {
    let scratch = Scratch::new("b438-there");
    let folder = scratch.create().to_path_buf();
    let options = parse_args(&words_in(&folder), false, false, 80).unwrap();
    assert_eq!(options.cwd, crate::os_fs::canonical(&folder).unwrap());
    assert_eq!(folder_line(&options.cwd), None);
    // No `--cwd`: the folder that this is run in, which is one.
    let options = parse_args(&words("-- agent --acp"), false, false, 80).unwrap();
    assert_eq!(options.cwd, std::env::current_dir().unwrap());
    assert_eq!(folder_line(&options.cwd), None);
}

#[test]
fn a_file_is_no_folder_to_work_in() {
    let scratch = Scratch::new("b438-file");
    let file = scratch.create().join("notes.txt");
    std::fs::write(&file, "text").unwrap();
    let options = parse_args(&words_in(&file), false, false, 80).unwrap();
    let said = folder_line(&options.cwd).expect("a file is no folder");
    assert_eq!(said, format!("cursio: acp: {} is not a folder", options.cwd.display()));
}

#[test]
fn a_command_that_was_run_in_a_folder_that_is_gone_has_none_and_says_so_in_words() {
    // `parse_args` gives such a command an empty folder (it has none to give), and what is said of it never carries the system's number.
    let said = folder_line(Path::new("")).expect("an empty folder is something to say");
    assert!(said.starts_with("cursio: acp: no folder to work in") && !said.contains("os error"), "{said}");
}

#[test]
fn a_line_that_is_wrong_is_still_a_mistake_of_the_line_whatever_its_folder_is() {
    // The usage is for a line that was not understood: this one is not, whatever the folder is.
    assert!(parse_args(&words("--approve sometimes -- agent --acp"), false, false, 80).is_err());
    assert!(parse_args(&words(&format!("--cwd {GONE} --approve sometimes -- agent --acp")), false, false, 80).is_err());
}
