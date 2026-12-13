//! Item 5, the slices at the end of the card: each one is the empty or the quiet value until a saved page or a looked-at turn says something
//! else, and the ones that are not empty say what they stand on.

use super::hermes;
use crate::vendors::launch_folder::LaunchFolder;
use crate::vendors::mode_look::ModeKind;
use crate::vendors::session_facts::{ForkOnScreen, InAThread};
use crate::vendors::session_picks::{Record, SessionPicks};
use crate::vendors::terminal_picks::TerminalPicks;
use crate::vendors::wake::Wake;
use crate::vendors::{NO_QUIRKS, ToolsDoor, VendorAcpQuirks};

#[test]
fn its_quirks_are_the_default_ones_but_for_the_numbered_fence_of_a_read_and_the_refusal_of_a_start_with_no_provider() {
    // Mended to the new fact (b4737): this said that the card had `NO_QUIRKS`, because the numbered fence of a file it read (`1|one`) was a dialect that no method of the trait could word. `read_result_without_numbers`
    // words it (`read_numbers.rs` of this folder; `doctor::cards_tests` names it), and the card says nothing else, so the other words are the default ones. Mended again: `start_means_setup` is the second word
    // (`sign_in.rs` of this folder says when it is true), and what it is given that is no such refusal is the default `false`.
    let quirks = hermes().acp_quirks;
    assert!(!std::ptr::addr_eq(quirks, &NO_QUIRKS as &dyn VendorAcpQuirks), "the card has a quirk of its own now");
    assert!(quirks.read_result_without_numbers("Read a.txt - 1 total line\n```\n1|one\n```").is_some());
    assert!(!quirks.start_means_setup(-32603, None, &[("hermes-setup", true)]));
    assert!(!quirks.stop_leaves_commands() && quirks.hidden_commands().is_empty() && quirks.kindless_title_words().is_empty());
    assert!(!quirks.is_replay_preamble("<session_context>\n</session_context>") && !quirks.is_replay_tool_answer("[Function Response: read_file]"));
}

#[test]
fn what_its_start_line_can_change_is_one_word_and_the_other_slices_of_the_card_are_still_the_quiet_value() {
    let spec = hermes();
    // Mended to the new fact (the real look of 2026-11-21, item 5): this said that its `power` is `NO_POWER` and that no word is named; its `--help` says what `--yolo` does, so the card names that one
    // word and nothing else (`power.rs` of this folder holds what it means), and its permission choice is still an option of the session whose modes name no level.
    assert_eq!(spec.power.words.len(), 1, "one word is named: `--yolo`");
    assert!(spec.power.mode_power.is_empty() && spec.power.bare.is_none(), "the descriptions of its modes speak of edits only, so no level of a mode is written");
    // Mended to the new fact (the record of a real session, 2026-12-04): the pin said `NO_PICKS`; its `state.db` says the model of a session, and a pick of its approvals or its level leaves no trace there, so the card reads
    // the model and nothing else (`session_picks_newer`), and has no flag that starts its screen in the mode.
    assert_eq!(spec.session_picks, SessionPicks { record: Some(Record::HermesStore), mode: None });
    assert_eq!(spec.terminal_picks, TerminalPicks::NONE, "the id that a Thread shows (`custom:glm-5.3-flash`) is not the model that the screen's own line reads");
    // Its `--help` has `-m/--model MODEL` and says that it applies to `-z/--oneshot` and `--tui`; a pane of it runs plain `hermes`, so no flag is named (`seen.rs` runs the refusal).
    assert_eq!(spec.terminal_model_flag, None);
    assert!(spec.forced_effort.is_none(), "no saved page names a setting that forces a level");
    // Mended to the new fact (its real screens of 2026-12-04, `draft_frame_newer_tests`): the card has a frame now, read with the cursor only (`ghost`), for the box shows an example sentence that is not the
    // same at each start.
    assert!(spec.rpc_ui.is_none() && !spec.refuses_programs);
    assert!(spec.draft_frame.is_some_and(|frame| frame.ghost));
    // Mended to the new fact (2026-12-04): this also said that `screen_only` is empty. Its table of what the gateway has names 28 commands of its screen that it refuses, and the card lists 27 of them (`/stop` goes to the gateway, which runs it), so the cell
    // is no quiet value any more: `chat_offer::droid_hermes_screen_tests` walks the list, and `unknown.rs` says what is still unknown of it.
    assert!(spec.air.is_empty());
    assert_eq!(spec.launch_folder, LaunchFolder::STAYS, "`session/new` takes the folder and the file it read was found in it");
}

#[test]
fn its_sessions_are_not_read_and_its_wake_is_load_because_a_recorded_go_back_shows_a_session_come_back() {
    let spec = hermes();
    assert!(spec.sessions.is_none(), "its sessions are rows of `state.db` and no reader of that file is built");
    // Mended to the new fact (the door of Hermes Agent): the id of a Thread's session is the id that its screen is told to go back to, by the `--resume SESSION` of its own `--help`.
    // `acpSessionId`, `currentHermesSessionId` and `rootHermesSessionId` of `session/new` are one `local-<64 hex>`. The pin said that the words were not written.
    assert_eq!(spec.session.resume_words, &["hermes", "--resume"][..]);
    // Mended to the new fact (a real Hermes Agent 0.23.2, 2026-11-25: its protocol forked a session that a protocol run began and one that its own screen began): `fork` is `Acp`; the pin said `No`. No flag of its SCREEN
    // forks a session, which is what `Acp` says (a Thread forks it over `session/fork`), and `in_a_thread` and `wire` are as they were.
    assert_eq!((spec.session.fork, spec.session.in_a_thread, spec.session.wire), (ForkOnScreen::Acp, InAThread::Never, "hermes"), "it forks a session over its protocol (no flag of its screen does), and its sessions are never read in a Thread's own folder");
    // Mended to the NEW fact (its skills in the `/` menu of its Thread): its skills are its own there, so the card names whose folders they are. The pin said that it named none.
    assert!(spec.session.format.is_none() && spec.session.native_source == Some(crate::library::NativeSource::Hermes));
    assert!(spec.side.is_none(), "it can fork a session, and none of its modes is known to only read");
    // Mended to the new fact (a real Hermes Agent 1.0.0, 2026-12-11, `traces/hermes/hermes_resume.jsonl`, read by `wake_traces_tests`): a second process went back to the session of an earlier one by `session/load`, the replayed
    // rows came before its answer and the next answer held the word that only the first turn had been given, so the card says `Load`; the pin said `Never` and that it comes back with nothing.
    assert!(matches!(spec.wake, Wake::Load), "{:?}", spec.wake);
    assert!(spec.wake.comes_back());
}

#[test]
fn it_runs_nothing_through_the_clients_terminal_and_takes_tool_servers_at_an_address_that_its_handshake_does_not_name() {
    let spec = hermes();
    assert!(!spec.client_terminal, "unknown: whether it runs its commands through the client's terminal has not been looked at");
    // Mended to the new fact (its question tool): the pin said `Stdio` and `!lacks_question_tool`. Its `initialize` still says no `mcpCapabilities`, but a real `session/new` that named a server at an address was
    // taken all the same, so the card says `Http` and that it takes an address unsaid (`takes_an_address_unsaid`); it has no question tool of its own (a real run found none among its 24), so Cursio's is given.
    assert_eq!(spec.tools_door, ToolsDoor::Http, "a real `session/new` with a server at an address was taken, though its `initialize` says no `mcpCapabilities`");
    assert!(spec.lacks_question_tool, "it searched its tools twice for a question tool and found none");
    assert!(spec.acp_quirks.takes_an_address_unsaid(), "the address is what its card says where its handshake does not");
    assert!(!spec.refuses_programs, "the person's own servers go beside the address as programs, as they went before");
}

#[test]
fn it_has_an_effort_look_of_its_own_with_no_word_and_a_plain_knob() {
    use crate::vendors::effort_look::{DEFAULT_EFFORT_LOOK, Handle, Ramp, Show};
    let look = hermes().effort_look;
    assert_ne!(look, DEFAULT_EFFORT_LOOK, "every card has a look of its own");
    assert_eq!(look.word, None, "no effort level of Hermes has been seen, so no word of its own names a stop");
    assert!(!look.rainbow);
    // MENDED to the new fact (b2795): Hermes Agent plays the courier, a show that no other card plays, and no longer the calm comet that dsh and Devin play; its ramp and its handle are as they were.
    assert_eq!((look.show, look.ramp, look.handle), (Show::Courier, Ramp::Strokes, Handle::Disc));
}

#[test]
fn its_modes_wear_the_kinds_that_the_agents_own_words_for_them_say_and_dont_ask_is_not_an_open_lock() {
    let look = hermes().mode_look;
    // `default` is "Ask before edits.", `accept_edits` is "Auto-allow workspace and temp-dir edits; still asks for sensitive paths." and `dont_ask` is "Auto-allow file edits for this session except
    // sensitive paths." (all SEEN in `session/new`): the last speaks of edits only, so it is a pencil like the one before it and never the open lock that its name might suggest.
    // Mended to the new fact, over the two lines of `default` and `ask`: they said `AsksFirst`, the lock, which says that the agent asks before it runs a command too, and a real run of 0.23.2 in
    // `default` ran a shell command that deletes a folder with no ask (`mode_kinds.rs`), so the kind is the one that claims nothing.
    assert_eq!(look.mode_kind("default"), Some(ModeKind::Other));
    assert_eq!(look.mode_kind("accept_edits"), Some(ModeKind::EditsOnly));
    assert_eq!(look.mode_kind("dont_ask"), Some(ModeKind::EditsOnly));
    // The option that says the same (`edit_approval_policy`: `ask` is "Default", `workspace_session` is "Accept Edits", `session` is "Don't Ask") wears the same kinds.
    assert_eq!(look.other_kind("edit_approval_policy", "ask"), Some(ModeKind::Other));
    assert_eq!(look.other_kind("edit_approval_policy", "workspace_session"), Some(ModeKind::EditsOnly));
    assert_eq!(look.other_kind("edit_approval_policy", "session"), Some(ModeKind::EditsOnly));
    // A word that no mode of it has gets no kind, and no mode of it is a plan or an open lock: none of the three says so.
    assert_eq!(look.mode_kind("yolo"), None);
    assert_eq!(look.other_kind("edit_approval_policy", "yolo"), None);
    assert!(look.modes.iter().all(|(_, kind)| !matches!(kind, ModeKind::FullAccess | ModeKind::Plan | ModeKind::ReadOnly)));
}
