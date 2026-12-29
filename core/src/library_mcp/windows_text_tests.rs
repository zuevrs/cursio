//! A file of an agent that a Windows program saved: with the byte-order mark of UTF-8 in front of its text (read as the text that it is),
//! or as UTF-16 (refused in words that say how it is saved, not read as letters with NUL bytes between them).

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn an_agents_file_with_a_mark_in_front_is_read_and_one_saved_as_utf16_is_refused_in_words() {
    let root = Scratch::new("library-mcp-text");
    root.create();
    let marked = root.join("mcp.json");
    std::fs::write(&marked, b"\xEF\xBB\xBF{\"mcpServers\":{}}").unwrap();
    assert_eq!(read_agent_file(&marked).unwrap().as_deref(), Some("{\"mcpServers\":{}}"), "the mark is no character of the text");
    let wide = root.join("wide.json");
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend("{\"mcpServers\":{}}".encode_utf16().flat_map(u16::to_le_bytes));
    std::fs::write(&wide, bytes).unwrap();
    assert_eq!(read_agent_file(&wide).unwrap_err(), "cannot be read (the file is saved as UTF-16, Cursio reads UTF-8)");
}
