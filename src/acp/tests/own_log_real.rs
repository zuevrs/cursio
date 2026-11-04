//! OpenCode 1.19.0's own log, as the owner's Mac wrote it (`fix192_real_sweep_faults`, t1, b813). The first reader of an agent's own log
//! (`own_log.rs` of this folder, b721) was written from the card and from memory, with a stand-in file of the same shape; the real OpenCode
//! 1.19.0 writes `timestamp=... level=ERROR ... message="stream error" ... error.error="the words"` into one rolling `opencode.log`, the reader
//! found no failure in any line of it, and a Thread stood at `Working` for 240 s three times in the sweep of 2026-11-04.
//!
//! The three lines below are COPIED from that file (no secret is in them; the run's id and the session's id are as they stand there). They
//! are the ratchet: whatever a later change does to the reader or to the card, these lines are read as they were written, and a stand-in
//! file is made from them and never from the card.

use super::own_log::{cancels, dones, facts, line_at, now, opencode, pass, scratch, utc, waiting, write};
use super::*;
use crate::acp::engine::{failure_in_line, failure_in_text, failure_since};
use crate::limits::rfc3339;

/// The provider's sentence of the real failure, as the Thread shows it after the agent's class name is taken off.
const WORDS: &str = "Free usage limit reached. Free models work in OpenCode (https://opencode.ai); subscribe to OpenCode Go to keep going: https://opencode.ai/go";

/// The session of the three lines.
const SESSION: &str = "ses_e5b05e78effejJNsRtis1gihxZ";

/// The failure of the request that the person made (`agent=build`, the big model).
const REAL_ERROR: &str = r#"timestamp=2026-11-04T05:13:43.396Z level=ERROR run=031ae05a message="stream error" providerID=opencode modelID=big-pickle session.id=ses_e5b05e78effejJNsRtis1gihxZ small=false agent=build mode=primary error.error="AI_APICallError: Free usage limit reached. Free models work in OpenCode (https://opencode.ai); subscribe to OpenCode Go to keep going: https://opencode.ai/go""#;

/// The failure of the small model that the agent asks for a title (`small=true agent=title`), four seconds later, behind the AI SDK's retry.
const REAL_TITLE: &str = r#"timestamp=2026-11-04T05:13:47.052Z level=ERROR run=031ae05a message="stream error" providerID=opencode modelID=big-pickle session.id=ses_e5b05e78effejJNsRtis1gihxZ small=true agent=title mode=primary error.error="AI_RetryError: Failed after 3 attempts. Last error: Free usage limit reached. Free models work in OpenCode (https://opencode.ai); subscribe to OpenCode Go to keep going: https://opencode.ai/go""#;

/// The line of a moment before them that says which runtime took the request (an INFO line).
const REAL_INFO: &str = r#"timestamp=2026-11-04T05:13:43.094Z level=INFO run=031ae05a message="llm runtime selected" llm.runtime=ai-sdk llm.provider=opencode llm.model=big-pickle"#;

/// The second of the failure, `2026-11-04T05:13:43Z`: a turn whose prompt went out at that second or before it.
fn t0() -> i64 {
    rfc3339("2026-11-04T05:13:43Z").unwrap()
}

/// A real line with its time put to `unix` and its session put to the stand-in's `s1`. A turn counts only the lines that are not older than
/// its prompt, which a Thread of a test sends now, so the time is the one thing of a line that cannot stay as it was written.
fn as_now(line: &str, unix: i64) -> String {
    let (stamp, rest) = line.split_once(' ').unwrap();
    assert!(stamp.starts_with("timestamp="), "{stamp}");
    format!("timestamp={}.396Z {rest}", utc(unix)).replace(SESSION, "s1")
}

#[test]
fn the_time_with_a_fraction_and_a_z_is_the_second_it_names() {
    assert_eq!(rfc3339("2026-11-04T05:13:43.396Z"), Some(t0()));
    assert_eq!(rfc3339("2026-11-04T05:13:43.396Z"), rfc3339("2026-11-04T05:13:43"));
    assert_eq!(rfc3339("2026-11-04T05:13:43.999Z"), Some(t0()), "the fraction is cut and not rounded: a line is never made later than it was");
    assert_eq!(rfc3339("2026-11-04T05:13:43.396Z").map(|at| at - 1), rfc3339("2026-11-04T05:13:42Z"));
}

#[test]
fn the_real_error_line_gives_the_providers_own_sentence_with_its_link() {
    assert_eq!(failure_in_line(facts(), REAL_ERROR, SESSION, t0()).as_deref(), Some(WORDS));
    assert_eq!(failure_in_line(facts(), REAL_ERROR, SESSION, t0() - 60).as_deref(), Some(WORDS), "a turn that began a minute before it");
}

#[test]
fn a_real_line_that_is_not_the_failure_of_the_turn_says_nothing() {
    let reads = |line: &str| failure_in_line(facts(), line, SESSION, t0());
    assert_eq!(reads(REAL_ERROR).as_deref(), Some(WORDS));
    assert_eq!(failure_in_line(facts(), REAL_ERROR, "ses_another", t0()), None, "another session's");
    assert_eq!(failure_in_line(facts(), REAL_ERROR, &format!("{SESSION}2"), t0()), None, "a session whose name only begins with the line's");
    assert_eq!(failure_in_line(facts(), REAL_ERROR, &SESSION[..SESSION.len() - 1], t0()), None, "a session whose name is only the first of the line's");
    assert_eq!(failure_in_line(facts(), REAL_ERROR, SESSION, t0() + 1), None, "a second before the prompt: an earlier turn's");
    assert_eq!(reads(&REAL_ERROR.replacen("level=ERROR", "level=WARN", 1)), None, "a warning");
    assert_eq!(reads(&REAL_ERROR.replacen("level=ERROR", "level=INFO", 1)), None, "an info line that says the same");
    assert_eq!(reads(REAL_INFO), None, "the real INFO line");
    assert_eq!(reads(&REAL_INFO.replace("llm runtime selected", "stream error")), None, "an INFO line that says `stream error`");
    assert_eq!(reads(REAL_TITLE), None, "the failure of the small model that makes the title is no failure of the person's request");
    assert_eq!(reads(&REAL_ERROR.replace("message=\"stream error\"", "message=\"tool error\"")), None, "an error of the agent that is not its provider's");
    assert_eq!(reads(&REAL_ERROR.replace("session.id=", "parent.session.id=")), None, "a key that only ends like ours");
    assert_eq!(reads(&REAL_ERROR.replace(&format!(" session.id={SESSION}"), "")), None, "no session named");
    assert_eq!(reads(&REAL_ERROR.replacen("timestamp=2026-11-04T05:13:43.396Z", "timestamp=yesterday", 1)), None, "a time that is none");
    assert_eq!(reads(&REAL_ERROR.replacen("timestamp=2026-11-04T05:13:43.396Z ", "", 1)), None, "no time at all");
    assert_eq!(reads(&REAL_ERROR.replacen("level=ERROR ", "", 1)), None, "no level at all");
    // `stream error` and no words of the agent's: the line before ` error.error=`, and the words that say nothing.
    let no_words = REAL_ERROR.split(" error.error=").next().unwrap();
    assert!(no_words.contains("stream error") && !no_words.contains("error.error"), "{no_words}");
    assert_eq!(reads(no_words), None, "no words");
    assert_eq!(reads(&REAL_ERROR.replacen("error.error=", "note=", 1)), None, "the words are not under a key that the card names");
    assert_eq!(reads(&format!("{no_words} error.error=\"\"")), None, "empty words");
    assert_eq!(reads(&format!("{no_words} error.error=\"AI_APICallError:\"")), None, "a class name and nothing after it");
    assert_eq!(reads(""), None);
}

#[test]
fn quoted_words_keep_a_quote_end_at_the_closing_quote_and_hide_the_keys_that_are_part_of_them() {
    let head = r#"timestamp=2026-11-04T05:13:43.396Z level=ERROR run=a message="stream error" session.id=ses_a small=false"#;
    let reads = |tail: &str| failure_in_line(facts(), &format!("{head} {tail}"), "ses_a", t0());
    assert_eq!(reads(r#"error.error="He said \"stop\" and left" agent=build"#).as_deref(), Some(r#"He said "stop" and left"#), "a quote inside is a quote");
    assert_eq!(
        reads(r#"error.error="Limit; try later: https://x.y/z?a=b&c=d now" agent=build mode=primary"#).as_deref(),
        Some("Limit; try later: https://x.y/z?a=b&c=d now"),
        "the words end at the closing quote, and the next key is not part of them"
    );
    assert_eq!(
        reads(r#"error.error="see level=INFO small=true session.id=ses_zzz" agent=build"#).as_deref(),
        Some("see level=INFO small=true session.id=ses_zzz"),
        "a key that stands inside the quotes is words: it bars nothing and names no session"
    );
    assert_eq!(reads(r#"error.error="back\\slash and a\ttab" agent=build"#).as_deref(), Some(r"back\slash and a tab"), "a backslash is one, a tab is a space");
    assert_eq!(reads(r#"error.error="An escape that is none: \u00e9 \x" agent=build"#).as_deref(), Some(r"An escape that is none: \u00e9 \x"), "left as written");
    assert_eq!(reads(r#"error.error="No end to it"#).as_deref(), Some("No end to it"), "a quote that is never closed runs to the end of the line");
    assert_eq!(reads(r#"error.error="Quota reached\"#).as_deref(), Some(r"Quota reached\"), "a backslash at the very end of the line");
    // The words before another key that the card names are the first of them: `error.error` before `error.message`.
    assert_eq!(reads(r#"error.message="second" error.error="first""#).as_deref(), Some("first"));
    assert_eq!(reads(r#"error.message="only this""#).as_deref(), Some("only this"));
    // An agent that put its session in quotes, as logfmt does for a value with a space.
    let quoted_session = format!("{}", head.replace("session.id=ses_a", "session.id=\"ses_a\""));
    assert_eq!(failure_in_line(facts(), &format!("{quoted_session} error.error=\"words\""), "ses_a", t0()).as_deref(), Some("words"));
}

#[test]
fn the_old_shape_is_still_read_beside_the_new_and_the_newest_failure_of_either_is_the_one_told() {
    let new = |unix: i64, words: &str, small: bool| {
        format!(r#"timestamp={}.100Z level=ERROR run=a message="stream error" session.id=ses_a small={small} error.error="AI_APICallError: {words}""#, utc(unix))
    };
    let text = format!("{}\n{}\n", line_at(5_000, "ses_a", "older words"), new(5_010, "newer words", false));
    assert_eq!(failure_in_text(facts(), &text, "ses_a", 5_000).as_deref(), Some("newer words"), "the new shape after the old");
    let text = format!("{}\n{}\n", new(5_000, "older words", false), line_at(5_010, "ses_a", "newer words"));
    assert_eq!(failure_in_text(facts(), &text, "ses_a", 5_000).as_deref(), Some("newer words"), "the old shape after the new");
    // The failure of the title that comes after is passed over, in either shape, and the request's own is told.
    let text = format!("{}\n{}\n", new(5_000, "main words", false), new(5_004, "title words", true));
    assert_eq!(failure_in_text(facts(), &text, "ses_a", 5_000).as_deref(), Some("main words"));
    let old_title = line_at(5_004, "ses_a", "title words").replacen("providerID=opencode", "small=true providerID=opencode", 1);
    assert!(old_title.contains("small=true"), "{old_title}");
    let text = format!("{}\n{}\n", line_at(5_000, "ses_a", "main words"), old_title);
    assert_eq!(failure_in_text(facts(), &text, "ses_a", 5_000).as_deref(), Some("main words"), "the old shape's title is the small model's too");
    // Neither shape's line is read for another session or from before the prompt.
    assert_eq!(failure_in_text(facts(), &text, "ses_b", 5_000), None);
    assert_eq!(failure_in_text(facts(), &text, "ses_a", 5_005), None);
}

#[test]
fn the_real_file_is_read_whole_in_either_order_of_its_lines_and_the_titles_failure_is_not_told() {
    let folder = scratch("real-file");
    let there = std::slice::from_ref(&folder);
    for lines in [[REAL_INFO, REAL_ERROR, REAL_TITLE], [REAL_ERROR, REAL_TITLE, REAL_INFO], [REAL_TITLE, REAL_INFO, REAL_ERROR]] {
        write(&folder, "opencode.log", &(lines.join("\n") + "\n"));
        assert_eq!(failure_since(facts(), there, SESSION, t0()).as_deref(), Some(WORDS), "{lines:?}");
    }
    write(&folder, "opencode.log", &([REAL_INFO, REAL_ERROR, REAL_TITLE].join("\n") + "\n"));
    assert_eq!(failure_since(facts(), there, "ses_another", t0()), None, "another session's");
    assert_eq!(failure_since(facts(), there, SESSION, t0() + 1), None, "the prompt went out after it");
    // Where the title's failure is the only one, nothing is told: the person's request has not failed as far as the log says.
    write(&folder, "opencode.log", &([REAL_INFO, REAL_TITLE].join("\n") + "\n"));
    assert_eq!(failure_since(facts(), there, SESSION, t0()), None);
    // The file of the old shape that the 1.2 versions wrote, one for each run, is read as it was.
    write(&folder, "opencode.log", "");
    write(&folder, "2026-09-17T174920.log", &format!("INFO  2026-09-17T17:49:20 +240ms service=default version=1.2.20 args=[\"acp\"] opencode\n{}\n", line_at(t0(), SESSION, WORDS)));
    assert_eq!(failure_since(facts(), there, SESSION, t0()).as_deref(), Some(WORDS));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_thread_of_opencode_1_19_whose_provider_refused_ends_in_the_providers_words_and_not_after_240_seconds() {
    let folder = scratch("real-thread");
    let mut talk = waiting(&folder, opencode());
    let at = now();
    write(&folder, "opencode.log", &([as_now(REAL_INFO, at), as_now(REAL_ERROR, at + 1), as_now(REAL_TITLE, at + 4)].join("\n") + "\n"));
    pass(&mut talk, Duration::from_secs(10));
    assert!(dones(&talk.heard()).is_empty(), "ten seconds of quiet is not the failure");
    pass(&mut talk, Duration::from_secs(12));
    let told = talk.heard();
    let said = format!("it failed: OpenCode's provider refused it: {WORDS}");
    assert_eq!(dones(&told), [(chat::How::Failed, said.clone())], "the turn ends once, in the provider's own sentence and not the title's retry: {told:?}");
    assert_eq!(cancels(&talk), 1, "the agent is asked to give the turn up");
    the_window_knows_the_sentence(&said);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The window knows that sentence: its line is the agent's words as they stand, and the ways out are another model and another agent.
#[cfg(feature = "gui")]
fn the_window_knows_the_sentence(said: &str) {
    use crate::chat_states::{Action, plain_error_for};
    let card = plain_error_for(said, None, Some(crate::vendors::VendorId::Codex), crate::limits::now());
    assert_eq!(card.line, format!("OpenCode's provider refused it: {WORDS}"));
    assert_eq!((card.action, card.also), (Some(Action::SwitchModel), Some(Action::ContinueWith(crate::vendors::VendorId::Codex))));
    assert!(card.details.is_empty(), "the whole of it is the line");
}

/// The headless build has no window to know it.
#[cfg(not(feature = "gui"))]
fn the_window_knows_the_sentence(_said: &str) {}

#[test]
fn a_thread_whose_real_log_has_only_the_titles_failure_or_another_sessions_is_left_at_its_work() {
    let folder = scratch("real-thread-not-ours");
    let mut talk = waiting(&folder, opencode());
    let at = now();
    write(&folder, "opencode.log", &([as_now(REAL_INFO, at), as_now(REAL_TITLE, at + 1), as_now(REAL_ERROR, at + 2).replace("session.id=s1", "session.id=ses_another")].join("\n") + "\n"));
    for _ in 0..8 {
        pass(&mut talk, Duration::from_secs(15));
    }
    assert!(dones(&talk.heard()).is_empty());
    assert_eq!(cancels(&talk), 0);
    let _ = std::fs::remove_dir_all(&folder);
}
