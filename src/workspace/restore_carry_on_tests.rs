//! A chat pane whose adapter is the person's own and is kept at a full path is carried on after a restart when the file is still there
//! (`night_restore_old_state`, second pass): a command word names a place by the separators of the system, and a Windows has two of them. The
//! pane of an adapter that is gone is left a shell with a note that names the program that was not found.

use super::carry_on::{WhatToDo, decide};
use crate::config::SavedAgent;

const SESSION: &str = "3f9a1c20-0000-4000-8000-000000000001";

fn chat_through(adapter: &std::path::Path) -> SavedAgent {
    SavedAgent {
        agent: "Mine".to_string(),
        chat: true,
        command: Some(format!("\"$CURSIO_BIN\" acp --name \"Mine\" -- \"{}\" --acp", adapter.display())),
        session: Some(SESSION.to_string()),
        ..SavedAgent::default()
    }
}

#[test]
fn an_adapter_at_a_full_path_that_is_not_on_path_is_carried_on_while_the_file_is_there_and_named_when_it_is_gone() {
    let dir = std::env::temp_dir().join(format!("cursio-restore-carry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let adapter = dir.join(if cfg!(windows) { "my-acp.exe" } else { "my-acp" });
    std::fs::write(&adapter, b"").unwrap();
    // Nothing is on `PATH` and the agent is none of the six: only the file at the path can say that the command is there.
    let there = decide(&chat_through(&adapter), |_| false, |_, _| true);
    assert!(matches!(there, WhatToDo::Chat { .. }), "{there:?}");
    std::fs::remove_file(&adapter).unwrap();
    match decide(&chat_through(&adapter), |_| false, |_, _| true) {
        WhatToDo::MissingCommand { binary, .. } => assert_eq!(binary, adapter.file_name().unwrap().to_string_lossy()),
        other => panic!("an adapter that is gone is a pane left as a shell, not {other:?}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}
