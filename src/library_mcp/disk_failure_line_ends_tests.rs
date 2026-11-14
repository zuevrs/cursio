//! The `config.toml` of Codex, saved by a program of Windows with CRLF at every line end, is changed in place with CRLF at every line end:
//! what the person wrote is as they wrote it (`toml_edit` prints every line end as LF, so that one server turned every line of the file
//! into another kind of line end). The file is in a folder of the test's own.

use super::*;

#[test]
fn codex_config_with_crlf_line_ends_is_changed_in_place_and_every_line_end_is_still_crlf() {
    let home = std::env::temp_dir().join(format!("cursio-library-line-ends-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    // Spelled the way the files are found, so that paths can be compared (a temp folder is a link on a Mac).
    let home = crate::os_fs::canonical(&home).unwrap();
    let (folders, library) = (Folders::under(&home), Library::at(home.join("lib")));
    library.add_server(Server::stdio("docs", "npx", &["-y", "docs-server"]), false).unwrap();

    let file = folders.codex.join("config.toml");
    let mine = "# my codex\r\nmodel = \"o3\"\r\n\r\n[projects.\"/work\"]\r\ntrust_level = \"trusted\" # keep\r\n";
    std::fs::write(&file, mine).unwrap();
    let done = change(&library, &folders, Agent::Codex, &["docs".to_string()], false, false);
    assert!(done.iter().all(|line| !line.bad), "{done:?}");
    let now = std::fs::read_to_string(&file).unwrap();
    assert!(now.starts_with(mine.trim_end()), "everything that was there is as it was:\n{now:?}");
    assert!(now.contains("[mcp_servers.docs]"), "{now:?}");
    assert_eq!(now.matches('\n').count(), now.matches("\r\n").count(), "a line end that is not CRLF: {now:?}");
    let _ = std::fs::remove_dir_all(&home);
}
