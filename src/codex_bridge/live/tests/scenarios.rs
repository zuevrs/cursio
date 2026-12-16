//! A call on a Thread that is in use: a task already running, a follow-up typed and sent, questions that wait to be answered, an account that is replaced, a line that drops, words that come late, and
//! asking for quiet. Each runs the whole path against the synthetic server (the relay's bookkeeping, the door that ships, the router, the controller), and ends by checking what must hold of any run.

use super::call::{observed, route, Fail, Input, Media, Route, Surface};
use super::negotiate::Why;
use super::stand_in::{Profile, StartMode, ADAPTER};
use super::wire;
use super::world::{World, THREAD};
use serde_json::{json, Value};

/// A call that is up: the person asked, and the server answered the offer and said that it started.
fn live() -> World {
    let mut world = World::good();
    world.press_call().expect("a call that is allowed");
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Listening);
    world
}

fn methods_to_adapter(world: &World) -> Vec<&str> {
    world.to_adapter.iter().filter_map(|line| line["method"].as_str()).collect()
}

#[test]
fn a_call_that_starts_leaves_the_startup_context_to_the_server_which_tells_it_to_the_voice_session() {
    // The one place where the Thread's own context leaves with a call, and the protocol's default is what decides it: a start that does not say includes it. That is a thing for the person to be asked
    // before a call is offered; until it is changed on purpose, this says that it is so.
    let world = live();
    assert!(world.server.context_told, "the startup context was left out without a word in the start");
    let start = world.server.received.iter().find(|line| line["method"] == wire::START).expect("a start");
    assert!(wire::LEFT_TO_THE_SERVER.iter().all(|key| start["params"].get(key).is_none()));
}

#[test]
fn a_call_on_a_thread_whose_task_is_already_running_leaves_the_task_alone() {
    let mut world = World::good();
    world.server.say_turn_started("turn-1");
    world.deliver();
    assert_eq!(world.tap.turn().as_deref(), Some("turn-1"));
    world.press_call().expect("a task that runs is no reason to refuse a call");
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Listening);
    // The call asked for a call and for nothing about the task, which is the same one and still runs.
    assert_eq!(world.methods_sent(), [wire::START]);
    assert_eq!(world.server.turn.as_deref(), Some("turn-1"));
    assert_eq!(world.tap.turn().as_deref(), Some("turn-1"));
    // The task's own words reach the adapter through the whole call, in order, and the call's words do not.
    world.server.say_turn_completed("completed");
    world.deliver();
    assert_eq!(methods_to_adapter(&world), ["turn/started", "turn/completed"]);
    assert_eq!(world.tap.turn(), None);
    assert_eq!(world.last_surface(), &Surface::Listening, "the end of the task ended the call");
    world.press_stop();
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Idle);
    world.check_always();
}

#[test]
fn a_follow_up_sent_during_a_call_goes_to_the_task_once_and_the_call_has_no_part_in_it() {
    let mut world = live();
    world.type_in_composer(" and the tests");
    let typed = world.composer.draft.clone();
    // No task runs: the adapter asks for one, with the words that were typed, and the composer is emptied as it is whenever something is sent.
    world.send_follow_up();
    world.deliver();
    assert!(world.composer.draft.is_empty() && world.composer.attachments.is_empty());
    assert_eq!(world.server.turns, 1);
    assert_eq!(world.server.received.iter().filter(|line| line.to_string().contains(&typed)).count(), 1, "the words were sent more than once, or by someone else");
    // A second follow-up, while that task runs, is a steer that names the task that runs, as it does with no call at all.
    world.type_in_composer("one more thing");
    world.send_follow_up();
    let steer = world.server.received.last().unwrap();
    assert_eq!((steer["method"].as_str(), steer["params"]["expectedTurnId"].as_str(), steer["params"]["threadId"].as_str()), (Some("turn/steer"), Some("turn-1"), Some(THREAD)));
    world.deliver();
    assert_eq!(world.server.asked.iter().filter(|method| method.as_str() == "turn/steer").count(), 1);
    // The call went on, and sent nothing of its own.
    assert_eq!(world.methods_sent(), [wire::START]);
    assert_eq!(world.last_surface(), &Surface::Listening);
    assert_eq!(world.server.interrupts, 0);
    world.check_always();
}

#[test]
fn a_permission_that_waits_is_still_the_adapters_to_answer_before_during_and_after_a_call() {
    let mut world = World::good();
    world.server.say_turn_started("turn-1");
    world.server.say_permission_request(7);
    world.deliver();
    assert_eq!(world.server.pending_requests, [7]);
    world.press_call().expect("a question that waits is no reason to refuse a call");
    world.deliver();
    // Another question comes while the call is up.
    world.server.say_permission_request(8);
    world.deliver();
    let asked: Vec<u64> = world.to_adapter.iter().filter(|line| line["method"] == "item/commandExecution/requestApproval").filter_map(|line| line["id"].as_u64()).collect();
    assert_eq!(asked, [7, 8], "a question of the Thread did not reach the adapter");
    assert!(world.consumed.iter().all(|line| line["method"] != "item/commandExecution/requestApproval"), "the call took a question for its own");
    assert_eq!(world.server.pending_requests, [7, 8], "the call answered, or dropped, a question");
    // The person answers the second while the call is up: only the adapter's connection answers.
    world.answer_permission(8, "accept");
    assert_eq!(world.server.pending_requests, [7]);
    world.press_stop();
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Idle);
    assert_eq!(world.server.pending_requests, [7], "the end of the call declined or answered a question that waits");
    world.answer_permission(7, "accept");
    assert!(world.server.pending_requests.is_empty());
    assert_eq!(world.server.answers.iter().map(|(connection, _)| *connection).collect::<Vec<_>>(), [ADAPTER, ADAPTER]);
    assert_eq!(world.methods_sent(), [wire::START, wire::STOP]);
    world.check_always();
}

#[test]
fn a_call_that_the_server_fails_to_make_ends_with_its_words_and_the_thread_goes_on() {
    let mut world = World::new(Profile { start: StartMode::FailsAfterAccepting("no voice session"), ..Profile::good() });
    world.press_call().expect("the server takes the request, and says later that it cannot");
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Failed(Fail::Error("no voice session".into())));
    assert_eq!(world.open_audio(), 0);
    // The follow-up that comes after is the Thread's as ever.
    world.type_in_composer("still here");
    world.send_follow_up();
    world.deliver();
    assert_eq!(world.server.turns, 1);
    assert_eq!(world.last_surface(), &Surface::Failed(Fail::Error("no voice session".into())));
    world.check_always();
}

#[test]
fn a_start_that_the_server_refuses_leaves_nothing_to_stop() {
    let mut world = World::new(Profile { start: StartMode::Refuses("not allowed here"), ..Profile::good() });
    world.press_call().expect("the refusal is the server's");
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Failed(Fail::Refused("not allowed here".into())));
    assert_eq!(world.open_audio(), 0);
    assert_eq!(world.methods_sent(), [wire::START], "a stop was sent for a call that never was");
    assert_eq!(world.server.starts, 0);
    world.check_always();
}

#[test]
fn an_account_that_is_replaced_during_a_call_ends_it_and_the_next_call_is_negotiated_again() {
    let mut world = live();
    let before = world.negotiate().expect("the same account");
    assert_eq!(before.epoch, 0);
    // Someone signs in with an API key.
    world.server.profile.account = json!({"account": {"type": "apiKey"}, "requiresOpenaiAuth": false});
    world.server.say_account_updated(Some("apikey"), None);
    world.deliver_one();
    assert_eq!(world.call.epoch(), 1);
    assert_eq!(world.open_audio(), 0, "the audio of the call was kept after the account changed");
    assert_eq!(world.methods_sent(), [wire::START, wire::STOP]);
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Failed(Fail::AccountChanged));
    assert!(methods_to_adapter(&world).contains(&"account/updated"), "the adapter was not told what it is told without a call");
    // What was found before is no longer known: a start on it is not made.
    world.start_with(before);
    assert_eq!(world.last_surface(), &Surface::Failed(Fail::NeedsNewNegotiation));
    assert_eq!(world.open_audio(), 0);
    // The next call asks what is true now, finds a key that is billed by the token, and opens no audio.
    let opened = world.opened;
    assert_eq!(world.press_call(), Err(Why::ApiKeyAccount));
    assert_eq!((world.opened, world.server.starts), (opened, 1));
    // Signed in with an account again, it is a new negotiation, and the call is made.
    world.server.profile.account = json!({"account": {"type": "chatgpt", "planType": "pro"}});
    world.server.say_account_updated(Some("chatgpt"), Some("pro"));
    world.deliver();
    assert_eq!(world.call.epoch(), 2);
    world.press_call().expect("an account that a call may use");
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Listening);
    assert_eq!(world.server.starts, 2);
    world.check_always();
}

#[test]
fn a_line_that_drops_in_the_middle_of_a_call_ends_it_and_nothing_is_sent_again() {
    let mut world = live();
    let negotiated = world.negotiate().expect("the same server");
    world.server.say_audio("never heard");
    world.disconnect();
    assert_eq!(world.last_surface(), &Surface::Failed(Fail::Disconnected));
    assert_eq!(world.open_audio(), 0);
    assert!(world.played().is_empty());
    assert_eq!(world.methods_sent(), [wire::START], "something was written to a line that is not there, or a start was sent again");
    // With no connection there is nothing to ask, and nothing starts; with a new one, what was found before is no longer known.
    assert_eq!(world.press_call(), Err(Why::NoThread));
    world.reconnect();
    world.start_with(negotiated);
    assert_eq!(world.last_surface(), &Surface::Failed(Fail::NeedsNewNegotiation));
    assert_eq!(world.open_audio(), 0);
    world.press_call().expect("a new connection");
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Listening);
    assert_eq!(world.server.starts, 2);
    world.check_always();
}

#[test]
fn a_line_that_drops_while_a_call_is_starting_or_ending_lets_go_of_the_audio_all_the_same() {
    // Starting: the request was written and nothing came back.
    let mut starting = World::good();
    starting.press_call().unwrap();
    starting.disconnect();
    assert_eq!(starting.last_surface(), &Surface::Failed(Fail::Disconnected));
    assert_eq!((starting.open_audio(), starting.methods_sent()), (0, vec![wire::START]));
    starting.check_always();
    // Ending: the person asked to stop, and what they asked for is what happened.
    let mut ending = live();
    ending.press_stop();
    ending.disconnect();
    assert_eq!(ending.last_surface(), &Surface::Idle);
    assert_eq!((ending.open_audio(), ending.methods_sent()), (0, vec![wire::START, wire::STOP]));
    ending.check_always();
}

#[test]
fn what_the_server_says_late_changes_nothing_and_reaches_no_one() {
    let mut world = live();
    world.press_stop();
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Idle);
    let (surfaces, media, forwarded, sent) = (world.surfaces.clone(), world.media.clone(), world.to_adapter.clone(), world.sent.clone());
    world.server.say_audio("late chunk");
    world.server.say_item("response.created");
    world.server.say_item("input_audio_buffer.speech_started");
    world.server.say_error("late error");
    world.server.say_closed(Some("error"));
    world.server.say_closed(None);
    for method in ["thread/realtime/started", "thread/realtime/sdp", "thread/realtime/transcript/delta", "thread/realtime/item/completed"] {
        world.server.outbox.push_back(json!({"method": method, "params": {"threadId": THREAD, "sdp": "v=0 late", "realtimeSessionId": "cursio-session-1", "version": "v3"}}));
    }
    world.deliver();
    assert_eq!((world.surfaces.clone(), world.media.clone()), (surfaces, media), "a late word moved the call or its audio");
    assert_eq!((world.to_adapter.clone(), world.sent.clone()), (forwarded, sent), "a late word reached the adapter, or made the call send something");
    assert!(world.call.is_idle());
    world.check_always();
}

#[test]
fn asking_for_quiet_drops_what_is_queued_and_neither_ends_the_call_nor_touches_the_task() {
    let mut world = World::good();
    world.server.say_turn_started("turn-1");
    world.deliver();
    world.press_call().unwrap();
    world.deliver();
    world.server.say_audio("a1");
    world.server.say_audio("a2");
    world.deliver();
    assert_eq!(world.played(), ["a1", "a2"]);
    world.press_stop_speaking();
    assert_eq!(world.media.last(), Some(&Media::DropQueued));
    // What is left of the reply that was being said is not played, and the next reply is.
    world.server.say_audio("a3");
    world.deliver();
    assert_eq!(world.played(), ["a1", "a2"]);
    world.server.say_item("response.created");
    world.server.say_audio("b1");
    world.deliver();
    assert_eq!(world.played(), ["a1", "a2", "b1"]);
    // Nothing was said to the server for it, the call is up and the task runs.
    assert_eq!(world.methods_sent(), [wire::START]);
    assert_eq!(world.last_surface(), &Surface::Listening);
    assert_eq!((world.server.turn.as_deref(), world.server.interrupts), (Some("turn-1"), 0));
    // The person speaking over the voice has the same effect.
    world.server.say_item("input_audio_buffer.speech_started");
    world.server.say_audio("c1");
    world.deliver();
    assert_eq!(world.played(), ["a1", "a2", "b1"]);
    // And the end of the call is no end of the task: it finishes as the person asked it to, not as interrupted.
    world.press_stop();
    world.deliver();
    assert_eq!(world.server.turn.as_deref(), Some("turn-1"));
    world.server.say_turn_completed("completed");
    world.deliver();
    let last = world.to_adapter.last().unwrap();
    assert_eq!((last["method"].as_str(), last["params"]["turn"]["status"].as_str()), (Some("turn/completed"), Some("completed")));
    world.check_always();
}

#[test]
fn a_second_press_while_a_call_is_up_changes_nothing_and_lets_go_of_the_second_audio() {
    let mut world = live();
    let before = world.surfaces.clone();
    world.press_call().expect("the reads are free");
    world.deliver();
    assert_eq!(world.methods_sent(), [wire::START], "a second call was started");
    assert_eq!(world.surfaces, before);
    assert_eq!((world.opened, world.closed, world.open_audio()), (2, 1, 1));
    world.press_stop();
    world.deliver();
    assert_eq!(world.open_audio(), 0);
    world.check_always();
}

#[test]
fn every_line_of_the_server_has_one_owner_and_none_is_lost_or_said_twice() {
    let mut world = World::good();
    world.server.say_turn_started("turn-1");
    world.server.say_permission_request(3);
    world.press_call().unwrap();
    world.server.say_audio("a1");
    world.server.say_item("response.created");
    world.server.say_turn_completed("completed");
    world.server.outbox.push_back(json!({"method": "thread/realtime/transcript/delta", "params": {"threadId": THREAD, "delta": "hello"}}));
    world.server.outbox.push_back(json!({"method": "thread/started", "params": {"thread": {"id": "title-thread", "ephemeral": true}}}));
    world.deliver();
    assert!(world.delivered > 8);
    assert_eq!(world.consumed.len() + world.to_adapter.len(), world.delivered, "a line was lost, or said twice");
    assert!(world.consumed.iter().all(|line| !world.to_adapter.contains(line)), "a line went to both");
    assert_eq!(methods_to_adapter(&world), ["turn/started", "item/commandExecution/requestApproval", "turn/completed", "thread/started"]);
    world.check_always();
}

#[test]
fn a_line_is_the_calls_only_when_it_answers_the_call_or_is_a_notice_of_the_family_about_this_thread() {
    let ours = [
        json!({"id": "cursio-live-3", "result": {}}),
        json!({"id": "cursio-live-4", "error": {"code": -32600, "message": "no"}}),
        json!({"method": "thread/realtime/started", "params": {"threadId": THREAD}}),
        json!({"method": "thread/realtime/outputAudio/delta", "params": {"threadId": THREAD, "audio": {"data": "AA"}}}),
        json!({"method": "thread/realtime/closed", "params": {"threadId": THREAD, "reason": "requested"}}),
    ];
    let theirs = [
        // The adapter's answers have the adapter's numbers.
        json!({"id": 3, "result": {}}),
        json!({"id": "3", "result": {}}),
        json!({"method": "turn/started", "params": {"threadId": THREAD}}),
        json!({"id": 9, "method": "item/commandExecution/requestApproval", "params": {"threadId": THREAD}}),
        // A request expects an answer and the call answers nothing: it is the adapter's, whatever its name.
        json!({"id": 9, "method": "thread/realtime/closed", "params": {"threadId": THREAD}}),
        json!({"method": "thread/realtime/started", "params": {"threadId": "another-thread"}}),
        json!({"method": "thread/realtime/started", "params": {}}),
        json!({"method": "account/updated", "params": {}}),
        json!({"jsonrpc": "2.0"}),
    ];
    for line in &ours {
        assert_eq!(route(line, THREAD), Route::Ours, "{line}");
    }
    for line in &theirs {
        assert_eq!(route(line, THREAD), Route::Forward, "{line}");
    }
}

#[test]
fn only_a_sign_in_that_changed_tells_the_call_so() {
    let line = |method: &str, params: Value| json!({"method": method, "params": params});
    assert_eq!(observed(&line("account/updated", json!({"authMode": "chatgpt"}))), Some(Input::AccountChanged));
    assert_eq!(observed(&line("account/login/completed", json!({"success": true, "loginId": null, "error": null}))), Some(Input::AccountChanged));
    for quiet in [line("account/login/completed", json!({"success": false})), line("account/rateLimits/updated", json!({})), line("turn/started", json!({})), json!({"id": 1, "result": {}})] {
        assert_eq!(observed(&quiet), None, "{quiet}");
    }
}
