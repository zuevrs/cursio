//! What the chips of a Thread (the model, how hard it thinks, the mode) say while an agent tells a value late, twice, with nothing in it or for another session. A person's
//! choice is theirs until the agent answers the change; an update that names no option says nothing of them; an update that changes nothing is no news. Each sequence is data:
//! what the person picked and what the agent said, in order, and what the chips say after it. A Thread that came later is asked (`settings_now`), so what is read is what a
//! window would draw.

use super::*;

/// The options of an agent that has the three chips a person moves, with the values that its session holds now.
fn agent(model: &str, thinking: &str, mode: &str) -> Value {
    json!({"configOptions": [
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": mode, "options": [
            {"value": "default", "name": "Default"}, {"value": "plan", "name": "Plan"}, {"value": "accept", "name": "Accept edits"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": model, "options": [
            {"value": "m1", "name": "Model One"}, {"value": "m2", "name": "Model Two"}, {"value": "m3", "name": "Model Three"}]},
        {"id": "thinking", "name": "Thinking", "category": "thought_level", "type": "select", "currentValue": thinking, "options": [
            {"value": "low", "name": "Low"}, {"value": "high", "name": "High"}]},
    ]})
}

/// What the agent says on its own, one step of a sequence.
#[derive(Clone, Copy)]
enum Said {
    /// Its options as `config_option_update` lists them: the model, the effort and the mode that they hold.
    Options(&'static str, &'static str, &'static str),
    /// The mode that it names by itself (`current_mode_update`).
    Mode(&'static str),
    /// An update of its options that lists none.
    NoOptions,
}

/// A Thread of that agent at `m1`, `low` and `default`, and the numbers of the requests that the person's picks made, in order.
struct Rig {
    talk: Talk,
    picks: Vec<u64>,
}

impl Rig {
    fn up() -> Rig {
        let mut talk = Talk::new(chatty());
        talk.up_saying(agent("m1", "low", "default"));
        talk.heard();
        Rig { talk, picks: Vec::new() }
    }

    fn pick(&mut self, id: &str, value: &str) {
        self.talk.says(chat::Input::Set { id: id.into(), value: value.into() });
        self.picks.push(last_id(&self.talk));
    }

    fn says(&mut self, said: Said) {
        match said {
            Said::Options(model, thinking, mode) => {
                self.talk.update(json!({"sessionUpdate": "config_option_update", "configOptions": agent(model, thinking, mode)["configOptions"]}));
            }
            Said::Mode(mode) => self.talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": mode})),
            Said::NoOptions => self.talk.update(json!({"sessionUpdate": "config_option_update", "configOptions": []})),
        }
    }

    /// The agent answers the `nth` pick of the person with its options as they stand then.
    fn answers(&mut self, nth: usize, model: &str, thinking: &str, mode: &str) {
        let options = agent(model, thinking, mode)["configOptions"].clone();
        self.talk.hears(json!({"jsonrpc": "2.0", "id": self.picks[nth], "result": {"configOptions": options}}));
    }

    /// What the model, the effort and the mode say, as a window that came now would be told.
    fn chips(&mut self) -> [String; 3] {
        let items = settings_now(&mut self.talk);
        ["model", "thinking", "mode"].map(|id| items.iter().find(|item| item.id == id).map(|item| item.current.clone()).unwrap_or_default())
    }
}

fn said(values: [&str; 3]) -> [String; 3] {
    values.map(str::to_string)
}

/// How many times the window was told its settings in what it heard.
fn settings_told_times(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Settings { .. })).count()
}

#[test]
fn a_value_the_agent_says_after_a_pick_that_the_person_moved_off_never_puts_it_back() {
    // (what moved, the pick, what the agent says before it has answered, what the chips say meanwhile and after the answer)
    type Case = (&'static str, (&'static str, &'static str), Said, [&'static str; 3]);
    let cases: [Case; 4] = [
        ("the model by its options", ("model", "m2"), Said::Options("m1", "low", "default"), ["m2", "low", "default"]),
        ("the effort by its options", ("thinking", "high"), Said::Options("m1", "low", "default"), ["m1", "high", "default"]),
        ("the mode by its options", ("mode", "plan"), Said::Options("m1", "low", "default"), ["m1", "low", "plan"]),
        ("the mode by its name", ("mode", "plan"), Said::Mode("default"), ["m1", "low", "plan"]),
    ];
    for (what, (id, value), says, chips) in cases {
        let mut rig = Rig::up();
        rig.pick(id, value);
        rig.says(says);
        assert_eq!(rig.chips(), said(chips), "{what}: while the change waits");
        rig.answers(0, chips[0], chips[1], chips[2]);
        assert_eq!(rig.chips(), said(chips), "{what}: after the answer");
    }
}

#[test]
fn the_pick_said_back_and_a_value_of_the_agents_own_are_both_believed() {
    // The agent that echoes the pick says what the chip says already; one that moves the mode on says its own word, which is the one value that is none of the person's.
    let cases: [(&str, Said, [&str; 3]); 3] = [
        ("an echo by name", Said::Mode("plan"), ["m1", "low", "plan"]),
        ("an echo by options", Said::Options("m1", "low", "plan"), ["m1", "low", "plan"]),
        ("the agent's own mode", Said::Mode("accept"), ["m1", "low", "accept"]),
    ];
    for (what, says, chips) in cases {
        let mut rig = Rig::up();
        rig.pick("mode", "plan");
        rig.says(says);
        assert_eq!(rig.chips(), said(chips), "{what}");
        rig.answers(0, chips[0], chips[1], chips[2]);
        assert_eq!(rig.chips(), said(chips), "{what}: after the answer");
    }
}

#[test]
fn the_echo_of_a_first_pick_does_not_move_the_chip_off_a_second_one() {
    let mut rig = Rig::up();
    rig.pick("mode", "plan");
    rig.pick("mode", "accept");
    rig.says(Said::Mode("plan"));
    assert_eq!(rig.chips(), said(["m1", "low", "accept"]), "the second pick stands");
    rig.answers(0, "m1", "low", "plan");
    assert_eq!(rig.chips(), said(["m1", "low", "accept"]), "the answer to the first pick does not take it off the second");
    rig.answers(1, "m1", "low", "accept");
    assert_eq!(rig.chips(), said(["m1", "low", "accept"]));
}

#[test]
fn an_agent_with_the_older_mode_request_keeps_the_mode_that_was_picked_whatever_it_says_late() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(json!({"modes": {"currentModeId": "ask", "availableModes": [{"id": "ask", "name": "Ask"}, {"id": "code", "name": "Code"}]}}));
    talk.heard();
    talk.says(chat::Input::Set { id: "mode".into(), value: "code".into() });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/set_mode");
    let call = last_id(&talk);
    // What it knew before it took the change, and its answer, which lists nothing.
    talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "ask"}));
    assert_eq!(picked_now(&mut talk, "mode"), "code");
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {}}));
    assert_eq!(picked_now(&mut talk, "mode"), "code", "an answer with no list leaves what the person picked");
    // Once the change is answered, what the agent says is its word again.
    talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "ask"}));
    assert_eq!(picked_now(&mut talk, "mode"), "ask");
}

#[test]
fn an_update_that_lists_no_option_is_held_until_the_agent_says_it_twice() {
    let mut rig = Rig::up();
    rig.says(Said::NoOptions);
    assert_eq!(rig.chips(), said(["m1", "low", "default"]), "one empty list over a whole one is not believed");
    // A list with options in it is the list, and the doubt starts again.
    rig.says(Said::Options("m2", "low", "default"));
    assert_eq!(rig.chips(), said(["m2", "low", "default"]));
    rig.says(Said::NoOptions);
    assert_eq!(rig.chips(), said(["m2", "low", "default"]), "the doubt began again with the list that had options");
    // Said twice in a row it is the agent's word: it has none.
    rig.says(Said::NoOptions);
    let told = rig.talk.heard();
    assert!(settings_told(&told).is_empty(), "the chips go when the agent says it twice: {told:?}");
}

#[test]
fn the_same_options_said_again_are_told_to_the_window_once() {
    let mut rig = Rig::up();
    // What the session said at its start, said again: nothing changed, so nothing is told.
    rig.says(Said::Options("m1", "low", "default"));
    assert_eq!(settings_told_times(&rig.talk.heard()), 0, "the start said again");
    rig.says(Said::Options("m2", "low", "default"));
    let told = rig.talk.heard();
    assert_eq!(settings_told_times(&told), 1);
    assert_eq!(picked(&told, "model"), "m2");
    for again in 0..3 {
        rig.says(Said::Options("m2", "low", "default"));
        assert_eq!(settings_told_times(&rig.talk.heard()), 0, "the same word said a {}th time", again + 2);
    }
    // And a window that comes later is told what the chips are now, which the engine keeps for it.
    assert_eq!(rig.chips(), said(["m2", "low", "default"]));
}

#[test]
fn what_another_session_says_is_no_word_of_this_thread() {
    let mut rig = Rig::up();
    in_session(&mut rig.talk, "other", json!({"sessionUpdate": "config_option_update", "configOptions": agent("m3", "high", "accept")["configOptions"]}));
    in_session(&mut rig.talk, "other", json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"}));
    in_session(&mut rig.talk, "other", json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "elsewhere"}]}));
    in_session(&mut rig.talk, "other", titled(json!("A name from elsewhere")));
    let told = rig.talk.heard();
    assert!(
        !told.iter().any(|event| matches!(event, chat::Event::Settings { .. } | chat::Event::Commands { .. } | chat::Event::Titled { .. })),
        "nothing of it reaches the window: {told:?}"
    );
    assert!(titles_of(&rig.talk.screen).is_empty(), "nor the pane's name: {}", rig.talk.screen);
    assert_eq!(rig.chips(), said(["m1", "low", "default"]));
}
