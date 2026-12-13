//! What the window gives the one search to find a message by (find anything): the sessions of every folder that are over, read into the
//! index of the words, which keeps nothing of what a tool printed; the index file is the person's own; and the search of the words that is
//! turned off lets go of everything it had. The folders are those a test makes: nothing of this computer's own sessions is read.

use super::*;
use crate::session_index::{Refreshed, Words};
#[cfg(unix)]
use crate::session_index::Who;
use serde_json::json;
use std::io::Write as _;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-goto-words-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn homes_in(dir: &Path) -> sessions::Homes {
    sessions::Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
}

/// A folder that is written as a path of a Unix, as a whole path of this system: `/work/api` has no drive on Windows, and the same text with `C:` before it has. A Unix says the
/// folder as it was written.
fn whole(folder: &str) -> String {
    if cfg!(windows) { format!("C:{folder}") } else { folder.to_string() }
}

/// A session of Claude Code in the folder `root`, with what the person said, what the agent said, and a tool's result, last written at `at`.
fn claude_session(homes: &sessions::Homes, root: &str, id: &str, said: &str, answer: &str, tool: &str, at: SystemTime) {
    let slug: String = root.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' }).collect();
    let dir = homes.claude.join("projects").join(slug);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{id}.jsonl"));
    let mut file = std::fs::File::create(&path).unwrap();
    for line in [
        json!({"type": "user", "cwd": root, "message": {"role": "user", "content": said}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": answer}]}}),
        json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": tool}]}}),
    ] {
        writeln!(file, "{line}").unwrap();
    }
    file.set_modified(at).unwrap();
}

/// Mended to the new fact: the index is made of the sessions in the folders of the Projects (and of the ones Cursio began: `sessions::scope`), no longer of every folder, so a
/// session in a folder that is no Project's is not read into it.
#[cfg(unix)]
#[test]
fn the_index_is_made_of_the_sessions_that_are_over_in_the_projects_folders_and_finds_what_was_said_and_not_what_a_tool_printed() {
    let dir = folder("every");
    let homes = homes_in(&dir);
    let now = SystemTime::now();
    let (a_day, a_week) = (Duration::from_secs(86_400), Duration::from_secs(7 * 86_400));
    claude_session(&homes, "/work/api", "11111111-aaaa", "regenerate the lockfile please", "the lockfile is regenerated", "TOOLWORD output of the build", now - a_day);
    claude_session(&homes, "/work/docs", "22222222-bbbb", "write the changelog", "the changelog has the release notes", "OTHERTOOL", now - a_week);
    // One that Claude says is going on (its program is there): it is not in the index until it is over.
    claude_session(&homes, "/work/live", "33333333-cccc", "a lockfile that is live", "still going", "x", now);
    // One in a folder that is no Project's: it is over, and it is not read.
    claude_session(&homes, "/elsewhere/tools", "55555555-eeee", "the lockfile of a tool", "nothing to regenerate here", "x", now - a_day / 2);
    std::fs::create_dir_all(homes.claude.join("sessions")).unwrap();
    let alive = json!({"pid": std::process::id(), "sessionId": "33333333-cccc"});
    std::fs::write(homes.claude.join("sessions").join("live.json"), alive.to_string()).unwrap();

    let projects = [PathBuf::from("/work/api"), PathBuf::from("/work/docs"), PathBuf::from("/work/live")];
    let sources = word_sources(&homes, &projects, now);
    let ids: Vec<&str> = sources.iter().map(|source| source.id.as_str()).collect();
    assert_eq!(ids, ["11111111-aaaa", "22222222-bbbb"], "newest first, the folders of the Projects, none that is going on, none of a folder that is no Project's");
    assert!(sources.iter().all(|source| source.file.is_file()));

    let index_at = dir.join("data").join(session_index::FILE);
    let Refreshed::New(index) = session_index::refresh(&index_at, &sources, 8 << 20, None) else { panic!("a first read builds the index") };
    assert_eq!(index.threads(), 2);
    let found = index.search(&Words::parse("lockfile regenerated").unwrap(), 8);
    assert_eq!(found.hits.len(), 1, "{found:?}");
    let hit = &found.hits[0];
    assert_eq!((hit.id.as_str(), hit.cwd.as_str(), hit.who), ("11111111-aaaa", "/work/api", Who::Agent));
    assert!(hit.sentence.contains("lockfile is regenerated"), "{}", hit.sentence);
    assert!(index.search(&Words::parse("changelog").unwrap(), 8).hits.iter().any(|hit| hit.cwd == "/work/docs"));
    // What a tool printed is not what was said.
    assert!(index.search(&Words::parse("TOOLWORD").unwrap(), 8).hits.is_empty());
    assert!(index.search(&Words::parse("OTHERTOOL").unwrap(), 8).hits.is_empty());
    // The index is the person's own.
    assert_eq!(std::fs::metadata(&index_at).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::metadata(index_at.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
    // Nothing changed: nothing is read again.
    assert!(matches!(session_index::refresh(&index_at, &sources, 8 << 20, Some(&index)), Refreshed::Same));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_session_that_is_over_by_the_time_of_the_next_look_comes_into_the_index_and_the_index_that_was_saved_is_read_back() {
    let dir = folder("later");
    let homes = homes_in(&dir);
    let now = SystemTime::now();
    let a_day = Duration::from_secs(86_400);
    claude_session(&homes, &whole("/work/api"), "11111111-aaaa", "first topic is migrations", "migrations are done", "x", now - a_day);
    let projects = [PathBuf::from(whole("/work/api")), PathBuf::from(whole("/work/web"))];
    let index_at = dir.join("data").join(session_index::FILE);
    let Refreshed::New(first) = session_index::refresh(&index_at, &word_sources(&homes, &projects, now), 8 << 20, None) else { panic!("built") };
    assert_eq!(first.threads(), 1);
    // What the last run saved is what the next window asks at once, before the files are looked at.
    let saved = session_index::Index::load(&index_at, 8 << 20).expect("the file that was saved is read back");
    assert_eq!(saved.threads(), 1);
    assert_eq!(saved.search(&Words::parse("migrations").unwrap(), 8).hits.len(), 1);
    // A session that ended since comes in with the next look.
    claude_session(&homes, &whole("/work/web"), "44444444-dddd", "second topic is the sidebar", "the sidebar is narrower", "x", now - a_day / 2);
    let Refreshed::New(next) = session_index::refresh(&index_at, &word_sources(&homes, &projects, now), 8 << 20, Some(&saved)) else { panic!("a new session is read") };
    assert_eq!(next.threads(), 2);
    assert_eq!(next.search(&Words::parse("sidebar").unwrap(), 8).hits.len(), 1);
    // A limit of nothing is off: the caller never gets as far as reading.
    assert_eq!(session_index::limit_of(0), None);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_search_that_is_turned_off_lets_go_of_the_index_it_held_and_the_file_it_kept() {
    let mut goto = Goto::new(&[]);
    let dir = folder("off");
    let path = dir.join(session_index::FILE);
    std::fs::write(&path, b"CTWIDX01").unwrap();
    goto.set_test_words(Arc::new(session_index::Index::build(Vec::new())));
    assert!(goto.words.is_some() && goto.words_at.is_some());
    goto.forget_words();
    assert!(goto.words.is_none() && goto.words_at.is_none(), "what was read is let go of");
    // `forget` is what takes the file away, wherever it is.
    session_index::forget(&path);
    assert!(!path.exists());
    goto.words_stale();
    assert!(goto.words_at.is_none(), "the next look at the sessions is not put off");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_thread_that_is_opened_from_a_message_is_told_which_when_it_begins_and_only_once() {
    let mut goto = Goto::new(&[]);
    let words = Words::parse("lockfile").unwrap();
    goto.hit_waits(7, words.clone(), 2);
    assert!(goto.take_hit(8).is_none(), "the Thread of another pane is not told");
    let (heard, nth) = goto.take_hit(7).expect("the Thread of the pane that was opened is told");
    assert_eq!((heard.list(), nth), (words.list(), 2));
    assert!(goto.take_hit(7).is_none(), "it is told once");
    // The same pane asked again before it began: the later message is the one that stays.
    goto.hit_waits(7, words.clone(), 0);
    goto.hit_waits(7, words.clone(), 3);
    assert_eq!(goto.take_hit(7).map(|(_, nth)| nth), Some(3));
    // The list is kept short, and the oldest are let go of.
    for pane in 0..(WAITING_HITS as PaneId + 4) {
        goto.hit_waits(pane, words.clone(), 0);
    }
    assert!(goto.take_hit(0).is_none() && goto.take_hit(3).is_none(), "the oldest four were let go of");
    assert!(goto.take_hit(WAITING_HITS as PaneId + 3).is_some());
}
