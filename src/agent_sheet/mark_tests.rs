//! A settings file that a Windows editor put its byte-order mark in front of (Notepad, or PowerShell 5.1 told `-Encoding UTF8`) is the file it was: the page of an agent reads it as
//! Cursio reads text (`os_fs::read_text`), and a whole JSON is not told to be no JSON at its first line.

use super::test_home::TestHome as Home;
use super::*;

#[test]
fn a_file_with_the_mark_of_a_windows_editor_in_front_is_read_as_the_file_it_is() {
    let home = Home::new("mark");
    home.write(".claude/settings.json", "\u{feff}{\n  \"model\": \"opus\"\n}\n");
    home.write(".claude.json", "\u{feff}{\"mcpServers\": {\"files\": {\"command\": \"npx\", \"args\": [\"-y\", \"@modelcontextprotocol/server-filesystem\"]}}}");
    let facts = home.facts(VendorId::Claude);
    let file = facts.file.as_ref().unwrap();
    if cfg!(windows) {
        let model = facts.settings.iter().find(|setting| setting.key.id == "model").and_then(|setting| setting.shown.as_deref());
        assert!(matches!(file.state, FileState::Found { .. }), "{:?}", file.state);
        assert_eq!(model, Some("opus"));
        assert!(facts.servers_notes.is_empty(), "{:?}", facts.servers_notes);
        assert_eq!(facts.servers.len(), 1, "{:?}", facts.servers);
    } else {
        // A Unix reads what `read_to_string` reads and says what it says (`os_fs::read_text`).
        assert_eq!(file.state, FileState::Unreadable("Not valid JSON at line 1.".to_string()));
    }
}
