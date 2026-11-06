//! A session that omp cannot send (A1 of build153, from `research32_tern_omp_deep`). In protocol 1 omp sends no frame over 1 MiB, and the messages of a
//! long session are over it: omp answers `get_messages` with `success: false` and the words `RPC response exceeded the transport limit`. The bridge
//! dropped that answer without a word, the engine found that the session told nothing, and the `Hello { ready: true }` took the rows of the preview
//! away for the replay that was to take their place: the Thread of a long session came up empty and said nothing of why. The failed frame is made by
//! the stand-in (`FakeOmp::messages_fail`) from omp's own words, read with `strings` and not run; its shape is that of the failed responses of the
//! recorded wires, which hold none for `get_messages`.

use super::omp_standin::*;
use super::*;

const ASKED: &str = "019a4c2e-7a31-7d11-8f41-5d2c0e8b1a77";

/// What the preview of the session's file shows, as the program tells it before the agent is up.
fn preview() -> chat::Event {
    chat::Event::Preview {
        rows: vec![
            chat::PreviewRow { user: true, text: "what is in this folder".into(), at: None },
            chat::PreviewRow { user: false, text: "two files".into(), at: None },
        ],
    }
}

/// A Thread of omp that goes back to the session in `name`'s folder, where `get_messages` fails with `fail`, and what it told.
fn goes_back(name: &str, fail: Option<&str>) -> Vec<chat::Event> {
    let folder = work_folder(name);
    let session = OmpSession::new(ASKED, &folder, &[("user", "what is in this folder"), ("assistant", "two files")]);
    let mut wired = Wired::start_with(omp_rpc_options(&folder, Some(ASKED)), vec![session], |omp| omp.messages_fail = fail.map(str::to_string));
    wired.heard()
}

/// What a window that was told the preview, and then all of `told`, shows: a line for each row.
fn shown(told: &[chat::Event]) -> Vec<String> {
    let mut log = chat::ChatLog::default();
    log.apply(preview());
    for event in told {
        log.apply(event.clone());
    }
    log.items
        .iter()
        .map(|item| match item {
            chat::Item::User { text, .. } => format!("user: {text}"),
            chat::Item::Said(text) => format!("said: {text}"),
            chat::Item::Note { text, bad: false } => format!("note: {text}"),
            chat::Item::Note { text, bad: true } => format!("bad note: {text}"),
            _ => "other".to_string(),
        })
        .collect()
}

#[test]
fn a_replay_omp_cannot_send_says_so_and_keeps_the_preview() {
    let told = goes_back("omp-replay-over-the-limit", Some(TRANSPORT_LIMIT));
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(known), .. } if known == ASKED)),
        "the Thread is up in the session that was asked for: {told:?}"
    );
    assert!(failure_notes(&told).is_empty(), "nothing failed in the Thread, only the replay: {told:?}");
    // One quiet note says why, and it comes after the `Hello`: the notes of the start are taken back when the agent is up.
    let says = |event: &chat::Event| matches!(event, chat::Event::Note { text, bad: false } if text.contains("could not send the earlier messages"));
    assert_eq!(told.iter().filter(|event| says(event)).count(), 1, "{told:?}");
    let up = told.iter().position(|event| matches!(event, chat::Event::Hello { ready: true, .. })).expect("up");
    let note = told.iter().position(says).expect("note");
    assert!(up < note, "the note is told after the agent is up, or the window takes it back with the notes of the start: {told:?}");
    let words = every_note(&told).into_iter().find(|words| words.contains("could not send")).expect("words");
    assert!(words.contains("1 MiB") && words.contains("remembers"), "the reason is told in plain words, and that the agent has it all: {words}");
    // The rows that the preview showed stay, with the note under them, and the Thread is not left empty.
    let rows = shown(&told);
    assert_eq!(&rows[..2], ["user: what is in this folder", "said: two files"], "the rows of the preview stay: {rows:?}");
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows[2].starts_with("note: omp could not send the earlier messages"), "{rows:?}");
}

#[test]
fn another_failure_of_the_replay_says_omps_own_words_and_keeps_the_preview_too() {
    let told = goes_back("omp-replay-other-failure", Some("session file is busy"));
    let rows = shown(&told);
    assert_eq!(&rows[..2], ["user: what is in this folder", "said: two files"], "{rows:?}");
    assert_eq!(rows.last().map(String::as_str), Some("note: omp could not send the earlier messages of this session: session file is busy"), "{rows:?}");
    assert!(failure_notes(&told).is_empty(), "{told:?}");
}

#[test]
fn a_replay_that_omp_sends_is_told_as_it_was_and_says_nothing_of_failing() {
    let told = goes_back("omp-replay-sent", None);
    assert!(!every_note(&told).iter().any(|words| words.contains("could not send")), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::PreviewKept)), "{told:?}");
    // The session's own rows take the place of the preview's, once and whole.
    assert_eq!(shown(&told), ["user: what is in this folder", "said: two files"]);
}

#[test]
fn the_words_of_a_failed_replay_are_cut_and_never_turn_a_line_round() {
    use crate::acp::omp_rpc::replay_failed_words;
    assert!(replay_failed_words(Some(TRANSPORT_LIMIT)).contains("1 MiB"));
    assert_eq!(replay_failed_words(None), "omp could not send the earlier messages of this session");
    assert_eq!(replay_failed_words(Some("  ")), "omp could not send the earlier messages of this session");
    let long = replay_failed_words(Some(&"x".repeat(5000)));
    assert!(long.chars().count() < 300, "the agent's words are cut: {}", long.chars().count());
    let bidi = replay_failed_words(Some("busy \u{202e}gnp.exe"));
    assert!(!bidi.contains('\u{202e}'), "a character that turns a line round is not shown: {bidi:?}");
}
