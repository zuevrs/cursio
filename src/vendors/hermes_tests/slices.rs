//! Item 5, the slices at the end of the card: each one is the empty or the quiet value until a saved page or a looked-at turn says something
//! else, and the ones that are not empty say what they stand on.

use super::hermes;
use crate::vendors::launch_folder::LaunchFolder;
use crate::vendors::mode_look::NO_MODE_LOOK;
use crate::vendors::power::NO_POWER;
use crate::vendors::session_facts::SessionFacts;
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
    assert_eq!(spec.power, NO_POWER, "its permission choice is an option of the session (`edit_approval_policy`), and what its `--help` says of `--yolo` is not in hand, so no word is named");
    assert_eq!(spec.mode_look, NO_MODE_LOOK, "what `dont_ask` means is not known, so every mode is a quiet dot");
    assert_eq!(spec.session_picks, NO_PICKS);
    assert_eq!(spec.terminal_picks, TerminalPicks::NONE, "the id that a Thread shows (`custom:glm-5.3-flash`) is not the model that the screen's own line reads");
    // Mended to the new fact (the real look at 0.23.2): its `--help` has `-m/--model MODEL`, which a helper started in a terminal with a model takes (`seen.rs` runs that line).
    // The pin said that no flag was known.
    assert_eq!(spec.terminal_model_flag, Some("-m"));
    assert!(spec.forced_effort.is_none(), "no saved page names a setting that forces a level");
    assert!(spec.rpc_ui.is_none() && spec.draft_frame.is_none() && !spec.refuses_programs);
    assert!(spec.air.is_empty() && spec.screen_only.is_empty());
    assert_eq!(spec.launch_folder, LaunchFolder::STAYS, "`session/new` takes the folder and the file it read was found in it");
}

#[test]
fn its_sessions_are_not_read_and_its_wake_is_never_because_no_recorded_handshake_shows_one_come_back() {
    let spec = hermes();
    assert!(spec.sessions.is_none(), "its sessions are rows of `state.db` and no reader of that file is built");
    assert_eq!(spec.session, SessionFacts::NONE, "the id of an ACP session is `local-<64 hex>`, and `hermes --resume` takes an id such as `20260225_143052_a1b2c3` or a title");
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
