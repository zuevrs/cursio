//! What ONE real run of `agy` 1.5.11 (2026-11-21, with a model that needed no sign-in, so no account, key or keyring of anyone's) said of its first screens, its flags, its session
//! words, its modes and models and the wording of its tool results, and what the card claims of each. A test below names a fact as SEEN where the run showed it, and where the run did not show it the
//! card says it is owed and the test pins that it says so, so that the missing line is added with the run that shows it and not from memory. A second run, of the same program after it had
//! replaced itself with 1.5.14, was beside a Cursio window (a Thread, its own screen, the way back): the tests that name it say `in a window`.

use super::first_hour::FirstScreen;
use super::session_facts::{ForkOnScreen, InAThread};
use super::*;
use crate::sessions::Product;

/// The text of the card, with the comment marks and the breaks of its lines taken out: a phrase that the card says across two lines is one phrase here.
fn prose() -> String {
    crate::testkit::tree::read("core/src/vendors/antigravity.rs")
        .lines()
        .map(|line| line.trim_start().trim_start_matches("//!").trim_start_matches("///").trim_start_matches("//").trim())
        .collect::<Vec<_>>()
        .join(" ")
}

fn card() -> &'static VendorSpec {
    VendorId::Antigravity.spec()
}

/// What the real `--help` of 1.5.11 listed as flags (and the two short ones that sit with them), as they were read off the run.
const HELP_FLAGS: [&str; 17] = [
    "--model",
    "--mode",
    "--effort",
    "-c",
    "--continue",
    "--conversation",
    "-p",
    "--print",
    "-i",
    "--prompt-interactive",
    "--dangerously-skip-permissions",
    "--sandbox",
    "--settings",
    "--add-dir",
    "--project",
    "--output-format",
    "--input-format",
];

#[test]
fn the_first_screens_that_were_seen_are_told_by_the_card_one_by_one() {
    let said = prose();
    for seen in [
        "a theme choice",
        "a Terms toggle (left off)",
        "a question whether to trust the folder",
        "`trustedWorkspaces`",
        "`Antigravity CLI 1.5.11`",
        "`Gemini API key`",
        "`Gemini 3.1 Pro (Low)`",
        "a `>` prompt",
        "`? for shortcuts`",
    ] {
        assert!(said.contains(seen), "the card does not tell of the screen that was seen: {seen}");
    }
    // The run answered no question for a person (the Terms stayed off), so the card claims nothing of what a signed-in screen shows beyond the title, the model line and the prompt.
    assert!(said.contains("SEEN on 1.5.11"), "it says that these were seen and on which version");
    // In a window (1.5.14): the screen with no `modelProvider` in its settings is the sign-in menu, and the first switch to its screen from a Thread is the trust question, which the head of the
    // pane showed as `Needs approval`. The card tells both, and says that neither is answered for the person.
    assert!(said.contains("SEEN again in a window (1.5.14)"), "it says where the two screens were seen");
    for seen in [
        "`Welcome to the Antigravity CLI. You are currently not signed in.`",
        "`Select login method:`",
        "`1. Google OAuth`, `2. Use a Google Cloud project`",
        "`Do you trust the contents of this project?`",
        "`> Yes, I trust this folder`, `No, exit`",
        "`Needs approval`",
    ] {
        assert!(said.contains(seen), "the card does not tell of the screen that the window showed: {seen}");
    }
    assert!(said.contains("nothing here answers"), "the sign-in is the person's account");
    assert!(said.contains("no setup can answer it for the person"), "and so is the trust of a folder");
}

#[test]
fn what_setting_it_up_gives_is_said_and_the_card_no_longer_says_that_there_is_nothing_to_set_up() {
    let spec = card();
    // Mended to the new fact: the card told Cursio that Antigravity says how it is by itself and had no hooks of Cursio's to put in. The hooks were SEEN (`antigravity_hooks_tests`), so there is a
    // pill and a button, and the sentence of the first screen says what they give.
    assert!(spec.hooks.is_some());
    assert!(!spec.first_screen.tells_by_itself, "it has hooks to set up, so it is not one that tells Cursio by itself");
    assert!(!crate::agents_health::tells_itself(spec), "and the pane's pill is the one of every agent that has hooks");
    assert!(!spec.first_screen.needs_its_program, "its folder is its own, in the root that no other program writes");
    assert!(!spec.first_screen.tells_when_it_asks, "none of the six events that were seen says that it asks the person: a pane reads that off its screen");
    assert_eq!(spec.first_screen.gives, "Shows when it works and when it is done. When it asks you, Cursio reads that off its screen; as a Thread it asks exactly");
    assert!(!spec.first_screen.gives.starts_with("Nothing to set up"), "{}", spec.first_screen.gives);
    assert_ne!(spec.first_screen.gives, FirstScreen::STANDARD.gives, "the sentence is its own: the standard one says that it waits for you and asks, which its hooks do not");
    // The sign-in is nothing that Cursio can read: its tokens are in the system keyring, which is never opened here.
    assert_eq!(spec.first_screen.signed_in, super::first_hour::SignedIn::NOTHING);
}

#[test]
fn the_flags_that_the_card_names_for_its_screen_are_ones_that_the_real_help_lists() {
    let spec = card();
    assert_eq!(spec.terminal_model_flag, Some("--model"), "`--model` is listed by the real `--help` of 1.5.11");
    assert_eq!(spec.initial_prompt_flag, Some("-i "), "`-i, --prompt-interactive` runs an initial prompt and keeps the session open; `-p, --print` is the headless one");
    for flag in [spec.terminal_model_flag.unwrap(), spec.initial_prompt_flag.unwrap().trim()] {
        assert!(HELP_FLAGS.contains(&flag), "{flag} is not in the help that was seen");
    }
    // Every flag of the start words of its power table and of its `bare` start is one the help lists (the same lint is in `antigravity_slices_tests`, where the levels are).
    for word in spec.power.words {
        for flag in word.flags {
            assert!(HELP_FLAGS.contains(flag), "{flag}: not in the real help");
        }
    }
    for flag in spec.power.bare.expect("a start that names no mode has a reading").mode_flags {
        assert!(HELP_FLAGS.contains(flag), "{flag}: not in the real help");
    }
    // Only the model is carried to the screen: its `--mode` and `--effort` are listed, and no word of the card turns a Thread's choice of either into a flag.
    assert_eq!(spec.terminal_picks, super::terminal_picks::TerminalPicks::NONE);
    assert!(spec.forced_effort.is_none());
    let said = prose();
    assert!(said.contains("only the model is carried to the screen"), "the card says so beside the flag");
}

#[test]
fn a_session_goes_back_by_its_conversation_id_and_no_words_fork_one_on_its_screen() {
    let spec = card();
    assert_eq!(spec.session.resume_words, ["agy", "--conversation"], "`--conversation ID` is listed by the real help, and `-c` goes to the last one");
    assert!(HELP_FLAGS.contains(&spec.session.resume_words[1]) && HELP_FLAGS.contains(&"-c") && HELP_FLAGS.contains(&"--continue"));
    // An id of the shape that `session/list` gave (`a299620b-...`, a UUID: made up here from that shape, no real one is kept).
    let id = "a299620b-1111-4222-8333-444455556666";
    assert_eq!(Product::Antigravity.resume(id).as_deref(), Some("agy --conversation a299620b-1111-4222-8333-444455556666"));
    assert_eq!(Product::Antigravity.resume("--dangerously-skip-permissions"), None, "what begins with a dash is an option and never an id");
    // A start line that goes back to a session by the flag does not keep the old one when it is made again for another id.
    let kept = Product::Antigravity.preserve_native_args(&["agy", "--conversation", "an-old-one", "--model", "gemini-4-carbon-high"]);
    assert_eq!(kept, ["--model", "gemini-4-carbon-high"], "{kept:?}");
    assert_eq!(spec.session.fork, ForkOnScreen::No, "no page names words that fork a conversation on its screen, and its `initialize` lists no `fork`");
    assert_eq!(spec.session.in_a_thread, InAThread::Never);
    assert_eq!(spec.session.wire, "antigravity");
}

#[test]
fn it_says_that_the_id_of_a_thread_is_the_id_of_a_conversation_by_the_signs_of_the_first_run_and_on_a_screen_in_a_window() {
    let said = prose();
    // SEEN: `session/list` answered for six sessions, each with `sessionId`, `cwd`, `title` and `updatedAt`, and a listed id is the `conversationId` of the hook payload of the run that made it and the
    // name of its `conversations/<id>.db`. Mended to the new fact (the run beside a window): the one thing that the first run did not show, an `agy --conversation` on a SCREEN with
    // the id of a Thread, was seen, and it showed the same turn; the card used to say that it was owed. The words below are the card's, and they are the claim.
    for seen in [
        "`session/list` answered for six sessions",
        "`sessionId`, `cwd`, `title` and `updatedAt`",
        "is the `conversationId` of the hook payload of the run that made it",
        "the name of its `conversations/<id>.db`",
        "The id that a Thread's `session/new` gives IS the id that `--conversation` takes",
        "SEEN on a screen, in a window (1.5.14, 2026-11-21)",
        "the line typed into the pane was `agy --conversation <the id of the Thread's own session>`",
        "the screen showed the SAME turn",
        "the way back to the Thread showed the same two lines with nothing added to the person's bubble",
    ] {
        assert!(said.contains(seen), "the card does not say: {seen}");
    }
    assert!(!said.contains("NOT seen: an `agy --conversation <id>` run on a SCREEN"), "that run was seen, so the card no longer says that it is not");
    assert!(!said.contains("that is owed to one run of the real program"), "and no longer says that it is owed");
    // Where the answers of `session/list` are kept for the Sessions panel is the card's `asked_sessions`, and nothing reads the `.db`.
    assert!(card().asked_sessions.is_some() && card().sessions.is_none() && !card().keeps_local_session_files);
}

#[test]
fn its_modes_and_models_that_the_session_listed_are_in_the_card_and_the_one_that_it_did_not_is_said_to_be_the_flags() {
    let said = prose();
    // The three modes that `session/new` listed, and the fourth that only `--mode` takes.
    let listed = ["default", "accept-edits", "plan"];
    for id in listed {
        assert!(card().mode_look.modes.iter().any(|(mode, _)| *mode == id), "{id} has a look");
        assert!(super::power::mode_row(card(), id).is_some_and(|row| row.why.starts_with("SEEN in the `session/new` of 1.5.11 (2026-11-21)")), "{id}");
    }
    assert!(said.contains("`auto` is not among them (its `--mode` flag takes it, and the ACP list did not name it)"), "the card says where `auto` is from");
    // The models that the list named: the effort is in the tail of an id, and a `thought_level` option stood at `low`.
    for seen in ["`gemini-4-carbon-high|medium|low`", "`gemini-4-hydrogen-high|xhigh`", "`thought_level`"] {
        assert!(said.contains(seen), "the card does not name what the session listed: {seen}");
    }
    assert!(said.contains("which model takes which is not a table here"), "and says that no table of it is kept");
    // The look of its effort is the default one: no page and no run named words for its stops.
    assert_eq!(card().effort_look, super::effort_look::DEFAULT_EFFORT_LOOK);
    // The first permission ask of the run came from an `execute` tool, and the card says that it does not claim what the terminal does with it.
    assert!(said.contains("its first permission ask came from an `execute` tool"), "{said}");
    assert!(!card().client_terminal, "what `agy acp` does with `terminal/*` was not seen");
}

// Mended to the new fact (b5380): the card names ONE quirk now, the words of a call of a tool of Cursio's own server (`reword_call`, from a real call of `pane_list` on 1.5.14), so the test no longer says
// that the card names none; the turn of 1.5.11 that it describes is the one that needed none, and its words are still the card's.
#[test]
fn the_card_names_one_quirk_for_a_tool_of_a_server_and_says_what_the_recorded_turn_was() {
    use super::{NO_QUIRKS, VendorAcpQuirks};
    let spec = card();
    assert!(!std::ptr::addr_eq(spec.acp_quirks, &NO_QUIRKS as &dyn VendorAcpQuirks), "the card says the words of a call of Cursio's own tool");
    // What the recorded turn of 1.5.11 was, as the card tells it: a `read` came as a `tool_call` of kind `read` titled `File notes.txt`, then an `execute` tool asked for a permission, and the
    // answer came as 93 `agent_message_chunk`.
    let said = prose();
    for turn in [
        "a `read` came as a `tool_call` of kind `read` titled `File notes.txt`",
        "then an `execute` tool asked for a permission",
        "the answer came as 93 `agent_message_chunk`",
    ] {
        assert!(said.contains(turn), "the card does not tell of the turn: {turn}");
    }
    // The questions that the engine puts to a card for the words of such a turn all get the default answer: a call that has a kind needs no word taken from its title, no command is hidden from
    // the menu, no start is held ahead and a Stop leaves no note for a command that went on.
    assert!(spec.acp_quirks.kindless_title_words().is_empty(), "the read had a kind, so no title is read for one");
    assert!(spec.acp_quirks.hidden_commands().is_empty());
    assert!(spec.acp_quirks.warm_initialize().is_none() && !spec.acp_quirks.stop_leaves_commands());
    assert!(spec.acp_quirks.try_slash_command("/help").is_none());
    assert!(!spec.acp_quirks.is_spelling_of_another("Same route as gemini-4-carbon-high"));
    // The shape of the two frames of that turn, as the run showed them: the title and the kind of the read, and the id of the `execute` tool that asked.
    let read = serde_json::json!({"sessionUpdate": "tool_call", "title": "File notes.txt", "kind": "read"});
    assert_eq!((read["kind"].as_str(), read["title"].as_str()), (Some("read"), Some("File notes.txt")));
}

#[test]
fn the_start_time_stays_the_default_because_one_run_on_one_route_is_no_table_and_the_card_says_what_it_saw() {
    let spec = card();
    assert_eq!(spec.typical_start_secs, super::DEFAULT_TYPICAL_START_SECS, "a test pins the default for every card, and one run does not move it");
    let said = prose();
    for seen in ["answered `initialize` in 0.1 s", "`session/new` in 0.0 s", "(`PONG`) came after 5.9 s", "a turn that read a file after 30 s", "a Thread of it was ready 1.2 s after it was opened"] {
        assert!(said.contains(seen), "the card does not keep what the run timed: {seen}");
    }
    assert!(spec.first_session_within_secs.is_none());
}

/// Mended to the new fact (the real look of 2026-11-21): the update feed was owed, and it was seen. The newest version is told by one JSON file for each kind of computer, and the program's own `--help`
/// lists `update`, so the card has both the file and the line, and the header says so.
#[test]
fn the_newest_version_of_agy_is_told_by_the_file_of_its_kind_of_computer_and_its_line_is_the_one_of_its_help() {
    let spec = card();
    assert_eq!(
        spec.update_feed,
        super::update_feed::Feed::Manifest("https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests/{platform}.json")
    );
    assert_eq!(spec.update_line, Some("agy update"));
    assert!(prose().contains("told by one JSON file for each kind of computer"), "the header does not say where its newest version is told");
}

#[test]
fn what_is_owed_to_one_more_real_run_is_listed_in_the_header_and_left_off_in_the_card() {
    let said = prose();
    for owed in [
        "`agy plugin install` and where a plugin is kept",
        // Mended to the new fact (its subagents, 2026-12-06): the subagents left the list of what is owed, for the card reads `.agents/agents` of a project (a page's word, in the study of the agents' folders); it said
        // "the commands and the subagents of the Customize view".
        "the commands of the Customize view",
        "which route its sign-in takes and whether that sign-in writes `modelProvider` into its settings",
    ] {
        assert!(said.contains(owed), "the header does not say that this is owed: {owed}");
    }
    // Mended to the new fact (a real go-back of 2026-12-09): a Thread that comes back after it was let go of while quiet was owed, and was seen, so it is off the list of what is owed.
    assert!(!said.contains("a Thread that comes back after it was let go of while quiet (`wake`)"));
    // Mended to the new fact (two real runs of 1.5.14 and 1.5.17, 2026-11-26): the stdin of a hook of a screen run and a turn that calls one of Cursio's own tools through `--tools` were owed, and
    // were seen, so they are off the list of what is owed and the header says what each run showed.
    assert!(!said.contains("the stdin of a hook of a screen run") && !said.contains("a turn that calls one of Cursio's own tools through `--tools`"));
    assert!(said.contains("The hooks of a SCREEN run (1.5.14 and 1.5.17, 2026-11-26): they fired inside the process tree of `agy` itself"), "the header says what the hooks of a screen did");
    assert!(said.contains("A server given in `session/new` (the same two versions, over `agy acp`): a stdio entry was TAKEN"), "and that a stdio entry of `session/new` was taken");
    // Mended to the new fact (the window run): an `agy --conversation` run on a screen was owed, and was seen, so it is not on the list of what is owed.
    assert!(!said.contains("an `agy --conversation` run on a screen with the id of a Thread"));
    // Mended to the new fact (the real look of 2026-11-21): an update feed was owed, and its place and its line were seen, so it is not on the list of what is owed either.
    assert!(!said.contains("an update feed (it replaces itself"));
    // Each of them is a cell that stays empty or off, and not a guess.
    let spec = card();
    // Mended to the new fact (A1061b item 2, 2026-11-22: `agy mcp add cursio -- PROGRAM mcp`, `agy mcp list` and `agy mcp remove cursio` were run against a real 1.5.14 in a private home, and the entry
    // that `add` wrote was listed as `enabled`): Cursio's tools are put on its list by its own command, so the question of an entry of fewer keys is gone from the header and the card is on.
    assert!(spec.mcp_install && spec.mcp_cli_setup.is_some(), "Cursio's tools are put on its list by the command that was run");
    // Mended to the new fact (a real go-back of 2026-12-09, `traces/antigravity/antigravity_resume.jsonl`, read by `wake_traces_tests`): `session/load` of an earlier process's session told the old answer again and the next
    // answer held the word only the first turn had, so a Thread of it is let go of while quiet like the others'. The pin said that a Thread that came back from its own screen was not that and that no recording was kept.
    assert!(matches!(spec.wake, super::wake::Wake::Load), "{:?}", spec.wake);
    assert!(matches!(spec.customize.commands, super::customize::Cell::Unknown));
    // Mended to the new fact (its subagents, 2026-12-06): the cell READS the project's `.agents/agents` (`antigravity_files_tests`), from the page of its guide and not from a run; the pin said `Unknown`. The header
    // does not list them as owed any more, and says what the cell reads.
    assert!(matches!(spec.customize.subagents, super::customize::Cell::Has(_)));
    assert!(!said.contains("the commands and the subagents of the Customize view"), "the subagents are read, so they are not owed");
    assert!(matches!(spec.customize.plugins, super::customize::Cell::Unknown));
    assert!(spec.extension.is_none());
}

/// Mended to the new fact (two real runs of 1.5.14 and 1.5.17, 2026-11-26): the hooks were seen with `agy acp` ONLY, and the stdin of a hook of a run in a pane was owed. It was seen, with the same
/// words, so the header says that the hooks were seen with `agy acp` first and in a run in a pane after it.
#[test]
fn the_header_says_which_facts_were_seen_and_which_come_from_its_pages_and_that_a_run_in_a_pane_was_seen_with_hooks_after_the_acp_one() {
    let said = prose();
    assert!(said.contains("SEEN: read off a real `agy` 1.5.11 on 2026-11-21"), "the header says what was seen, and when");
    assert!(said.contains("no account, key or keyring of anyone's was used"), "and that no sign-in was used");
    assert!(said.contains("was then run beside a Cursio window: a Thread of it, its own screen, and the way back"), "and that a window run came after it");
    assert!(said.contains("`1.5.14` once the program had replaced itself"), "and that the version moved under it");
    assert!(said.contains("PAGES: read in its own pages (CLI commands, Headless mode) on 2026-11-18"), "and what is only from its pages");
    assert!(said.contains("They were seen with `agy acp` first, and the stdin of a hook of a run in a pane (the screen) was seen after it: the same words"), "{said}");
    assert!(said.contains("INHERITED `CURSIO_PANE` and `CURSIO_SOCK` (set in 12 of 12 events)"), "{said}");
    assert!(said.contains("A fact that neither says is left out and said so beside its line, never guessed"));
}
