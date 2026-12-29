//! What a Thread asks of OpenCode, Hermes and dsh when a person picks a value of a setting twice before the agent has answered, or picks two settings one after the other (the model, then how hard
//! it thinks). The values and the ids are the agents' own, from the lists in their recorded starts. `settings_parity` holds one change at a time against every agent; what is added here is the
//! frames and the chips of CHANGES THAT OVERLAP: each is asked in the order it was chosen, the chip shows the last choice while it waits, a refusal puts the chip back where the agent is (not
//! on a value that the agent never took), and an old word of the agent's, or an answer that comes out of order, does not move it. The answers are made up; the frames are the engine's own.

use super::*;

/// One agent as its recorded start says it, and the two settings of it that a person moves.
struct Agent {
    label: &'static str,
    card: VendorId,
    /// The recording that holds the answer to `initialize` and the first answer to `session/new` with its options.
    file: &'static str,
    /// The setting that is picked twice in a row, and the one that is picked after it, by the ids that the agent gives them.
    first: &'static str,
    second: &'static str,
}

const AGENTS: [Agent; 4] = [
    Agent { label: "OpenCode 2.4.5", card: VendorId::OpenCode, file: "core/src/vendors/traces/opencode/opencode_helpers.jsonl", first: "model", second: "effort" },
    Agent { label: "OpenCode 1.19.5", card: VendorId::OpenCode, file: "core/src/acp/tests/captures/opencode-1.19.5-long-command.jsonl", first: "model", second: "mode" },
    Agent { label: "Hermes 1.0.0", card: VendorId::Hermes, file: "core/src/acp/tests/captures/hermes-1.0.0-edit.jsonl", first: "edit_approval_policy", second: "reasoning_effort" },
    Agent { label: "dsh 0.0.1", card: VendorId::Dsh, file: "core/src/acp/tests/wires/dsh-0.0.1-handshake.jsonl", first: "model", second: "reasoning_effort" },
];

/// A Thread of the agent, begun as its recording says: its answer to `initialize`, then its answer to `session/new`. The Thread, and that answer.
fn up_on(agent: &Agent) -> (Talk, Value) {
    let (answer, mut session) = start_of(agent.file);
    assert!(!answer.is_null() && !session.is_null(), "{}: the recording holds both answers", agent.label);
    session["sessionId"] = json!("s1");
    let mut talk = Talk::new(Options { command: line_of(agent.card), ..chatty() });
    talk.ev(Ev::Start);
    let hello = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": hello, "result": answer}));
    let new = talk.sent.iter().find(|sent| sent["method"] == "session/new").expect("a session was asked for")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": new, "result": session.clone()}));
    talk.heard();
    (talk, session)
}

/// What the agent lists for the option `id` in `session`: the value it is at and the values of its list, in its order, each once (the groups of a list made one).
fn listed(session: &Value, id: &str) -> (String, Vec<String>) {
    let option = session["configOptions"]
        .as_array()
        .expect("a list of options")
        .iter()
        .find(|option| option["id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("the start lists {id}"));
    let mut values: Vec<String> = Vec::new();
    for entry in option["options"].as_array().expect("a list of values") {
        let items: Vec<&Value> = match entry["options"].as_array() {
            Some(group) => group.iter().collect(),
            None => vec![entry],
        };
        for item in items {
            let value = item["value"].as_str().expect("a value").to_string();
            if !values.contains(&value) {
                values.push(value);
            }
        }
    }
    (option["currentValue"].as_str().expect("a current value").to_string(), values)
}

/// The first value of the agent's list for `id` that is none of `not`.
fn other_than(session: &Value, id: &str, not: &[&str]) -> String {
    let (_, values) = listed(session, id);
    values.into_iter().find(|value| !not.contains(&value.as_str())).unwrap_or_else(|| panic!("{id} lists a value besides {not:?}"))
}

/// The options of `session` as the agent has them when the settings of `now` (an id and a value each) are at those values.
fn options_with(session: &Value, now: &[(&str, &str)]) -> Value {
    let mut options = session["configOptions"].clone();
    for option in options.as_array_mut().expect("a list of options") {
        if let Some((_, value)) = now.iter().find(|(id, _)| option["id"].as_str() == Some(*id)) {
            option["currentValue"] = json!(value);
        }
    }
    options
}

/// The person picks `value` for `id`: the number of the request that asks the agent for it, which is the one frame that goes.
fn pick(talk: &mut Talk, id: &str, value: &str) -> u64 {
    let sent = talk.sent.len();
    talk.says(chat::Input::Set { id: id.into(), value: value.into() });
    assert_eq!(talk.sent.len(), sent + 1, "choosing {value} for {id} asks the agent once: {:?}", &talk.sent[sent..]);
    last_id(talk)
}

/// The agent refuses request `call`, for `why`, and what the window is told of it.
fn refuses(talk: &mut Talk, call: u64, why: &str) -> Vec<chat::Event> {
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": why}}));
    talk.heard()
}

/// The agent takes request `call` and says its options as they stand.
fn takes(talk: &mut Talk, call: u64, options: Value) -> Vec<chat::Event> {
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {"configOptions": options}}));
    talk.heard()
}

/// The notes that say a change did not happen.
fn red(told: &[chat::Event]) -> Vec<String> {
    notes(told).into_iter().filter(|(_, bad)| *bad).map(|(text, _)| text).collect()
}

/// What the agent is asked, for a change of `id` to `value`: its own method with its own words.
fn asks_for(frame: &Value, id: &str, value: &str) -> bool {
    frame["method"] == "session/set_config_option" && frame["params"] == json!({"sessionId": "s1", "configId": id, "value": value})
}

#[test]
fn two_picks_of_one_setting_that_the_agent_refuses_leave_the_chip_where_the_agent_is() {
    for agent in &AGENTS {
        let (mut talk, session) = up_on(agent);
        let (now, _) = listed(&session, agent.first);
        let one = other_than(&session, agent.first, &[now.as_str()]);
        let two = other_than(&session, agent.first, &[now.as_str(), one.as_str()]);
        let before = talk.sent.len();
        let (a, b) = (pick(&mut talk, agent.first, &one), pick(&mut talk, agent.first, &two));
        assert!(asks_for(&talk.sent[before], agent.first, &one), "{}: the first pick is asked as chosen: {}", agent.label, talk.sent[before]);
        assert!(asks_for(&talk.sent[before + 1], agent.first, &two), "{}: the second pick is asked as chosen: {}", agent.label, talk.sent[before + 1]);
        assert_eq!(picked_now(&mut talk, agent.first), two, "{}: the chip shows the last choice while both wait", agent.label);

        // The first is refused while the second waits: the chip stays on the choice that is still to be answered, and the Thread says what was refused.
        let told = refuses(&mut talk, a, "not on this plan");
        let said = red(&told);
        assert!(said.len() == 1 && said[0].contains(agent.first) && said[0].contains(&one) && said[0].contains("not on this plan"), "{}: {said:?}", agent.label);
        assert_eq!(picked_now(&mut talk, agent.first), two, "{}: the refusal of the first leaves the second choice on the chip", agent.label);

        // The second is refused too: the agent took neither, so the chip is where the agent is and not on the value in between.
        let told = refuses(&mut talk, b, "not on this plan");
        let said = red(&told);
        assert!(said.len() == 1 && said[0].contains(&two) && said[0].contains("not on this plan"), "{}: {said:?}", agent.label);
        assert_eq!(picked_now(&mut talk, agent.first), now, "{}: both were refused, so the setting is at what the agent had", agent.label);
        assert_eq!(talk.sent.len(), before + 2, "{}: nothing else was asked of the agent", agent.label);
    }
}

#[test]
fn a_pick_refused_after_a_newer_one_of_the_setting_was_taken_leaves_what_the_agent_took() {
    for agent in &AGENTS {
        let (mut talk, session) = up_on(agent);
        let (now, _) = listed(&session, agent.first);
        let one = other_than(&session, agent.first, &[now.as_str()]);
        let two = other_than(&session, agent.first, &[now.as_str(), one.as_str()]);
        let (a, b) = (pick(&mut talk, agent.first, &one), pick(&mut talk, agent.first, &two));
        // An agent that answers out of order says the newer pick first.
        let told = takes(&mut talk, b, options_with(&session, &[(agent.first, two.as_str())]));
        assert!(red(&told).is_empty(), "{}: {told:?}", agent.label);
        assert_eq!(picked_now(&mut talk, agent.first), two, "{}: the agent took the second pick", agent.label);
        // The refusal of the older one comes after it: the agent is at the second, whatever the setting was before the first.
        let told = refuses(&mut talk, a, "not on this plan");
        let said = red(&told);
        assert!(said.len() == 1 && said[0].contains(&one), "{}: the refusal of the older pick is said: {said:?}", agent.label);
        assert_eq!(picked_now(&mut talk, agent.first), two, "{}: and the chip stays on what the agent took", agent.label);
    }
}

#[test]
fn a_pick_of_one_setting_and_then_of_another_go_in_that_order_and_each_chip_follows_its_own_answer() {
    for agent in &AGENTS {
        let (mut talk, session) = up_on(agent);
        let ((first_now, first_listed), (second_now, second_listed)) = (listed(&session, agent.first), listed(&session, agent.second));
        let one = other_than(&session, agent.first, &[first_now.as_str()]);
        let two = other_than(&session, agent.second, &[second_now.as_str()]);
        let before = talk.sent.len();
        let (a, b) = (pick(&mut talk, agent.first, &one), pick(&mut talk, agent.second, &two));
        assert!(asks_for(&talk.sent[before], agent.first, &one), "{}: {}", agent.label, talk.sent[before]);
        assert!(asks_for(&talk.sent[before + 1], agent.second, &two), "{}: {}", agent.label, talk.sent[before + 1]);

        // The agent says again what it knew before it took either: its whole list, as it was recorded. That is no undoing of what was chosen.
        talk.update(json!({"sessionUpdate": "config_option_update", "configOptions": session["configOptions"].clone()}));
        assert_eq!(picked_now(&mut talk, agent.first), one, "{}: an old word leaves the first choice", agent.label);
        assert_eq!(picked_now(&mut talk, agent.second), two, "{}: and the second", agent.label);

        // The first is refused and the second taken: each chip follows the answer of its own request.
        let told = refuses(&mut talk, a, "not on this plan");
        let said = red(&told);
        assert!(said.len() == 1 && said[0].contains(agent.first) && said[0].contains(&one), "{}: {said:?}", agent.label);
        let told = takes(&mut talk, b, options_with(&session, &[(agent.second, two.as_str())]));
        assert!(red(&told).is_empty(), "{}: the second was taken: {told:?}", agent.label);

        // What the window can choose among is what the agent lists, and each chip is on a value of its list.
        let items = settings_now(&mut talk);
        for (id, at, values) in [(agent.first, &first_now, &first_listed), (agent.second, &two, &second_listed)] {
            let setting = items.iter().find(|setting| setting.id == id).unwrap_or_else(|| panic!("{}: the window has {id}", agent.label));
            assert_eq!(&setting.current, at, "{}: {id}", agent.label);
            let offered: Vec<&String> = setting.choices.iter().map(|choice| &choice.value).collect();
            assert_eq!(offered, values.iter().collect::<Vec<_>>(), "{}: {id}: the choices are the agent's list", agent.label);
        }
        assert_eq!(talk.sent.len(), before + 2, "{}: nothing else was asked of the agent", agent.label);
    }
}

/// The clock of the engine goes on by `by` and the engine is ticked, as the minutes of a person's picks go.
fn after(talk: &mut Talk, by: std::time::Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

#[test]
fn of_three_picks_the_one_that_got_no_answer_in_time_leaves_the_others_as_the_agent_answers_them() {
    for agent in &AGENTS {
        let (mut talk, session) = up_on(agent);
        // A setting that has room for three picks, and the value it is at.
        let id = [agent.first, agent.second]
            .into_iter()
            .find(|id| listed(&session, id).1.len() >= 4)
            .unwrap_or_else(|| panic!("{}: a setting lists four values", agent.label));
        let (now, _) = listed(&session, id);
        let one = other_than(&session, id, &[now.as_str()]);
        let two = other_than(&session, id, &[now.as_str(), one.as_str()]);
        let three = other_than(&session, id, &[now.as_str(), one.as_str(), two.as_str()]);
        let _first = pick(&mut talk, id, &one);
        after(&mut talk, std::time::Duration::from_secs(10));
        let second = pick(&mut talk, id, &two);
        after(&mut talk, std::time::Duration::from_secs(10));
        let third = pick(&mut talk, id, &three);

        // The first has had its time and no answer: the Thread says so, and the chip stays on the pick that is last and still waits.
        after(&mut talk, crate::acp::engine::CHANGE_WITHIN - std::time::Duration::from_secs(19));
        let said = red(&talk.heard());
        assert!(said.len() == 1 && said[0].contains(&one) && said[0].contains("no answer"), "{}: {said:?}", agent.label);
        assert_eq!(picked_now(&mut talk, id), three, "{}: the third pick stands while it waits", agent.label);

        // The agent took the second, and then refused the third: it is at the second, not at what it was before the first.
        takes(&mut talk, second, options_with(&session, &[(id, two.as_str())]));
        assert_eq!(picked_now(&mut talk, id), three, "{}: the third pick stands over the word of the second", agent.label);
        let said = red(&refuses(&mut talk, third, "not on this plan"));
        assert!(said.len() == 1 && said[0].contains(&three), "{}: {said:?}", agent.label);
        assert_eq!(picked_now(&mut talk, id), two, "{}: the agent is at the value of the second pick", agent.label);
    }
}
