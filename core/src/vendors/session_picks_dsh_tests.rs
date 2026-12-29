//! What dsh's session log says that its newest request ran with (`session_picks_dsh`).
//!
//! The lines are written in the shape of a real log (a `type`, a `seq`, a `time` in milliseconds and the `data`; a request's header holds its tools, which the test shortens to one) and
//! compressed into frames as dsh appends them. They are made in a folder of the test's own, never the person's `~/.dsh`. No agent runs.

use super::session_picks::{self, Found, Look, Pick};
use super::session_picks_dsh::{found_in_log, read_in};
use super::session_picks_fixture::place;
use crate::sessions::Product;
use ruzstd::encoding::{CompressionLevel, compress_to_vec};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SESSION: &str = "5b0e4c2a-9d11-4f3e-a7c8-2e6f1d9b3a40";
const CWD: &str = "/work/project";
const FLASH: &str = r#"["deepseek-official","deepseek-v4-flash"]"#;
const GLM: &str = r#"["deepseek-official","glm-5.3"]"#;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// A request's header as dsh logs it, `at` seconds into the day of the test; `default` says that the level is the adapter's own.
fn header(at: u64, model: &str, effort: &str, default: bool) -> String {
    format!(
        r#"{{"type":"request/header","seq":11,"time":{},"data":{{"header":{{"config":{{"provider":"deepseek-official","model":"{model}","maxTokens":256000,"reasoningEffort":"{effort}"}},"adapterDefaults":{{"reasoningEffort":{default},"maxTokens":true}},"tools":[{{"name":"bash","description":"runs a command"}}]}},"reason":"initial"}}}}"#,
        at * 1000 + 327
    )
}

fn context(at: u64, model: &str) -> String {
    format!(r#"{{"type":"request/context","seq":12,"time":{},"data":{{"provider":"deepseek-official","model":"{model}","contextWindow":1000000}}}}"#, at * 1000 + 328)
}

fn log(lines: &[String]) -> String {
    let mut text = String::from(r#"{"type":"session","version":3,"id":"5b0e4c2a-9d11-4f3e-a7c8-2e6f1d9b3a40","createdAt":1790110894082,"cwd":"/work/project","isSeeded":false,"delegationDepth":0}"#);
    text.push('\n');
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
    text
}

fn pick(word: &str) -> Option<Pick> {
    Some(Pick::Is(word.to_string()))
}

// ---- the lines of the log ------------------------------------------------------------------------------------------------------------

#[test]
fn the_newest_request_after_the_screen_began_says_the_model_as_the_thread_names_it_and_the_level() {
    // Before the screen began the session ran on the first model; on the screen the person picked the other model and the highest level, and sent a message.
    let begun = now() - 60;
    let text = log(&[header(begun - 3600, "deepseek-v4-flash", "high", true), header(begun + 30, "glm-5.3", "max", false)]);
    assert_eq!(found_in_log(&text, begun), Found { model: pick(GLM), effort: pick("max"), ..Found::default() });
}

#[test]
fn a_level_that_is_only_the_adapters_default_is_nobodys_pick_and_the_threads_own_stands() {
    let begun = now() - 60;
    let text = log(&[header(begun + 30, "deepseek-v4-flash", "high", true)]);
    assert_eq!(found_in_log(&text, begun), Found { model: pick(FLASH), ..Found::default() });
    // The newest header is the one that says it: an older one that was somebody's choice is not read in its place.
    let both = log(&[header(begun + 10, "deepseek-v4-flash", "max", false), header(begun + 30, "deepseek-v4-flash", "high", true)]);
    assert_eq!(found_in_log(&both, begun), Found { model: pick(FLASH), ..Found::default() });
}

#[test]
fn a_request_from_before_the_screen_began_says_nothing() {
    let begun = now() - 60;
    let text = log(&[header(begun - 3600, "glm-5.3", "max", false), context(begun - 3599, "glm-5.3")]);
    assert_eq!(found_in_log(&text, begun), Found::default());
    assert_eq!(found_in_log(&log(&[]), begun), Found::default());
}

#[test]
fn the_context_of_a_request_names_the_model_when_no_header_does_and_a_level_of_another_model_is_not_read() {
    let begun = now() - 60;
    let alone = log(&[context(begun + 30, "glm-5.3")]);
    assert_eq!(found_in_log(&alone, begun), Found { model: pick(GLM), ..Found::default() });
    // The level in the older header is the first model's; the newest request ran on the other.
    let changed = log(&[header(begun + 10, "deepseek-v4-flash", "low", false), context(begun + 30, "glm-5.3")]);
    assert_eq!(found_in_log(&changed, begun), Found { model: pick(GLM), ..Found::default() });
}

#[test]
fn lines_that_are_no_request_or_not_whole_are_let_go_of() {
    let begun = now() - 60;
    let whole = header(begun + 30, "glm-5.3", "max", false);
    let text = format!("{}\n{whole}\nnot json at all \"request/\"\n{{\"type\":\"request/header\",\"seq\":1,\"time\":{}", log(&[]), (begun + 40) * 1000);
    assert_eq!(found_in_log(&text, begun), Found { model: pick(GLM), effort: pick("max"), ..Found::default() }, "the cut line at the end is nobody's");
    let no_model = r#"{"type":"request/header","seq":2,"time":99999999999999,"data":{"header":{"config":{"maxTokens":1}}}}"#;
    assert_eq!(found_in_log(&log(&[no_model.to_string()]), begun), Found::default());
    let no_time = r#"{"type":"request/context","seq":3,"data":{"provider":"p","model":"m"}}"#;
    assert_eq!(found_in_log(&log(&[no_time.to_string()]), begun), Found::default());
}

// ---- the file --------------------------------------------------------------------------------------------------------------------------

/// The log in the place dsh keeps it, with a frame for each line as it appends them.
fn log_in(sessions: &Path, lines: &[String]) -> PathBuf {
    let dir = sessions.join(crate::asked::dsh_project_key(CWD)).join(crate::asked::dsh_segment(SESSION));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("session.v3.jsonl.zstd");
    let mut bytes = Vec::new();
    for line in log(lines).lines() {
        bytes.extend_from_slice(&compress_to_vec(format!("{line}\n").as_bytes(), CompressionLevel::Uncompressed));
    }
    std::fs::write(&file, bytes).unwrap();
    file
}

fn look_at(since: u64) -> Look<'static> {
    Look { product: Product::Dsh, cwd: Path::new(CWD), session: SESSION, since: UNIX_EPOCH + std::time::Duration::from_secs(since), alone: true }
}

#[test]
fn a_log_in_the_sessions_folder_is_found_decoded_and_read_only_when_it_was_written_after_the_screen_began() {
    let dir = place("dsh-file");
    let sessions = dir.join("sessions");
    log_in(&sessions, &[header(now() + 5, "glm-5.3", "max", false)]);
    let begun = now() - 60;
    assert_eq!(read_in(std::slice::from_ref(&sessions), &look_at(begun), begun), Found { model: pick(GLM), effort: pick("max"), ..Found::default() });
    // The same lines in a file that was last written before the screen began are not decoded at all.
    let later = now() + 3600;
    assert_eq!(read_in(std::slice::from_ref(&sessions), &look_at(later), later), Found::default());
    // No folder that holds the session: nothing.
    assert_eq!(read_in(&[dir.join("elsewhere")], &look_at(begun), begun), Found::default());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_card_of_dsh_reads_the_log_in_its_home_and_the_session_id_that_is_no_id_finds_nothing() {
    if std::env::var_os("DSH_HOME").is_some() {
        eprintln!("SKIPPED: DSH_HOME names a folder here, which the test cannot put its own in place of");
        return;
    }
    let home = place("dsh-card");
    let _pin = crate::procinfo::pin_home_in_test(home.clone());
    log_in(&home.join(".dsh").join("sessions"), &[header(now() + 5, "deepseek-v4-flash", "low", false)]);
    let begun = now() - 60;
    assert_eq!(session_picks::read(&look_at(begun)), Found { model: pick(FLASH), effort: pick("low"), ..Found::default() });
    assert_eq!(session_picks::read(&Look { session: "../x", ..look_at(begun) }), Found::default());
    let _ = std::fs::remove_dir_all(&home);
}
