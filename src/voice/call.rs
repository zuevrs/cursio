//! A spoken conversation as the window offers it: which Thread it can be held with, what it is tied to, and what the call panel does at each stage of it.
//!
//! The order of the conversation itself is `turns`. This is what is decided around it, as plain functions with tests, so that the window that draws it and drives it is thin:
//! whether a pane can have one (and why not, in no worse words than the truth), the one place that the target's identity is read from, what the main button of the panel does at
//! each stage, and where the panel stands in a window of any size.

use super::turns::{Binding, Facts, Look, Mode, Pause, Phase, Snapshot};

/// Why a conversation cannot be begun with a pane. None of them is worked round: what cannot be held is not offered as if it could.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// The pane is gone, or what it shows is no Thread: a Terminal, the Browser, the page of a new tab.
    NotAThread,
    /// The Thread has no agent yet.
    NoAgent,
    /// The agent is one that a conversation is not held with (carries the name it gave): only those whose replies are told apart from their work are supported.
    OtherAgent(String),
    /// Only a Mac listens and speaks for a conversation.
    NotThisSystem,
    /// Voice is switched off in the settings.
    Off,
    /// Another conversation of this app has the microphone.
    Taken,
}

/// The Thread that a conversation is held with, as it was found at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The pane of the Thread (its number on the computer it is on).
    pub pane: u32,
    pub binding: Binding,
    /// What the agent is called, as the Thread calls it.
    pub agent: String,
    /// What the Thread is called.
    pub thread: String,
    /// The computer that the agent runs on; empty for this Mac.
    pub computer: String,
    pub facts: Facts,
}

impl Target {
    /// What the conversation is told of the Thread.
    pub fn look(&self) -> Look {
        Look { binding: Some(self.binding.clone()), facts: self.facts.clone() }
    }
}

/// What the account of a Thread is called to tell one from another: the name of the folder of the account that the agent is signed in with, never anything inside it.
pub fn account_of(folder: Option<&std::path::Path>) -> String {
    folder.and_then(|folder| folder.file_name()).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// What changes whenever the agent's session of a Thread is begun again: the program that ran it ended (a restart, a sign-in, a switch of agent, a resume from the history) or the
/// session is another. Two numbers that are not the same mean another agent, though the name is the same.
pub fn generation_of(restarts: u32, session: Option<&str>) -> u64 {
    // FNV-1a over the session's name: the number only has to differ when the name does, and be the same for the same name in every run of the window.
    let mut hash: u32 = 0x811c_9dc5;
    for byte in session.unwrap_or_default().bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    (u64::from(restarts) << 32) | u64::from(hash)
}

/// Whether the system and the settings let a conversation be begun at all, before any pane is looked at.
pub fn may_begin(enabled: bool, taken_elsewhere: bool) -> Result<(), Unavailable> {
    if !cfg!(any(target_os = "macos", test)) {
        return Err(Unavailable::NotThisSystem);
    }
    if !enabled {
        return Err(Unavailable::Off);
    }
    if taken_elsewhere {
        return Err(Unavailable::Taken);
    }
    Ok(())
}

/// The file whose presence says that the person has been told what a conversation does with their voice, and does not need to be told again: the first conversation shows it before any
/// microphone is asked for, and no other one does.
fn intro_marker_in(folder: &std::path::Path) -> std::path::PathBuf {
    folder.join("voice_call_intro")
}

/// Whether the explanation of a first conversation was read.
pub fn intro_seen_in(folder: &std::path::Path) -> bool {
    intro_marker_in(folder).exists()
}

/// Notes that it was read (the panel's `Begin`).
pub fn mark_intro_seen_in(folder: &std::path::Path) {
    let _ = std::fs::create_dir_all(folder);
    let _ = crate::atomic_file::write_quick(&intro_marker_in(folder), b"1\n", crate::atomic_file::PRIVATE);
}

/// Whether the Mac slept between two looks: the wall clock went on while the clock that stops in sleep did not. The windows of an app are told of no sleep, so this is how it is known.
pub fn slept(wall: std::time::Duration, kept: std::time::Duration) -> bool {
    wall > kept + SLEPT
}

/// The gap that is taken for a sleep: no beat of the conversation is this late unless the computer was away.
pub const SLEPT: std::time::Duration = std::time::Duration::from_secs(3);

/// What the main button of the panel is, at a stage of the conversation. The one control that changes: the others (mute, hands-free, the way back, End) stand where they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Main {
    /// Held to talk, as the key is: a press opens the microphone, and letting go hands the words over.
    HoldToTalk,
    /// Hands-free is on and nothing listens: begins to listen.
    Listen,
    /// Hands-free listens or will: stops that, and drops what was being said.
    StopListening,
    /// Hands-free has a phrase that is about to go: drops it.
    CancelPhrase,
    /// The reply is said aloud: stops the voice, and nothing else.
    StopSpeaking,
    /// Nothing can be asked for now, and the person is told what is waited for.
    Wait,
    /// The conversation stands still and can go on.
    Resume,
    /// The conversation is over: the panel can be closed.
    Close,
}

/// What the main button does for a conversation that stands as `snapshot` says.
pub fn main_of(snapshot: &Snapshot) -> Main {
    let hands_free = snapshot.mode == Mode::HandsFree;
    match snapshot.phase {
        Phase::Idle if hands_free => {
            if snapshot.armed {
                Main::StopListening
            } else {
                Main::Listen
            }
        }
        Phase::Idle => Main::HoldToTalk,
        Phase::Listening if hands_free => Main::StopListening,
        Phase::Listening => Main::HoldToTalk,
        Phase::Pending => Main::CancelPhrase,
        Phase::Finalizing | Phase::Sending | Phase::Waiting => Main::Wait,
        Phase::Speaking => Main::StopSpeaking,
        Phase::Paused(Pause::Uncertain) => Main::Wait,
        Phase::Paused(_) => Main::Resume,
        Phase::Ended(_) => Main::Close,
    }
}

/// Whether the agent's own work can be stopped from the panel: only while a message of the conversation is with the agent. It is a control apart from the voice's, and from End.
pub fn can_stop_task(snapshot: &Snapshot) -> bool {
    matches!(snapshot.phase, Phase::Sending | Phase::Waiting)
}

/// Whether the person is asked for something on the screen that no word said into the microphone can answer.
pub fn needs_the_screen(snapshot: &Snapshot) -> bool {
    snapshot.ask_waits
}

/// How long a conversation has lasted, as a clock reads it: `00:16`, `12:05`, and with hours `1:02:03`. It is digits and colons only, so every language reads it alike.
pub fn clock(secs: u64) -> String {
    let (hours, minutes, seconds) = (secs / 3600, secs / 60 % 60, secs % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes:02}:{seconds:02}") }
}

// ---- where the panel stands -------------------------------------------------------------------------------------------------

/// The room that the panel leaves between itself and the edge of the window.
pub const EDGE: f32 = 12.0;
/// The least height, in points, that the panel is held to, however short the window: below it the window has no room for a card of buttons.
pub const LEAST_ROOM: f32 = 160.0;

/// The size of something, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub w: f32,
    pub h: f32,
}

/// Where the panel stands, as a part of the room it has: 0 is its left (top) edge against the window's and 1 is its right (bottom) edge against the other, so that a window of another size
/// keeps it in the same relative place and never leaves it outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
}

impl Place {
    /// Where it stands when it is first shown: at the right, over the field of the Thread, as far down as a card over the foot of a Thread goes.
    pub const FIRST: Place = Place { x: 1.0, y: 0.82 };

    /// The room that the panel can move in, of a window and a panel of these sizes: never less than none, so that a window smaller than the panel puts it at the edge.
    fn room(window: Size, panel: Size) -> (f32, f32) {
        ((window.w - panel.w - 2.0 * EDGE).max(0.0), (window.h - panel.h - 2.0 * EDGE).max(0.0))
    }

    /// The top left corner of the panel in the window.
    pub fn corner(self, window: Size, panel: Size) -> (f32, f32) {
        let (room_x, room_y) = Self::room(window, panel);
        (EDGE + self.x.clamp(0.0, 1.0) * room_x, EDGE + self.y.clamp(0.0, 1.0) * room_y)
    }

    /// The place of a panel whose top left corner is at (`x`, `y`), held inside the window.
    pub fn at(x: f32, y: f32, window: Size, panel: Size) -> Place {
        let (room_x, room_y) = Self::room(window, panel);
        let part = |at: f32, room: f32| if room <= 0.0 { 0.0 } else { ((at - EDGE) / room).clamp(0.0, 1.0) };
        Place { x: part(x, room_x), y: part(y, room_y) }
    }

    /// The place after the pointer carried the panel by (`dx`, `dy`) from where it stood when it was taken.
    pub fn carried(self, dx: f32, dy: f32, window: Size, panel: Size) -> Place {
        let (x, y) = self.corner(window, panel);
        Place::at(x + dx, y + dy, window, panel)
    }
}

#[cfg(test)]
mod tests {
    use super::super::turns::{Agent, Call, End, Notice};
    use super::*;

    #[test]
    fn the_length_of_a_conversation_reads_as_a_clock() {
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(16), "00:16");
        assert_eq!(clock(75), "01:15");
        assert_eq!(clock(3599), "59:59");
        assert_eq!(clock(3600), "1:00:00");
        assert_eq!(clock(3725), "1:02:05");
    }

    #[test]
    fn a_gap_of_the_wall_clock_over_the_one_that_stops_in_sleep_is_a_sleep() {
        use std::time::Duration;
        assert!(!slept(Duration::from_millis(100), Duration::from_millis(100)), "an ordinary beat");
        assert!(!slept(Duration::from_secs(2), Duration::from_millis(100)), "a beat that was late, not asleep");
        assert!(slept(Duration::from_secs(600), Duration::from_millis(100)), "ten minutes of the wall clock and no time of the other");
        assert!(!slept(Duration::from_secs(600), Duration::from_secs(600)), "a long wait that was lived through");
    }

    #[test]
    fn the_explanation_is_asked_for_until_it_was_read_and_then_never() {
        let folder = std::env::temp_dir().join(format!("cursio-intro-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(!intro_seen_in(&folder));
        mark_intro_seen_in(&folder);
        assert!(intro_seen_in(&folder));
        let _ = std::fs::remove_dir_all(&folder);
    }

    fn snapshot(phase: Phase) -> Snapshot {
        Snapshot {
            call: Call(1),
            binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
            phase,
            mode: Mode::PushToTalk,
            armed: false,
            muted: false,
            listening: false,
            words: String::new(),
            saying: None,
            grace_left: None,
            levels: Vec::new(),
            notice: None::<Notice>,
            kept: None,
            ask_waits: false,
            reply_held: false,
        }
    }

    #[test]
    fn a_session_that_is_begun_again_is_another_generation_and_the_same_one_is_the_same() {
        assert_eq!(generation_of(0, Some("abc")), generation_of(0, Some("abc")));
        assert_ne!(generation_of(0, Some("abc")), generation_of(0, Some("abd")), "another session of the agent");
        assert_ne!(generation_of(0, Some("abc")), generation_of(1, Some("abc")), "the same session after the program ended and began again");
        assert_ne!(generation_of(0, None), generation_of(0, Some("abc")));
    }

    #[test]
    fn an_account_is_told_by_the_name_of_its_folder_and_nothing_inside_it() {
        assert_eq!(account_of(Some(std::path::Path::new("/home/p/.config/cursio/accounts/claude/work"))), "work");
        assert_eq!(account_of(None), "");
    }

    #[test]
    fn nothing_begins_where_voice_is_off_or_the_microphone_is_taken() {
        assert_eq!(may_begin(true, false), Ok(()));
        assert_eq!(may_begin(false, false), Err(Unavailable::Off));
        assert_eq!(may_begin(true, true), Err(Unavailable::Taken));
    }

    #[test]
    fn the_main_button_follows_the_stage_of_a_push_to_talk_conversation() {
        assert_eq!(main_of(&snapshot(Phase::Idle)), Main::HoldToTalk);
        assert_eq!(main_of(&snapshot(Phase::Listening)), Main::HoldToTalk);
        assert_eq!(main_of(&snapshot(Phase::Finalizing)), Main::Wait);
        assert_eq!(main_of(&snapshot(Phase::Sending)), Main::Wait);
        assert_eq!(main_of(&snapshot(Phase::Waiting)), Main::Wait);
        assert_eq!(main_of(&snapshot(Phase::Speaking)), Main::StopSpeaking);
        assert_eq!(main_of(&snapshot(Phase::Paused(Pause::Person))), Main::Resume);
        assert_eq!(main_of(&snapshot(Phase::Paused(Pause::Uncertain))), Main::Wait, "the words are decided on, not the pause");
        assert_eq!(main_of(&snapshot(Phase::Ended(End::Person))), Main::Close);
    }

    #[test]
    fn the_main_button_of_a_hands_free_conversation_listens_stops_or_drops_the_phrase() {
        let mut idle = snapshot(Phase::Idle);
        idle.mode = Mode::HandsFree;
        assert_eq!(main_of(&idle), Main::Listen);
        idle.armed = true;
        assert_eq!(main_of(&idle), Main::StopListening);
        let mut listening = snapshot(Phase::Listening);
        listening.mode = Mode::HandsFree;
        assert_eq!(main_of(&listening), Main::StopListening);
        let mut pending = snapshot(Phase::Pending);
        pending.mode = Mode::HandsFree;
        assert_eq!(main_of(&pending), Main::CancelPhrase);
    }

    #[test]
    fn stopping_the_task_is_offered_only_while_the_agent_has_a_message_of_the_conversation() {
        assert!(can_stop_task(&snapshot(Phase::Waiting)));
        assert!(can_stop_task(&snapshot(Phase::Sending)));
        assert!(!can_stop_task(&snapshot(Phase::Speaking)), "stopping the voice and stopping the task are two things");
        assert!(!can_stop_task(&snapshot(Phase::Idle)));
    }

    #[test]
    fn the_panel_stays_inside_the_window_whatever_its_size() {
        let panel = Size { w: 320.0, h: 180.0 };
        for window in [Size { w: 1400.0, h: 900.0 }, Size { w: 500.0, h: 400.0 }, Size { w: 200.0, h: 100.0 }] {
            for place in [Place { x: 0.0, y: 0.0 }, Place::FIRST, Place { x: 1.0, y: 1.0 }, Place { x: 7.0, y: -3.0 }] {
                let (x, y) = place.corner(window, panel);
                assert!(x >= EDGE - 0.001 && y >= EDGE - 0.001, "{place:?} in {window:?}");
                if window.w >= panel.w + 2.0 * EDGE {
                    assert!(x + panel.w <= window.w - EDGE + 0.001, "{place:?} in {window:?}");
                }
                if window.h >= panel.h + 2.0 * EDGE {
                    assert!(y + panel.h <= window.h - EDGE + 0.001, "{place:?} in {window:?}");
                }
            }
        }
    }

    #[test]
    fn a_panel_that_was_carried_comes_to_rest_where_the_pointer_left_it_or_at_the_edge() {
        let (window, panel) = (Size { w: 1000.0, h: 800.0 }, Size { w: 320.0, h: 180.0 });
        let start = Place { x: 0.5, y: 0.5 };
        let (x0, y0) = start.corner(window, panel);
        let moved = start.carried(40.0, -30.0, window, panel);
        let (x1, y1) = moved.corner(window, panel);
        assert!((x1 - (x0 + 40.0)).abs() < 0.01 && (y1 - (y0 - 30.0)).abs() < 0.01);
        let far = start.carried(5000.0, 5000.0, window, panel);
        assert_eq!(far, Place { x: 1.0, y: 1.0 }, "carried past the edge, it stops at the edge");
    }

    #[test]
    fn a_place_is_kept_when_the_window_is_made_smaller_and_the_panel_is_still_reachable() {
        let panel = Size { w: 320.0, h: 180.0 };
        let place = Place { x: 0.9, y: 0.9 };
        let small = Size { w: 400.0, h: 300.0 };
        let (x, y) = place.corner(small, panel);
        assert!(x + panel.w <= small.w && y + panel.h <= small.h, "it did not stay where the big window had it");
    }

    #[test]
    fn a_target_tells_the_conversation_what_it_is_tied_to() {
        let binding = Binding { thread: 4, host: String::new(), agent: Agent::Claude, account: "work".into(), generation: 9 };
        let target = Target { pane: 4, binding: binding.clone(), agent: "Claude Code".into(), thread: "Search".into(), computer: String::new(), facts: Facts::open() };
        assert_eq!(target.look().binding, Some(binding));
    }
}
