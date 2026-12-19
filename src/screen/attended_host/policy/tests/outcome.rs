//! What a selection is held to when the window did not take the keys that the policy let through, on the real controller and the real policy over a stand-in window: the guard clears keys
//! before the window has them, and only the platform's answer says that they went out. A delete that the window refused, or that the person took over before it went out, ended nothing, so
//! the selection is still noted and the replacement asks; the yes that was said for the delete is used up; and a step that did go out ends it even when the lease did not outlive the answer.

use super::*;

/// The person says yes to the question that is open.
fn say_yes(scene: &Scene) {
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");
}

/// What the window has taken when the keys that select everything went out and nothing else did.
fn only_the_select_all() -> Vec<(String, Vec<String>)> {
    vec![("Name".to_string(), vec!["cmd-a".to_string()])]
}

/// Everything selected in the Name field, and a delete of it that the person says yes to and the window does not take, as when the app is busy or the person has the keyboard.
fn a_delete_that_the_window_did_not_take(scene: &Scene, grant: &Grant, frame: &Value) {
    let selected = keys_in(scene, grant, frame, "Name", &["cmd-a"]);
    assert_eq!(selected["ok"], true, "{selected}");
    assert_eq!(code(&keys_in(scene, grant, frame, "Name", &["backspace"])), "needs_approval");
    say_yes(scene);
    scene.fake.take_keys(false);
    let lost = keys_in(scene, grant, frame, "Name", &["backspace"]);
    scene.fake.take_keys(true);
    assert_eq!(lost["ok"], false, "the window did not take it: {lost}");
    assert_eq!(scene.fake.keyed(), only_the_select_all(), "nothing but the select-all went out");
}

#[test]
fn a_delete_that_the_window_did_not_take_leaves_the_selection_noted_and_what_follows_asks_again() {
    let (scene, grant, frame) = scene_of_one_lease_taking_keys();
    a_delete_that_the_window_did_not_take(&scene, &grant, &frame);

    // The text is still selected, and the yes that was said was for the delete that failed: it is used up, so each of these asks for its own.
    for asked in [
        typed_into(&scene, &grant, &frame, "Name", "hello"),
        keys_in(&scene, &grant, &frame, "Name", &["backspace"]),
        keys_in(&scene, &grant, &frame, "Name", &["h"]),
        keys_in(&scene, &grant, &frame, "Name", &["cmd-x"]),
    ] {
        assert_eq!(code(&asked), "needs_approval", "{asked}");
    }
    assert!(scene.fake.typed().is_empty(), "nothing was typed over the selection unasked");
    assert_eq!(scene.fake.keyed(), only_the_select_all());
}

#[test]
fn a_retry_that_the_person_agrees_to_ends_the_selection_once_the_window_takes_it() {
    let (scene, grant, frame) = scene_of_one_lease_taking_keys();
    a_delete_that_the_window_did_not_take(&scene, &grant, &frame);

    let again = keys_in(&scene, &grant, &frame, "Name", &["backspace"]);
    assert_eq!(code(&again), "needs_approval", "the first yes is no yes to the retry: {again}");
    say_yes(&scene);
    let done = keys_in(&scene, &grant, &frame, "Name", &["backspace"]);
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(scene.fake.keyed().len(), 2, "the select-all and the retry went out");

    // The window took the delete: nothing is selected now, so the replacement is text and a delete is a key.
    let typed = typed_into(&scene, &grant, &frame, "Name", "hello");
    assert_eq!(typed["ok"], true, "{typed}");
    assert_eq!(scene.fake.typed(), vec![("Name".to_string(), "hello".to_string())]);
    let delete = keys_in(&scene, &grant, &frame, "Name", &["backspace"]);
    assert_eq!(delete["ok"], true, "{delete}");
}

#[test]
fn a_replacement_after_a_lost_delete_needs_its_own_yes_and_takes_the_place_of_the_selection_once_it_is_typed() {
    let (scene, grant, frame) = scene_of_one_lease_taking_keys();
    a_delete_that_the_window_did_not_take(&scene, &grant, &frame);

    assert_eq!(code(&typed_into(&scene, &grant, &frame, "Name", "hello")), "needs_approval");
    say_yes(&scene);
    let typed = typed_into(&scene, &grant, &frame, "Name", "hello");
    assert_eq!(typed["ok"], true, "{typed}");
    assert_eq!(scene.fake.typed(), vec![("Name".to_string(), "hello".to_string())]);

    // It took the place of what was selected: what is typed next is text, and so is a delete.
    let more = typed_into(&scene, &grant, &frame, "Name", "more");
    assert_eq!(more["ok"], true, "{more}");
    let delete = keys_in(&scene, &grant, &frame, "Name", &["backspace"]);
    assert_eq!(delete["ok"], true, "{delete}");
}

#[test]
fn the_persons_no_to_the_replacement_after_a_lost_delete_leaves_the_selection_noted() {
    let (scene, grant, frame) = scene_of_one_lease_taking_keys();
    a_delete_that_the_window_did_not_take(&scene, &grant, &frame);

    assert_eq!(code(&typed_into(&scene, &grant, &frame, "Name", "hello")), "needs_approval");
    let id = scene.question().expect("the person is asked");
    scene.controller.decline(THREAD, &id).expect("their no is taken");
    let again = typed_into(&scene, &grant, &frame, "Name", "hello");
    assert_eq!(code(&again), "denied", "a no stands for the same thing on the same screen: {again}");
    assert!(scene.fake.typed().is_empty());

    // Their no was no yes to anything else: another thing that takes the place of the selection asks, and so does the same on another screen.
    assert_eq!(code(&keys_in(&scene, &grant, &frame, "Name", &["backspace"])), "needs_approval");
    scene.fake.change();
    let frame = scene.frame(&grant);
    assert_eq!(code(&typed_into(&scene, &grant, &frame, "Name", "hello")), "needs_approval");
    assert!(scene.fake.typed().is_empty());
}

/// One step of a replay: keys pressed in the Name field, found by what it is called.
fn pressing(keys: &[&str]) -> Value {
    json!({ "selector": { "role": "textfield", "name": "Name" }, "action": { "kind": "key", "keys": keys } })
}

/// A replay of `steps`, as the agent writes it.
fn replay(scene: &Scene, grant: &Grant, steps: Vec<Value>) -> Value {
    scene.ask(json!({ "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "recipe": steps }))
}

#[test]
fn a_replayed_delete_that_the_window_did_not_take_leaves_the_selection_noted_and_a_replay_that_it_took_ends_it() {
    let (scene, grant, _) = scene_of_one_lease_taking_keys();
    let stopped = replay(&scene, &grant, vec![pressing(&["cmd-a"]), pressing(&["backspace"])]);
    assert_eq!((stopped["ok"].clone(), code(&stopped)), (json!(false), "needs_approval"), "{stopped}");
    assert_eq!(stopped["evidence"]["replayed"], 1, "the select-all was done and the delete waits for the person: {stopped}");
    say_yes(&scene);

    scene.fake.take_keys(false);
    let lost = replay(&scene, &grant, vec![pressing(&["backspace"])]);
    scene.fake.take_keys(true);
    assert_eq!((lost["ok"].clone(), lost["evidence"]["replayed"].clone()), (json!(false), json!(0)), "{lost}");

    // Nothing was deleted: the replacement asks, and so does the same delete again, for the yes was used up by the one that failed.
    let frame = scene.frame(&grant);
    assert_eq!(code(&typed_into(&scene, &grant, &frame, "Name", "hello")), "needs_approval");
    assert_eq!(code(&replay(&scene, &grant, vec![pressing(&["backspace"])])), "needs_approval");
    say_yes(&scene);
    let done = replay(&scene, &grant, vec![pressing(&["backspace"])]);
    assert_eq!(done["ok"], true, "{done}");

    let frame = scene.frame(&grant);
    let typed = typed_into(&scene, &grant, &frame, "Name", "hello");
    assert_eq!(typed["ok"], true, "the replayed delete went out, so nothing is selected: {typed}");
}

#[test]
fn a_step_whose_lease_was_taken_back_while_it_went_out_ends_the_selection_only_if_the_window_took_it() {
    for (took, what) in [(true, "the window took the delete"), (false, "the window did not take the delete")] {
        let (scene, grant, frame) = scene_of_one_lease_taking_keys();
        keys_in(&scene, &grant, &frame, "Name", &["cmd-a"]);
        assert_eq!(code(&keys_in(&scene, &grant, &frame, "Name", &["backspace"])), "needs_approval", "{what}");
        say_yes(&scene);

        // The person takes the lease back while the delete is under way, after the window has answered it.
        let (controller, armed) = (scene.controller.clone(), Arc::new(AtomicBool::new(true)));
        scene.fake.after("act", move || {
            if armed.swap(false, Ordering::SeqCst) {
                controller.handle(&Asker::new("", Caller::Person), &json!({ "v": 1, "op": "stop" }));
            }
        });
        scene.fake.take_keys(took);
        let said = keys_in(&scene, &grant, &frame, "Name", &["backspace"]);
        assert_eq!(said["ok"], took, "{what}: the agent is told what the window said: {said}");
        scene.fake.take_keys(true);

        // The window is lent again. If the keys went out, nothing is selected in it; if they did not, the selection from before still is.
        let grant = scene.lend(Authority::Do);
        let frame = scene.frame(&grant);
        let replacement = typed_into(&scene, &grant, &frame, "Name", "hello");
        if took {
            assert_eq!(replacement["ok"], true, "{what}: {replacement}");
        } else {
            assert_eq!(code(&replacement), "needs_approval", "{what}: {replacement}");
        }
    }
}

#[test]
fn a_delete_that_did_not_go_out_in_one_window_is_still_asked_about_when_another_window_was_worked_in_between() {
    let (scene, grant, frame) = scene_of_one_lease_taking_keys();
    a_delete_that_the_window_did_not_take(&scene, &grant, &frame);

    // The person lends another window: what is selected and deleted there, with a delete that goes out, ends the note of that window and no other.
    scene.fake.move_to("w2");
    let second = scene.controller.grant(THREAD, "w2", Scope::Window, Authority::Do, 60_000).expect("the person's yes is taken");
    let frame = scene.frame(&second);
    assert_eq!(keys_in(&scene, &second, &frame, "Name", &["cmd-a"])["ok"], true);
    assert_eq!(code(&keys_in(&scene, &second, &frame, "Name", &["backspace"])), "needs_approval");
    say_yes(&scene);
    assert_eq!(keys_in(&scene, &second, &frame, "Name", &["backspace"])["ok"], true);
    assert_eq!(typed_into(&scene, &second, &frame, "Name", "elsewhere")["ok"], true, "nothing is selected in the second window now");

    // The first is lent again, and its delete never went out: what was selected there still is.
    scene.fake.move_to("w1");
    let again = scene.controller.grant(THREAD, "w1", Scope::Window, Authority::Do, 60_000).expect("the person's yes is taken");
    let frame = scene.frame(&again);
    assert_eq!(code(&typed_into(&scene, &again, &frame, "Name", "hello")), "needs_approval");
    assert_eq!(code(&keys_in(&scene, &again, &frame, "Name", &["backspace"])), "needs_approval");
}

/// What the policy answers when the controller asks it about `request` of the Name field, with the ticket of the person's yes or without it.
fn asked_of_the_policy(scene: &Scene, mut request: Value, ticket: bool) -> Value {
    let lease = scene.controller.lease_facts(THREAD).expect("a window is lent to the Thread");
    let target = json!({ "role": "textfield", "name": "Name", "secure": false, "enabled": true });
    let host = Host { thread: THREAD.to_string(), caller: Caller::Agent, now_ms: scene.now.load(Ordering::SeqCst), lease: Some(lease), target: Some(target) };
    request[attended::HOST_KEY] = host.to_value();
    if ticket {
        request[attended::HOST_KEY]["approval"] = json!("ticket");
    }
    scene.policy.handle(&request)
}

/// The request of an agent for `op` of the Name field, with `action` if it has one.
fn written(grant: &Grant, frame: &Value, op: &str, action: Option<Value>) -> Value {
    let mut request = json!({
        "v": 1, "op": op, "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
        "selector": { "role": "textfield", "name": "Name" },
    });
    if let Some(action) = action {
        request["action"] = action;
    }
    request
}

#[test]
fn the_policy_hears_the_word_only_for_the_step_it_let_through_last_and_for_the_thread_that_step_was_for() {
    let (scene, grant, frame) = scene_of_one_lease_taking_keys();
    let keys = |keys: &[&str], ticket: bool| {
        asked_of_the_policy(&scene, written(&grant, &frame, "act", Some(json!({ "kind": "key", "keys": keys }))), ticket)
    };
    let point = || asked_of_the_policy(&scene, written(&grant, &frame, "show", None), false);
    assert_eq!(keys(&["cmd-a"], false)["ok"], true);
    assert_eq!(code(&keys(&["backspace"], false)), "needs_approval");

    // A delete is let through with the person's ticket, and the word is for another Thread: it is no word for this step, and the step is let go of.
    assert_eq!(keys(&["backspace"], true)["ok"], true);
    scene.policy.delivered("thread-2");
    scene.policy.delivered(THREAD);
    assert_eq!(code(&keys(&["backspace"], false)), "needs_approval", "nothing was said for the delete, so the selection is still noted");

    // The word for the step that was let through last, for its own Thread, ends it.
    assert_eq!(keys(&["backspace"], true)["ok"], true);
    scene.policy.delivered(THREAD);
    assert_eq!(keys(&["backspace"], false)["ok"], true, "the delete went out: a bare delete is a key again");

    // A step that was never answered for is let go of by the next decision, and a word that follows is for that one, which ended nothing.
    assert_eq!(keys(&["cmd-a"], false)["ok"], true);
    assert_eq!(keys(&["backspace"], true)["ok"], true);
    assert_eq!(point()["ok"], true);
    scene.policy.delivered(THREAD);
    assert_eq!(code(&keys(&["backspace"], false)), "needs_approval", "the word was for the point, and the delete before it was never said to have gone out");
}
