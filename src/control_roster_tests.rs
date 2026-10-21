use super::*;
use crate::catalogue::RosterEntry;

#[test]
fn agent_roster_formats_in_words_and_json() {
    let roster = vec![
        RosterEntry {
            id: "codex",
            name: "Codex",
            command: "codex",
            installed: true,
            version: Some("codex 0.99.0".to_string()),
            opens: "Thread",
            signed_in: "yes",
            models: None,
        },
        RosterEntry {
            id: "omp",
            name: "Oh My Pi",
            command: "omp",
            installed: true,
            version: Some("omp 1.4.0".to_string()),
            opens: "Thread",
            signed_in: "unknown",
            models: Some(vec!["anthropic/claude-sonnet-4-5".to_string(), "openai/gpt-4.1-mini".to_string()]),
        },
        RosterEntry {
            id: "grok",
            name: "Grok CLI",
            command: "grok",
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
         grok (Grok CLI): not installed | opens: Terminal | signed in: unknown | models: unknown"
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
