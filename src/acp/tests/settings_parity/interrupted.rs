//! A turn that a person interrupts, held against the recorded start of each of the thirteen agents: the person picks another model and another level of effort, a permission waits, a
//! message with a file waits behind it, the person presses Stop, the agent says the end of the stopped turn late, and the person sends what came back. For each agent the agent is
//! told to stop before its request is answered, the request is given up once and so is a request that comes after the Stop, what waited comes back to the field with its file and goes
//! once when it is sent again, the end of the stopped turn that is said again ends no other turn, every line names the one session, and the chips say what the person picked. The agents
//! that come back to a session (`WAKING`) are then let go of and woken, and are asked for the model and the level again, once. The agents of an adapter group (Claude Code and Codex) have
//! more of this in `claude_codex::interrupted`, and omp's own queue in `omp_stop_steer`.
//!
//! Nothing here runs an agent: the answers are the recordings' own, a stand-in takes each change, and the late words are made up for the test. What a real agent says after a Stop is not
//! held here.

use super::super::hostile::answers_to;
use super::kit::*;
use super::restore::{choose, start_of, take_changes, wake_saying, WAKING};
use super::*;
use crate::vendors::VendorId;

/// How each turn that the Thread was told about ended.
fn ended(told: &[chat::Event]) -> Vec<chat::How> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, .. } => Some(*how),
            _ => None,
        })
        .collect()
}

/// What the chips say, as `(setting id, value)`.
fn chips_of(thread: &Thread) -> Vec<(String, String)> {
    thread.settings.iter().map(|setting| (setting.id.clone(), setting.current.clone())).collect()
}

/// What a person picks before the turn: another model than the Thread is on and, where the menu has levels, another level.
fn picks_of(thread: &Thread) -> Vec<(String, String)> {
    let footer = thread.footer();
    let mut picks = Vec::new();
    let Some(model) = &footer.model else { return picks };
    let at = |id: &str| thread.setting(id).map(|setting| setting.current.clone());
    if let Some(row) = model.rows.iter().find(|row| at(&model.id).as_deref() != Some(row.value.as_str())) {
        picks.push((model.id.clone(), row.value.clone()));
    }
    if let Some(id) = &model.levels_id
        && let Some(level) = model.levels.iter().find(|level| at(id).as_deref() != Some(level.value.as_str()))
    {
        picks.push((id.clone(), level.value.clone()));
    }
    picks
}

/// The request with which the agent asks the person for a permission.
fn asking(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {"toolCallId": "c1", "title": "Edit notes.txt", "kind": "edit"},
        "options": [
            {"optionId": "once", "name": "Allow once", "kind": "allow_once"},
            {"optionId": "always", "name": "Always allow", "kind": "allow_always"},
            {"optionId": "no", "name": "Reject", "kind": "reject_once"},
        ],
    }})
}

/// The end of the turn `id`, as the agent says it after it was told to stop.
fn stopped_end(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "cancelled"}})
}

/// What the program answered to the agent's request `id`, each answer of it.
fn replies(thread: &Thread, id: u64) -> Vec<Value> {
    thread.talk.sent.iter().filter(|line| line["id"] == id && line.get("method").is_none()).map(|line| line["result"].clone()).collect()
}

/// A message of the person's, with files.
fn say_with(thread: &mut Thread, words: &str, files: &[&String]) {
    thread.talk.says(chat::Input::Say { text: words.into(), files: files.iter().map(|file| file.to_string()).collect() });
    thread.hear();
}

/// One interrupted turn of `agent`, from the start that its recording holds. What does not hold is pushed to `faults`; the turn is left where a step that the rest stands on is missing.
fn interrupted(agent: VendorId, faults: &mut Vec<String>) {
    let rec = start_of(agent);
    let mut thread = begin(agent, &rec);
    let name = thread.name();
    let picks = picks_of(&thread);
    let at_start = chips_of(&thread);
    choose(&mut thread, &picks, faults);
    let chips = chips_of(&thread);
    let notes = crate::testkit::scratch::fresh("interrupted-matrix").join("notes.txt");
    std::fs::write(&notes, "line one\n").expect("a file");
    let notes = notes.to_string_lossy().into_owned();
    let cancelled = json!({"outcome": {"outcome": "cancelled"}});

    // The first message begins the turn, and the agent asks for a permission.
    say_with(&mut thread, "first words", &[]);
    let prompts = prompts_sent(&thread.talk);
    if prompts.len() != 1 || !prompts[0].contains("first words") {
        faults.push(format!("{name}: the first message went as {prompts:?}"));
        return;
    }
    let first = last_prompt(&thread.talk);
    thread.talk.hears(asking(9000));
    if !thread.hear().iter().any(|event| matches!(event, chat::Event::Ask { .. })) {
        faults.push(format!("{name}: a permission that the agent asks for was not put to the person"));
        return;
    }
    // What is said while the turn waits waits too, with its file.
    say_with(&mut thread, "then this", &[&notes]);
    if prompts_sent(&thread.talk).len() != 1 {
        faults.push(format!("{name}: a message said while the turn waits went to the agent at once: {:?}", thread.talk.sent_methods()));
        return;
    }

    // The Stop: the agent is told first and its request is given up once, nothing begins, and what waited comes back to the field with its file.
    let from = thread.talk.sent.len();
    let stopped_at = from;
    thread.talk.says(chat::Input::Cancel);
    let told = thread.hear();
    let cancel_at = thread.talk.sent[from..].iter().position(|line| line["method"] == "session/cancel");
    let answer_at = thread.talk.sent[from..].iter().position(|line| line["id"] == 9000 && line.get("method").is_none());
    match (cancel_at, answer_at) {
        (Some(cancel), Some(answer)) if cancel < answer => {}
        other => faults.push(format!("{name}: a Stop is to tell the agent to stop and then to give up its request, and it went {other:?}")),
    }
    if replies(&thread, 9000) != [cancelled.clone()] {
        faults.push(format!("{name}: the request that waited was answered {:?}, and it was to be given up once", replies(&thread, 9000)));
    }
    if thread.talk.sent[from..].iter().any(|line| line["method"] == "session/prompt") {
        faults.push(format!("{name}: a Stop began a turn"));
    }
    let back: Vec<(Vec<String>, Vec<Vec<String>>)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::QueueDropped { texts, files, .. } => Some((texts.clone(), files.clone())),
            _ => None,
        })
        .collect();
    if back != [(vec!["then this".to_string()], vec![vec![notes.clone()]])] {
        faults.push(format!("{name}: what waited was to come back to the field with its file, and the window was told {back:?}"));
    }
    if !thread.talk.engine.queued_words().is_empty() {
        faults.push(format!("{name}: something still waits for the turn after a Stop: {:?}", thread.talk.engine.queued_words()));
    }

    // What was in flight when the Stop was pressed: a late word, and a request again, which is given up and put to nobody.
    thread.talk.update(said("late words"));
    thread.hear();
    thread.talk.hears(asking(9001));
    let told = thread.hear();
    if replies(&thread, 9001) != [cancelled.clone()] {
        faults.push(format!("{name}: a request that comes while the turn is stopped was answered {:?}, and it was to be given up once", replies(&thread, 9001)));
    }
    if told.iter().any(|event| matches!(event, chat::Event::Ask { .. })) {
        faults.push(format!("{name}: a request that comes while the turn is stopped was put to the person"));
    }
    if answers_to(&thread.talk, &json!(9000)) != 1 {
        faults.push(format!("{name}: the first request was answered {} times", answers_to(&thread.talk, &json!(9000))));
    }

    // The agent ends the stopped turn, and says it again late.
    thread.talk.hears(stopped_end(first));
    let hows = ended(&thread.hear());
    if hows != [chat::How::Stopped] {
        faults.push(format!("{name}: the stopped turn was to end once, as a stopped one, and it ended {hows:?}"));
    }
    thread.talk.hears(stopped_end(first));
    if !ended(&thread.hear()).is_empty() {
        faults.push(format!("{name}: the end of the stopped turn said again ended another turn"));
    }
    if prompts_sent(&thread.talk).len() != 1 {
        faults.push(format!("{name}: something went to the agent by itself after the Stop: {:?}", prompts_sent(&thread.talk)));
    }

    // The person sends what came back: it goes once, with its file once, to the session that the Thread has.
    let from = thread.talk.sent.len();
    say_with(&mut thread, "then this", &[&notes]);
    let sent: Vec<Value> = thread.talk.sent[from..].iter().filter(|line| line["method"] == "session/prompt").cloned().collect();
    if sent.len() != 1 {
        faults.push(format!("{name}: the message that came back went {} times: {:?}", sent.len(), thread.talk.sent_methods()));
        return;
    }
    let blocks = sent[0]["params"]["prompt"].as_array().cloned().unwrap_or_default();
    let words = blocks.iter().filter(|block| block["text"].as_str().is_some_and(|text| text.contains("then this"))).count();
    let files = blocks.iter().filter(|block| block.to_string().contains("notes.txt")).count();
    if words != 1 || files != 1 {
        faults.push(format!("{name}: the message that came back went with its words {words} times and its file {files} times: {blocks:?}"));
    }
    if sent[0]["params"]["sessionId"] != "s1" {
        faults.push(format!("{name}: the message that came back went to {}", sent[0]["params"]["sessionId"]));
    }
    let second = last_prompt(&thread.talk);
    if second == first {
        faults.push(format!("{name}: the message that came back went as the request of the turn that was stopped"));
        return;
    }
    thread.talk.hears(stopped_end(first));
    if !ended(&thread.hear()).is_empty() || thread.talk.engine.is_at_rest() {
        faults.push(format!("{name}: the late end of the stopped turn ended the turn that came after it"));
    }
    thread.talk.update(said("done"));
    thread.talk.hears(json!({"jsonrpc": "2.0", "id": second, "result": {"stopReason": "end_turn"}}));
    let hows = ended(&thread.hear());
    if hows != [chat::How::Fine] || !thread.talk.engine.is_at_rest() {
        faults.push(format!("{name}: the turn that came after the Stop was to end once, as its own, and it ended {hows:?}"));
    }

    // The same Thread all through: from the Stop on no new session and no setting asked for again, every line to the one session, and the chips are the person's picks.
    let never = ["initialize", "session/new", "session/load", "session/resume", "authenticate", "session/set_config_option", "session/set_mode", "session/set_model", "session/set_session_model"];
    let methods: Vec<String> = thread.talk.sent[stopped_at..].iter().filter_map(|line| line["method"].as_str().map(str::to_string)).collect();
    if methods.iter().any(|method| never.contains(&method.as_str())) {
        faults.push(format!("{name}: the interrupted turn began a session or asked for a setting: {methods:?}"));
    }
    let strays: Vec<&Value> = thread.talk.sent[stopped_at..]
        .iter()
        .filter(|line| matches!(line["method"].as_str(), Some("session/prompt" | "session/cancel")) && line["params"]["sessionId"] != "s1")
        .collect();
    if !strays.is_empty() {
        faults.push(format!("{name}: a line went to another session: {strays:?}"));
    }
    if chips_of(&thread) != chips {
        faults.push(format!("{name}: the chips were {chips:?} before the turn and are {:?} after it", chips_of(&thread)));
    }
    if prompts_sent(&thread.talk).len() != 2 {
        faults.push(format!("{name}: each message was to go once: {:?}", prompts_sent(&thread.talk)));
    }

    // The agents that come back to a session: let go of at rest and woken by a message, the model and the level are asked for again, once, as they were picked.
    if !WAKING.contains(&agent) || picks.is_empty() {
        return;
    }
    let had = chips_of(&thread);
    // What the person moved, as the Thread holds it: the agent says its own start when it loads the session, so each chip that is not what that start says is asked of it again.
    let moved: Vec<&(String, String)> = had.iter().filter(|chip| !at_start.contains(chip)).collect();
    let before = prompts_sent(&thread.talk).len();
    let Some(from) = wake_saying(&mut thread, &rec, &rec.opened, "woken", faults) else { return };
    let asked = take_changes(&mut thread, from);
    for (id, value) in &moved {
        let times = asked.iter().filter(|(own, got)| own == id && got == value).count();
        if times != 1 {
            faults.push(format!("{name}: after the wake the agent was asked for {value} for {id} {times} times, and the Thread had it; it was asked {asked:?}"));
        }
    }
    for (id, value) in &asked {
        if !had.iter().any(|(own, held)| own == id && held == value) {
            faults.push(format!("{name}: after the wake the agent was asked for {value} for {id}, and the Thread did not have it"));
        }
    }
    let went = prompts_sent(&thread.talk);
    if went.len() != before + 1 || went.last().map(String::as_str) != Some("woken") {
        faults.push(format!("{name}: the message that woke the Thread was to go once, and the messages that went are {went:?}"));
    }
    if chips_of(&thread).iter().filter(|chip| moved.contains(chip)).count() != moved.len() {
        faults.push(format!("{name}: after the wake the chips are {:?}, and the Thread had {moved:?} moved", chips_of(&thread)));
    }
}

#[test]
fn an_interrupted_turn_of_each_agent_gives_up_what_waits_gives_back_what_was_said_and_goes_on_as_the_same_thread() {
    let mut faults = Vec::new();
    for shape in &CANON {
        interrupted(shape.agent, &mut faults);
    }
    no_faults(faults, "an interrupted turn did not leave the Thread as it was");
}
