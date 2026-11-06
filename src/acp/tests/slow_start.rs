//! A Thread of omp's own protocol whose first answers come late (fix209, item 5; his two helper Threads said `Starting omp…` for over half a minute).
//! What a session waits for is `get_state`, the answer that says which session omp is in, and nothing else: `Hello { ready: true }` goes to the window
//! when that comes, a message that is said then goes to omp at once, and the models and the commands that omp lists 8 seconds later fill in when they
//! come. The stand-in (`omp_standin.rs`) keeps `get_available_models` and `get_available_commands` back until the test lets them go, and the clock of
//! the test (`Talk::later`) says that the 8 seconds have gone. No real omp is run.

use super::omp_standin::*;
use super::*;

/// How late the catalog of a slow omp comes.
const SLOW: Duration = Duration::from_secs(8);

fn model(id: &str, name: &str) -> Value {
    json!({"provider": "llm-router", "id": id, "name": name, "api": "openai-completions", "reasoning": true, "contextWindow": 200_000})
}

/// omp with a slow catalog: the session is known at once, and the models and the commands are answered when the test says.
fn slow_to_list(omp: &mut FakeOmp) {
    omp.models = vec![model("glm-5.3", "GLM-5.3 (z.ai)"), model("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")];
    omp.commands = vec![json!({"name": "review", "description": "Review the changes"})];
    omp.hold(&["get_available_models", "get_available_commands"]);
}

fn slow_thread(name: &str) -> Wired {
    Wired::start_with(omp_rpc_options(&work_folder(name), None), Vec::new(), slow_to_list)
}

/// The names of the models that the last `settings` of `told` lists: none while omp has not listed them.
fn models_listed(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Settings { items } => Some(items.iter().filter(|item| item.id == "model").flat_map(|item| item.choices.iter().map(|choice| choice.name.clone())).collect()),
            _ => None,
        })
        .unwrap_or_default()
}

fn commands_listed(told: &[chat::Event]) -> Vec<String> {
    commands_told(told).unwrap_or_default().into_iter().map(|command| command.name).collect()
}

#[test]
fn the_thread_is_ready_when_omp_has_its_session_while_the_models_and_the_commands_are_still_to_come() {
    let mut wired = slow_thread("slow-start-ready");
    let told = wired.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "ready with the catalog still on its way: {told:?}");
    assert_eq!(failure_notes(&told), Vec::<String>::new(), "a late answer is no failure");
    assert_eq!(models_listed(&told), ["GLM-5.3 (z.ai)"], "only the model that omp is in (its `get_state` says it) is told: the list has not come");
    assert!(!commands_listed(&told).contains(&"review".to_string()), "nor the commands of omp's own: {:?}", commands_listed(&told));
    // They were asked for at the start, so the lateness is all omp's and none of it is ours.
    let types = wired.omp.types();
    assert!(types.contains(&"get_available_models".to_string()) && types.contains(&"get_available_commands".to_string()), "{types:?}");
}

#[test]
fn a_message_that_is_said_before_omp_lists_its_models_goes_to_omp_at_once() {
    let mut wired = slow_thread("slow-start-message");
    wired.heard();
    wired.talk.says(chat::Input::Say { text: "write the docs".into(), files: Vec::new() });
    wired.run();
    assert!(
        wired.omp.got.iter().any(|frame| frame["type"] == "prompt" && frame["message"] == "write the docs"),
        "the message was not held for the catalog: {:?}",
        wired.omp.types()
    );
}

#[test]
fn the_models_and_the_commands_that_omp_lists_eight_seconds_late_fill_in_and_the_thread_is_not_started_again_for_them() {
    let mut wired = slow_thread("slow-start-late");
    wired.heard();
    wired.talk.later(SLOW);
    wired.release_held();
    let late = wired.heard();
    assert_eq!(models_listed(&late), ["GLM-5.3 (z.ai)", "GLM-5.3-Flash (z.ai)"], "the chip's list fills in: {late:?}");
    assert!(commands_listed(&late).contains(&"review".to_string()), "and so do the commands: {:?}", commands_listed(&late));
    assert!(!late.iter().any(|event| matches!(event, chat::Event::Hello { .. } | chat::Event::Reset)), "no new start for them: {late:?}");
}

#[test]
fn a_model_that_was_asked_for_at_the_start_is_chosen_when_omp_lists_its_models_and_is_not_called_unoffered_before() {
    // `agent start omp --model X` puts `--model X` on the line of `cursio acp`, and the engine chooses it when the session is up (`apply_initial_model`)
    // out of what the options of the session list. omp that lists its models later has only the model it is in there at that moment: X is not unoffered,
    // it is not listed yet.
    crate::acp::options::remember_parsed_model(Some("llm-router/glm-5.3-flash".to_string()));
    let mut wired = slow_thread("slow-start-model");
    let told = wired.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "ready while the models are still to come: {told:?}");
    assert_eq!(failure_notes(&told), Vec::<String>::new(), "the model is not called unoffered: omp has not listed its models yet");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Over)), "and the Thread did not end for it: {told:?}");
    wired.talk.later(SLOW);
    wired.release_held();
    let late = wired.heard();
    assert_eq!(failure_notes(&late), Vec::<String>::new(), "{late:?}");
    let chosen: Vec<&Value> = wired.omp.got.iter().filter(|frame| frame["type"] == "set_model").collect();
    assert_eq!(chosen.len(), 1, "the model that was asked for is chosen once, when it is listed: {:?}", wired.omp.types());
    assert_eq!(chosen[0]["modelId"], "glm-5.3-flash", "{:?}", chosen[0]);
}

/// What `--model` does on the line of `cursio acp`: the engine reads it when the session is up.
fn asked_for_model(name: &str) {
    crate::acp::options::remember_parsed_model(Some(name.to_string()));
}

fn position(types: &[String], kind: &str) -> Option<usize> {
    types.iter().position(|one| one == kind)
}

#[test]
fn what_is_said_while_the_model_waits_for_the_list_goes_to_omp_after_the_model_is_chosen() {
    asked_for_model("llm-router/glm-5.3-flash");
    let mut wired = slow_thread("slow-start-model-order");
    wired.heard();
    wired.talk.says(chat::Input::Say { text: "write the docs".into(), files: Vec::new() });
    wired.run();
    let said = wired.heard();
    assert!(
        said.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "write the docs")),
        "the words are shown waiting: {said:?}"
    );
    assert_eq!(position(&wired.omp.types(), "prompt"), None, "nothing is said to omp while the model waits: {:?}", wired.omp.types());
    wired.talk.later(SLOW);
    wired.release_held();
    let types = wired.omp.types();
    let (chose, prompted) = (position(&types, "set_model"), position(&types, "prompt"));
    assert!(chose.is_some() && prompted.is_some() && chose < prompted, "the first turn does not run on the wrong model: {types:?}");
}

#[test]
fn a_model_that_the_list_does_not_hold_ends_the_thread_with_the_whole_list_in_the_words_once_the_list_has_come() {
    asked_for_model("llm-router/no-such-model");
    let mut wired = slow_thread("slow-start-model-unlisted");
    let early = wired.heard();
    assert_eq!(failure_notes(&early), Vec::<String>::new(), "judged by a list that is not there yet, it would have been said now");
    assert!(!early.iter().any(|event| matches!(event, chat::Event::Over)), "{early:?}");
    wired.talk.later(SLOW);
    wired.release_held();
    let late = wired.heard();
    assert_eq!(
        failure_notes(&late),
        ["model `llm-router/no-such-model` is not offered by omp (offered: llm-router/glm-5.3, llm-router/glm-5.3-flash)"],
        "the words that it always had, with the models that omp listed in them"
    );
    assert!(late.iter().any(|event| matches!(event, chat::Event::Over)), "{late:?}");
}

#[test]
fn a_list_that_does_not_come_is_waited_for_twenty_seconds_and_then_the_model_is_judged_by_what_there_is() {
    asked_for_model("llm-router/glm-5.3-flash");
    let mut wired = slow_thread("slow-start-model-never");
    wired.heard();
    wired.talk.later(Duration::from_secs(19));
    wired.talk.ev(Ev::Tick);
    let waiting = wired.heard();
    assert_eq!(failure_notes(&waiting), Vec::<String>::new(), "19 seconds is not the end of the wait: {waiting:?}");
    wired.talk.later(Duration::from_secs(2));
    wired.talk.ev(Ev::Tick);
    let late = wired.heard();
    assert_eq!(
        failure_notes(&late),
        ["model `llm-router/glm-5.3-flash` is not offered by omp (offered: llm-router/glm-5.3)"],
        "after 20 seconds the model is judged by the list that there is, as it was before the wait: {late:?}"
    );
}

#[test]
fn a_model_that_the_options_hold_is_chosen_at_once_and_nothing_waits_for_the_list() {
    asked_for_model("llm-router/glm-5.3-flash");
    // omp answers everything at once here: the list is in the options that the session is opened with.
    let mut wired = Wired::start_with(omp_rpc_options(&work_folder("slow-start-model-fast"), None), Vec::new(), |omp| {
        omp.models = vec![model("glm-5.3", "GLM-5.3 (z.ai)"), model("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")];
    });
    let told = wired.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{told:?}");
    assert_eq!(failure_notes(&told), Vec::<String>::new());
    assert!(position(&wired.omp.types(), "set_model").is_some(), "chosen when the session is up: {:?}", wired.omp.types());
    wired.talk.says(chat::Input::Say { text: "go".into(), files: Vec::new() });
    wired.run();
    let types = wired.omp.types();
    assert!(position(&types, "set_model") < position(&types, "prompt") && position(&types, "prompt").is_some(), "{types:?}");
}
