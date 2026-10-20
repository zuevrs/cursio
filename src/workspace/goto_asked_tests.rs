use super::*;
use crate::palette::Choice;
use crate::sessions::Product;
use std::fs::File;
use std::io::Write;
use std::time::{Duration, UNIX_EPOCH};

fn write_claude_session(homes: &sessions::Homes, root: &Path, id: &str, text: &str, at: SystemTime) {
    let folder: String = root
        .to_string_lossy()
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect();
    let dir = homes.claude.join("projects").join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{id}.jsonl"));
    let mut file = File::create(&path).unwrap();
    writeln!(
        file,
        r#"{{"type":"user","cwd":{:?},"message":{{"content":{:?}}}}}"#,
        root.to_string_lossy(),
        text,
    )
    .unwrap();
    file.set_modified(at).unwrap();
}

#[test]
fn the_one_search_lists_the_sessions_that_cursor_agent_keeps() {
    let dir = std::env::temp_dir().join(format!("cursio-goto-asked-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("app");
    std::fs::create_dir_all(&root).unwrap();
    let root_str = root.to_string_lossy().to_string();
    let asked_dir = dir.join("data");
    let homes = sessions::Homes {
        claude: dir.join("claude"),
        codex: dir.join("codex"),
        omp: dir.join("omp"),
        pi: dir.join("pi"),
    };
    let now = UNIX_EPOCH + Duration::from_secs(2_000);

    // A file-backed Claude session from two minutes ago.
    write_claude_session(&homes, &root, "claude-1111", "wire the palette", now - Duration::from_secs(120));

    // Two Cursor Agent sessions in `asked`: one newer than Claude's, one older.
    asked::save(
        &asked_dir,
        &asked::Cache {
            agent: "Cursor Agent".to_string(),
            root: root_str.clone(),
            machine: None,
            when: 2_000,
            sessions: vec![
                asked::Said {
                    id: "cursor-new".to_string(),
                    title: Some("polish the search".to_string()),
                    cwd: root_str.clone(),
                    at: Some(1_950),
                    agent: "Cursor Agent".to_string(),
                },
                asked::Said {
                    id: "cursor-old".to_string(),
                    title: Some("earlier cursor note".to_string()),
                    cwd: root_str,
                    at: Some(1_500),
                    agent: "Cursor Agent".to_string(),
                },
            ],
        },
    )
    .unwrap();

    let heard = read_goto_sessions(std::slice::from_ref(&root), &homes, &asked_dir, SESSIONS_EACH, SESSIONS_ALL, now);
    let ordered: Vec<(Product, &str, &str)> = heard
        .iter()
        .map(|found| (found.past.product, found.past.id.as_str(), found.past.title.as_str()))
        .collect();
    assert_eq!(
        ordered,
        [
            (Product::Cursor, "cursor-new", "polish the search"),
            (Product::Claude, "claude-1111", "wire the palette"),
            (Product::Cursor, "cursor-old", "earlier cursor note"),
        ]
    );

    // Every row becomes a `Choice::Session` entry in the one search with its resume command ready.
    let entries = session_entries_of(&heard, |_| Given::default(), now);
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].title, "polish the search");
    match &entries[0].choice {
        Choice::Session(past) => {
            assert_eq!(past.product, Product::Cursor);
            assert_eq!(past.id, "cursor-new");
            assert_eq!(past.product.resume(&past.id).as_deref(), Some("cursor-agent --resume cursor-new"));
        }
        other => panic!("expected Choice::Session, got {other:?}"),
    }

    // The per-project cap (`SESSIONS_EACH`) is honoured across both stores combined.
    let capped = read_goto_sessions(std::slice::from_ref(&root), &homes, &asked_dir, 2, SESSIONS_ALL, now);
    let capped_ids: Vec<&str> = capped.iter().map(|found| found.past.id.as_str()).collect();
    assert_eq!(capped_ids, ["cursor-new", "claude-1111"]);

    let _ = std::fs::remove_dir_all(&dir);
}
