//! Item 5, the slices at the end of the card: each one is the empty or the quiet value until a saved page or a looked-at turn says something
//! else, and the ones that are not empty say what they stand on.

use super::hermes;
use crate::vendors::launch_folder::LaunchFolder;
use crate::vendors::mode_look::ModeKind;
use crate::vendors::power::NO_POWER;
use crate::vendors::session_facts::{ForkOnScreen, InAThread};
use crate::vendors::session_picks::NO_PICKS;
use crate::vendors::terminal_picks::TerminalPicks;
use crate::vendors::wake::Wake;
use crate::vendors::{NO_QUIRKS, ToolsDoor, VendorAcpQuirks};

#[test]
fn its_quirks_are_the_default_ones_until_a_recorded_turn_differs_from_what_the_protocol_words() {
    // The numbered fence of a file it read (`1|one`) is a dialect that no method of the trait can word today: the replay of that turn
    // (`traces/hermes`, `acp/tests/hermes_wire.rs`) pins what a Thread draws of it, and says that it is the raw text.
    assert!(std::ptr::addr_eq(hermes().acp_quirks, &NO_QUIRKS as &dyn VendorAcpQuirks));
}

#[test]
fn what_its_start_line_can_change_is_not_known_so_nothing_is_named_and_nothing_is_refused() {
    let spec = hermes();
    assert_eq!(spec.power, NO_POWER, "its permission choice is an option of the session (`edit_approval_policy`), and the descriptions of its modes speak of edits only, so no level is written and no word is named");
    assert_eq!(spec.session_picks, NO_PICKS);
    assert_eq!(spec.terminal_picks, TerminalPicks::NONE, "the id that a Thread shows (`custom:glm-5.3-flash`) is not the model that the screen's own line reads");
    // Its `--help` has `-m/--model MODEL` and says that it applies to `-z/--oneshot` and `--tui`; a pane of it runs plain `hermes`, so no flag is named (`seen.rs` runs the refusal).
    assert_eq!(spec.terminal_model_flag, None);
    assert!(spec.forced_effort.is_none(), "no saved page names a setting that forces a level");
    assert!(spec.rpc_ui.is_none() && spec.draft_frame.is_none() && !spec.refuses_programs);
    assert!(spec.air.is_empty() && spec.screen_only.is_empty());
    assert_eq!(spec.launch_folder, LaunchFolder::STAYS, "`session/new` takes the folder and the file it read was found in it");
}

#[test]
fn its_sessions_are_not_read_and_its_wake_is_never_because_no_recorded_handshake_shows_one_come_back() {
    let spec = hermes();
    assert!(spec.sessions.is_none(), "its sessions are rows of `state.db` and no reader of that file is built");
    // Mended to the new fact (the door of Hermes Agent): the id of a Thread's session is the id that its screen is told to go back to, by the `--resume SESSION` of its own `--help`.
    // `acpSessionId`, `currentHermesSessionId` and `rootHermesSessionId` of `session/new` are one `local-<64 hex>`. The pin said that the words were not written.
    assert_eq!(spec.session.resume_words, &["hermes", "--resume"][..]);
    assert_eq!((spec.session.fork, spec.session.in_a_thread, spec.session.wire), (ForkOnScreen::No, InAThread::Never, "hermes"), "no flag of its screen forks a session, and its sessions are never read in a Thread's own folder");
    assert!(spec.session.format.is_none() && spec.session.native_source.is_none());
    assert!(spec.side.is_none(), "it can fork a session, and none of its modes is known to only read");
    let Wake::Never(why) = spec.wake else { panic!("{:?}", spec.wake) };
    assert!(why.len() > 20 && !why.ends_with('.'), "a reason in words, as the other cards write theirs: {why:?}");
    assert!(!spec.wake.comes_back());
}

#[test]
fn it_runs_nothing_through_the_clients_terminal_and_takes_tool_servers_on_stdio() {
    let spec = hermes();
    assert!(!spec.client_terminal, "unknown: whether it runs its commands through the client's terminal has not been looked at");
    assert_eq!(spec.tools_door, ToolsDoor::Stdio, "its `initialize` says no `mcpCapabilities`");
    assert!(!spec.lacks_question_tool);
}

#[test]
fn it_has_an_effort_look_of_its_own_with_no_word_and_a_plain_knob() {
    use crate::vendors::effort_look::{DEFAULT_EFFORT_LOOK, Handle, Ramp, Show};
    let look = hermes().effort_look;
    assert_ne!(look, DEFAULT_EFFORT_LOOK, "every card has a look of its own");
    assert_eq!(look.word, None, "no effort level of Hermes has been seen, so no word of its own names a stop");
    assert!(!look.rainbow);
    assert_eq!((look.show, look.ramp, look.handle), (Show::Comet, Ramp::Strokes, Handle::Disc));
}

#[test]
fn its_modes_wear_the_kinds_that_the_agents_own_words_for_them_say_and_dont_ask_is_not_an_open_lock() {
    let look = hermes().mode_look;
    // `default` is "Ask before edits.", `accept_edits` is "Auto-allow workspace and temp-dir edits; still asks for sensitive paths." and `dont_ask` is "Auto-allow file edits for this session except
    // sensitive paths." (all SEEN in `session/new`): the last speaks of edits only, so it is a pencil like the one before it and never the open lock that its name might suggest.
    assert_eq!(look.mode_kind("default"), Some(ModeKind::AsksFirst));
    assert_eq!(look.mode_kind("accept_edits"), Some(ModeKind::EditsOnly));
    assert_eq!(look.mode_kind("dont_ask"), Some(ModeKind::EditsOnly));
    // The option that says the same (`edit_approval_policy`: `ask` is "Default", `workspace_session` is "Accept Edits", `session` is "Don't Ask") wears the same kinds.
    assert_eq!(look.other_kind("edit_approval_policy", "ask"), Some(ModeKind::AsksFirst));
    assert_eq!(look.other_kind("edit_approval_policy", "workspace_session"), Some(ModeKind::EditsOnly));
    assert_eq!(look.other_kind("edit_approval_policy", "session"), Some(ModeKind::EditsOnly));
    // A word that no mode of it has gets no kind, and no mode of it is a plan or an open lock: none of the three says so.
    assert_eq!(look.mode_kind("yolo"), None);
    assert_eq!(look.other_kind("edit_approval_policy", "yolo"), None);
    assert!(look.modes.iter().all(|(_, kind)| !matches!(kind, ModeKind::FullAccess | ModeKind::Plan | ModeKind::ReadOnly)));
}
