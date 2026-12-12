use super::*;
use crate::asked;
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

    let heard = read_goto_sessions(std::slice::from_ref(&root), &[], &homes, &asked_dir, SESSIONS_EACH, SESSIONS_ALL, now);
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
    let entries = session_entries_of(&heard, |_| Given::default(), crate::projects::name_of, now);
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
    let capped = read_goto_sessions(std::slice::from_ref(&root), &[], &homes, &asked_dir, 2, SESSIONS_ALL, now);
    let capped_ids: Vec<&str> = capped.iter().map(|found| found.past.id.as_str()).collect();
    assert_eq!(capped_ids, ["cursor-new", "claude-1111"]);

    let _ = std::fs::remove_dir_all(&dir);
}

/// What dsh keeps of a session in `root`: its log (`.dsh/sessions/KEY/SEGMENT/session.v3.jsonl.zstd`, two frames of lines), which is not what dsh
/// says of the same session, and not under the id that dsh resumes it by.
fn write_dsh_log(home: &Path, root: &Path, id: &str, said: &str, at: SystemTime) {
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};
    let cwd = root.to_string_lossy().into_owned();
    let folder = home.join(".dsh").join("sessions").join(crate::vendors::dsh::dsh_project_key(&cwd)).join(crate::vendors::dsh::dsh_segment(id));
    std::fs::create_dir_all(&folder).unwrap();
    let head = format!("{{\"type\":\"session\",\"version\":3,\"id\":\"{id}\",\"createdAt\":1700000000000,\"cwd\":{}}}\n", serde_json::to_string(&cwd).unwrap());
    let event = format!(
        "{{\"type\":\"event\",\"seq\":1,\"event\":\"user/message\",\"data\":{{\"source\":{{\"kind\":\"user\"}},\"content\":[{{\"type\":\"text\",\"text\":{}}}]}}}}\n",
        serde_json::to_string(said).unwrap()
    );
    let mut bytes = Vec::new();
    for chunk in [head.as_str(), event.as_str()] {
        bytes.extend_from_slice(&compress_to_vec(chunk.as_bytes(), CompressionLevel::Uncompressed));
    }
    let path = folder.join("session.v3.jsonl.zstd");
    std::fs::write(&path, bytes).unwrap();
    std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_modified(at).unwrap();
}

#[test]
fn the_one_search_reads_the_threads_of_a_project_as_the_at_list_does_and_lists_a_dsh_session_once() {
    let dir = std::env::temp_dir().join(format!("cursio-goto-one-list-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("app");
    std::fs::create_dir_all(&root).unwrap();
    let root_str = root.to_string_lossy().to_string();
    let asked_dir = dir.join("data");
    let homes = sessions::Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
    let now = UNIX_EPOCH + Duration::from_secs(2_000);

    write_claude_session(&homes, &root, "claude-1111", "wire the palette", now - Duration::from_secs(120));
    // dsh has a log of one session, and says that it has the session: the two are one Thread, and dsh resumes it by the id that it says.
    write_dsh_log(&dir, &root, "log-event-42", "Inspect token usage", now - Duration::from_secs(300));
    let said = |id: &str, title: &str, at: u64| asked::Said { id: id.to_string(), title: Some(title.to_string()), cwd: root_str.clone(), at: Some(at), agent: Product::Dsh.name().to_string() };
    asked::save(
        &asked_dir,
        &asked::Cache {
            agent: Product::Dsh.name().to_string(),
            root: root_str.clone(),
            machine: None,
            when: 2_000,
            sessions: vec![said("dsh-said-7", "Inspect token usage", 1_700)],
        },
    )
    .unwrap();

    let heard = read_goto_sessions(std::slice::from_ref(&root), &[], &homes, &asked_dir, SESSIONS_EACH, SESSIONS_ALL, now);
    let found: Vec<(Product, String)> = heard.iter().map(|found| (found.past.product, found.past.id.clone())).collect();
    // f7: the one search and the `@` list are one function of `project::threads`, so they say the same Threads in the same order.
    let at_list: Vec<(Product, String)> = crate::project::threads::project_past(&root, &homes, &asked_dir, now).into_iter().map(|past| (past.product, past.id)).collect();
    assert_eq!(found, at_list, "the one search and the @ list read a project's earlier Threads the same way");
    assert_eq!(
        found,
        [(Product::Claude, "claude-1111".to_string()), (Product::Dsh, "dsh-said-7".to_string())],
        "the log of dsh is read for what a session used and is not a row: dsh's own row, with the id that it resumes by, is the one"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
