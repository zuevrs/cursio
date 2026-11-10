//! What the tests of `session_picks` and of the window's switch lay down in a made-up home: the folders and files of an agent as it writes them, never a real
//! agent's and never the home of the person who runs the test. OpenCode keeps its messages in a database that the test makes with the `sqlite3` program that the
//! reader itself uses; where there is none, the test says it was skipped and passes.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A new empty folder for the test `name`, in the system's folder for temporary files and named by this process.
pub(crate) fn place(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-session-picks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder for the test");
    dir
}

pub(crate) fn seconds_ago(seconds: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(seconds)
}

/// A time that is later than now: what a message written after a screen began is, for a screen that began a moment ago.
pub(crate) fn seconds_on(seconds: u64) -> SystemTime {
    SystemTime::now() + Duration::from_secs(seconds)
}

fn millis(at: SystemTime) -> u128 {
    at.duration_since(UNIX_EPOCH).unwrap().as_millis()
}

/// OpenCode's database as its schema makes it, with `messages` in it (the session, when it was written, the JSON of its `data`): false where there is no `sqlite3` to make it.
pub(crate) fn opencode_database(file: &Path, messages: &[(&str, SystemTime, &str)]) -> bool {
    let mut sql = String::from("create table `message` (`id` text primary key, `session_id` text not null, `time_created` integer not null, `time_updated` integer not null, `data` text not null);");
    for (number, (session, at, data)) in messages.iter().enumerate() {
        sql.push_str(&format!("insert into message values ('m{number}', '{session}', {at}, {at}, '{data}');", at = millis(*at)));
    }
    match std::process::Command::new("sqlite3").arg(file).arg(sql).output() {
        Ok(done) if done.status.success() => true,
        _ => {
            eprintln!("SKIPPED: no sqlite3 here to make OpenCode's database with");
            false
        }
    }
}

/// A message of the person's, in the JSON that OpenCode keeps.
pub(crate) fn user(agent: &str, model: &str, variant: Option<&str>) -> String {
    let (provider, id) = model.split_once('/').unwrap();
    let variant = variant.map(|variant| format!(r#","variant":"{variant}""#)).unwrap_or_default();
    format!(r#"{{"role":"user","agent":"{agent}","model":{{"providerID":"{provider}","modelID":"{id}"}}{variant}}}"#)
}

/// The home of a person who runs OpenCode: its folders as the agent makes them, with the database and the stored picks given. `None` where there is no `sqlite3`.
pub(crate) fn opencode_home(name: &str, messages: &[(&str, SystemTime, String)], stored: Option<&str>) -> Option<(PathBuf, crate::procinfo::HomePin)> {
    let home = place(name);
    let data = home.join(".local/share/opencode");
    let state = home.join(".local/state/opencode");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::create_dir_all(&state).unwrap();
    let borrowed: Vec<(&str, SystemTime, &str)> = messages.iter().map(|(session, at, data)| (*session, *at, data.as_str())).collect();
    if !opencode_database(&data.join("opencode.db"), &borrowed) {
        let _ = std::fs::remove_dir_all(&home);
        return None;
    }
    if let Some(stored) = stored {
        std::fs::write(state.join("model.json"), stored).unwrap();
    }
    let pin = crate::procinfo::pin_home_in_test(home.clone());
    Some((home, pin))
}

/// What a chat of Cursor Agent holds, as its screen files it.
pub(crate) struct CursorChat<'a> {
    /// The JSON of the store's one `meta` row (the chat's own facts).
    pub facts: &'a str,
    /// When `store.db` was written.
    pub store_at: SystemTime,
    /// When the chat's last turn was (`updatedAtMs` of its `meta.json`): none for a chat that has had none.
    pub turn_at: Option<SystemTime>,
}

fn touch(file: &Path, at: SystemTime) {
    std::fs::File::options().write(true).open(file).unwrap().set_modified(at).unwrap();
}

/// The folder of Cursor Agent's own files with the chat `id` of `folder` in it, filed as the screen files it (`chats/<hash>/<id>/store.db` with a `meta` table of one row, hex-encoded, and
/// `meta.json` beside it), and `cli-config.json` as the person's picks leave it, with the time it was written. `None` where there is no `sqlite3` to make the store with.
pub(crate) fn cursor_base(name: &str, folder: &Path, id: &str, chat: &CursorChat, config: Option<(&str, SystemTime)>) -> Option<PathBuf> {
    let base = place(name).join(".cursor");
    let dir = crate::cursor_store::chat_dir(&base, &crate::cursor_store::chat_hash(&base, folder), id);
    std::fs::create_dir_all(&dir).unwrap();
    let store = dir.join("store.db");
    let hex: String = chat.facts.bytes().map(|byte| format!("{byte:02x}")).collect();
    let sql = format!("create table blobs (id text primary key, data blob); create table meta (key text primary key, value text); insert into meta values ('0', '{hex}');");
    match std::process::Command::new("sqlite3").arg(&store).arg(sql).output() {
        Ok(done) if done.status.success() => {}
        _ => {
            eprintln!("SKIPPED: no sqlite3 here to make Cursor Agent's store with");
            let _ = std::fs::remove_dir_all(base.parent().unwrap());
            return None;
        }
    }
    touch(&store, chat.store_at);
    let turn = chat.turn_at.map(millis).unwrap_or(0);
    std::fs::write(dir.join("meta.json"), format!(r#"{{"schemaVersion":1,"createdAtMs":1,"hasConversation":true,"updatedAtMs":{turn},"cwd":"{}"}}"#, folder.display())).unwrap();
    if let Some((json, at)) = config {
        let file = base.join("cli-config.json");
        std::fs::write(&file, json).unwrap();
        touch(&file, at);
    }
    Some(base)
}
