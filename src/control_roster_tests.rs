use super::*;
use crate::catalogue::RosterEntry;

#[test]
fn agent_roster_formats_in_words_and_json() {
    let roster = vec![
        RosterEntry {
            id: "codex".into(),
            name: "Codex".into(),
            command: "codex".into(),
            installed: true,
            version: Some("codex 0.99.0".to_string()),
            opens: "Thread",
            signed_in: "yes",
            models: None,
        },
        RosterEntry {
            id: "omp".into(),
            name: "Oh My Pi".into(),
            command: "omp".into(),
            installed: true,
            version: Some("omp 1.4.0".to_string()),
            opens: "Thread",
            signed_in: "unknown",
            models: Some(vec!["anthropic/claude-sonnet-4-5".to_string(), "openai/gpt-4.1-mini".to_string()]),
        },
        RosterEntry {
            id: "grok".into(),
            name: "Grok".into(),
            command: "grok".into(),
            installed: false,
            version: None,
            opens: "Terminal",
            signed_in: "unknown",
            models: None,
        },
    ];

    let words = format_agent_roster_words(&roster);
    assert_eq!(
        words,
        "codex (Codex): installed (codex 0.99.0) | opens: Thread | signed in: yes | models: unknown\n\
         omp (Oh My Pi): installed (omp 1.4.0) | opens: Thread | signed in: unknown | models: anthropic/claude-sonnet-4-5, openai/gpt-4.1-mini\n\
         grok (Grok): not installed | opens: Terminal | signed in: unknown | models: unknown"
    );

    let as_json = format_agent_roster_json(&roster);
    let arr = as_json.as_array().unwrap();
    assert_eq!(arr.len(), 3);
    assert_eq!(
        arr[0],
        json!({
            "id": "codex",
            "name": "Codex",
            "command": "codex",
            "installed": true,
            "version": "codex 0.99.0",
            "opens": "Thread",
            "signed_in": "yes",
            "models": "unknown",
        })
    );
    assert_eq!(
        arr[1]["models"],
        json!(["anthropic/claude-sonnet-4-5", "openai/gpt-4.1-mini"])
    );
    assert_eq!(arr[2]["installed"], json!(false));
    assert_eq!(arr[2]["version"], Value::Null);
    assert_eq!(arr[2]["opens"], json!("Terminal"));
}

#[cfg(unix)]
#[test]
fn with_agent_model_handles_thread_and_terminal_helpers_and_refuses_unsupported_terminal_agents() {
    let thread_cmd = crate::agents::StartLine::Thread(
        "\"$CURSIO_BIN\" acp --tools panes --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp"
            .to_string(),
    );
    let (updated, is_thread) = with_agent_model(thread_cmd, Some("claude-opus-4-1")).unwrap();
    assert!(is_thread);
    assert_eq!(
        updated,
        "\"$CURSIO_BIN\" acp --tools panes --name \"Claude Code\" --model claude-opus-4-1 -- npx -y @agentclientprotocol/claude-agent-acp"
    );

    let terminal_claude = crate::agents::StartLine::AsGiven("claude".to_string());
    let (updated_term, is_thread) = with_agent_model(terminal_claude, Some("claude-sonnet-4-5")).unwrap();
    assert!(!is_thread);
    assert_eq!(updated_term, "claude --model claude-sonnet-4-5");

    let terminal_dsh = crate::agents::StartLine::AsGiven("dsh".to_string());
    let err = with_agent_model(terminal_dsh, Some("gpt-5")).unwrap_err();
    assert!(err.contains("`dsh` has no model flag on its vendor card for Terminal mode"), "{err}");

    let terminal_unknown = crate::agents::StartLine::AsGiven("sh -c 'echo hi'".to_string());
    let err = with_agent_model(terminal_unknown, Some("gpt-5")).unwrap_err();
    assert!(err.contains("`sh` has no model flag on its vendor card for Terminal mode"), "{err}");

    assert_eq!(
        acp_start_error("starting Claude Code…\n\u{2717} model `foo` is not offered by Claude Code (offered: a, b)\n"),
        Some("model `foo` is not offered by Claude Code (offered: a, b)".to_string())
    );
}

#[test]
fn with_agent_model_knows_a_thread_that_runs_cursio_as_the_file_of_a_build() {
    // `$CURSIO_BIN` is `~/.cursio/bin/cursio-<build>` in a pane of a Computer that Cursio updated, and a Thread that is given as a command
    // may name it so: its model goes where a Thread's does, and it is not refused as a terminal program with no model flag.
    let command = "/home/me/.cursio/bin/cursio-9d8b40f12 acp --name \"omp\" -- omp acp";
    let (updated, is_thread) = with_agent_model(crate::agents::StartLine::AsGiven(command.to_string()), Some("fast")).unwrap();
    assert!(is_thread);
    assert_eq!(updated, "/home/me/.cursio/bin/cursio-9d8b40f12 acp --name \"omp\" --model fast -- omp acp");
    // A program that is only called alike is a terminal command, as it was, and is judged by its own vendor card.
    let err = with_agent_model(crate::agents::StartLine::AsGiven("cursio-notes acp -- omp acp".to_string()), Some("fast")).unwrap_err();
    assert!(err.contains("`cursio-notes` has no model flag on its vendor card for Terminal mode"), "{err}");
}
