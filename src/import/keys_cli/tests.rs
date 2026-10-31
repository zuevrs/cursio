//! `cursio import --keys`: the text and the JSON that it prints, the exit codes, and that it only reads. The files are small ones that a test
//! writes in a folder of its own.

use super::*;
use crate::import::tests_folder;

const TMUX: &str = "set -g prefix C-a\nbind c new-window\nbind | split-window -h\nbind r source-file ~/.tmux.conf\n";

/// A file of `source` with `text` in a folder of the test's own, and what was read from it.
fn file(source: KeySource, name: &str, text: &str) -> (PathBuf, Vec<Block>) {
    let folder = tests_folder("keys-cli");
    let path = folder.join(name);
    std::fs::write(&path, text).expect("a file to read");
    let blocks = read_all(&[KeyFound { source, path: path.clone() }]);
    (path, blocks)
}

#[test]
fn the_text_names_the_terminal_and_lists_what_comes_and_what_does_not() {
    let (_, blocks) = file(KeySource::Tmux, "tmux.conf", TMUX);
    let text = report(&blocks);
    assert!(text.starts_with("tmux ("), "{text}");
    assert!(text.contains("prefix C-a comes along as Cursio's prefix (ctrl-a)"), "{text}");
    assert!(text.contains("2 keys come along:"), "{text}");
    assert!(text.contains("1 key has no counterpart in Cursio:"), "a count of one is told in the singular: {text}");
    assert!(text.lines().any(|line| line.contains("C-a c") && line.contains("new-tab") && line.contains("prefix c")), "{text}");
    assert!(text.lines().any(|line| line.contains("C-a r") && line.contains("source-file")), "a key with no counterpart says what it does: {text}");
}

#[test]
fn the_json_has_a_row_for_each_key_and_says_that_it_writes_nothing() {
    let (path, blocks) = file(KeySource::Tmux, "tmux.conf", TMUX);
    let json = json_of(&blocks);
    assert_eq!(json["writes"], false);
    let terminal = &json["terminals"][0];
    assert_eq!(terminal["source"], "tmux");
    assert_eq!(terminal["path"], path.to_string_lossy().as_ref());
    assert_eq!(terminal["prefix"]["word"], "ctrl-a");
    let keys = terminal["keys"].as_array().expect("a list of keys");
    assert_eq!(keys.len(), 3, "{keys:?}");
    for key in keys {
        for field in ["key", "does", "command", "line", "why", "remark"] {
            assert!(key.get(field).is_some(), "{field} is there, null or not: {key}");
        }
    }
    let left: Vec<_> = keys.iter().filter(|key| key["command"].is_null()).collect();
    assert_eq!(left.len(), 1, "{keys:?}");
    assert!(left[0]["line"].is_null(), "a key with no counterpart has no line to write: {}", left[0]);
    assert!(left[0]["why"].as_str().is_some_and(|why| why.contains("source-file")), "{}", left[0]);
    assert!(keys.iter().filter(|key| !key["command"].is_null()).all(|key| key["line"].is_string()), "{keys:?}");
}

#[test]
fn a_file_with_no_keys_and_a_file_that_is_gone_are_told_each_in_its_own_words() {
    let (_, blocks) = file(KeySource::Tmux, "empty.conf", "");
    let text = report(&blocks);
    assert!(text.contains("no keys in it"), "{text}");
    assert_eq!(json_of(&blocks)["terminals"][0]["keys"].as_array().map(Vec::len), Some(0));

    let folder = tests_folder("keys-cli-gone");
    let missing = folder.join("vanished.conf");
    let blocks = read_all(&[KeyFound { source: KeySource::Kitty, path: missing }]);
    assert!(blocks[0].read.is_err());
    let text = report(&blocks);
    assert!(text.contains("vanished.conf"), "the file is named: {text}");
    assert!(json_of(&blocks)["terminals"][0]["problem"].is_string());
}

#[test]
fn the_command_says_by_its_exit_code_what_it_found() {
    let (path, _) = file(KeySource::Tmux, "tmux.conf", TMUX);
    assert_eq!(command(Some(KeySource::Tmux), Some(&path), true), 0);
    assert_eq!(command(Some(KeySource::Tmux), Some(&path), false), 0);
    let gone = path.with_file_name("vanished.conf");
    assert_eq!(command(Some(KeySource::Tmux), Some(&gone), true), 1, "a file that cannot be read is a failure");
    assert_eq!(command(None, Some(&path), false), 2, "a file with no terminal named is not guessed at");
}

#[test]
fn it_reads_and_never_writes() {
    let (path, blocks) = file(KeySource::Tmux, "tmux.conf", TMUX);
    let before = std::fs::read_to_string(&path).expect("the file");
    let folder = path.parent().expect("a folder").to_path_buf();
    let _ = report(&blocks);
    let _ = json_of(&blocks);
    let _ = command(Some(KeySource::Tmux), Some(&path), true);
    assert_eq!(std::fs::read_to_string(&path).expect("the file"), before, "the file that was read is as it was");
    let names: Vec<_> = std::fs::read_dir(&folder).expect("the folder").filter_map(Result::ok).map(|entry| entry.file_name()).collect();
    assert_eq!(names.len(), 1, "nothing was made beside it: {names:?}");
}
