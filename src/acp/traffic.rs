//! A record of what went over the three pipes of an agent, for a person who has to show what an agent was told and said (build154, B3). Tern keeps
//! one (its ACP log, which a person exports); here the only wire that could be looked at was the orchestrator's own tap (`tools/wires/tap.py`), and a
//! report said nothing of it.
//!
//! It is OFF, and costs one test of a pointer for each line, until the person asks: `CURSIO_ACP_LOG=FILE` in the environment that `cursio acp` is
//! started in appends each line, both ways, to FILE as one JSON object, `{"t": seconds since the first line of this run, "d": ">" (to the agent) |
//! "<" (from the agent) | "!" (the agent's own error output), "line": the text}`. That is the shape of `tap.py` and of `acp_probe.py`, so the scrub
//! and the replay of the recorded wires (`tools/wires/scrub.py`, `src/acp/tests/wires/`) read it as they read those.
//!
//! What is in it is the conversation itself: the person's words, the agent's, the addresses of files. So it is made to be READ before it is sent on,
//! and it is kept small: the file is private to its owner (0600, one that was there before too), each line goes through what `cursio report` takes
//! out of a config (keys, tokens, passwords and addresses with them: `report::redact`) and has the home folder as `~`, a line is cut at 16 KiB (a
//! picture goes over the wire as base64 and would fill the file alone), and the file stops at 16 MiB with one line that says so. Taking secrets out
//! works by shape and cannot be perfect, as the report's own README says. Threads that were started with the variable write to the same file, a
//! line at a time and each line whole, and their lines are mixed: record one Thread at a time. `cursio report` neither reads this file nor attaches
//! it (it holds no transcript); a person who wants it in a report sends it by hand.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use serde_json::json;

/// The most of one line that is written; past it the line ends in how long it was.
const MOST_LINE: usize = 16 << 10;
/// The most of a line that is looked at for secrets: a picture is megabytes of base64, and what is past this is cut and never read.
const MOST_SCANNED: usize = 64 << 10;
/// The most that the file may come to, what was in it before included.
const MOST_FILE: u64 = 16 << 20;

/// Which pipe a line went over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// What Cursio wrote to the agent's input.
    To,
    /// What the agent wrote on its output.
    From,
    /// What the agent wrote on its error output.
    Error,
}

impl Way {
    fn sign(self) -> &'static str {
        match self {
            Way::To => ">",
            Way::From => "<",
            Way::Error => "!",
        }
    }
}

/// The record that is being kept: the file, and how much of it is used.
pub(super) struct Traffic {
    began: Instant,
    most: u64,
    inside: Mutex<Inside>,
}

struct Inside {
    /// None once the record has stopped: it was full, or the disk refused a line.
    file: Option<File>,
    written: u64,
}

impl Traffic {
    /// The record that the person asked for: the file that `CURSIO_ACP_LOG` names, and none where it names none or the file cannot be opened (which is
    /// said once, on the error output, and never stops the agent).
    pub(super) fn asked_for() -> Option<&'static Traffic> {
        static ASKED: OnceLock<Option<Traffic>> = OnceLock::new();
        ASKED
            .get_or_init(|| {
                let path = std::env::var_os("CURSIO_ACP_LOG").filter(|path| !path.is_empty())?;
                match Traffic::open(Path::new(&path)) {
                    Ok(traffic) => Some(traffic),
                    Err(error) => {
                        let _ = writeln!(std::io::stderr(), "cursio: CURSIO_ACP_LOG: {} did not open: {}", Path::new(&path).display(), crate::io_words::why(&error));
                        None
                    }
                }
            })
            .as_ref()
    }

    /// A record in FILE, appended to; the file is made private to its owner.
    pub(super) fn open(path: &Path) -> std::io::Result<Traffic> {
        Traffic::open_within(path, MOST_FILE)
    }

    pub(super) fn open_within(path: &Path, most: u64) -> std::io::Result<Traffic> {
        let file = OpenOptions::new().create(true).append(true).mode(0o600).open(path)?;
        // A file that was there already may be open to others: what is written into it is not.
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        let written = file.metadata()?.len();
        Ok(Traffic { began: Instant::now(), most, inside: Mutex::new(Inside { file: Some(file), written }) })
    }

    /// Writes one line that went over a pipe. Nothing here can fail the agent: a line that cannot be written stops the record, once, and says so.
    pub(super) fn line(&self, way: Way, text: &str) {
        let record = self.record(way.sign(), &clean(text));
        let mut inside = self.inside.lock().unwrap_or_else(|error| error.into_inner());
        let Inside { file, written } = &mut *inside;
        let Some(open) = file.as_mut() else {
            return;
        };
        let full = *written + record.len() as u64 > self.most;
        let bytes = if full {
            self.record("!", &format!("cursio: the record is full ({} MiB); the rest of this run is not written", self.most >> 20))
        } else {
            record
        };
        match open.write_all(bytes.as_bytes()) {
            Ok(()) if !full => *written += bytes.len() as u64,
            Ok(()) => *file = None,
            Err(error) => {
                *file = None;
                let _ = writeln!(std::io::stderr(), "cursio: the record of the agent's lines could not be written: {}; it stopped", crate::io_words::why(&error));
            }
        }
    }

    /// One line of the file, with its end.
    fn record(&self, sign: &str, text: &str) -> String {
        let seconds = (self.began.elapsed().as_secs_f64() * 1000.0).round() / 1000.0;
        format!("{}\n", json!({"t": seconds, "d": sign, "line": text}))
    }
}

/// What of a line is written: the secrets taken out, the home folder as `~`, and the end of a long one cut and counted. The secrets go first, over
/// as much as is looked at, so that a key is not cut in two and left half-shown; and the home folder goes after them, as in a report.
fn clean(text: &str) -> String {
    let seen = crate::graphemes::head_bytes(text, MOST_SCANNED);
    // The home folder is `procinfo::home`'s, so this file adds no read of `HOME` of its own to the Windows table (`win_rules`).
    let home = crate::config::home_of(crate::procinfo::home().map(std::path::PathBuf::into_os_string)).to_string_lossy().into_owned();
    let hidden = crate::report::hide_home(&crate::report::redact(seen), &home);
    // What was not looked at is cut whatever the rest comes to; what was looked at is cut where it is still too long.
    if seen.len() == text.len() && hidden.len() <= MOST_LINE {
        return hidden;
    }
    let kept = crate::graphemes::head_bytes(&hidden, MOST_LINE);
    format!("{kept}\u{2026} [cut: the line is {} bytes]", text.len())
}
