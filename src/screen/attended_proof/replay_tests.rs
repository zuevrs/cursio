//! The loop a person is promised: the agent points at what it means, reproduces the defect, a code correction makes a fresh build, and the same steps are
//! replayed on it. The agent is a stand-in (`agent.rs`); the controller and the fixture's two builds are what they are everywhere else.

use super::agent::{Agent, Step, Stop};
use super::bench::{Bench, by};
use super::fixture::{Build, Input};
use crate::screen::attended::{Authority, Grant};
use serde_json::{Value, json};

const THREAD: &str = "thread-1";

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("")
}

fn save_a() -> Value {
    by("button", "Save", &[("toolbar", "Main")])
}

/// The number of a frame the window gave out.
fn number(frame: &str) -> u32 {
    frame.strip_prefix('f').and_then(|digits| digits.parse().ok()).expect("a frame is an f and a number")
}

/// The newest frame any of these requests carried.
fn newest(requests: &[Value]) -> u32 {
    requests.iter().filter_map(|request| request["frame"].as_str()).map(number).max().unwrap_or(0)
}

/// The oldest frame any of these requests carried.
fn oldest(requests: &[Value]) -> u32 {
    requests.iter().filter_map(|request| request["frame"].as_str()).map(number).min().unwrap_or(u32::MAX)
}

#[test]
fn pointing_needs_only_a_look_and_working_waits_for_the_person_to_say_yes() {
    let bench = Bench::new(Build::A);
    let agent = Agent::new(&bench, THREAD);
    let looking = bench.grant(THREAD, Authority::View);

    let shown = agent.show(&looking, save_a());
    assert_eq!(shown["ok"], true, "{shown}");
    assert_eq!(bench.fixture.shown(), ["Save"]);

    let refused = agent.work(&looking, save_a(), json!("click"));
    assert_eq!(code(&refused), "view_only", "{refused}");
    assert!(bench.fixture.input().is_empty(), "pointing, and a no, touch nothing of the app");

    // The yes to work is the person's and is another lease for the same window: the one for looking is not the lease any more.
    let working = bench.grant(THREAD, Authority::Do);
    assert_ne!(working.lease, looking.lease);
    assert_eq!(code(&agent.look(&looking).err().expect("the old lease is not the lease")), "wrong_lease");
    let found = agent.reproduce(&working, "Ada").expect("the steps are made");
    assert_eq!(bench.fixture.clicks(), ["Save"]);
    assert_eq!(found.status, "Saved: ");
}

#[test]
fn a_thread_points_reproduces_the_defect_and_replays_the_same_steps_on_the_mended_build() {
    let bench = Bench::new(Build::A);
    let agent = Agent::new(&bench, THREAD);

    // Build A. The window is lent to look at; the agent points at the button it means; the person says yes to work; the agent reproduces.
    let looking = bench.grant(THREAD, Authority::View);
    assert_eq!(agent.show(&looking, save_a())["ok"], true);
    let working = bench.grant(THREAD, Authority::Do);
    let found = agent.reproduce(&working, "Ada").expect("the steps are made");
    assert!(!found.names("Ada"), "the defect: the status line leaves out the name: {:?}", found.status);
    assert!(found.keeps("Ada"));
    assert_eq!(found.steps.len(), 2);
    assert_eq!(found.steps[1].selector, save_a(), "the step is kept by what the element is and what it is in");
    for step in &found.steps {
        let keys: Vec<&String> = step.selector.as_object().expect("a selector is an object").keys().collect();
        assert!(keys.iter().all(|key| ["role", "name", "within"].contains(&key.as_str())), "no ref and no place in a kept step: {keys:?}");
    }
    let sent = bench.fixture.seen().len();
    let reached = bench.fixture.input();
    assert_eq!(bench.fixture.typed(), "Ada");

    // The code is mended and the app is built and started again: a window of another build. Nothing of the old lease reaches it.
    bench.fixture.relaunch(Build::B);
    let gone = agent.work(&working, found.steps[1].selector.clone(), json!("click"));
    assert_eq!(code(&gone), "window_gone", "{gone}");
    assert_eq!(bench.fixture.input(), reached, "the old lease did nothing to the new build");

    // The person lends the new window to the same Thread: another window, generation and lease. The agent looks anew and replays what it kept.
    let lent = bench.grant(THREAD, Authority::Do);
    assert_ne!(lent.window, working.window);
    assert_ne!(lent.generation, working.generation);
    assert_ne!(lent.lease, working.lease);
    let replayed = agent.run(&lent, &found.steps).expect("the kept steps are replayed");
    assert!(replayed.names("Ada"), "the status line names what was typed now: {:?}", replayed.status);
    assert!(!replayed.keeps("Ada"), "but the save emptied the field: the loss moved, and the replay shows it");
    assert_eq!(replayed.steps[0].selector, found.steps[0].selector, "what is the same on both builds is the same step");
    assert_eq!(replayed.steps[1].selector, by("button", "Save changes", &[("group", "Actions")]), "the step is what it means on this build");
    assert_eq!(bench.fixture.clicks(), ["Save", "Save changes"]);
    assert_eq!(bench.fixture.typed(), "AdaAda");

    // What the new window was asked began with a look at it, named its elements and never used a ref, and had frames that no older window gave out.
    let all = bench.fixture.seen();
    let to_new: Vec<Value> = all[sent..].iter().filter(|request| request["window"] == json!(lent.window)).cloned().collect();
    assert_eq!(to_new[0]["op"], "preview");
    assert!(to_new.iter().any(|request| request["op"] == "act" && request["frame"].is_string()));
    assert!(oldest(&to_new) > newest(&all[..sent]), "a frame of the old window was never given to the new one");
    assert!(to_new.iter().all(|request| request["selector"].get("ref").is_none()), "no ref of one window was used in another");
}

#[test]
fn a_kept_step_that_means_nothing_on_the_new_build_is_not_done_and_nothing_else_is_done_in_its_place() {
    let bench = Bench::new(Build::A);
    let agent = Agent::new(&bench, THREAD);
    let working = bench.grant(THREAD, Authority::Do);
    agent.reproduce(&working, "Ada").expect("the steps are made");
    bench.fixture.relaunch(Build::B);
    let lent = bench.grant(THREAD, Authority::Do);
    let reached = bench.fixture.input();

    let archive = Step { selector: by("button", "Archive", &[("toolbar", "Main")]), action: json!("click") };
    match agent.run(&lent, &[archive]) {
        Err(Stop::Lost { step: 0 }) => {}
        other => panic!("the step means nothing here and is not made: {other:?}"),
    }
    assert_eq!(bench.fixture.input(), reached);
}

#[test]
fn a_step_whose_words_fit_two_elements_is_not_made() {
    // Both buttons of build B have an e in their names and none is called that: the agent does not choose between two things a step could mean.
    let bench = Bench::new(Build::B);
    let agent = Agent::new(&bench, THREAD);
    let lent = bench.grant(THREAD, Authority::Do);
    let step = Step { selector: json!({ "role": "button", "name": "e" }), action: json!("click") };
    match agent.run(&lent, &[step]) {
        Err(Stop::Lost { step: 0 }) => {}
        other => panic!("two buttons are like that and none is exactly it: {other:?}"),
    }
    assert!(bench.fixture.input().is_empty());
}

/// What a replay by the boundary's own `replay` op is held to: with an old identity it reaches nothing, and with a new one nothing but the recipe's own events reach the app, and
/// only for the steps that it says it made.
#[test]
fn the_replay_op_reaches_nothing_with_an_old_identity_and_only_its_recipe_with_a_new_one() {
    let bench = Bench::new(Build::A);
    let agent = Agent::new(&bench, THREAD);
    let old = bench.grant(THREAD, Authority::Do);
    let found = agent.reproduce(&old, "Ada").expect("the steps are made");
    bench.fixture.relaunch(Build::B);
    let recipe: Vec<Value> = found.steps.iter().map(|step| json!({ "selector": step.selector, "action": step.action })).collect();
    let replay = |grant: &Grant| {
        bench.ask(
            &Bench::agent(THREAD),
            json!({ "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "recipe": recipe }),
        )
    };

    let before = bench.fixture.input();
    let stale = replay(&old);
    assert_eq!(stale["ok"], false, "{stale}");
    assert_eq!(bench.fixture.input(), before, "a replay with the identity of a window that is gone reached nothing");

    let fresh = bench.grant(THREAD, Authority::Do);
    let reply = replay(&fresh);
    let reached = bench.fixture.input().split_off(before.len());
    let own = |input: &Input| matches!(input, Input::Key { .. }) || *input == Input::Click("Save changes".to_string());
    assert!(reached.iter().all(own), "nothing but the recipe's own events reached the app: {reached:?}");
    if reply["ok"] != true {
        // Mended to the new fact: a replay that stops says how far it got (`replayed` of `of`), and the steps before the one it stopped at were made; it used to be held to having done
        // nothing. Here the typing was made, and the save, which this build calls by another name, was found by no word the recipe has and was not made in its place.
        let made = reply["evidence"]["replayed"].as_u64().expect("a replay that stops says how far it got");
        assert_eq!((made, reply["evidence"]["of"].as_u64()), (1, Some(2)), "{reply}");
        assert!(reached.iter().all(|input| matches!(input, Input::Key { .. })), "the step it stopped at was not made, nor another in its place: {reached:?}");
    }
}

#[test]
fn the_agent_looks_before_each_thing_it_does_and_asks_for_nothing_else() {
    let bench = Bench::new(Build::A);
    let agent = Agent::new(&bench, THREAD);
    let working = bench.grant(THREAD, Authority::Do);
    agent.reproduce(&working, "Ada").expect("the steps are made");
    let calls = agent.calls();
    let ops: Vec<&str> = calls.iter().map(|call| call.op).collect();
    assert_eq!(ops, ["preview", "act", "preview", "act", "preview"]);
    assert!(calls.iter().all(|call| call.answer == "ok"));
}

#[test]
fn a_run_stops_at_the_first_no_and_does_nothing_after_it() {
    let bench = Bench::new(Build::A);
    let agent = Agent::new(&bench, THREAD);
    let working = bench.grant(THREAD, Authority::Do);
    bench.fixture.close();
    match agent.reproduce(&working, "Ada") {
        Err(Stop::Refused { step: 0, reply }) => assert_eq!(code(&reply), "window_gone", "{reply}"),
        other => panic!("the window is gone and the run stops at its first look: {other:?}"),
    }
    assert_eq!(agent.calls().len(), 1, "one look, and no other request after the no");
    assert!(bench.fixture.input().is_empty());
}
