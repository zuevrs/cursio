//! dsh's reader for `session_picks`: the model and the level that its newest request ran with, from the session's own log.
//!
//! dsh keeps a session as `session.v3.jsonl.zstd`, concatenated Zstandard frames of JSON lines, each with its `type` and the `time` it was written in milliseconds. Every request that
//! it makes to a model is logged twice: `request/header` (`data.header.config`: `provider`, `model`, `maxTokens`, `reasoningEffort`, and `data.header.adapterDefaults`, which says
//! with `true` that a value is the adapter's own and nobody's choice) and `request/context` (`data.provider`, `data.model`). The Thread lists the same models as the JSON array of the two
//! words (`["provider","model"]`) and the level in the same words as the log (`off`, `low`, `high`, `max`), so what the log says is what the Thread's choices are called.
//!
//! A pick that was made and not yet used by a request is in no log. The screen cannot be started in the Thread's model or level (there is no flag), so a request that it made is what the
//! session ran with, and a level that is only the adapter's default is not read: the Thread's own pick is then still the person's. The log is decoded only when it was written after the
//! screen began, within a size that an ordinary session never reaches (on disk and decoded), and a log that cannot be read finds nothing.

use super::session_picks::{Found, Look, Pick};
use super::session_picks_read::text;
use serde_json::{Value, json};
use std::path::Path;
use std::time::UNIX_EPOCH;

/// A log whose file is larger than this is let go of, since it is decoded whole.
const MOST_LOG: u64 = 32 << 20;

/// A log that decodes to more text than this is let go of, whole: a few kilobytes of Zstandard can stand for hundreds of megabytes of one letter, and the window thread that reads the
/// log (a switch) is not to hold them. A session's own log is far under it (a log of 64 MiB of text is a session of days); past it nothing is read and the Thread keeps what it had.
const MOST_TEXT: usize = 64 << 20;

/// What the session's log says that its newest request ran with, when the request was made at or after `since` (Unix seconds): the log is looked for in dsh's own sessions folder, then in
/// the `.dsh/sessions` of each folder above the session's, as dsh itself finds it.
pub(super) fn read(look: &Look, since: u64) -> Found {
    let mut roots = vec![crate::asked::dsh_sessions()];
    roots.extend(look.cwd.ancestors().map(|folder| folder.join(".dsh").join("sessions")).filter(|folder| folder.is_dir()));
    read_in(&roots, look, since)
}

/// `read` with the folders of sessions to look in given.
pub(super) fn read_in(roots: &[std::path::PathBuf], look: &Look, since: u64) -> Found {
    for root in roots {
        if let Some(file) = crate::acp::dsh_history::find_session_file(root, look.session, look.cwd) {
            return found_in_file(&file, since);
        }
    }
    Found::default()
}

fn found_in_file(file: &Path, since: u64) -> Found {
    let Some(meta) = std::fs::metadata(file).ok().filter(|meta| meta.is_file() && meta.len() <= MOST_LOG) else { return Found::default() };
    // A log that was not written after the screen began has nothing the person did there, and it is not decoded.
    if meta.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).is_none_or(|at| at.as_secs() < since) {
        return Found::default();
    }
    let Some(text) = std::fs::read(file).ok().and_then(|bytes| crate::acp::dsh_history::decode_bytes_within(&bytes, MOST_TEXT)) else { return Found::default() };
    found_in_log(&text, since)
}

/// The newest request of the log (`text_of_log`, its lines in the order they were written) that was made at or after `since`: its model, as the Thread names it, and its level, unless that is
/// the adapter's default or belongs to another model than the newest request's.
pub(super) fn found_in_log(text_of_log: &str, since: u64) -> Found {
    let mut model: Option<String> = None;
    // The newest header: the model of its config, and its level where that is somebody's choice.
    let mut header: Option<(Option<String>, Option<String>)> = None;
    for line in text_of_log.rsplit('\n') {
        if !line.contains("\"request/") {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else { continue };
        let kind = text(&value, "event").or_else(|| text(&value, "type"));
        if !matches!(kind, Some("request/header" | "request/context")) {
            continue;
        }
        let Some(at) = value.get("time").and_then(Value::as_u64).map(|millis| millis / 1000) else { continue };
        // The lines are in the order they were written: nothing before this one is newer, so nothing after it in this walk is a pick of the screen's.
        if at < since {
            break;
        }
        if kind == Some("request/header") {
            if header.is_none() {
                let config = value.pointer("/data/header/config");
                let defaulted = value.pointer("/data/header/adapterDefaults/reasoningEffort").and_then(Value::as_bool) == Some(true);
                let level = config.and_then(|config| text(config, "reasoningEffort")).filter(|_| !defaulted).map(str::to_string);
                header = Some((config.and_then(model_in), level));
            }
        } else if model.is_none() {
            model = value.get("data").and_then(model_in);
        }
        if model.is_none() {
            model = header.as_ref().and_then(|(own, _)| own.clone());
        }
        if model.is_some() && header.is_some() {
            break;
        }
    }
    let mut found = Found::default();
    if let Some(model) = &model {
        found.model = Some(Pick::Is(model.clone()));
        found.effort = header.filter(|(own, _)| own.as_ref() == Some(model)).and_then(|(_, level)| level).map(Pick::Is);
    }
    found
}

/// The model of a `config` or a `data` that has a `provider` and a `model`, as the Thread's choice for it is written: the JSON array of the two words.
fn model_in(from: &Value) -> Option<String> {
    Some(json!([text(from, "provider")?, text(from, "model")?]).to_string())
}
