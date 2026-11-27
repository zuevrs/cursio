//! An agent that is slow to say which sessions it has, or never says, for the tests of the lookup that a switch from an agent's own screen to its
//! Thread waits on (`asked::refresh_direct`, `Workspace::lookup_switched_session`).
//!
//! The agent that the owner met was Antigravity's: its `agy acp` was still signing in when the window ended the question after three seconds, so the
//! Thread that came up knew no conversation to go back to. A stand-in that answers at once cannot show that, and a test build whose wait was ten times
//! the app's never met it. These are shell scripts that answer `initialize` at once and then do what the test wants of `session/list`: answer after
//! `late`, stay silent until they are ended, or end by themselves. They are staged by `stage::executable`, so that a fork that happens at the same
//! moment never meets one half written. A Unix has them; the module is not built elsewhere.

use super::stage;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What the agent says of `initialize`: a protocol that has a list of sessions (`session/list`) and goes back to one (`session/load`).
fn initialized() -> String {
    serde_json::json!({
        "jsonrpc": "2.0", "id": 1,
        "result": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true, "sessionCapabilities": {"list": {}, "resume": {}}}},
    })
    .to_string()
}

/// What the agent says of `session/list`: the sessions `listed` of `root`, each `(id, seconds ago it was written)`.
fn listed_sessions(listed: &[(&str, u64)], root: &Path) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0);
    let rows: Vec<serde_json::Value> = listed
        .iter()
        .map(|(id, ago)| {
            serde_json::json!({
                "sessionId": id,
                "cwd": root.to_string_lossy(),
                "title": "a turn",
                "updatedAt": crate::vendors::dsh::iso_of(now.saturating_sub(*ago)),
            })
        })
        .collect();
    serde_json::json!({"jsonrpc": "2.0", "id": 2, "result": {"sessions": rows}}).to_string()
}

/// The text of a stand-in that answers `initialize` as soon as it is asked and runs `on_list` when it is asked for the sessions, after it has left the mark that says that it
/// was asked (`was_asked`).
fn script(on_list: &str) -> String {
    let init = initialized();
    format!(
        "#!/bin/sh\nwhile IFS= read -r line; do\n  case \"$line\" in\n    *'\"method\":\"initialize\"'*) printf '%s\\n' '{init}' ;;\n    *'\"method\":\"session/list\"'*) : > \"$0.asked\"; {on_list} ;;\n  esac\ndone\n"
    )
}

/// Whether the stand-in `program` (`answers_late`, `never_answers`) was asked which sessions it has: it leaves a mark beside itself when it is, so that a test can say that
/// NOBODY was asked, which a screen that has a rival is meant not to ask.
pub fn was_asked(program: &Path) -> bool {
    let mut mark = program.as_os_str().to_owned();
    mark.push(".asked");
    PathBuf::from(mark).exists()
}

/// An agent that says which sessions it has in `root` (`listed`, each `(id, seconds ago it was written)`) `late` after it is asked, staged as `slow-list.sh`
/// in `dir`. The wait is the agent's own: a test that holds the lookup to a time does it with the time that the lookup is given.
pub fn answers_late(dir: &Path, root: &Path, late: Duration, listed: &[(&str, u64)]) -> PathBuf {
    let list = listed_sessions(listed, root);
    stage::executable(&dir.join("slow-list.sh"), script(&format!("sleep {:.1}; printf '%s\\n' '{list}'", late.as_secs_f64())))
}

/// An agent that answers `initialize` and then says nothing at all to `session/list` until it is ended, staged as `silent-list.sh` in `dir`.
pub fn never_answers(dir: &Path) -> PathBuf {
    stage::executable(&dir.join("silent-list.sh"), script("sleep 600"))
}

/// An agent that ends at once with `code`, having said a line on its error output, before it says anything of the sessions, staged as `ends-at-once.sh`
/// in `dir`.
pub fn ends_at_once(dir: &Path, code: i32) -> PathBuf {
    stage::executable(&dir.join("ends-at-once.sh"), format!("#!/bin/sh\necho 'cannot sign in' >&2\nexit {code}\n"))
}
