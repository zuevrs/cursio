//! The decoder of omp's own protocol against a real turn (`fix128_recorded_wires`, w4): `omp --mode rpc` 18.13.3 was asked for the single word PONG,
//! and the whole of what it said (`src/acp/tests/wires/omp-18.13.3-rpc-pong.jsonl`) is played through `OmpRpcBridge` and the engine, as `cursio acp`
//! runs it, by `cassette.rs`.
//!
//! The expectations are written from the frames of the wire, by hand: the agent says `ready` and lists its models, its levels of thinking and its
//! commands; the prompt is answered by `message_start` of the user (the agent says again what was asked), a `text_delta` `P`, a `text_delta` `ONG`,
//! a `text_end` that says `PONG` whole, the end of the message, `turn_end`, `agent_end` (which says the message whole once more), and
//! `prompt_result`; then the two answers of `get_session_stats` say 8175 tokens of 1048576 and a cost of 0.00219668. The words of the answer must reach
//! the Thread once, and not each time that the agent says them again.

use super::cassette::{answer_of, ends_of, first_at, last_usage, need, red_when_changed, red_when_said_again_changed, went_wrong, Cassette};
use super::*;

const WIRE: &str = "omp-18.13.3-rpc-pong";
const ASKED: &str = "Reply with the single word PONG and nothing else.";

/// What the Thread is told of the turn, in omp's own protocol.
fn rpc_turn_is_told(told: &[chat::Event]) -> Result<(), String> {
    let ready = first_at(told, |event| matches!(event, chat::Event::Hello { ready: true, .. })).ok_or("the Thread is never told that the agent is ready")?;
    let asked = told.iter().filter(|event| matches!(event, chat::Event::User { text, .. } if text == ASKED)).count();
    need(asked == 1, || format!("the person asked once, and the agent says it again (message_start of the user); the Thread shows what was asked {asked} times: {told:?}"))?;
    let asked_at = first_at(told, |event| matches!(event, chat::Event::User { .. })).ok_or("the Thread does not show what the person asked")?;
    let answer = answer_of(told);
    need(answer == "PONG", || format!("the agent said P, then ONG, and PONG whole two times after; the Thread has {answer:?}"))?;
    let said = first_at(told, |event| matches!(event, chat::Event::Said { .. })).ok_or("the Thread is never told what the agent said")?;
    let ends = ends_of(told);
    need(ends == [chat::How::Fine], || format!("the agent ended its turn once, with turn_end and agent_end and a prompt_result that says completed; the Thread says the turns ended {ends:?}"))?;
    let done = first_at(told, |event| matches!(event, chat::Event::Done { .. })).ok_or("the turn never ends")?;
    let usage = last_usage(told);
    let cost = chat::Cost { amount: 0.00219668, currency: "USD".to_string() };
    need(usage == Some((8_175, 1_048_576, Some(cost))), || format!("the agent says the context holds 8175 of 1048576 tokens, and the cost so far is 0.00219668 dollars; the Thread says {usage:?}"))?;
    need(ready < asked_at && asked_at < said && said < done, || format!("the order is: ready, what was asked, the answer, the end; the Thread has {ready}, {asked_at}, {said}, {done}"))?;
    need(!went_wrong(told), || format!("nothing went wrong in the turn; the Thread was told of something: {told:?}"))
}

/// What the Thread can be set to, as the frames `get_available_models`, `get_available_thinking_levels`, `get_state` and `get_available_commands`
/// say: four models of one provider, of which the first is on, `high` as the level of thinking that is on, and 48 commands. The agent lists the
/// levels off, low, medium and high for this model; the Thread has `auto` as well, as omp's own ACP mode has it for the same agent (the wire
/// `omp-18.13.3-acp-handshake` lists off, auto, low, medium and high, and says of auto "Auto-detect per prompt"). The model that is on says
/// `requiresEffort` in its entry (lines 13 and 16 of the wire), so the Thread has no `off` for it (b1073, `omp_requires_effort.rs`): omp sends the lowest
/// level for `off` and goes on saying `off`.
fn rpc_settings_are_told(told: &[chat::Event]) -> Result<(), String> {
    let settings = told
        .iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Settings { items } => Some(items.clone()),
            _ => None,
        })
        .ok_or("the Thread is never told what can be changed in the session")?;
    let thinking = settings.iter().find(|setting| setting.id == "thinking").ok_or_else(|| format!("the Thread has no setting of the level of thinking: {:?}", settings.iter().map(|s| s.id.as_str()).collect::<Vec<_>>()))?;
    let levels: Vec<&str> = thinking.choices.iter().map(|choice| choice.value.as_str()).collect();
    // The new fact of b1073: this model says `requiresEffort`, so `off`, which the agent lists, is not offered (it was: off, auto, low, medium, high).
    need(levels == ["auto", "low", "medium", "high"], || format!("the levels of thinking are the named ones that the agent lists, with auto as omp's own ACP mode has it, and no off for a model that requires an effort: auto, low, medium, high; the Thread has {levels:?}"))?;
    need(
        thinking.choices.iter().any(|choice| choice.value == "auto" && choice.note == "Auto-detect per prompt"),
        || format!("auto is worded as omp words it in its ACP mode, Auto-detect per prompt; the Thread has {:?}", thinking.choices.iter().map(|choice| choice.note.as_str()).collect::<Vec<_>>()),
    )?;
    need(thinking.current == "high", || format!("the level that is on is high; the Thread says {}", thinking.current))?;
    let model = settings.iter().find(|setting| setting.id == "model").ok_or("the Thread has no setting of the model")?;
    let names: Vec<&str> = model.choices.iter().map(|choice| choice.name.as_str()).collect();
    need(names == ["model-b", "model-f", "model-h", "model-h"], || format!("the agent says its models are model-b, model-f, model-h, model-h; the Thread has {names:?}"))?;
    need(model.current_name() == "model-b", || format!("the model that is on is model-a, named model-b; the Thread says {}", model.current_name()))?;
    let commands = commands_told(told).ok_or("the Thread is never told the commands of the agent")?;
    let names: Vec<&str> = commands.iter().map(|command| command.name.as_str()).collect();
    need(names.len() == 51 && names[..48] == COMMANDS, || format!("the Thread tells the 48 commands of the agent, in the agent's order; it has {names:?}"))?;
    need(names[48..] == ["goal", "smol", "role"], || format!("after them the Thread adds the three that omp has of Cursio's own, goal, smol and role; it has {:?}", &names[48..]))?;
    let security = &commands[0];
    need(
        security.about == "Plan, run, inspect, import, and compare OMP-native security scans"
            && security.hint.as_deref() == Some("<plan|scan|status|cancel|scans|show|import|export|validate|compare|disposition>"),
        || format!("the agent words security as it does, with what it takes; the Thread has {security:?}"),
    )?;
    let switch = &commands[2];
    need(
        switch.about == "Switch model for this session only" && switch.hint.as_deref() == Some("[model]"),
        || format!("the agent words switch as it does, with what it takes; the Thread has {switch:?}"),
    )
}

/// The commands that the agent lists in its frame `available_commands_update`, by name and in its order.
const COMMANDS: [&str; 48] = [
    "security", "model", "switch", "fast", "slow", "skillful", "extended-context", "computer", "ratchet", "prewalk", "modelpreset", "effort", "advisor", "export",
    "trace", "dump", "share", "browser", "todo", "session", "jobs", "usage", "stats", "changelog", "tools", "context", "mcp", "ssh", "fresh", "compact", "shake",
    "handoff", "pin", "retry", "memory", "rename", "move", "wt", "add-dir", "remove-dir", "dirs", "marketplace", "plugins", "reload-plugins", "force",
    "forget-approvals", "autoresearch", "init",
];

fn turn_played(cassette: &Cassette) -> Result<(), String> {
    rpc_turn_is_told(&cassette.heard())
}

fn settings_played(cassette: &Cassette) -> Result<(), String> {
    rpc_settings_are_told(&cassette.heard())
}

#[test]
fn omp_in_its_own_protocol_asked_for_pong_answers_pong_once_ends_the_turn_and_tells_its_usage_and_cost() {
    rpc_turn_is_told(&Cassette::load(WIRE).heard()).unwrap_or_else(|why| panic!("{WIRE}: {why}"));
}

#[test]
fn omp_in_its_own_protocol_tells_its_models_levels_of_thinking_and_commands() {
    rpc_settings_are_told(&Cassette::load(WIRE).heard()).unwrap_or_else(|why| panic!("{WIRE}: {why}"));
}

#[test]
fn the_omp_rpc_expectations_are_red_when_the_recorded_answer_or_cost_or_level_say_another_word() {
    // The second part of the answer is in one frame (`text_delta`).
    let why = red_when_changed(WIRE, "\"delta\":\"ONG\"", "\"delta\":\"ING\"", turn_played);
    assert!(why.contains("PING"), "it names what the Thread had: {why}");
    // The usage and the cost are told after each of two requests, and the Thread reads the last: the agent's words are changed in both.
    let why = red_when_said_again_changed(WIRE, "\"cost\":0.00219668", "\"cost\":0.5", turn_played);
    assert!(why.contains("0.5"), "{why}");
    let why = red_when_said_again_changed(WIRE, "\"tokens\":8175", "\"tokens\":9000", turn_played);
    assert!(why.contains("9000"), "{why}");
    // The agent says its level, its levels and its commands more than once (the frame of the state, the answer to each question): every time.
    let why = red_when_said_again_changed(WIRE, "\"thinkingLevel\":\"high\"", "\"thinkingLevel\":\"low\"", settings_played);
    assert!(why.contains("the Thread says low"), "{why}");
    let why = red_when_said_again_changed(WIRE, "\"levels\":[\"off\",\"low\",\"medium\",\"high\"]", "\"levels\":[\"off\",\"low\",\"high\"]", settings_played);
    // The model on requires an effort (b1073), so the changed list reaches the Thread with no `off`, as `low` and `high` and the auto that the Thread adds.
    assert!(why.contains("the Thread has [\"auto\", \"low\", \"high\"]"), "{why}");
    let why = red_when_said_again_changed(WIRE, "\"name\":\"security\"", "\"name\":\"safety\"", settings_played);
    assert!(why.contains("safety"), "{why}");
    let why = red_when_said_again_changed(WIRE, "Switch model for this session only", "Switch the model", settings_played);
    assert!(why.contains("Switch the model"), "{why}");
}
