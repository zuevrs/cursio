//! `server_manager_notes`: what the helpers of a Manager did, written to the notes of the Manager's Project. The panes are the server's test panes
//! (no program, no terminal) and each test has folders of its own: nothing here starts a shell or an agent.

use super::*;
use crate::manager_notes;
use crate::testkit::scratch;
use std::path::{Path, PathBuf};

fn server_in(data: &Path) -> Arc<Server> {
    let server = Server::new_test_server();
    server.remember_in(data);
    server
}

/// A folder of the test's own, as the system names it.
fn folder(name: &str) -> PathBuf {
    let dir = scratch::fresh(name);
    crate::os_fs::canonical(&dir).unwrap_or(dir)
}

/// A Project: a folder with a `.git` in it.
fn project(base: &Path, name: &str) -> PathBuf {
    let root = base.join(name);
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    root
}

/// A Manager (pane `id`: a test pane with no parent is one) that works in `at`.
fn manager_in(server: &Server, id: u32, at: &Path) {
    let _rx = server.add_test_pane(id, None, "claude", None);
    lock(&server.pane(id).expect("the pane").inner).cwd = Some(at.to_string_lossy().into_owned());
}

/// A helper (pane `id`) of the pane `parent`, called `name`.
fn helper(server: &Server, id: u32, parent: u32, name: &str) {
    let _rx = server.add_test_pane(id, Some(parent), "sh", None);
    lock(&server.pane(id).expect("the pane").inner).name = Some(name.into());
}

fn finished(server: &Server, parent: u32, child: u32, name: &str, secs: u64, said: &str) {
    server.note_feed(parent, child, name, FeedKind::Finished, Some(Duration::from_secs(secs)), Some(said));
}

/// The lines of notes that the file of `project` has, oldest first.
fn notes_of(data: &Path, project: &Path) -> Vec<String> {
    let text = manager_notes::read_in(data, project).unwrap().unwrap_or_default();
    text.lines().filter(|line| line.starts_with("- ")).map(str::to_string).collect()
}

fn said(state: AgentState, message: &str) -> Said {
    Said { state: Some(state), agent: Some("Codex".into()), session: Some("bbbb-2222".into()), message: Some(message.into()), ..Said::nothing() }
}

#[test]
fn the_helpers_of_a_manager_come_to_the_notes_of_its_project_in_the_order_they_were_heard() {
    let (data, base) = (folder("notes-data"), folder("notes-base"));
    let app = project(&base, "app");
    let server = server_in(&data);
    manager_in(&server, 1, &app.join("src"));
    helper(&server, 2, 1, "builder");
    helper(&server, 3, 1, "reviewer");
    server.note_feed(1, 2, "builder", FeedKind::Started, None, None);
    server.note_feed(1, 3, "reviewer", FeedKind::Started, None, None);
    finished(&server, 1, 2, "builder", 360, "Wrote the schema");
    server.note_feed(1, 3, "reviewer", FeedKind::Failed, None, Some("cargo test failed"));
    assert_eq!(server.notes_waiting(), 4, "heard, and not yet on the disk: the disk is waited for by the tick");
    assert!(manager_notes::read_in(&data, &app).unwrap().is_none());
    server.notes_flush().expect("written");
    assert_eq!(server.notes_waiting(), 0);
    let lines = notes_of(&data, &app);
    // `- 2027-01-15 11:00 ` is 19 letters: the time is the clock's and the rest is what this says.
    let ends: Vec<&str> = lines.iter().map(|line| &line[19..]).collect();
    assert_eq!(
        ends,
        ["builder started", "reviewer started", "builder finished in 6m: Wrote the schema", "reviewer failed: cargo test failed"],
        "{lines:?}"
    );
}

#[test]
fn a_manager_that_comes_back_after_a_restart_finds_what_was_done_and_its_helpers_go_on_below() {
    let (data, base) = (folder("notes-restart-data"), folder("notes-restart-base"));
    let app = project(&base, "app");
    {
        let first = server_in(&data);
        manager_in(&first, 1, &app);
        helper(&first, 2, 1, "builder");
        first.note_feed(1, 2, "builder", FeedKind::Started, None, None);
        finished(&first, 1, 2, "builder", 120, "Wrote the schema");
        first.notes_flush().expect("the tick writes what it holds");
    }
    // The server that starts next has no feed, and its Manager is in a pane with another number.
    let second = server_in(&data);
    manager_in(&second, 7, &app);
    helper(&second, 8, 7, "fixer");
    second.note_feed(7, 8, "fixer", FeedKind::Started, None, None);
    second.notes_flush().expect("written");
    let lines = notes_of(&data, &app);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[0].ends_with("builder started") && lines[1].ends_with("builder finished in 2m: Wrote the schema"), "{lines:?}");
    assert!(lines[2].ends_with("fixer started"), "what the new server heard is after what the old one wrote: {lines:?}");
}

#[test]
fn the_manager_of_a_worktree_writes_where_the_manager_of_the_project_does() {
    let (data, base) = (folder("notes-copy-data"), folder("notes-copy-base"));
    let app = project(&base, "app");
    std::fs::create_dir_all(app.join(".git/worktrees/side")).unwrap();
    std::fs::create_dir_all(base.join("side")).unwrap();
    std::fs::write(app.join(".git/worktrees/side/HEAD"), "0123456789abcdef0123456789abcdef01234567\n").unwrap();
    std::fs::write(base.join("side/.git"), format!("gitdir: {}\n", app.join(".git/worktrees/side").display())).unwrap();
    let server = server_in(&data);
    manager_in(&server, 1, &base.join("side"));
    helper(&server, 2, 1, "builder");
    server.note_feed(1, 2, "builder", FeedKind::Started, None, None);
    server.notes_flush().expect("written");
    assert_eq!(notes_of(&data, &app).len(), 1, "the Project's file");
    assert!(notes_of(&data, &base.join("side")).is_empty(), "and none for the Worktree");
}

#[test]
fn a_pane_that_is_not_a_manager_has_no_notes() {
    let (data, base) = (folder("notes-plain-data"), folder("notes-plain-base"));
    let app = project(&base, "app");
    let server = server_in(&data);
    manager_in(&server, 1, &app);
    helper(&server, 2, 1, "builder");
    helper(&server, 3, 2, "grandchild");
    // Pane 2 started pane 3, and the person never marked pane 2: nobody leads, so nothing is noted. Pane 1 was a Manager and stops being one.
    server.note_feed(2, 3, "grandchild", FeedKind::Started, None, None);
    server.set_manager(1, false).expect("unmarked");
    server.note_feed(1, 2, "builder", FeedKind::Started, None, None);
    assert_eq!(server.notes_waiting(), 0);
    server.notes_flush().expect("nothing to write");
    assert!(!data.join(manager_notes::FOLDER).exists(), "no file and no folder were made");
}

#[test]
fn a_server_that_keeps_no_files_keeps_no_notes() {
    let (base,) = (folder("notes-nofile-base"),);
    let app = project(&base, "app");
    let server = Server::new_test_server();
    manager_in(&server, 1, &app);
    helper(&server, 2, 1, "builder");
    server.note_feed(1, 2, "builder", FeedKind::Started, None, None);
    assert_eq!(server.notes_waiting(), 0, "a server inside a window keeps nothing that outlives it, and this is the same");
    server.notes_flush().expect("nothing to write");
}

#[test]
fn the_same_word_twice_is_one_line_as_it_is_one_line_of_the_feed() {
    let (data, base) = (folder("notes-twice-data"), folder("notes-twice-base"));
    let app = project(&base, "app");
    let server = server_in(&data);
    manager_in(&server, 1, &app);
    helper(&server, 2, 1, "builder");
    for _ in 0..3 {
        server.note_feed(1, 2, "builder", FeedKind::Waiting, None, Some("Run the migration? (y/n)"));
    }
    server.notes_flush().expect("written");
    let lines = notes_of(&data, &app);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with("builder is waiting for an answer: Run the migration? (y/n)"), "{lines:?}");
}

#[test]
fn a_helper_that_says_it_is_done_is_noted_through_the_door_that_an_agent_uses() {
    let (data, base) = (folder("notes-said-data"), folder("notes-said-base"));
    let app = project(&base, "app");
    let server = server_in(&data);
    manager_in(&server, 1, &app);
    helper(&server, 2, 1, "builder");
    let pane = server.pane(2).expect("the helper");
    server.apply_said(&pane, &mut lock(&pane.inner), said(AgentState::Working, "Ran cargo test"));
    server.apply_said(&pane, &mut lock(&pane.inner), said(AgentState::Done, "all green"));
    server.notes_flush().expect("written");
    let lines = notes_of(&data, &app);
    assert_eq!(lines.len(), 1, "work is no news and the finish is: {lines:?}");
    assert!(lines[0].ends_with("builder finished: all green"), "{lines:?}");
}

#[test]
fn a_manager_in_no_project_is_not_noted() {
    let (data, base) = (folder("notes-home-data"), folder("notes-home-base"));
    let home = base.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let _pin = crate::procinfo::pin_home_in_test(home.clone());
    let server = server_in(&data);
    manager_in(&server, 1, &home);
    helper(&server, 2, 1, "builder");
    server.note_feed(1, 2, "builder", FeedKind::Started, None, None);
    server.notes_flush().expect("nothing to write");
    assert!(!data.join(manager_notes::FOLDER).exists(), "the home folder is every Project of the person at once");
}

#[test]
fn the_folder_is_read_when_a_line_is_heard_so_a_manager_that_moved_or_closed_before_the_tick_is_still_noted_where_it_was() {
    let (data, base) = (folder("notes-moved-data"), folder("notes-moved-base"));
    let (app, other) = (project(&base, "app"), project(&base, "other"));
    let server = server_in(&data);
    manager_in(&server, 1, &app);
    helper(&server, 2, 1, "builder");
    server.note_feed(1, 2, "builder", FeedKind::Started, None, None);
    lock(&server.pane(1).expect("the Manager").inner).cwd = Some(other.to_string_lossy().into_owned());
    server.note_feed(1, 2, "builder", FeedKind::Failed, None, Some("it broke"));
    assert!(server.close_pane(1, false));
    server.notes_flush().expect("written");
    assert_eq!(notes_of(&data, &app).len(), 1, "the line heard in `app`");
    assert_eq!(notes_of(&data, &other).len(), 1, "the line heard after the move");
}

#[test]
fn lines_that_cannot_be_written_wait_for_the_next_tick_and_go_in_before_what_came_after() {
    let (data, base) = (folder("notes-wait-data"), folder("notes-wait-base"));
    let app = project(&base, "app");
    let server = server_in(&data);
    manager_in(&server, 1, &app);
    helper(&server, 2, 1, "builder");
    // A file where the folder of the notes should be: nothing can be written.
    std::fs::write(data.join(manager_notes::FOLDER), b"in the way").unwrap();
    server.note_feed(1, 2, "builder", FeedKind::Started, None, None);
    finished(&server, 1, 2, "builder", 60, "first");
    assert!(server.notes_flush().is_err());
    assert_eq!(server.notes_waiting(), 2, "kept for the next tick");
    std::fs::remove_file(data.join(manager_notes::FOLDER)).unwrap();
    server.note_feed(1, 2, "builder", FeedKind::Failed, None, Some("later"));
    server.notes_flush().expect("written now");
    let lines = notes_of(&data, &app);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[0].ends_with("builder started") && lines[1].ends_with("first") && lines[2].ends_with("builder failed: later"), "{lines:?}");
}

#[test]
fn a_disk_that_cannot_be_written_does_not_grow_the_memory_of_the_server_without_an_end() {
    let (data, base) = (folder("notes-flood-data"), folder("notes-flood-base"));
    let app = project(&base, "app");
    let server = server_in(&data);
    manager_in(&server, 1, &app);
    std::fs::write(data.join(manager_notes::FOLDER), b"in the way").unwrap();
    for child in 0..server_manager_notes::WAITING_MOST as u32 + 100 {
        server.note_feed(1, 100 + child, "builder", FeedKind::Started, None, None);
    }
    assert_eq!(server.notes_waiting(), server_manager_notes::WAITING_MOST);
    assert!(server.notes_flush().is_err());
    assert_eq!(server.notes_waiting(), server_manager_notes::WAITING_MOST, "and a failed write puts back no more than it took");
}
