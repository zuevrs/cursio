//! A path that is not text (a Folder that another program of the person's made) in the JSON of `cursio import`: `json!` unwraps what `serde`
//! refuses, and `serde` refuses a path that is not valid text, so each document names such a path with the mark for what could not be read.

use super::*;
use crate::testkit::small::not_text;

fn odd() -> PathBuf {
    PathBuf::from("/home/anna").join(not_text())
}

/// Whether `said` is what a document names `odd()` by: a path whose parent is the folder that `odd()` was made under, compared as paths so that the separator the system writes is no matter
/// (a Windows path has `\` where this one has `/`), and the mark for what could not be read where the name is.
fn names_the_odd_path(said: &str) -> bool {
    PathBuf::from(said).parent() == Some(PathBuf::from("/home/anna").as_path()) && said.contains('\u{fffd}')
}

#[test]
fn the_document_of_a_read_names_a_path_that_is_not_text_and_does_not_stop() {
    let document = json_of(&Imported::new(Source::Ghostty), &odd());
    let said = document["path"].as_str().expect("the path is a word");
    assert!(names_the_odd_path(said), "{said}");
}

#[test]
fn the_document_of_the_keys_names_a_path_that_is_not_text_and_does_not_stop() {
    use super::key_files::KeySource;
    use super::keys_cli::Block;
    let blocks = [Block { source: KeySource::Tmux, path: odd(), read: Err("it cannot be read".to_string()) }];
    let document = keys_cli::json_of(&blocks);
    let said = document["terminals"][0]["path"].as_str().expect("the path is a word");
    assert!(names_the_odd_path(said), "{said}");
}
