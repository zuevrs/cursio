//! Gemini CLI 0.68.0 against the engine, with the lines that the real program said on 2026-11-21 (a private home, a local router for the model, no account of anybody's). These
//! are NOT recorded wires of the folder `wires/`: that run was not made under the tap, so what is typed here are the lines that its own notes kept: the whole answers to
//! `initialize`, `authenticate`, `session/new` and `session/list`, and the beginning of each line of two turns (a read tool and a shell tool), which the notes cut at 320
//! characters. A part that the cut took (the `locations` of a tool, the text in the content of the shell row, what the permission request names its tool call by, the last of its
//! options) is not typed as seen: a line says ASSUMED where one stands in its place. No agent runs here, and no hook is fired.
//!
//! What it shows of the card: its `acp_quirks` says only how the program tells a saved session again (b4736), and these wires are the proof that a turn needs no word (a row that begins
//! and ends, a word of the answer for each piece, an ask that is one card, the turn that ends); its `asked_sessions` is a list that the program cannot give, which `gemini_real_list` shows.

use super::dialect_helpers::{last_prompt, ids, ready, say, setting, state_of, thread_of, values};
use super::gemini_dialect::{ASK, hello};
use super::*;
use crate::vendors::VendorId;
use crate::wire::AgentState;

const SESSION: &str = "d01f2ce3-e2fe-4063-bd29-c5d47d829bbf";
const READ_CALL: &str = "read_file__read_file_1795255428683_0";
const SHELL_CALL: &str = "run_shell_command__run_shell_command_1795255491932_0";

/// What 0.68.0 answered to `session/new`: four modes, `plan` among them, and six models, `auto` the one in use. No `configOptions`, so no thought level and no other setting.
fn real_session(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {
        "sessionId": SESSION,
        "modes": {"availableModes": [
            {"id": "default", "name": "Default", "description": "Prompts for approval"},
            {"id": "autoEdit", "name": "Auto Edit", "description": "Auto-approves edit tools"},
            {"id": "yolo", "name": "YOLO", "description": "Auto-approves all tools"},
            {"id": "plan", "name": "Plan", "description": "Read-only mode"},
        ], "currentModeId": "default"},
        "models": {"availableModels": [
            {"modelId": "auto", "name": "Auto", "description": "Let Gemini CLI decide the best model for the task: gemini-3.1-pro-preview, gemini-3.8-flash"},
            {"modelId": "gemini-3.1-pro-preview-customtools", "name": "gemini-3.1-pro-preview"},
            {"modelId": "gemini-3-flash-preview", "name": "gemini-3-flash-preview"},
            {"modelId": "gemini-2.5-pro", "name": "gemini-2.5-pro"},
            {"modelId": "gemini-3.8-flash", "name": "gemini-3.8-flash"},
            {"modelId": "gemini-3.5-flash-lite", "name": "gemini-3.5-flash-lite"},
        ], "currentModelId": "auto"},
    }})
}

/// A Thread of Gemini as the window starts it, up on the real answers, with no turn begun and nothing yet told that a test has not looked at.
fn up_on_real_answers(options: Options) -> Talk {
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    talk.hears(real_session(2));
    talk.heard();
    talk
}

/// What the program tells of a session, under the id that `session/new` gave it.
fn tell(talk: &mut Talk, update: Value) {
    super::in_session(talk, SESSION, update);
}

/// The end of a turn as the program says it: the stop reason, the counts (all nought on the router that the run used) and the quota that it adds in `_meta`.
fn ends_as_real(talk: &mut Talk) {
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {
        "stopReason": "end_turn",
        "usage": {"inputTokens": 0, "outputTokens": 0, "totalTokens": 0},
        "_meta": {"quota": {"token_count": {"input_tokens": 0, "output_tokens": 0}, "model_usage": []}},
    }}));
}

/// The two lines of a tool row as the program wrote them in a read turn (the cut took the `locations`): the title is the path as the program shortens it.
fn read_row(kind: &str, status: &str) -> Value {
    json!({"sessionUpdate": kind, "toolCallId": READ_CALL, "status": status, "title": "../.../gemini_acp_hooks/notes.txt", "content": [], "kind": "read"})
}

/// The lines of a tool row of a shell turn: it is told `pending` first, and the cut took its `content` and `locations`.
fn shell_row(kind: &str, status: &str) -> Value {
    json!({"sessionUpdate": kind, "toolCallId": SHELL_CALL, "status": status, "title": "wc -c notes.txt", "kind": "execute"})
}

/// The permission request of the shell turn: the program's own id for it is 0, and its first two options were typed as the notes kept them. ASSUMED: the third, which is the
/// one that its source builds, and the name that the request gives its tool call.
fn real_ask() -> Value {
    let mut ask = permission_request(0, SHELL_CALL, &ASK);
    ask["params"]["sessionId"] = json!(SESSION);
    ask
}

/// What a window was told of the tool rows, one word for each: the id, what it is, and whether it went well.
fn rows_told(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::ToolBegan { id, title, kind, .. } => Some(format!("began {id} [{kind}] {title}")),
            chat::Event::ToolEnded { id, title, ok, .. } => Some(format!("ended {id} {title} ok={ok}")),
            _ => None,
        })
        .collect()
}

/// What a window was told of the answer, put together.
fn answer_told(told: &[chat::Event]) -> String {
    told.iter().filter_map(|event| match event { chat::Event::Said { text, .. } => Some(text.as_str()), _ => None }).collect()
}

#[test]
fn a_thread_of_gemini_0_68_0_is_ready_with_the_four_modes_and_the_six_models_that_it_listed_and_nothing_else() {
    let mut talk = Talk::new(thread_of(VendorId::Gemini));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    // Four ways to sign in are listed and none is gone through before the session says that one is needed: the second thing said is the session.
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk.hears(real_session(2));
    let told = talk.heard();
    assert!(ready(&told), "{told:?}");
    let items = settings_told(&told);
    assert_eq!(ids(&items), ["mode", "model"], "no `configOptions`: no thought level, and `plan` is a mode and has no setting of its own");
    let (mode, model) = (setting(&items, "mode"), setting(&items, "model"));
    assert_eq!((mode.current.as_str(), values(mode)), ("default", vec!["default", "autoEdit", "yolo", "plan"]));
    let models = vec!["auto", "gemini-3.1-pro-preview-customtools", "gemini-3-flash-preview", "gemini-2.5-pro", "gemini-3.8-flash", "gemini-3.5-flash-lite"];
    assert_eq!((model.current.as_str(), values(model)), ("auto", models));
    // The one that is called `gemini-3.1-pro-preview` is the id `gemini-3.1-pro-preview-customtools`: the menu shows the name, and what is set is the id.
    assert_eq!(model.choices[1].name, "gemini-3.1-pro-preview");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Takes { image: true })), "{told:?}");
    // Nothing of the session list: its handshake has none, so a Thread never asks for it.
    assert!(!talk.sent_methods().iter().any(|method| method == "session/list"));
}

#[test]
fn a_read_turn_of_gemini_0_68_0_is_a_row_with_no_ask_and_an_answer_in_pieces_and_no_quirk_was_needed_to_tell_it() {
    // Mended to the new fact (b4736): this said that the card had `NO_QUIRKS`. It has two quirks now, and both are how the program tells a SAVED session again (`is_replay_preamble` and
    // `is_replay_tool_answer`, which the replay tests hold); the card says no word of a turn, and this turn is what that is held against.
    // Mended to the new fact again (b5380): a third word is the card's, `reword_call`, which says a call of a tool of a server as the window reads one and a read whose title is only the name of
    // its file as `Read` and the path (b5377). Neither is of this turn: its title is the path of the file as the program trimmed it (`../.../notes.txt`), which names a place and not the file's own
    // name, so the card leaves the row as it came, and the rows told below are the same words as before.
    // Mended to the new fact again (Gemini's `[MODE_UPDATE] NAME` message): a fourth word is the card's, `mode_said_in_words`, which names the mode where a whole message is that notice and nothing else. Nothing
    // of it is in this turn either: no mode is changed in it, so no such message comes and the rows told below are the same words as before (`gemini_mode_words` holds the notice).
    // Mended to the new fact again: a fifth word is the card's, `helper_frame`, which names a call by the tool that its id says (`NAME__NAME_TIME`) where the frame has no title, and the call that hands work to a
    // helper, `invoke_agent`, as that tool. The id of this turn's call is of that shape and its frames have a title, so the card leaves both of them as they came.
    // Mended to the new fact again (the ask to call Cursio's question tool): a sixth word is the card's, `is_own_question_call`, which says of the id of a request for leave that it is for Cursio's own
    // question tool. The only request of this turn is for a shell call, whose id names another tool, so it is asked of the person as it was (`real_ask` below); `gemini_question_tool` holds the leave.
    // Mended to the new fact again (the wrapper of a failed call of a tool of a server): a seventh word is the card's, `result_without_marks`, which says the one line that such a failed call holds. The read of this turn
    // did not fail, so the card leaves its updates as they came and the rows told below are the same words as before (`gemini_result_tests` holds the wrapper).
    // Mended to the new fact again (the command that an agent moved to the background): an eighth word is the card's, `background_command`, which says of a call that stopped whether it left a command running
    // behind it. The read of this turn leaves none, so the rows told below are the same words as before.
    // Mended to the new fact again (the calls of a loaded session): a ninth word is the card's, `replayed_call`, which tells a call that `session/load` named by its tool alone (`ReadFile`, `Shell`) as the live window
    // said it, from the chat file that the program keeps of the session (`gemini_replayed_tests` holds it). Nothing of it is in this turn: it is told live, and the hook is asked of a replay only, so the rows told below are
    // the same words as before.
    let card = crate::testkit::tree::read("core/src/vendors/gemini.rs");
    assert!(!card.contains("acp_quirks: &super::NO_QUIRKS") && card.contains("acp_quirks: &ACP_QUIRKS"), "the card names the quirks of its replay");
    let overridden: Vec<&str> = card
        .split("impl VendorAcpQuirks for GeminiQuirks {")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .into_iter()
        .flat_map(str::lines)
        .filter_map(|line| line.strip_prefix("    fn "))
        .filter_map(|rest| rest.split('(').next())
        .collect();
    // Mended to the new fact (the real run of Gemini CLI in its plan mode, 2026-12-09): the card also says which file a request to leave the plan mode names (`plan_file_of_approval`), the last word of the list that stood here then.
    // Mended to the new fact again (the link of an attached file for Gemini CLI, `gemini_links`): an eleventh word is the card's, `plain_link_address`, which says that the program is given the path of a file as it is and not as an
    // escaped address. It is no word of how a turn is told, and no file is attached in this turn, so the rows told below are the same words as before.
    assert_eq!(
        overridden,
        [
            "background_command",
            "is_replay_preamble",
            "is_replay_tool_answer",
            "reword_call",
            "mode_said_in_words",
            "helper_frame",
            "is_own_question_call",
            "result_without_marks",
            "replayed_call",
            "plan_file_of_approval",
            "plain_link_address"
        ],
        "no word of how a turn is told is the card's but the one that says a command left running, the ones that say a call by its names, the one that says a mode, the one that words a helper's frame, the one that says which request for leave is for Cursio's question tool, the one that says the line of a failed call of a tool of a server, the one that tells a call of a loaded session from the program's own chat file, the one that says which file a request to leave the plan mode names and the one that says that a link of a file is given as its path as it is"
    );
    let mut talk = up_on_real_answers(thread_of(VendorId::Gemini));
    say(&mut talk, "Read the file notes.txt in the current folder with your read tool and tell me its first word.");
    assert_eq!(state_of(&talk), Some(AgentState::Working));
    tell(&mut talk, json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "memory", "description": "Manage memory."}]}));
    tell(&mut talk, json!({"sessionUpdate": "usage_update", "used": 0, "size": 1048576}));
    tell(&mut talk, read_row("tool_call", "in_progress"));
    tell(&mut talk, read_row("tool_call_update", "completed"));
    for piece in ["The", " first", " word", " is", " **", "alpha", "**", "."] {
        tell(&mut talk, said(piece));
    }
    tell(&mut talk, json!({"sessionUpdate": "usage_update", "used": 0, "size": 1048576}));
    ends_as_real(&mut talk);
    let told = talk.heard();
    assert_eq!(
        rows_told(&told),
        [format!("began {READ_CALL} [read] ../.../gemini_acp_hooks/notes.txt"), format!("ended {READ_CALL} ../.../gemini_acp_hooks/notes.txt ok=true")],
        "{told:?}"
    );
    assert_eq!(answer_told(&told), "The first word is **alpha**.");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "a read of a file in the folder asked nothing: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
    assert_eq!(state_of(&talk), Some(AgentState::Done));
}

#[test]
fn a_shell_turn_of_gemini_0_68_0_waits_for_one_ask_whose_first_offer_is_the_broadest_and_is_answered_by_the_one_that_was_chosen() {
    let mut talk = up_on_real_answers(thread_of(VendorId::Gemini));
    say(&mut talk, "Run the shell command: wc -c notes.txt");
    tell(&mut talk, shell_row("tool_call", "pending"));
    // The request of the program has the id 0, and the options in the order of the program: the one for the whole session first, then the one for this call.
    talk.hears(real_ask());
    assert_eq!(state_of(&talk), Some(AgentState::Waiting), "waited for from the ask alone: no `Notification` hook fires on it");
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Permission);
    assert_eq!(offers, ["Allow for this session", "Allow", "Reject"]);
    assert!(title.contains("wc -c notes.txt"), "the card names the command: {title}");
    // The row began before the ask was told, and the rest of the turn comes after the answer: what the window was told is read as one list.
    let mut all = told;
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 0);
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "proceed_once"}));
    assert_eq!(state_of(&talk), Some(AgentState::Working));
    tell(&mut talk, shell_row("tool_call_update", "completed"));
    for piece in ["`", "17", "`", " \u{2014}", " that", "'s", " the", " byte", " count", " of", " `", "notes", ".txt", "`."] {
        tell(&mut talk, said(piece));
    }
    ends_as_real(&mut talk);
    all.extend(talk.heard());
    assert_eq!(
        rows_told(&all),
        [format!("began {SHELL_CALL} [execute] wc -c notes.txt"), format!("ended {SHELL_CALL} wc -c notes.txt ok=true")],
        "{all:?}"
    );
    assert_eq!(answer_told(&all), "`17` \u{2014} that's the byte count of `notes.txt`.");
    assert_eq!(state_of(&talk), Some(AgentState::Done));
}

#[test]
fn a_policy_that_allows_what_gemini_asks_gives_the_plain_allow_and_never_the_offer_that_comes_first() {
    // The first offer of the real request is `Allow for this session`. A policy of `--approve` allows by the KIND of the offer and prefers `allow_once`, so it gives
    // `proceed_once` at once, with no card, and never the one that would allow every later call of the session as well.
    let options = Options { approve: Approve::All, ..thread_of(VendorId::Gemini) };
    let mut talk = up_on_real_answers(options);
    say(&mut talk, "Run the shell command: wc -c notes.txt");
    tell(&mut talk, shell_row("tool_call", "pending"));
    talk.hears(real_ask());
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 0);
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "proceed_once"}), "{:?}", talk.sent_methods());
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Ask { .. })), "nobody was asked");
}
