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
