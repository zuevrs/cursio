//! The pid files of Claude Code (`running`, which `claude_registry` reads) when there are more files in their folder than are read (the audit
//! `night_hostile_sessions`, second pass). The files that were read were the first that the folder gave, in the order that the disk gives them
//! (the order of the names, on Windows), so a program that runs was not read when more files than that stood before it: its pid file is the one
//! that was written to last.

use super::Homes;
use super::running::{Look, Reading, claude_registry};
use crate::testkit::scratch::Scratch;
use serde_json::json;
use std::time::{Duration, SystemTime};

#[test]
fn a_crowd_of_files_in_the_folder_of_the_pid_files_does_not_hide_the_one_that_is_a_program() {
    let scratch = Scratch::new("running-crowd");
    let base = scratch.create().to_path_buf();
    let homes = Homes { claude: base.join("claude"), codex: base.join("codex"), omp: base.join("omp"), pi: base.join("pi") };
    let dir = homes.claude.join("sessions");
    std::fs::create_dir_all(&dir).unwrap();
    let now = SystemTime::now();
    // 300 files that no program of Claude Code wrote, left a day ago, whose names come before the name of the one that is a pid file.
    for n in 0..300 {
        let path = dir.join(format!("a{n:03}.json"));
        std::fs::write(&path, "{}").unwrap();
        crate::os_fs::set_modified(&path, now - Duration::from_secs(86_400)).unwrap();
    }
    let me = i64::from(std::process::id());
    let cwd = base.to_str().unwrap();
    std::fs::write(dir.join("zz.json"), json!({"pid": me, "sessionId": "mine", "cwd": cwd}).to_string()).unwrap();
    let look = Look { homes, roots: vec![base.clone()], now, caches: Vec::new() };
    match claude_registry(&look) {
        Reading::Said(found) => assert_eq!(found.iter().map(|one| one.id.as_str()).collect::<Vec<_>>(), ["mine"]),
        other => panic!("the folder is read, and says what runs: {other:?}"),
    }
}
