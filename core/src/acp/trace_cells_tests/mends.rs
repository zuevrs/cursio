//! What the replays of the real wires of 2026-12-06 showed, mended or held: one named test for each.
//!
//! A test here reads the page of a replay (`replay`, the same lines as an `.expected`) or the card's own answer to one frame, and says the fact that the mend made. The wire itself is the trace of the corpus; where
//! a test needs a case that no recording has (a helper that failed, a call that names no helper of the roster), it takes the trace and changes one line of it.

use super::*;

/// The first word of each line of a page, a run of one word written once with its count: what the shape of a turn is, for a message that says what failed.
fn outline(lines: &[String]) -> String {
    let mut words: Vec<(String, usize)> = Vec::new();
    for line in lines {
        let word = line.split([' ', '{']).find(|word| !word.is_empty()).unwrap_or_default().to_string();
        match words.last_mut() {
            Some((last, count)) if *last == word => *count += 1,
            _ => words.push((word, 1)),
        }
    }
    words.iter().map(|(word, count)| if *count > 1 { format!("{word}x{count}") } else { word.clone() }).collect::<Vec<_>>().join(" ")
}

fn count(lines: &[String], head: &str) -> usize {
    lines.iter().filter(|line| line.starts_with(head)).count()
}

fn position(lines: &[String], head: &str) -> Option<usize> {
    lines.iter().position(|line| line.starts_with(head))
}

fn last_position(lines: &[String], head: &str) -> Option<usize> {
    lines.iter().rposition(|line| line.starts_with(head))
}

/// The part of a turn that follows a helper comes, in Droid and in Antigravity, with no prompt open: the first turn ends with `end_turn` while the helper goes on. It is a turn of its own, which begins when the
/// agent speaks and ends when it has gone quiet, so that it is Working with its Stop and ends with the words that it said, as the first part did.
fn is_followed_as_a_turn_of_its_own(lines: &[String]) {
    // The first message of the person and what follows it, up to the next message if the recording has one.
    let next = lines.iter().enumerate().filter(|(_, line)| line.starts_with("Person says")).nth(1).map_or(lines.len(), |(at, _)| at);
    let lines = &lines[..next];
    let shape = outline(lines);
    assert_eq!(count(lines, "Started"), 2, "the person's message begins one turn and the part after the helper another: {shape}");
    assert_eq!(count(lines, "Done"), 2, "each turn ends: {shape}");
    let (second_start, last_done) = (last_position(lines, "Started").unwrap(), last_position(lines, "Done").unwrap());
    let first_done = position(lines, "Done").unwrap();
    assert!(first_done < second_start, "the second turn begins after the first has ended: {shape}");
    let last_words = last_position(lines, "Said").unwrap();
    assert!(second_start < last_words && last_words < last_done, "the words after the helper are the second turn's: {shape}");
    let told = lines[last_done..].iter().find(|line| line.starts_with("Told state=Done")).expect("the end of the second turn is told");
    assert!(!told.contains("message=\"Done\""), "the end is told with the first line of what the agent said: {told}");
}

#[test]
fn droid_words_after_its_helper_are_a_turn_of_its_own() {
    assert!(VendorId::Droid.spec().acp_quirks.starts_own_turns(&json!({})), "the card says it");
    is_followed_as_a_turn_of_its_own(&replay(VendorId::Droid, "droid/droid_helper").lines);
}

#[test]
fn antigravity_words_after_its_helper_are_a_turn_of_its_own() {
    assert!(VendorId::Antigravity.spec().acp_quirks.starts_own_turns(&json!({})), "the card says it");
    is_followed_as_a_turn_of_its_own(&replay(VendorId::Antigravity, "antigravity/antigravity_helper").lines);
}

/// Two agents (Hermes Agent, Devin) name a session after the start of its first prompt, and the first prompt of a Thread begins with Cursio's own note, so the name was the start of the note, cut with an ellipsis.
#[test]
fn a_session_name_that_is_the_start_of_the_note_names_nothing() {
    use crate::acp::system_paragraph::is_start_of_the_note;
    let the_line = "Cursio, the app this Thread runs in, tells you the following before the user's first message. It is not a message from the user:";
    for name in [
        // As Hermes Agent cut it, with an ellipsis, and as Devin did, with three dots.
        "Cursio, the app this Thread runs in, tells you\u{2026}",
        "Cursio, the app this Thread runs in, tells you the following before the user's f...",
        the_line,
        "Cursio, the app this Thread runs in, tells you the following before the user's first message. It is not a message from the user: and more",
        "Standing instructions from the user, set in Cursio's Settings for every agent:",
        "Standing instructions from the user, set in Cursio's\u{2026}",
        "  Cursio, the app this Thread runs in, tells you\u{2026}  ",
    ] {
        assert!(is_start_of_the_note(name), "{name:?} is the note");
    }
    for name in [
        "",
        "Cursio, the app",
        "Cursio roadmap",
        "Cursio, the app that I built tells me nothing",
        "Spawn sub-agent to read README first line",
        "Session title request",
        "Standing instructions",
        "Why does Cursio, the app this Thread runs in, tell me this?",
    ] {
        assert!(!is_start_of_the_note(name), "{name:?} is a name");
    }
}

#[test]
fn hermes_and_devin_keep_the_name_of_the_pane_until_the_agent_names_the_work() {
    // Mended to the new fact (a deliberate change, `note_titles.rs`): Hermes Agent says a second name later in the same recording (`Understanding Cursio thread environment`), but it is a summary of the note, from an agent that has
    // shown by the start of the note that it names the exchange from it, so the pane keeps the person's own words and no `titled` line is told for it. Devin's recording ends with the name of the note as the only name it gave.
    for (vendor, trace, names_the_work) in [(VendorId::Hermes, "hermes/hermes_helper", false), (VendorId::Devin, "devin/devin_helper", false)] {
        let lines = replay(vendor, trace).lines;
        let note = lines.iter().filter(|line| line.contains("Cursio, the app this Thread runs in")).collect::<Vec<_>>();
        assert!(note.is_empty(), "[{trace}] no title and no note to the Manager is the start of Cursio's own note: {note:?}");
        assert_eq!(count(&lines, "{\"t\":\"titled\"") >= 1, names_the_work, "[{trace}] {}", outline(&lines));
    }
}

/// Hermes Agent's titler gave a session whose first turn was stopped the title `Session title request`, a placeholder that names no work, and the tab took it for its name (`hermes_question_stop`).
#[test]
fn a_placeholder_title_after_a_stopped_first_turn_leaves_the_tab_its_name() {
    let hermes = VendorId::Hermes.spec().acp_quirks;
    for title in ["Session title request", "  session title request  ", "SESSION TITLE REQUEST"] {
        assert!(hermes.is_wakeup_label(title), "{title:?} names no work");
    }
    // Hostile: a real name that holds those words stays a name, and so does the same words from any other agent.
    for title in ["Session title request handler review", "Review the session title request", "Session title requests", ""] {
        assert!(!hermes.is_wakeup_label(title), "{title:?} is a name");
    }
    assert!(!VendorId::Grok.spec().acp_quirks.is_wakeup_label("Session title request"), "only the titler of Hermes Agent says it");
    let lines = replay(VendorId::Hermes, "hermes/hermes_question_stop").lines;
    assert_eq!(count(&lines, "{\"t\":\"titled\""), 0, "no name is given: {}", outline(&lines));
    assert!(!lines.iter().any(|line| line.contains("Session title request")), "nothing is told of it to the Manager: {}", outline(&lines));
}

/// Grok Build says the listing of a folder as `rawOutput.Content.content`, under the name of its variant, and the row of the call was drawn with nothing under it (`grok_question`).
#[test]
fn the_listing_of_a_folder_that_grok_gives_is_the_output_of_the_row() {
    let lines = replay(VendorId::Grok, "grok/grok_question").lines;
    let ended = lines.iter().find(|line| line.starts_with("ToolEnded id=\"call_b153f2bcd45543f380a36e10\"")).expect("the row of the listing ends");
    assert!(ended.contains("out:\"- /work/project/\""), "the listing is under the row: {ended}");
    let words = |raw: Value| {
        let shown = crate::acp::dialect::shown_of(&[], Some(&raw), None, "completed");
        shown.content.iter().filter_map(|block| block.pointer("/content/text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n")
    };
    assert_eq!(words(json!({"type": "ListDir", "Content": {"content": "- src/\n  - main.rs\n- README.md\n", "absolute_root_path": "/work/project/."}})), "- src/\n  - main.rs\n- README.md\n");
    // Hostile: a `Content` that is a string, a listing with nothing in it, and a number say nothing, and no other key of the result is taken for words.
    assert_eq!(words(json!({"type": "ListDir", "Content": "- src/"})), "");
    assert_eq!(words(json!({"type": "ListDir", "Content": {"content": "  \n"}})), "");
    assert_eq!(words(json!({"type": "ListDir", "Content": {"content": 7}})), "");
    assert_eq!(words(json!({"type": "ListDir", "Content": {"absolute_root_path": "/work/project/."}})), "");
}

// ---- Gemini CLI: its leave to call Cursio's question tool

#[test]
fn geminis_leave_for_the_question_tool_is_given_at_the_door_with_no_card() {
    let with_door = replay_with(VendorId::Gemini, "gemini/gemini_question", true).lines;
    let cards: Vec<&String> = with_door.iter().filter(|line| line.starts_with("Ask ")).collect();
    assert!(cards.is_empty(), "the ask to call Cursio's own question tool is let go once and draws no card: {cards:?}");
    assert!(with_door.iter().any(|line| line.starts_with("Sent answer") && line.contains("selected")), "the leave is given: {}", outline(&with_door));
    // Without the door the same ask is a card of the person's, as it was for any call of a tool of a server.
    let shut = replay_with(VendorId::Gemini, "gemini/gemini_question", false).lines;
    assert!(shut.iter().any(|line| line.starts_with("Ask ") && line.contains("what=permission")), "{}", outline(&shut));
}

// ---- Grok Build: the end of a helper's call

#[test]
fn the_end_of_groks_helper_call_leaves_what_the_helper_was_for_in_the_roster() {
    let lines = replay(VendorId::Grok, "grok/grok_helper").lines;
    let rows: Vec<&String> = lines.iter().filter(|line| line.starts_with("Subagents ")).collect();
    assert!(rows.len() >= 2, "the helper began and ended: {}", outline(&lines));
    let last = rows.last().expect("a roster");
    assert!(last.contains(":completed:") && last.contains("desc=\"Read README.md first line\""), "the roster keeps what the start told: {last}");
    assert!(!rows.iter().any(|row| row.contains("desc=\"general-purpose\"")), "the kind of a helper is no description of its work: {rows:?}");
    // The helper's own row under its call keeps the title that the call has, and is not called by the helper's id.
    let child = lines.iter().find(|line| line.starts_with("ToolBegan id=\"call_4ec933560a594af8b13d2837:")).expect("the helper's row under its call");
    assert!(child.contains("title=\"Read README.md first line\""), "{child}");
}

#[test]
fn a_helper_row_with_no_words_of_its_own_is_called_what_the_call_that_began_it_is_called() {
    // Hostile: the two notices that told the helper's start and its end are taken out of the recording, so the only telling of it is the end of the call, which names neither what the helper is for nor what it was sent to do.
    let raw = std::fs::read_to_string(traces_dir().join("grok/grok_helper.jsonl")).expect("the trace");
    let kept: Vec<&str> = raw.lines().filter(|line| !line.contains("subagent_spawned") && !line.contains("subagent_finished")).collect();
    let lines = replay_raw(VendorId::Grok, "grok_helper without the notices", &kept.join("\n"), false).lines;
    let child = lines.iter().find(|line| line.starts_with("ToolBegan id=\"call_4ec933560a594af8b13d2837:")).expect("the helper's row under its call");
    assert!(child.contains("title=\"Read README.md first line\""), "{child}");
    assert!(!lines.iter().any(|line| line.contains("title=\"01a24af5")), "no row is called by the id of a helper: {}", outline(&lines));
}

#[test]
fn an_end_that_names_what_the_helper_is_for_still_says_it_and_one_that_names_nothing_says_nothing() {
    let end = |input: Option<Value>, title: Option<&str>| {
        let mut update = json!({"sessionUpdate": "tool_call_update", "toolCallId": "call-1", "status": "completed",
            "rawOutput": {"type": "SubagentCompleted", "output": "done", "subagent_id": "H1", "subagent_type": "general-purpose", "tool_calls": 1, "turns": 1, "duration_ms": 900}});
        if let Some(input) = input {
            update["rawInput"] = input;
        }
        if let Some(title) = title {
            update["title"] = json!(title);
        }
        crate::vendors::extract_task_subagent(&update, update.get("rawOutput")).expect("a helper").remove(0)
    };
    let said = end(Some(json!({"description": "Compute 6 times 7", "prompt": "Multiply six by seven."})), None);
    assert_eq!((said.description.as_str(), said.task.as_str()), ("Compute 6 times 7", "Multiply six by seven."));
    let titled = end(None, Some("Read the first line"));
    assert_eq!((titled.description.as_str(), titled.task.as_str()), ("Read the first line", "Read the first line"));
    let nameless = end(None, None);
    assert_eq!((nameless.description.as_str(), nameless.task.as_str(), nameless.agent.as_str()), ("", "", "general-purpose"), "its kind is told, and no words of the work are made up");
    // A roster that was told the start keeps the words of the start through that end, and takes its status and numbers.
    let mut roster = crate::acp::plan::Roster::default();
    let began = crate::acp::plan::Subagent {
        id: "H1".into(),
        agent: "general-purpose".into(),
        description: "Read the first line".into(),
        task: "Read the first line of the file".into(),
        status: crate::acp::plan::AgentStatus::Running,
        ..Default::default()
    };
    roster.told_by_task("", vec![began]);
    roster.told_by_task("call-1", vec![nameless]);
    let held = &roster.agents()[0];
    assert_eq!((held.description.as_str(), held.task.as_str()), ("Read the first line", "Read the first line of the file"));
    assert_eq!(held.status, crate::acp::plan::AgentStatus::Completed);
    assert_eq!(held.parent_call.as_deref(), Some("call-1"));
}

// ---- Devin: the steps of a helper end with the helper

const DEVIN_STEP: &str = "call_f5414431323f43bcabbdbd27";
const DEVIN_CALL: &str = "call_ed71486364794e85a264dd22";

/// The Devin helper's recording with `change` applied to the text of every line.
fn devin_helper_changed(change: impl Fn(&str) -> String) -> Vec<String> {
    let raw = std::fs::read_to_string(traces_dir().join("devin/devin_helper.jsonl")).expect("the trace");
    let changed: Vec<String> = raw.lines().map(change).collect();
    replay_raw(VendorId::Devin, "[devin: devin/devin_helper, changed]", &changed.join("\n"), false).lines
}

/// Devin's helper makes a call and says nothing of how it ended, and its own end is told in a frame that is no call: the row of the step went on working to the end of the turn and was then settled as stopped.
#[test]
fn the_steps_that_a_helper_made_end_with_the_helper() {
    let lines = replay(VendorId::Devin, "devin/devin_helper").lines;
    let step = format!("ToolBegan id=\"{DEVIN_STEP}\"");
    let began = position(&lines, &step).expect("the step that the helper made");
    assert!(lines[began].contains(&format!("parent=\"{DEVIN_CALL}\"")), "it is a step of the helper's call: {}", lines[began]);
    let ended = position(&lines, &format!("ToolEnded id=\"{DEVIN_STEP}\"")).expect("the step ends");
    let card = position(&lines, &format!("ToolEnded id=\"{DEVIN_CALL}\"")).expect("the helper's call ends");
    assert!(began < ended && ended < card, "the step ends with the helper, before the card that holds it: {}", outline(&lines));
    assert!(lines[ended].contains("ok=true"), "{}", lines[ended]);
    assert!(card < position(&lines, "Done").unwrap(), "and well before the turn ends: {}", outline(&lines));
    assert_eq!(count(&lines, &format!("ToolEnded id=\"{DEVIN_STEP}\"")), 1, "once");
}

#[test]
fn the_steps_of_a_helper_that_failed_end_as_failed() {
    let lines = devin_helper_changed(|line| line.replace("\"success\":true", "\"success\":false"));
    let ended = lines.iter().find(|line| line.starts_with(&format!("ToolEnded id=\"{DEVIN_STEP}\""))).expect("the step ends");
    assert!(ended.contains("ok=false"), "{ended}");
}

#[test]
fn a_call_that_names_no_helper_of_the_roster_is_no_step_of_one() {
    // Hostile: the step says that another helper made it, so no helper of the roster ends it.
    let lines = devin_helper_changed(|line| line.replace("\"parentAgentId\":\"39234d22\"", "\"parentAgentId\":\"another-helper\""));
    let ended = position(&lines, &format!("ToolEnded id=\"{DEVIN_STEP}\""));
    let done = position(&lines, "Done").unwrap();
    assert!(ended.is_none_or(|at| at > done), "the end of a helper does not end a call that is not its own: {}", outline(&lines));
}

// ---- Gemini CLI: the row of Cursio's own question tool

const OWN_QUESTION_ID: &str = "mcp_cursio_ask_user_question__mcp_cursio_ask_user_question_1796545845830_0";

/// Gemini CLI titles the call of Cursio's question tool by the whole call, its questions and options, and the row was a line of that text (`gemini_question`).
#[test]
fn the_call_of_geminis_question_tool_is_said_as_that_tool_and_not_as_the_whole_call() {
    for door in [true, false] {
        let lines = replay_with(VendorId::Gemini, "gemini/gemini_question", door).lines;
        let said = "title=\"mcp__cursio__ask_user_question\"";
        for head in ["ToolBegan", "ToolEnded"] {
            let line = lines.iter().find(|line| line.starts_with(head)).unwrap_or_else(|| panic!("{head}: {}", outline(&lines)));
            assert!(line.contains(said), "[door {door}] {line}");
        }
        // With the door shut the person is asked to allow the call, and that card has the agent's own words for the call, as the note to the Manager that the pane waits has: they are the agent's, and left
        // as they are (a Thread that gives Cursio's question tool has the door open and no such card).
        let long: Vec<&String> = lines.iter().filter(|line| line.contains("questions: [(header") && !line.starts_with("Ask ") && !line.starts_with("Told state=Waiting")).collect();
        assert!(long.is_empty(), "[door {door}] the whole call is in no row and no line of work: {long:?}");
    }
    // A Stop ends the row of the call, and the agent's request for leave had put the whole call back as its title: the end is said by the same words as the beginning, for either state of the door.
    for door in [true, false] {
        let lines = replay_with(VendorId::Gemini, "gemini/gemini_question_stop", door).lines;
        let ended = lines.iter().find(|line| line.starts_with("ToolEnded")).unwrap_or_else(|| panic!("[door {door}] the row ends: {}", outline(&lines)));
        assert!(ended.contains("title=\"mcp__cursio__ask_user_question\"") && ended.contains("stopped=true"), "[door {door}] {ended}");
        let long: Vec<&String> = lines.iter().filter(|line| line.contains("questions: [(header") && !line.starts_with("Ask ") && !line.starts_with("Told state=Waiting")).collect();
        assert!(long.is_empty(), "[door {door}] the whole call is in no row and no line of work after a Stop: {long:?}");
    }
    let card = &VendorId::Gemini.spec().acp_quirks;
    let said = |id: &str, title: &str| match card.helper_frame(&json!({"sessionUpdate": "tool_call", "toolCallId": id, "status": "pending", "title": title, "kind": "other"}), None) {
        Some(crate::vendors::reword::HelperFrame::Said { update, .. }) => update["title"].as_str().map(str::to_string),
        other => panic!("{other:?}"),
    };
    assert_eq!(said(OWN_QUESTION_ID, "ask_user_question(questions: [(header: Pick, id: pick, options: [], question: Which?)])").as_deref(), Some("mcp__cursio__ask_user_question"));
    // Hostile: the call that said it already, another tool of the same server, the same tool on another server, and an id of no shape of Gemini's are told as they came.
    let kept = |id: &str, title: &str| card.helper_frame(&json!({"sessionUpdate": "tool_call", "toolCallId": id, "status": "pending", "title": title, "kind": "other"}), None).is_none();
    assert!(kept(OWN_QUESTION_ID, "mcp__cursio__ask_user_question"));
    assert!(kept("mcp_cursio_pane_list__mcp_cursio_pane_list_1796399407535_0", "pane_list (cursio MCP Server)"));
    assert!(kept("mcp_other_ask_user_question__mcp_other_ask_user_question_1796545845830_0", "ask_user_question(questions: [])"));
    assert!(kept("ask_user_question", "ask_user_question(questions: [])"));
    // And a frame of that call that has no title of its own is not given one.
    let untitled = json!({"sessionUpdate": "tool_call_update", "toolCallId": OWN_QUESTION_ID, "status": "failed", "kind": "other"});
    assert!(card.helper_frame(&untitled, Some(crate::vendors::reword::Earlier { title: "mcp__cursio__ask_user_question", input: None })).is_none());
    // The frame that says the call is that tool also marks it for the card's `reword_call`, which keeps those words for a frame that does not pass `helper_frame` (the request for leave).
    let frame = |extra: Value| {
        let mut update = json!({"sessionUpdate": "tool_call", "toolCallId": OWN_QUESTION_ID, "status": "pending", "title": "ask_user_question(questions: [])", "kind": "other"});
        update.as_object_mut().expect("an object").extend(extra.as_object().expect("an object").clone());
        match card.helper_frame(&update, None) {
            Some(crate::vendors::reword::HelperFrame::Said { update, .. }) => update,
            other => panic!("{other:?}"),
        }
    };
    let words = |meta: Option<&Value>, title: &str| card.reword_call(&crate::vendors::CallWords { title, kind: "other", meta, input: None, places: None }).map(|said| said.title);
    let marked = frame(json!({}));
    assert_eq!(words(marked.get("_meta"), "ask_user_question(questions: [])").as_deref(), Some("mcp__cursio__ask_user_question"));
    // Hostile: the same title with no mark, a mark that is not `true`, and a mark that is not a mark say nothing; the meta that the agent sent stays, and a meta that is no object is not touched.
    assert_eq!(words(None, "ask_user_question(questions: [])"), None);
    assert_eq!(words(Some(&json!({"cursio_own_question": false})), "ask_user_question(questions: [])"), None);
    assert_eq!(words(Some(&json!({"cursio_own_question": "yes"})), "ask_user_question(questions: [])"), None);
    let kept = frame(json!({"_meta": {"agent": {"turn": 3}}}));
    assert_eq!(kept.pointer("/_meta/agent/turn"), Some(&json!(3)));
    assert_eq!(words(kept.get("_meta"), "ask_user_question(questions: [])").as_deref(), Some("mcp__cursio__ask_user_question"));
    let odd = frame(json!({"_meta": "text"}));
    assert_eq!((odd["title"].as_str(), odd["_meta"].as_str()), (Some("mcp__cursio__ask_user_question"), Some("text")));
}

// ---- OpenCode: what the parent said last, and the rows of a helper's steps

const OPENCODE_STOP_CALL: &str = "call_ed5126b116064f0e83b8cfae";

/// OpenCode's parent says that it launched a helper, and the helper's thought is told as a row of the helper's card as the turn ends. That row begins a step, which clears what was said; but the agent took no step after
/// its words, so they are still the answer of the turn, and the Manager is told them and not `Done`.
#[test]
fn what_the_parent_said_last_is_the_answer_of_the_turn_though_the_words_of_its_helper_are_told_at_the_end() {
    let lines = replay(VendorId::OpenCode, "opencode/opencode_helper_stop").lines;
    let row = position(&lines, &format!("ToolBegan id=\"{OPENCODE_STOP_CALL}:words-1\"")).expect("the helper's words are a row of its card");
    let done = position(&lines, "Done how=").expect("the turn ends");
    assert!(row < done, "the row is told before the end of the turn: {}", outline(&lines));
    let told = lines.iter().find(|line| line.starts_with("Told state=Done")).expect("the end of the turn is told");
    assert!(told.contains("message=\"Sub-agent launched"), "the Manager is told what the parent said last: {told}");
}

#[test]
fn the_words_that_a_row_took_are_given_back_only_where_the_agent_said_nothing_since() {
    use crate::acp::transcript::Transcript;
    let say = |transcript: &mut Transcript, id: &str, words: &str| {
        transcript.update(&json!({"sessionUpdate": "agent_message_chunk", "messageId": id, "content": {"type": "text", "text": words}}));
    };
    let mut transcript = Transcript::default();
    say(&mut transcript, "m-1", "Launched it.");
    let said = transcript.answer().to_string();
    assert_eq!(said, "Launched it.");
    transcript.stepped();
    assert_eq!(transcript.answer(), "", "a row that begins is a step");
    transcript.keep_answer(said.clone());
    assert_eq!(transcript.answer(), "Launched it.");
    // Hostile: the words that the agent said after the step are its answer, and the earlier ones are not put in front of them or in their place.
    transcript.stepped();
    say(&mut transcript, "m-2", "Later words.");
    transcript.keep_answer(said);
    assert_eq!(transcript.answer(), "Later words.");
    // And nothing said is nothing given back.
    let mut quiet = Transcript::default();
    quiet.keep_answer(String::new());
    assert_eq!(quiet.answer(), "");
}

const OPENCODE_READ_STEP: &str = "ses_db5818010ffeMOfjMEnvTQUzxQ:call_497a9e7374ca469292db7039";
const OPENCODE_OTHER_STEP: &str = "ses_db581603effe83RG1Z78EN7DQr:call_0b3b1025c50d491284ff1b2c";

/// OpenCode titles a step that a helper made by the helper's own title, a colon and the tool (`Read README.md first line: read`), so each row said what the helper was for and none said what the step did.
#[test]
fn the_step_of_an_opencode_helper_is_said_by_what_it_did_and_not_by_what_its_helper_is_for() {
    let lines = replay(VendorId::OpenCode, "opencode/opencode_helpers").lines;
    // The first frame of a step says no file yet, so the row is told twice, as the tool and then as what it is; the end of the row has the last words.
    let ended = |id: &str| lines.iter().find(|line| line.starts_with(&format!("ToolEnded id=\"{id}\""))).unwrap_or_else(|| panic!("{id}: {}", outline(&lines))).clone();
    let read = ended(OPENCODE_READ_STEP);
    assert!(read.contains("title=\"Read /work/project/README.md\""), "a read says its file, as the agent's own reads do: {read}");
    let other = ended(OPENCODE_OTHER_STEP);
    // Mended to the new fact: this step is a call of the tool that runs code, which is said by the first line of the code it was given (`opencode/code_mode.rs`) and not by the name of the tool; any other call says its tool.
    assert!(other.contains("title=\"const r1 = await search({ query: \\\"task subagent\\\", limit: 10 });\""), "a call of code says the first line of its code, as the agent's own calls do: {other}");
    for old in ["Read README.md first line: read", "List folder file names: read", "Nested sub-agent reads README: execute"] {
        let said_by_the_helper: Vec<&String> = lines.iter().filter(|line| line.contains(old)).collect();
        assert!(said_by_the_helper.is_empty(), "no row, live line or note says the helper's title and the tool: {said_by_the_helper:?}");
    }
    // The helper's own card keeps the words of its task.
    assert!(lines.iter().any(|line| line.starts_with("ToolBegan id=\"call_2ce6fcbb8d354e38ba5d94d3\"") && line.contains("title=\"Read README.md first line\"")), "{}", outline(&lines));

    let card = &VendorId::OpenCode.spec().acp_quirks;
    let meta = json!({"opencode/child-session": {"id": "ses_x", "parentID": "ses_p", "depth": 1, "title": "Fix: the build"}});
    let places = json!({"locations": [{"path": "/work/project/src/lib.rs"}]});
    let said = |title: &str, kind: &str, meta: Option<&serde_json::Value>, places: Option<&serde_json::Value>| {
        card.reword_call(&crate::vendors::CallWords { title, kind, meta, input: None, places }).map(|said| said.title)
    };
    // The helper's title may hold a colon itself: what is cut off is that title and the colon after it.
    assert_eq!(said("Fix: the build: read", "read", Some(&meta), Some(&places)).as_deref(), Some("Read /work/project/src/lib.rs"));
    assert_eq!(said("Fix: the build: bash", "execute", Some(&meta), None).as_deref(), Some("bash"));
    assert_eq!(said("Fix: the build: read", "read", Some(&meta), None).as_deref(), Some("read"), "a read that named no file is said by its tool");
    // Hostile: a call that no helper made, a title that is not the helper's and the tool, and a title with no tool in it are left as they were said.
    assert_eq!(said("bash", "execute", None, None), None);
    assert_eq!(said("Another title: read", "read", Some(&meta), Some(&places)), None);
    assert_eq!(said("Fix: the build", "other", Some(&meta), None), None);
    assert_eq!(said("Fix: the build:  ", "other", Some(&meta), None), None);
    assert_eq!(said("Fix: the build: read", "read", Some(&json!({"opencode/child-session": {"id": "ses_x"}})), Some(&places)), None);
}
/// The turn that Grok begins when a helper has ended is over at the program's own notice, `turn_completed`, which comes right after its last words (`grok_loop_fire`), and not after twelve seconds of quiet: it
/// was ended by the quiet before the notice was read (`secs=12` on the last `Done` of the page), and the Thread stayed at work with its Stop for that long after the answer was whole.
#[test]
fn the_turn_that_the_end_of_a_helper_began_ends_at_the_programs_notice_and_not_after_a_quiet() {
    let lines = replay(VendorId::Grok, "grok/grok_loop_fire").lines;
    let dones: Vec<&String> = lines.iter().filter(|line| line.starts_with("Done ")).collect();
    assert_eq!(dones.len(), 2, "the person's message and the turn that the end of the helper began: {}", outline(&lines));
    assert!(dones[1].ends_with("secs=0"), "the notice ends it as it comes, with no quiet before it: {}", dones[1]);
}
