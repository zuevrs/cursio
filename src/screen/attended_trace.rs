//! Opt-in attended session history. No frames, action arguments or window contents cross this boundary.

pub mod cli;
mod recorder;
mod storage;

pub use recorder::{TraceEventKind, TraceRecorder, TraceState};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atomic_file;
    use serde_json::Value;
    use std::fs;
    use std::path::{Path, PathBuf};
    use TraceEventKind::*;

    fn folder() -> PathBuf {
        atomic_file::fresh_private_folder(&std::env::temp_dir(), "screen-trace").unwrap()
    }

    fn run(dir: &Path, words: &[&str]) -> Result<String, String> {
        let args = words.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        cli::run(dir, &args).map(|(code, out)| {
            assert_eq!(code, 0);
            out
        })
    }

    fn json(dir: &Path, words: &[&str]) -> Value {
        serde_json::from_str(&run(dir, words).unwrap()).unwrap()
    }

    fn only(dir: &Path) -> storage::Session {
        let sessions = storage::list_sessions(dir).unwrap();
        assert_eq!(sessions.len(), 1);
        storage::load_session(dir, &sessions[0].id).unwrap()
    }

    #[test]
    fn off_never_touches_disk_even_under_protection() {
        let dir = folder();
        let mut trace = TraceRecorder::default();
        trace.record(Act, "requested", false, false);
        trace.record(Show, "allowed", true, true);
        assert_eq!(trace.state(), TraceState::Off);
        trace.finish(&dir).unwrap();
        assert_eq!(json(&dir, &["list", "--json"]), serde_json::json!([]));
        assert_eq!(storage::clean_sessions(&dir).unwrap(), 0);
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn one_marker_per_protected_interval_and_no_stop_payload() {
        let dir = folder();
        let mut trace = TraceRecorder::start();
        trace.record(Preview, "requested", false, false);
        trace.record(Act, "allowed", true, false);
        assert_eq!(trace.state(), TraceState::ProtectedPaused);
        trace.record(Verify, "succeeded", false, true);
        trace.record(Refusal, "denied", true, true);
        trace.record(Show, "succeeded", false, false);
        assert_eq!(trace.state(), TraceState::Active);
        trace.record(VisualDispatch, "allowed", false, true);
        assert_eq!(trace.state(), TraceState::ProtectedPaused);
        trace.record(Stop, "failed", false, true);
        trace.record(Act, "requested", false, false);
        trace.finish(&dir).unwrap();
        trace.finish(&dir).unwrap();
        let session = only(&dir);
        assert_eq!(session.events.iter().map(|e| e.kind).collect::<Vec<_>>(), [Preview, Pause, Show, Pause]);
        for e in session.events.iter().filter(|e| e.kind == Pause) {
            assert_eq!(e.summary, recorder::Summary::Redacted);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn untrusted_descriptions_never_reach_the_log_or_display() {
        let dir = folder();
        let mut trace = TraceRecorder::start();
        for label in ["password=sample", "Bearer sample", "typed words", "clipboard contents", "succeeded\nother"] {
            trace.record(Act, label, false, false);
        }
        trace.finish(&dir).unwrap();
        let session = only(&dir);
        assert_eq!(session.events.len(), 5);
        assert!(session.events.iter().all(|e| e.summary == recorder::Summary::Redacted));
        let root = dir.join("screen-traces");
        let path = root.join(format!("trace-{}.jsonl", session.manifest.id));
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 6);
        for word in ["sample", "typed", "clipboard", "other"] {
            assert!(!text.contains(word));
        }
        #[cfg(unix)]
        {
            use crate::os_fs::PermissionsExt as _;
            assert_eq!(fs::metadata(root).unwrap().permissions().mode() & 0o777, 0o700);
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        atomic_file::write(&path, text.replace("redacted", "injected").as_bytes(), atomic_file::PRIVATE).unwrap();
        assert!(run(&dir, &["show", &session.manifest.id]).is_err());
        assert_eq!(storage::clean_sessions(&dir).unwrap(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ring_and_retention_keep_the_latest() {
        let dir = folder();
        let mut trace = TraceRecorder::start();
        trace.record(Preview, "requested", false, false);
        for _ in 0..499 {
            trace.record(Act, "allowed", false, false);
        }
        trace.record(Stop, "succeeded", false, false);
        trace.finish(&dir).unwrap();
        let session = only(&dir);
        assert_eq!(session.events.len(), 500);
        assert_eq!(session.events[0].kind, Act);
        assert_eq!(session.events[499].kind, Stop);
        storage::clean_sessions(&dir).unwrap();
        let events = std::collections::VecDeque::from([recorder::Event {
            at_ms: 42, kind: Takeover, summary: recorder::Summary::Requested,
        }]);
        for time in 0..22 {
            storage::save_session(&dir, time, &events).unwrap();
            storage::prune(&dir).unwrap();
        }
        let sessions = storage::list_sessions(&dir).unwrap();
        assert_eq!(sessions.len(), 20);
        assert_eq!(sessions[0].started_ms, 21);
        assert_eq!(sessions[19].started_ms, 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn commands_validate_before_acting_and_return_structured_results() {
        let dir = folder();
        let mut trace = TraceRecorder::start();
        trace.record(VisualProposal, "requested", false, false);
        trace.record(VisualApprove, "allowed", false, false);
        trace.finish(&dir).unwrap();
        for id in ["", "..", "../file", "a/b", "a\\b", "C:drive", "a.b", "é"] {
            assert_eq!(storage::load_session(&dir, id).unwrap_err().kind(), std::io::ErrorKind::InvalidInput);
        }
        for args in [&[][..], &["show"], &["clean", "extra"], &["clean", "--json", "--json"], &["unknown"]] {
            assert!(run(&dir, args).is_err());
        }
        let list = json(&dir, &["list", "--json"]);
        let id = list[0]["id"].as_str().unwrap();
        assert!(run(&dir, &["list"]).unwrap().contains(id));
        assert!(run(&dir, &["show", id]).unwrap().contains(id));
        let shown = json(&dir, &["show", id, "--json"]);
        assert_eq!(shown["manifest"], list[0]);
        assert_eq!(shown["events"][1]["kind"], "visual_approve");
        assert_eq!(json(&dir, &["clean", "--json"])["removed"], 1);
        assert!(run(&dir, &["show", id]).is_err());
        assert!(run(&dir, &["list"]).unwrap().is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn links_block_read_write_and_cleanup() {
        let dir = folder();
        let root = dir.join("screen-traces");
        let target = dir.join("target");
        atomic_file::private_folder(&target).unwrap();
        crate::os_fs::symlink(&target, &root).unwrap();
        let mut trace = TraceRecorder::start();
        trace.record(Act, "allowed", false, false);
        assert!(trace.finish(&dir).is_err());
        assert!(storage::clean_sessions(&dir).is_err());
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
        fs::remove_file(&root).unwrap();
        trace.finish(&dir).unwrap();
        let link = root.join("trace-link.jsonl");
        crate::os_fs::symlink(target.join("missing"), &link).unwrap();
        assert!(storage::list_sessions(&dir).is_err());
        assert!(storage::load_session(&dir, "link").is_err());
        assert!(storage::clean_sessions(&dir).is_err());
        fs::remove_file(link).unwrap();
        assert_eq!(storage::clean_sessions(&dir).unwrap(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
