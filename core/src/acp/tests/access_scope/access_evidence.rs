//! What a person picks and what an agent says, as evidence of what a Thread may do (`engine/scope.rs`). A pick of an access that is wider than what the Thread had is the person's word for what the Thread
//! has only where the agent has it: an agent that refuses it, does not answer it, or takes it and says another gives the Thread no more than it had, and what the Thread holds and says then is what it
//! had, never the pick. A pick made while the agent is let go of is one that the agent has not been asked yet. An access that an agent says late is judged as one that it says in time, and an agent that
//! says none holds what waits. The agents here are stand-ins that say what Codex's adapter and Claude Code's say, and one that lists no mode; no agent runs, and nothing is kept outside the folders that
//! each test makes.

use super::*;

/// The modes that Claude Code's stand-in offers, narrowest first.
const OFFERS: [&str; 3] = ["default", "acceptEdits", "bypassPermissions"];

/// The agents whose adapters say their permissions, as the stand-ins of this file say them.
#[derive(Clone, Copy, Debug)]
pub(super) enum Agent {
    Codex,
    Claude,
}

pub(super) const AGENTS: [Agent; 2] = [Agent::Codex, Agent::Claude];

impl Agent {
    /// The modes that matter here, narrowest first: what the Thread had, what a session that is made again comes up in (wider than that), and what the person picks (wider than both).
    pub(super) fn ids(self) -> [&'static str; 3] {
        match self {
            Agent::Codex => ["read-only", "agent", "agent-full-access"],
            Agent::Claude => ["default", "acceptEdits", "bypassPermissions"],
        }
    }

    /// The words that the agent gives the first two of them, as the Thread says them.
    pub(super) fn names(self) -> [&'static str; 2] {
        match self {
            Agent::Codex => ["Read-only", "Auto review"],
            Agent::Claude => ["Default", "Accept Edits"],
        }
    }

    fn product(self) -> Product {
        match self {
            Agent::Codex => Product::Codex,
            Agent::Claude => Product::Claude,
        }
    }

    pub(super) fn options(self) -> Options {
        match self {
            Agent::Codex => thread_of(VendorId::Codex),
            Agent::Claude => claude(),
        }
    }

    /// What the stand-in says of its session in the mode `current`.
    pub(super) fn said(self, current: &str) -> Value {
        match self {
            Agent::Codex => said_in(current, &[]),
            Agent::Claude => claude_said(current, &OFFERS),
        }
    }

    /// A Thread of it in the session `s1` that came up in `access` and has had one turn: it can be let go of, and it waits for the next.
    pub(super) fn thread(self, access: &str) -> Talk {
        let mut talk = Talk::new(self.options());
        up_with(&mut talk, comes_back());
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": self.said(access)}));
        say(&mut talk, "hi");
        ends_turn(&mut talk, "end_turn");
        talk.heard();
        talk
    }
}

/// The agent says its options as they are now, as an update of its session.
fn says_late(talk: &mut Talk, agent: Agent, mode: &str) {
    in_session(talk, "s1", json!({"sessionUpdate": "config_option_update", "configOptions": agent.said(mode)["configOptions"]}));
}

/// A Thread of `agent` that had its first mode, was let go of, and woke in its second, which it will not leave: the agent refuses to be put back, and what waits is held, said once.
fn held_after_a_wake(agent: Agent) -> Talk {
    let [had, now, _] = agent.ids();
    let mut talk = agent.thread(had);
    wakes_saying(&mut talk, agent.said(now));
    let asked = mode_asked(&talk).expect("what the Thread had is asked of the agent again");
    assert_eq!(asked["params"]["value"], had, "{agent:?}: {asked}");
    agent_refuses(&mut talk, &asked);
    let said = access_notes(&talk.heard());
    assert!(said.len() == 1 && said[0].1, "{agent:?}: {said:?}");
    assert_eq!(prompts_sent(&talk), ["hi"], "{agent:?}");
    assert_eq!(talk.engine.queued_words(), ["again"], "{agent:?}");
    talk
}

#[test]
fn a_wider_access_that_the_person_picks_and_the_agent_will_not_keep_is_not_what_the_thread_had() {
    for agent in AGENTS {
        let [_, now, wider] = agent.ids();
        for refused in [true, false] {
            let at = format!("{agent:?}, {}", if refused { "the pick is refused" } else { "the pick is taken and another access is said" });
            let mut talk = held_after_a_wake(agent);
            talk.says(chat::Input::Set { id: "mode".into(), value: wider.into() });
            let asked = mode_asked(&talk).expect("what the person picked is asked of the agent");
            assert_eq!(asked["params"]["value"], wider, "{at}: {asked}");
            assert_eq!(prompts_sent(&talk), ["hi"], "{at}: the pick is not the agent having it");
            if refused {
                agent_refuses(&mut talk, &asked);
            } else {
                agent_takes(&mut talk, &asked, agent.said(now));
            }
            let told = talk.heard();
            assert!(access_notes(&told).is_empty(), "{at}: the hold that was said stands, and the pick is not named as what the Thread had: {told:?}");
            assert_eq!(prompts_sent(&talk), ["hi"], "{at}: what waited does not go in an access that the Thread never had: {:?}", talk.sent_methods());
            assert_eq!(talk.engine.queued_words(), ["again"], "{at}");
            // The person's word lets it go, once.
            talk.says(chat::Input::SendNow { at: 0, text: "again".into() });
            assert_eq!(prompts_sent(&talk), ["hi", "again"], "{at}");
            ends_turn(&mut talk, "end_turn");
            assert!(access_notes(&talk.heard()).is_empty(), "{at}: what the person accepted is not said again");
        }
    }
}

#[test]
fn a_wider_access_that_the_agent_does_not_answer_holds_what_waits_until_the_agent_takes_it_at_last() {
    for agent in AGENTS {
        let [_, _, wider] = agent.ids();
        let mut talk = held_after_a_wake(agent);
        talk.says(chat::Input::Set { id: "mode".into(), value: wider.into() });
        let asked = mode_asked(&talk).expect("what the person picked is asked of the agent");
        talk.later(CHANGE_WITHIN + Duration::from_secs(1));
        talk.ev(Ev::Tick);
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("did not change"))), "{agent:?}: {told:?}");
        assert!(access_notes(&told).is_empty(), "{agent:?}: the pick that was not answered is not what the Thread had: {told:?}");
        assert_eq!(prompts_sent(&talk), ["hi"], "{agent:?}: {:?}", talk.sent_methods());
        // The answer comes late and says that the agent has it: the pick is the agent's, and what waits is let go.
        agent_takes(&mut talk, &asked, agent.said(wider));
        assert_eq!(prompts_sent(&talk), ["hi", "again"], "{agent:?}");
        assert!(access_notes(&talk.heard()).is_empty(), "{agent:?}: an access that the person picked and the agent has is no change that the agent made");
    }
}

#[test]
fn a_wider_access_picked_while_the_agent_is_let_go_of_is_not_what_the_thread_had_when_the_agent_wakes_without_it() {
    for agent in AGENTS {
        let [had, now, wider] = agent.ids();
        let [had_name, now_name] = agent.names();
        let mut talk = agent.thread(had);
        talk.says(chat::Input::Sleep);
        assert_eq!(talk.sleeps, 1, "{agent:?}: the agent is let go of");
        let before = talk.sent.len();
        talk.says(chat::Input::Set { id: "mode".into(), value: wider.into() });
        assert_eq!(talk.sent.len(), before, "{agent:?}: nothing is asked of an agent that is not there");
        say(&mut talk, "again");
        assert_eq!(talk.wakes, ["s1"], "{agent:?}: and begun again for the next message");
        // The agent comes up in a mode of its own, wider than what the Thread had and narrower than the pick, and is asked for the pick.
        answers_load(&mut talk, agent.said(now));
        let asked = mode_asked(&talk).expect("what the person picked is asked of the agent that woke");
        assert_eq!(asked["params"]["value"], wider, "{agent:?}: {asked}");
        assert_eq!(prompts_sent(&talk), ["hi"], "{agent:?}: nothing goes before the agent has said what it holds");
        agent_refuses(&mut talk, &asked);
        let said = access_notes(&talk.heard());
        assert_eq!(said.len(), 1, "{agent:?}: {said:?}");
        let had_it = format!("it had {had_name}");
        assert!(said[0].1 && said[0].0.contains(now_name) && said[0].0.contains(&had_it), "{agent:?}: it holds, and says what the agent has and what the Thread had: {said:?}");
        assert_eq!(prompts_sent(&talk), ["hi"], "{agent:?}: {:?}", talk.sent_methods());
        // The person picks the access that the agent has: that is their word for it, and what waited goes.
        talk.says(chat::Input::Set { id: "mode".into(), value: now.into() });
        assert_eq!(prompts_sent(&talk), ["hi", "again"], "{agent:?}");
    }
}

#[test]
fn a_wider_access_that_nobody_answered_when_the_account_was_switched_is_not_asked_of_the_new_account_and_what_waited_is_held_where_it_refuses_what_the_thread_had() {
    for (n, agent) in AGENTS.into_iter().enumerate() {
        let [had, now, wider] = agent.ids();
        let [had_name, now_name] = agent.names();
        let at = format!("{agent:?}");
        let profiles = Profiles::new(&format!("access-account-pick-{n}"), agent.product());
        let mut talk = Talk::new(agent.options());
        talk.engine.watch_account(profiles.base.clone(), agent.product(), Some(profiles.dir("alpha")));
        talk.up_saying(agent.said(had));
        talk.heard();
        // The person widens the access, and the agent has not answered when the account is changed.
        talk.says(chat::Input::Set { id: "mode".into(), value: wider.into() });
        assert!(mode_asked(&talk).is_some(), "{at}: asked of the session that is left");
        profiles.switch_to("work");
        say(&mut talk, "and then this");
        assert_eq!(talk.restarts, 1, "{at}: the agent is begun again for the account that is in use");
        talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
        // Mended to the new fact: a wider access that nobody answered is taken back when the agent is begun again for the account, as when it is begun again for itself (`scope_drops_unanswered_pick`). The pick
        // was carried and asked of the session of the other account, and an account that took it gave the Thread an access that no agent had confirmed; it is asked for what the Thread had now.
        let told = talk.heard();
        let unanswered = notes(&told).into_iter().filter(|(text, bad)| *bad && text.contains("did not change") && text.contains("no answer")).count();
        assert_eq!(unanswered, 1, "{at}: the pick is said not to have changed, once: {told:?}");
        // The session of the other account comes up in a mode of its own, and what the Thread had is asked of it.
        comes_up(&mut talk, "s2", agent.said(now));
        let asked = mode_asked(&talk).expect("what the Thread had is asked of the session of the other account");
        assert_eq!(asked["params"]["value"], had, "{at}: {asked}");
        assert!(
            !talk.sent.iter().any(|sent| sent["method"] == "session/set_config_option" && sent["params"]["sessionId"] == "s2" && sent["params"]["value"] == wider),
            "{at}: the pick that nobody answered is not asked of the session of the other account: {:?}",
            talk.sent_methods()
        );
        assert!(prompts_sent(&talk).is_empty(), "{at}: the turn that waited for the account does not begin before the agent has the access: {:?}", talk.sent_methods());
        agent_refuses(&mut talk, &asked);
        let told = talk.heard();
        let said = access_notes(&told);
        assert_eq!(said.len(), 1, "{at}: {told:?}");
        let had_it = format!("it had {had_name}");
        assert!(said[0].1 && said[0].0.contains(now_name) && said[0].0.contains(&had_it), "{at}: {said:?}");
        assert!(prompts_sent(&talk).is_empty(), "{at}: the pick that was not kept is not an access that the Thread had: {:?}", talk.sent_methods());
        // The person's word lets it go, in the session of the other account.
        talk.says(chat::Input::Set { id: "mode".into(), value: now.into() });
        let prompt = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").expect("the turn that waited began");
        assert_eq!((prompt["params"]["sessionId"].as_str(), prompt["params"]["prompt"][0]["text"].as_str()), (Some("s2"), Some("and then this")), "{at}: {prompt}");
    }
}

#[test]
fn an_agent_that_says_no_access_when_it_wakes_is_judged_by_each_access_that_it_says_later() {
    for agent in AGENTS {
        let [had, now, _] = agent.ids();
        let [had_name, now_name] = agent.names();
        let mut no_value = agent.said(now);
        no_value["configOptions"][0].as_object_mut().expect("an option").remove("currentValue");
        let mut talk = agent.thread(had);
        wakes_saying(&mut talk, no_value);
        let asked = mode_asked(&talk).expect("what the Thread had is asked of the agent again");
        agent_refuses(&mut talk, &asked);
        let said = access_notes(&talk.heard());
        assert!(said.len() == 1 && said[0].1 && said[0].0.contains("does not say what access") && said[0].0.contains(had_name), "{agent:?}: {said:?}");
        assert_eq!(prompts_sent(&talk), ["hi"], "{agent:?}");
        // It says an access that is wider than what the Thread had, late: that is said by name, and what waits stays.
        says_late(&mut talk, agent, now);
        let said = access_notes(&talk.heard());
        assert!(said.len() == 1 && said[0].1 && said[0].0.contains(now_name) && said[0].0.contains(had_name), "{agent:?}: {said:?}");
        assert_eq!(prompts_sent(&talk), ["hi"], "{agent:?}: a wider access that is said late holds what waits as one that is said in time");
        // It says the access that the Thread had: that lets what waits go, with nothing to say.
        says_late(&mut talk, agent, had);
        assert_eq!(prompts_sent(&talk), ["hi", "again"], "{agent:?}");
        assert!(access_notes(&talk.heard()).is_empty(), "{agent:?}");
    }
}

#[test]
fn an_agent_that_lists_no_modes_when_it_wakes_keeps_what_waits_held_whatever_the_person_picks_until_it_takes_it() {
    // The older way of saying it, and a session that lists no modes: nothing of its access is said, and what the Thread had is asked of it again.
    let mut talk = woken_saying(json!({"sessionId": "s1"}));
    let asked = mode_set(&talk).expect("what the Thread had is asked of the agent again, by the older request");
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "error": {"code": -32602, "message": "no such mode"}}));
    let said = access_notes(&talk.heard());
    assert!(said.len() == 1 && said[0].1 && said[0].0.contains("does not say what access") && said[0].0.contains("read-only"), "{said:?}");
    // The person picks a wider access and the agent refuses that too: the hold stands as it was said, of what the Thread had.
    talk.says(chat::Input::Set { id: "mode".into(), value: "agent-full-access".into() });
    let wider = mode_set(&talk).expect("what the person picked is asked of the agent");
    assert_eq!(wider["params"]["modeId"], "agent-full-access", "{wider}");
    talk.hears(json!({"jsonrpc": "2.0", "id": wider["id"], "error": {"code": -32602, "message": "no such mode"}}));
    let told = talk.heard();
    assert!(access_notes(&told).is_empty(), "the pick is not named as what the Thread had: {told:?}");
    assert_eq!(prompts_sent(&talk), ["hi"], "{:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["again"]);
    // The agent that takes the pick when it is asked again has it, and what waited goes.
    talk.says(chat::Input::Set { id: "mode".into(), value: "agent-full-access".into() });
    let again = mode_set(&talk).expect("asked once more");
    talk.hears(json!({"jsonrpc": "2.0", "id": again["id"], "result": {}}));
    assert_eq!(prompts_sent(&talk), ["hi", "again"]);
}
