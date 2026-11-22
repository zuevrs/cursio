//! `server_lineage` when the file of the memory (`lineage.json`) cannot be read: another program holds it (a scan, a backup tool: a reader that comes while it does is told that the file
//! is in use, and a Windows file that is held so can still be put over), so what is in it is not known. A file that was whole is not written over by a memory that knows nothing of it, and
//! what the server learns meanwhile is put with what the file has, once it can be read. Each test has a folder of its own, and the panes are the server's test panes.

use super::*;
use crate::lineage::{self, Read};
use crate::testkit::scratch;
use std::path::Path;

fn said(session: Option<&str>) -> Said {
    Said { state: Some(AgentState::Done), agent: Some("Claude Code".into()), session: session.map(str::to_string), ..Said::nothing() }
}

/// A Manager (pane `id`) whose agent said its session.
fn manager(server: &Server, id: u32, session: &str) {
    let _rx = server.add_test_pane(id, None, "claude", None);
    let pane = server.pane(id).expect("the pane");
    server.apply_said(&pane, &mut lock(&pane.inner), said(Some(session)));
}

/// A helper (pane `id`) under `parent` that the line made, called `name`.
fn helper(server: &Server, id: u32, parent: u32, name: &str, line: &str) {
    let _rx = server.add_test_pane(id, Some(parent), "sh", None);
    let pane = server.pane(id).expect("the pane");
    lock(&pane.inner).name = Some(name.into());
    server.lineage_began(&pane, parent, Some(line));
}

/// The names of the helpers that the memory of a server has.
fn names(server: &Server) -> Vec<String> {
    let mut names: Vec<String> = server.lineage_snapshot().kin().iter().map(|kin| kin.name.clone()).collect();
    names.sort();
    names
}

/// A server that kept a helper called `older` in a file of this folder, and the bytes of the file as it left them.
fn an_earlier_server_left_a_file(dir: &Path) -> Vec<u8> {
    let server = Server::new_test_server();
    assert_eq!(server.remember_in(dir), Read::Missing);
    manager(&server, 1, "mgr-0001");
    helper(&server, 2, 1, "older", "claude --resume aaaa-1111\r");
    server.lineage_flush().expect("the file is written");
    let whole = std::fs::read(dir.join(lineage::FILE)).expect("the file is there");
    assert!(String::from_utf8_lossy(&whole).contains("older"), "the file has the helper");
    whole
}

/// What a program that reads the file for a while is to the system: it shares no read with anyone (a reader that comes is told `in use`, as it is by a scan that has it open) and it shares the
/// delete, so a file that is put over it is put (which is what a save does). The file is read again when the holder is dropped.
#[cfg(windows)]
fn held(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const FILE_SHARE_DELETE: u32 = 0x0000_0004;
    std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_DELETE).open(path).expect("the test holds the file")
}

#[cfg(windows)]
#[test]
fn a_file_that_cannot_be_read_is_not_written_over_by_a_memory_that_knows_nothing_of_it() {
    let dir = scratch::fresh("lineage-unreadable");
    let whole = an_earlier_server_left_a_file(&dir);
    let holder = held(&dir.join(lineage::FILE));

    // The next server begins while the file is held: it cannot read it, and it knows nothing of it.
    let server = Server::new_test_server();
    let read = server.remember_in(&dir);
    assert_ne!(read, Read::Whole, "a file that cannot be opened was not read");
    manager(&server, 1, "mgr-0002");
    helper(&server, 2, 1, "newer", "claude --resume bbbb-2222\r");
    let _ = server.lineage_flush();

    drop(holder);
    assert_eq!(std::fs::read(dir.join(lineage::FILE)).unwrap(), whole, "the file was whole and was not read: it is as it was left, and nothing of this server was put over it");
    assert!(!dir.join(format!("{}.bad", lineage::FILE)).exists(), "nothing was set aside either: the file is no damaged one");

    // The file can be read now: what it has and what this server learned are one memory, and are written.
    server.lineage_flush().expect("the file is written once it can be read");
    let after = Server::new_test_server();
    assert_eq!(after.remember_in(&dir), Read::Whole);
    assert_eq!(names(&after), ["newer", "older"], "the helper of the earlier server is not lost, and the one of this server is kept");
}
