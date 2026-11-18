//! A database like the one OpenCode keeps its sessions in, for the tests that read the tail of a session from it (`opencode_tail_tests`, the window tests of a Thread that comes
//! back from the agent's screen).
//!
//! The tables are the real schema of `message` and `part` (as OpenCode 1.19.5 made them in a scratch home; no person's conversation was read for these), made by the `sqlite3`
//! program that the reader itself uses. Where there is none, or it has no JSON functions, a test that needs it says so and passes.

use crate::testkit::scratch::Scratch;
use serde_json::json;
use std::path::Path;
use std::process::{Command, Stdio};

/// The two tables as OpenCode makes them, with their indexes.
pub(crate) const SCHEMA: &str = "create table `message` (`id` text primary key, `session_id` text not null, `time_created` integer not null, `time_updated` integer not null, `data` text not null);
create index `message_session_time_created_id_idx` on `message` (`session_id`,`time_created`,`id`);
create table `part` (`id` text primary key, `message_id` text not null, `session_id` text not null, `time_created` integer not null, `time_updated` integer not null, `data` text not null);
create index `part_message_id_id_idx` on `part` (`message_id`,`id`);
";

/// Runs `sql` on `file` through the program that reads: its answer, or none where it is not here or refuses.
pub(crate) fn sqlite(file: &Path, sql: &str) -> Option<String> {
    use std::io::Write;
    let mut child = Command::new("sqlite3").arg(file).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    child.stdin.take()?.write_all(sql.as_bytes()).ok()?;
    let done = child.wait_with_output().ok()?;
    done.status.success().then(|| String::from_utf8_lossy(&done.stdout).into_owned())
}

/// Whether this computer has a `sqlite3` that can make the database and read it as the reader asks: said once for the test that asks.
pub(crate) fn can_run(test: &str) -> bool {
    let dir = Scratch::new("opencode-tail-probe");
    let file = dir.create().join("probe.db");
    let answer = sqlite(&file, "select json_extract('{\"a\":7}', '$.a');");
    let ok = answer.is_some_and(|text| text.trim() == "7");
    if !ok {
        eprintln!("SKIPPED {test}: no sqlite3 here, or one with no JSON functions, to make OpenCode's database with");
    }
    ok
}

/// The statements that lay a conversation down in the two tables.
pub(crate) struct Db {
    sql: String,
    count: usize,
}

fn quote(text: &str) -> String {
    text.replace('\'', "''")
}

impl Db {
    pub(crate) fn new() -> Db {
        Db { sql: SCHEMA.to_string(), count: 0 }
    }

    /// A message of `session` at `at` (milliseconds) with the JSON `parts`, each made at `at` plus its place. The ids rise as OpenCode's do, so that the order of the ids is the order of the messages.
    pub(crate) fn message(&mut self, session: &str, role: &str, at: u64, parts: &[serde_json::Value]) -> &mut Db {
        self.count += 1;
        let id = format!("msg_{:06}", self.count);
        let data = json!({"role": role, "time": {"created": at}, "agent": "build"}).to_string();
        self.sql.push_str(&format!("insert into message values ('{id}', '{session}', {at}, {at}, '{}');\n", quote(&data)));
        for (place, part) in parts.iter().enumerate() {
            let when = at + place as u64;
            self.sql.push_str(&format!("insert into part values ('prt_{:06}_{place:02}', '{id}', '{session}', {when}, {when}, '{}');\n", self.count, quote(&part.to_string())));
        }
        self
    }

    /// A question and its answer: the parts that OpenCode writes for a turn (`step-start`, a thought, a tool, the words, `step-finish`) around the words.
    pub(crate) fn exchange(&mut self, session: &str, number: usize, at: u64) -> &mut Db {
        self.message(session, "user", at, &[json!({"type": "text", "text": format!("question {number}")})]);
        self.message(
            session,
            "assistant",
            at + 100,
            &[
                json!({"type": "step-start"}),
                json!({"type": "reasoning", "text": format!("thinking about {number}")}),
                json!({"type": "tool", "tool": "read", "state": {"status": "completed", "input": {}, "output": "an output that says \"type\":\"text\" inside a tool"}}),
                json!({"type": "text", "text": format!("answer {number}"), "time": {"start": at + 150, "end": at + 160}}),
                json!({"type": "step-finish", "reason": "stop", "tokens": {"total": 3}}),
            ],
        );
        self
    }

    /// What is added after a checkpoint to a database that has the tables already: no schema, and the ids go on where `earlier` stopped.
    pub(crate) fn after(earlier: &Db) -> Db {
        Db { sql: String::new(), count: earlier.count }
    }

    /// The file, made by `sqlite3`: false where it cannot be.
    pub(crate) fn make(&self, file: &Path, wal: bool) -> bool {
        let head = if wal { "pragma journal_mode=wal;\n" } else { "" };
        sqlite(file, &format!("{head}{}", self.sql)).is_some()
    }

    /// `copy` as a program that was cut off leaves its database: what `self` says is in the file proper and what `later` says (made with `Db::after`) only in the write-ahead log beside it, with
    /// no shared-memory file. The two files are copied while the connection that wrote them still has the log open, in a session of `sqlite3` that writes `made` first. False where that cannot be
    /// done here (no `sqlite3`, no `cp`, a path that has a quote in it).
    pub(crate) fn make_left_in_log(&self, later: &Db, made: &Path, copy: &Path) -> bool {
        let (Some(made), Some(copy)) = (made.to_str(), copy.to_str()) else { return false };
        if made.contains('\'') || copy.contains('\'') {
            return false;
        }
        let script = format!(
            "pragma journal_mode=wal;\npragma wal_autocheckpoint=0;\n{}pragma wal_checkpoint(truncate);\n{}.shell cp '{made}' '{copy}'\n.shell cp '{made}-wal' '{copy}-wal'\n",
            self.sql, later.sql
        );
        let held = sqlite(Path::new(made), &script).is_some();
        held && std::fs::metadata(format!("{copy}-wal")).is_ok_and(|log| log.len() > 0) && !Path::new(&format!("{copy}-shm")).exists()
    }
}
