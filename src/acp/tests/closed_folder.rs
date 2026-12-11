//! A folder that this program may not look into (b5975): macOS keeps Desktop, Documents, Downloads and the drives from an app until the person allows it, and the agent that is started there
//! says it in its own words (`EPERM ... uv_cwd`). The Thread says what is the matter before it asks the agent for a session, and the start goes on. The folder here is one whose mode refuses
//! everybody, which is the same refusal with another number (`engine/folder.rs` words the two); no agent runs.

use super::*;
use crate::testkit::scratch::Scratch;
use std::os::unix::fs::PermissionsExt as _;

/// A folder that nobody may look into for as long as this lives: its mode is given back at the end, so that the scratch folder can be taken away.
struct Closed(PathBuf);

impl Closed {
    /// None for a person that may look into it anyway (root): that is no test of this.
    fn make(scratch: &Scratch) -> Option<Closed> {
        let folder = scratch.create().join("closed");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o000)).unwrap();
        let closed = Closed(folder);
        std::fs::read_dir(&closed.0).is_err().then_some(closed)
    }
}

impl Drop for Closed {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

/// The red notes that a window was told.
fn red_notes(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_folder_that_may_not_be_read_is_said_before_the_agent_is_asked_for_a_session_and_the_start_goes_on() {
    let scratch = Scratch::new("acp-closed-folder");
    let Some(closed) = Closed::make(&scratch) else { return };
    let mut talk = Talk::new(Options { cwd: closed.0.clone(), ..chatty() });
    talk.ev(Ev::Start);
    let told = talk.heard();
    let notes = red_notes(&told);
    assert_eq!(notes.len(), 1, "one note, and no other red one: {told:?}");
    assert!(notes[0].contains("closed") && notes[0].contains("cannot work"), "it names the folder and what follows: {}", notes[0]);
    assert!(!notes[0].contains("Privacy"), "a folder's own mode is none of the pane that allows apps: {}", notes[0]);
    assert!(talk.plain().contains("cannot work"), "a Thread seen as a terminal reads it too: {}", talk.plain());
    assert_eq!(talk.sent_methods(), ["initialize"], "the agent is asked all the same");
    assert_eq!(talk.exit, None);
}

#[test]
fn a_folder_that_may_be_read_and_a_side_in_one_that_may_not_say_nothing() {
    let scratch = Scratch::new("acp-open-folder");
    let mut open = Talk::new(Options { cwd: scratch.create().to_path_buf(), ..chatty() });
    open.ev(Ev::Start);
    assert!(red_notes(&open.heard()).is_empty());
    let shut = Scratch::new("acp-closed-side");
    let Some(closed) = Closed::make(&shut) else { return };
    let mut side = Talk::new(Options { cwd: closed.0.clone(), side: Some(("mode".into(), "plan".into())), ..chatty() });
    side.ev(Ev::Start);
    assert!(red_notes(&side.heard()).is_empty(), "a side is in the folder of its Thread, which has said it");
}

/// What a Node program says when it cannot read its working folder: the line of a stand-in, as a real one printed it.
const NODE_SAYS: &str = "node:internal/process: EPERM: operation not permitted, uv_cwd";

/// The position in `told` of the first note that `is` (the notes that the window was told, in order).
fn at_note(told: &[chat::Event], is: impl Fn(&str, bool) -> bool) -> usize {
    told.iter()
        .position(|event| matches!(event, chat::Event::Note { text, bad } if is(text, *bad)))
        .unwrap_or_else(|| panic!("no such note in {told:?}"))
}

#[cfg(target_os = "macos")]
#[test]
fn an_agent_that_ends_with_the_refusal_of_a_folder_that_the_start_let_by_is_told_the_sentence_of_the_folder_after_its_own_words() {
    let scratch = Scratch::new("acp-closed-after");
    let mut talk = Talk::new(Options { cwd: scratch.create().to_path_buf(), ..chatty() });
    talk.ev(Ev::Start);
    assert!(red_notes(&talk.heard()).is_empty(), "this program can read the folder, so the start says nothing");
    talk.ev(Ev::Log(NODE_SAYS.into()));
    talk.ev(Ev::Gone(Some(1)));
    let told = talk.heard();
    let notes = red_notes(&told);
    assert_eq!(notes.len(), 2, "the words of the end, and the sentence of the folder: {told:?}");
    assert!(notes[0].contains("the agent ended") && notes[0].contains("uv_cwd"), "{}", notes[0]);
    assert!(notes[1].contains("Privacy & Security") && notes[1].contains("cannot work"), "{}", notes[1]);
    // The sentence stands after what the agent printed, which stands after the words of the end.
    let ended = at_note(&told, |text, bad| bad && text.contains("the agent ended"));
    let printed = at_note(&told, |text, bad| !bad && text.contains(NODE_SAYS));
    let sentence = at_note(&told, |text, bad| bad && text.contains("Privacy & Security"));
    assert!(ended < printed && printed < sentence, "{told:?}");
    assert!(talk.plain().contains("Privacy & Security"), "a Thread seen as a terminal reads it too: {}", talk.plain());
}

#[cfg(target_os = "macos")]
#[test]
fn an_eperm_about_another_place_is_the_agent_s_words_alone() {
    let scratch = Scratch::new("acp-eperm-elsewhere");
    let mut talk = Talk::new(Options { cwd: scratch.create().to_path_buf(), ..chatty() });
    talk.ev(Ev::Start);
    talk.heard();
    talk.ev(Ev::Log("npm error code EPERM".into()));
    talk.ev(Ev::Log("npm error path /Users/someone/.npm/_cacache/tmp/x".into()));
    talk.ev(Ev::Gone(Some(1)));
    let told = talk.heard();
    assert_eq!(red_notes(&told).len(), 1, "only the words of the end: {told:?}");
}

#[test]
fn a_folder_that_the_start_said_is_closed_is_not_said_again_when_the_agent_ends_with_its_refusal() {
    let scratch = Scratch::new("acp-closed-twice");
    let Some(closed) = Closed::make(&scratch) else { return };
    let mut talk = Talk::new(Options { cwd: closed.0.clone(), ..chatty() });
    talk.ev(Ev::Start);
    let mut told = talk.heard();
    talk.ev(Ev::Log(NODE_SAYS.into()));
    talk.ev(Ev::Gone(Some(1)));
    told.extend(talk.heard());
    let said = red_notes(&told).iter().filter(|note| note.contains("cannot work")).count();
    assert_eq!(said, 1, "the start said it, and that is enough: {told:?}");
}

#[cfg(target_os = "macos")]
#[test]
fn a_turn_that_fails_with_the_refusal_of_the_folder_is_told_the_sentence_once() {
    let scratch = Scratch::new("acp-closed-turn");
    let mut talk = Talk::new(Options { cwd: scratch.create().to_path_buf(), ..chatty() });
    talk.up();
    talk.heard();
    let mut told = Vec::new();
    for _ in 0..2 {
        talk.says(chat::Input::Say { text: "go".into(), files: Vec::new() });
        let id = last_prompt(&talk);
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": NODE_SAYS}}}));
        told.extend(talk.heard());
    }
    let ends = dones(&told);
    assert_eq!(ends.len(), 2, "{told:?}");
    assert!(ends.iter().all(|(how, words)| *how == chat::How::Failed && words.contains("uv_cwd")), "the agent's own words stay: {ends:?}");
    let sentences = red_notes(&told).iter().filter(|note| note.contains("Privacy & Security")).count();
    assert_eq!(sentences, 1, "told after the first failure, and not again: {told:?}");
    let done = told.iter().position(|event| matches!(event, chat::Event::Done { .. })).unwrap();
    assert!(done < at_note(&told, |text, bad| bad && text.contains("Privacy & Security")), "after the words of the end: {told:?}");
}
