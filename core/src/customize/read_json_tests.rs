//! The JSON files of the agents that the Customize page reads are read as text that a person or a program saved on Windows: a file that an editor put
//! its mark in front of is the JSON that it holds, and a file that was saved as UTF-16 is told as that, not as JSON that is not valid.

use super::*;
use crate::testkit::scratch::Scratch;

const SERVERS: &str = "{\"mcpServers\":{\"files\":{\"command\":\"files-server\"}}}\n";

/// The file `name` that holds these bytes, in a folder of its own that the returned place takes away when it ends.
fn saved(name: &str, bytes: &[u8]) -> (Scratch, std::path::PathBuf) {
    let place = Scratch::new("customize-json");
    let file = place.create().join(name);
    std::fs::write(&file, bytes).unwrap();
    (place, file)
}

#[test]
fn a_json_file_that_a_windows_editor_saved_with_its_mark_is_read_as_the_json_that_it_holds() {
    let (_place, file) = saved("mcp.json", format!("\u{feff}{SERVERS}").as_bytes());
    let read = read_json(&file);
    if cfg!(windows) {
        let value = read.unwrap().expect("a file that is there has a value");
        assert_eq!(value["mcpServers"]["files"]["command"], "files-server");
    } else {
        // A Unix reads a file as it is, and a mark in front of the first brace is no JSON.
        assert_eq!(read, Err("is not valid JSON".to_string()));
    }
}

#[test]
fn a_json_file_without_the_mark_is_read_as_it_is_and_a_file_that_is_not_there_is_no_value() {
    let (place, file) = saved("mcp.json", SERVERS.as_bytes());
    let value = read_json(&file).unwrap().expect("a file that is there has a value");
    assert_eq!(value["mcpServers"]["files"]["command"], "files-server");
    assert_eq!(read_json(&place.join("none.json")), Ok(None));
    let (_other, damaged) = saved("mcp.json", b"{\"mcpServers\":");
    assert_eq!(read_json(&damaged), Err("is not valid JSON".to_string()));
}

#[test]
fn a_json_file_that_was_saved_as_utf16_is_told_to_be_so_where_a_windows_program_saves_it_so() {
    let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain(SERVERS.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let (_place, file) = saved("mcp.json", &wide);
    let why = read_json(&file).expect_err("UTF-16 is not what Cursio reads");
    assert!(!why.is_empty());
    if cfg!(windows) {
        assert_eq!(why, crate::import::UTF16_WORDS);
    }
}
