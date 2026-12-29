//! What a Thread of Claude Code and of Codex asks of the agent when a person picks a model and an effort one after the other, and what its chips say when the agent
//! refuses one of the picks, lists other levels of effort for the model it took, or says a value late that it held before. In both adapters the levels of effort depend on
//! the model (a model that has fewer levels is listed with its own, and the effort moves to one of them), so these are sequences that the chips of independent options
//! never meet (`live_chip_sequences`). The lists are the ones each adapter said when its session began; the answers are made of the same lists, with the model and the
//! levels of the other model.

use super::*;

/// One of the two agents: the line that starts it, what it said when its session began, and the levels of effort that two of its models list.
pub(super) struct Agent {
    pub(super) name: &'static str,
    pub(super) options: fn() -> Options,
    pub(super) heard: fn() -> Heard,
    /// The id of its option for the effort.
    pub(super) effort: &'static str,
    /// The model that the session begins on, and another one that lists fewer levels.
    pub(super) model: &'static str,
    pub(super) other: &'static str,
    /// The effort that the session begins on: a level that `other` does not list.
    pub(super) began_on: &'static str,
    /// The levels that `model` lists, and those that `other` lists.
    pub(super) wide: &'static [&'static str],
    pub(super) narrow: &'static [&'static str],
}

/// Claude Code's start with the effort on its highest level, which the smaller models do not have.
fn claude_session() -> Heard {
    let mut heard = heard_in(CLAUDE_WIRE);
    heard.session["configOptions"] = listing(&heard.session["configOptions"], "opus", "effort", "max", &["low", "medium", "high", "xhigh", "max"]);
    heard
}

/// Codex's start as it was read from a model that has levels of effort (`vendors/fixtures/codex.json`); the recording of the pinned adapter was made on a model that has none.
fn codex_session() -> Heard {
    let mut heard = heard_in(CODEX_WIRE);
    let path = crate::testkit::tree::root().join("core/src/vendors/fixtures/codex.json");
    let mut session: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("the fixture is there")).expect("JSON");
    session.as_object_mut().expect("an object").remove("_facts");
    session["sessionId"] = json!("s1");
    heard.session = session;
    heard
}

pub(super) const AGENTS: [Agent; 2] = [
    Agent {
        name: "Claude Code",
        options: claude_options,
        heard: claude_session,
        effort: "effort",
        model: "opus",
        other: "sonnet",
        began_on: "max",
        wide: &["low", "medium", "high", "xhigh", "max"],
        narrow: &["low", "medium", "high"],
    },
    Agent {
        name: "Codex",
        options: codex_options,
        heard: codex_session,
        effort: "reasoning_effort",
        model: "model-a",
        other: "model-b",
        began_on: "ultra",
        wide: &["low", "medium", "high", "xhigh", "max", "ultra"],
        narrow: &["low", "medium", "high"],
    },
];

/// The options of a session as its agent lists them when it holds `model` and `effort` and offers `levels` of effort.
pub(super) fn listing(options: &Value, model: &str, effort_id: &str, effort: &str, levels: &[&str]) -> Value {
    let mut options = options.clone();
    for option in options.as_array_mut().expect("a list of options") {
        if option["id"] == "model" {
            option["currentValue"] = json!(model);
        } else if option["id"] == effort_id {
            option["currentValue"] = json!(effort);
            let kept: Vec<Value> = option["options"].as_array().expect("levels").iter().filter(|level| levels.iter().any(|name| level["value"] == *name)).cloned().collect();
            option["options"] = json!(kept);
        }
    }
    options
}

pub(super) fn up(agent: &Agent) -> Talk {
    begun((agent.options)(), &(agent.heard)())
}

pub(super) fn full_list(agent: &Agent) -> Value {
    (agent.heard)().session["configOptions"].clone()
}

#[test]
fn a_model_and_an_effort_picked_one_after_the_other_go_out_as_two_requests_in_that_order_for_the_session() {
    for agent in AGENTS {
        let mut talk = up(&agent);
        let from = talk.sent.len();
        set(&mut talk, "model", agent.other);
        set(&mut talk, agent.effort, "low");
        let sent = out_since(&talk, from);
        let words: Vec<(&str, &str, Value)> = sent.iter().map(|(method, params)| (method.as_str(), params["configId"].as_str().unwrap_or_default(), params["value"].clone())).collect();
        assert_eq!(
            words,
            [("session/set_config_option", "model", json!(agent.other)), ("session/set_config_option", agent.effort, json!("low"))],
            "{}: the picks are asked in the order they were made, and nothing else is",
            agent.name
        );
        assert!(sent.iter().all(|(_, params)| params["sessionId"] == "s1"), "{}: each names the session: {sent:?}", agent.name);
        assert_eq!(chip(&mut talk, "model").0, agent.other, "{}: the chip shows the pick at once", agent.name);
        assert_eq!(chip(&mut talk, agent.effort).0, "low", "{}", agent.name);
    }
}

#[test]
fn a_mode_and_a_model_are_asked_as_options_though_both_adapters_list_them_the_older_way_too() {
    // The two recordings list `modes` and `models` as well as `configOptions`: what a pick of a window goes out as is the option's request, and the older requests are never made.
    let cases = [
        ("Claude Code", claude_options as fn() -> Options, CLAUDE_WIRE, vec![("mode", "plan"), ("model", "haiku")]),
        ("Codex", codex_options as fn() -> Options, CODEX_WIRE, vec![("mode", "read-only"), ("collaboration_mode", "plan"), ("model", "gpt-6.2-sol")]),
    ];
    for (name, options, wire, picks) in cases {
        let mut talk = begun(options(), &heard_in(wire));
        let from = talk.sent.len();
        for (id, value) in &picks {
            set(&mut talk, id, value);
        }
        let methods: Vec<String> = out_since(&talk, from).into_iter().map(|(method, _)| method).collect();
        assert_eq!(methods, vec!["session/set_config_option"; picks.len()], "{name}: {methods:?}");
        let ids: Vec<String> = asked(&talk, from).into_iter().map(|(_, id, _)| id).collect();
        assert_eq!(ids, picks.iter().map(|(id, _)| id.to_string()).collect::<Vec<_>>(), "{name}");
    }
}

#[test]
fn the_levels_the_agent_lists_for_the_model_it_took_are_what_is_offered_and_a_level_it_dropped_is_never_asked() {
    for agent in AGENTS {
        let mut talk = up(&agent);
        let full = full_list(&agent);
        set(&mut talk, "model", agent.other);
        let call = last_id(&talk);
        answer(&mut talk, call, listing(&full, agent.other, agent.effort, "high", agent.narrow));
        assert_eq!(chip(&mut talk, agent.effort), ("high".to_string(), levels(agent.narrow)), "{}: the effort is the agent's, and so are the levels", agent.name);
        assert_eq!(chip(&mut talk, "model").0, agent.other, "{}", agent.name);
        // The level that the session began on is one the model does not list: the window has no such choice, and a pick of it asks the agent nothing.
        let from = talk.sent.len();
        set(&mut talk, agent.effort, agent.began_on);
        assert!(out_since(&talk, from).is_empty(), "{}: a level that the agent dropped is not asked of it: {:?}", agent.name, out_since(&talk, from));
        assert_eq!(chip(&mut talk, agent.effort).0, "high", "{}", agent.name);
        set(&mut talk, agent.effort, "medium");
        assert_eq!(asked(&talk, from).len(), 1, "{}: a level that it lists is asked", agent.name);
    }
}

#[test]
fn an_effort_that_the_agent_refuses_goes_back_to_what_the_agent_holds_and_not_to_what_the_chip_said_when_it_was_asked() {
    for agent in AGENTS {
        let mut talk = up(&agent);
        let full = full_list(&agent);
        set(&mut talk, "model", agent.other);
        let model_call = last_id(&talk);
        set(&mut talk, agent.effort, "low");
        let effort_call = last_id(&talk);
        // The agent takes the model first and moves the effort to a level that the model has (the level the session began on is not one of them).
        answer(&mut talk, model_call, listing(&full, agent.other, agent.effort, "high", agent.narrow));
        talk.heard();
        // Then it refuses the pick that was asked of it while it still held the old model.
        refuse(&mut talk, effort_call, "Unsupported reasoning effort low");
        let told = talk.heard();
        assert!(notes(&told).iter().any(|(_, bad)| *bad), "{}: the Thread says in red that the effort did not change: {told:?}", agent.name);
        assert_eq!(
            chip(&mut talk, agent.effort),
            ("high".to_string(), levels(agent.narrow)),
            "{}: the chip says the effort that the agent holds, never the level it began on ({}), which the model does not list now",
            agent.name,
            agent.began_on
        );
        assert_eq!(chip(&mut talk, "model").0, agent.other, "{}", agent.name);
    }
}

#[test]
fn a_model_that_is_refused_leaves_the_model_where_it_was_and_the_effort_asked_behind_it_is_the_agents_to_say() {
    for agent in AGENTS {
        let mut talk = up(&agent);
        let full = full_list(&agent);
        set(&mut talk, "model", agent.other);
        let model_call = last_id(&talk);
        set(&mut talk, agent.effort, "low");
        let effort_call = last_id(&talk);
        refuse(&mut talk, model_call, "That model is not available");
        assert_eq!(chip(&mut talk, "model").0, agent.model, "{}: the model goes back", agent.name);
        assert_eq!(chip(&mut talk, agent.effort).0, "low", "{}: the pick that waits is still the person's", agent.name);
        answer(&mut talk, effort_call, listing(&full, agent.model, agent.effort, "low", agent.wide));
        assert_eq!(chip(&mut talk, agent.effort), ("low".to_string(), levels(agent.wide)), "{}", agent.name);
        assert_eq!(chip(&mut talk, "model").0, agent.model, "{}", agent.name);
    }
}

#[test]
fn a_list_that_still_names_the_old_model_and_levels_is_no_undoing_of_the_pick_and_the_answer_decides() {
    for agent in AGENTS {
        let mut talk = up(&agent);
        let full = full_list(&agent);
        let from = talk.sent.len();
        set(&mut talk, "model", agent.other);
        let call = last_id(&talk);
        // The agent says its options as it held them before it took the change.
        update(&mut talk, listing(&full, agent.model, agent.effort, agent.began_on, agent.wide));
        assert_eq!(chip(&mut talk, "model").0, agent.other, "{}: the pick stands while the change waits", agent.name);
        assert_eq!(chip(&mut talk, agent.effort), (agent.began_on.to_string(), levels(agent.wide)), "{}: the effort that nobody moved is the agent's word", agent.name);
        answer(&mut talk, call, listing(&full, agent.other, agent.effort, "high", agent.narrow));
        assert_eq!(chip(&mut talk, "model").0, agent.other, "{}", agent.name);
        assert_eq!(chip(&mut talk, agent.effort), ("high".to_string(), levels(agent.narrow)), "{}: the answer is what the agent holds", agent.name);
        assert_eq!(asked(&talk, from).len(), 1, "{}: nothing was asked again of the agent for it", agent.name);
    }
}

#[test]
fn an_effort_that_the_model_brings_is_a_chip_from_the_answer_that_lists_it_and_not_before() {
    // The recording of the pinned adapter was made on a model with no levels of effort: its start lists none, and the Thread draws none.
    let heard = heard_in(CODEX_WIRE);
    let mut talk = begun(codex_options(), &heard);
    assert!(settings_now(&mut talk).iter().all(|item| item.id != "reasoning_effort"), "no effort chip where the agent lists none");
    let from = talk.sent.len();
    set(&mut talk, "reasoning_effort", "high");
    assert!(out_since(&talk, from).is_empty(), "a chip that is not there asks the agent nothing: {:?}", out_since(&talk, from));
    set(&mut talk, "model", "gpt-6.2-sol");
    let call = last_id(&talk);
    // What the adapter lists when the model it took has levels: the option of the category `thought_level`, with the model's own levels.
    let mut options = listing(&heard.session["configOptions"], "gpt-6.2-sol", "reasoning_effort", "medium", &[]);
    let effort_levels = ["low", "medium", "high", "xhigh", "max", "ultra"];
    options.as_array_mut().expect("a list").push(json!({
        "id": "reasoning_effort", "name": "Reasoning effort", "category": "thought_level", "type": "select", "currentValue": "medium",
        "options": effort_levels.iter().map(|level| json!({"value": level, "name": level})).collect::<Vec<_>>(),
    }));
    answer(&mut talk, call, options);
    assert_eq!(chip(&mut talk, "reasoning_effort"), ("medium".to_string(), levels(&effort_levels)));
    let from = talk.sent.len();
    set(&mut talk, "reasoning_effort", "ultra");
    assert_eq!(asked(&talk, from).iter().map(|(_, id, value)| (id.as_str(), value.clone())).collect::<Vec<_>>(), [("reasoning_effort", json!("ultra"))]);
}
