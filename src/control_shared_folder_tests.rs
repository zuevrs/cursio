// The note that `agent start` adds when the pane it has just started works in the Folder of another helper of the same caller (b178):
// the words, who counts as a sibling, which Folders are one, and the call of it through the server's own list of panes. The default
// (nothing said, nothing refused) is pinned by the first test, and by `manager_start_thread_gui.sh` with a real server.
use super::*;
use crate::wire::{PaneStatus, pane_info_for_test};

const THERE: &str = "/tmp/project";

/// The words for pane 4 (builder), which is what most tests expect to be told.
const NOTE: &str = "note: pane 4 (builder) works in this Folder already; workers that write at the same time need a Worktree each (worktree_new with agent and prompt)";

/// A helper of pane 1 (the caller) that runs `process` in `folder`.
fn helper(id: u32, name: Option<&str>, process: &str, folder: &str) -> PaneInfo {
    PaneInfo {
        process: process.into(),
        cwd: Some(folder.into()),
        name: name.map(str::to_string),
        parent: Some(1),
        ..pane_info_for_test(id)
    }
}

/// The note for the new pane `new_pane` of the caller, pane 1.
fn note(panes: &[PaneInfo], new_pane: u32) -> Option<String> {
    shared_folder_note(panes, 1, new_pane, &Config::default())
}

#[test]
fn the_first_helper_in_a_folder_is_told_nothing_not_even_when_its_manager_is_in_that_folder() {
    let manager = PaneInfo { parent: None, ..helper(1, Some("manager"), "claude", THERE) };
    let panes = [manager, helper(4, Some("builder"), "claude", THERE)];
    assert_eq!(note(&panes, 4), None, "the caller is the parent of the helper and not its sibling");
    assert_eq!(note(&[], 4), None, "no panes at all");
}

#[test]
fn a_second_helper_in_the_same_folder_is_told_who_works_there_already_in_these_words() {
    let panes = [helper(4, Some("builder"), "claude", THERE), helper(5, Some("reviewer"), "codex", THERE)];
    assert_eq!(note(&panes, 5).as_deref(), Some(NOTE));
    // The first helper, asked about alone, is told nothing: it has no neighbour, and a pane is no neighbour of itself.
    assert_eq!(note(&panes[..1], 4), None);
}

#[test]
fn a_helper_in_another_folder_is_told_nothing_whatever_the_folders_share() {
    for other in ["/tmp/other", "/tmp/project-2", "/tmp/project/sub", "/tmp", "/"] {
        let panes = [helper(4, Some("builder"), "claude", THERE), helper(5, None, "claude", other)];
        assert_eq!(note(&panes, 5), None, "{other}");
    }
}

#[test]
fn a_trailing_slash_and_a_dot_do_not_make_another_folder() {
    for same in ["/tmp/project/", "/tmp/project//", "/tmp/./project", "/tmp/project/."] {
        let panes = [helper(4, Some("builder"), "claude", THERE), helper(5, None, "claude", same)];
        assert_eq!(note(&panes, 5).as_deref(), Some(NOTE), "{same}");
        let flipped = [helper(4, Some("builder"), "claude", same), helper(5, None, "claude", THERE)];
        assert_eq!(note(&flipped, 5).as_deref(), Some(NOTE), "{same}, the other way round");
    }
}

#[cfg(unix)]
#[test]
fn one_folder_under_two_names_on_disk_is_one_folder() {
    // macOS tells `/private/var/...` for what a program was given as `/var/...`; a link is the same thing made by hand.
    let base = std::env::temp_dir().join(format!("cursio-b178-{}", std::process::id()));
    let (real, alias) = (base.join("real"), base.join("alias"));
    std::fs::create_dir_all(&real).unwrap();
    let _ = std::fs::remove_file(&alias);
    crate::os_fs::symlink(&real, &alias).unwrap();
    let panes = [
        helper(4, Some("builder"), "claude", real.to_str().unwrap()),
        helper(5, None, "claude", alias.to_str().unwrap()),
    ];
    let said = note(&panes, 5);
    std::fs::remove_dir_all(&base).unwrap();
    assert_eq!(said.as_deref(), Some(NOTE));
}

#[test]
fn only_a_live_helper_of_the_same_caller_that_is_an_agent_counts() {
    let mut others = vec![
        PaneInfo { exited: Some(0), ..helper(2, Some("done"), "claude", THERE) },
        helper(3, Some("shell"), "zsh", THERE),
        helper(6, Some("server"), "node", THERE),
        PaneInfo { parent: Some(9), ..helper(7, Some("theirs"), "claude", THERE) },
        PaneInfo { parent: None, ..helper(8, Some("loose"), "claude", THERE) },
    ];
    let new = helper(5, None, "claude", THERE);
    others.push(new);
    assert_eq!(note(&others, 5), None, "an ended helper, a shell, a dev server and the helpers of others are no one to share with");
    // A live agent of the caller joins them, and then it is told: all that changed is who is there.
    others.push(helper(4, Some("builder"), "claude", THERE));
    assert_eq!(note(&others, 5).as_deref(), Some(NOTE));
}

#[test]
fn an_agent_is_a_pane_with_a_status_a_thread_or_the_program_of_a_known_agent() {
    let said = |sibling: PaneInfo| note(&[sibling, helper(5, None, "claude", THERE)], 5).is_some();
    assert!(said(helper(4, None, "cursio", THERE)), "a Thread runs `cursio acp`");
    assert!(said(helper(4, None, "codex", THERE)), "a known agent's program");
    let working: PaneStatus = serde_json::from_value(json!({"state": "working"})).unwrap();
    assert_eq!(working.state, AgentState::Working);
    assert!(said(PaneInfo { status: Some(working), ..helper(4, None, "node", THERE) }), "an agent that has said how it is");
    assert!(!said(helper(4, None, "node", THERE)), "a program that has said nothing and is no agent");
    assert!(!said(helper(4, None, "vim", THERE)));
}

#[test]
fn a_pane_the_server_made_for_a_thread_is_an_agent_whatever_its_program_is_called() {
    // The name `cursio` is a guess that a renamed copy, or a build on a Computer that is named otherwise, does not meet. The server knows which panes it made for a
    // Thread and says so in the list (`thread`, b5050); it is read here from the words of the wire, which is how an older server's list, with no such word, is read too.
    let made_for_a_thread = |info: PaneInfo| -> PaneInfo {
        let mut words = serde_json::to_value(&info).expect("a pane is written");
        words["thread"] = json!(true);
        serde_json::from_value(words).expect("a pane is read")
    };
    let said = |sibling: PaneInfo| note(&[sibling, helper(5, None, "claude", THERE)], 5).is_some();
    assert!(said(made_for_a_thread(helper(4, None, "node", THERE))), "a Thread that runs under a name that is not `cursio`");
    assert!(!said(helper(4, None, "node", THERE)), "the same program that no Thread was made for is no agent");
    assert!(said(made_for_a_thread(helper(4, None, "cursio", THERE))), "a Thread that is called `cursio` is one, with the word and without it");
}

#[test]
fn with_two_helpers_there_the_oldest_is_named_and_one_without_a_name_is_told_by_its_number() {
    let panes = [
        helper(6, Some("late"), "claude", THERE),
        helper(4, Some("builder"), "claude", THERE),
        helper(7, None, "claude", THERE),
    ];
    assert_eq!(note(&panes, 7).as_deref(), Some(NOTE));
    let plain = [helper(4, None, "claude", THERE), helper(5, None, "claude", THERE)];
    assert_eq!(
        note(&plain, 5).as_deref(),
        Some("note: pane 4 works in this Folder already; workers that write at the same time need a Worktree each (worktree_new with agent and prompt)")
    );
}

#[test]
fn a_pane_the_list_does_not_have_or_that_has_no_folder_gets_no_note() {
    let sibling = helper(4, Some("builder"), "claude", THERE);
    assert_eq!(note(std::slice::from_ref(&sibling), 5), None, "the new pane is not in the list");
    assert_eq!(note(&[sibling.clone(), PaneInfo { cwd: None, ..helper(5, None, "claude", THERE) }], 5), None);
    assert_eq!(note(&[sibling.clone(), helper(5, None, "claude", "")], 5), None);
    assert_eq!(note(&[PaneInfo { cwd: None, ..sibling }, helper(5, None, "claude", THERE)], 5), None);
}

#[test]
fn a_name_the_list_gives_too_long_is_cut_at_a_whole_character_never_in_a_family() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let name = format!("{}{family}", "a".repeat(crate::wire::MAX_NAME - 1));
    let panes = [helper(4, Some(&name), "claude", THERE), helper(5, None, "claude", THERE)];
    let said = note(&panes, 5).unwrap();
    assert!(said.starts_with(&format!("note: pane 4 ({}) works", "a".repeat(crate::wire::MAX_NAME - 1))), "{said}");
    assert!(!said.contains('\u{200d}') && !said.contains('\u{1f468}'), "a family cut in the middle: {said}");
}

#[test]
fn the_call_through_the_server_names_the_helper_that_is_there_and_says_nothing_for_the_first_or_another_caller() {
    use crate::os_socket::Stream as UnixStream;
    let server = crate::server::Server::new_test_server();
    let _manager = server.add_test_pane(1, None, "claude", None);
    let _first = server.add_test_pane(2, Some(1), "claude", None);
    let _second = server.add_test_pane(3, Some(1), "claude", None);
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let s = server.clone();
    std::thread::spawn(move || s.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();
    let config = Config::default();
    let said = shared_folder_note_now(&mut line, Some(1), 3, &config).expect("pane 2 is in the folder of pane 3");
    // The server calls a pane nobody named `pane-N`, and a name is what the note puts after the number.
    assert!(said.starts_with("note: pane 2 (pane-2) works in this Folder already; "), "{said}");
    assert_eq!(shared_folder_note_now(&mut line, None, 3, &config), None, "a command that is no pane's: no parent, no sibling");
    assert_eq!(shared_folder_note_now(&mut line, Some(5), 3, &config), None, "a caller that has no other helper there");
}
