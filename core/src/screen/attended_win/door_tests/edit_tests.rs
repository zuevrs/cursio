use super::*;
use crate::screen::attended::{Caller, Host, LeaseFacts, Request, Scope, forwarded};

#[test]
fn the_host_replaces_one_edit_and_must_look_again_before_another_step() {
    use crate::screen::attended_host::policy::{GuardPolicy, Sight};
    struct Foreground;
    impl Sight for Foreground {
        fn selected(&self) -> Option<String> { Some(THREAD.into()) }
        fn foreground(&self) -> bool { true }
    }
    let guard = GuardPolicy::new(Arc::new(Foreground));
    let session = opened_with(World::new(), guard.clone());
    guard.attach(&session.live.controller());
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("consent");
    let field = session.world.fake(|fake| fake.element_mut(3).clone());
    let selector = json!({ "role": field.role, "name": field.name });
    looked(&session);
    // The existing guard declines focus. The provider must not receive it,
    // even for an edit that can receive focus via UI Automation.
    let focus = said(&session, &json!({
        "op": "act", "frame": frame_of(&session), "selector": selector, "action": { "kind": "focus" },
    }));
    assert!(!is_ok(&focus));
    session.world.nothing_was_done();
    looked(&session);
    let frame = frame_of(&session).expect("a live observation");
    let change = |frame: &str, value: &str| said(&session, &json!({
        "op": "act", "frame": frame, "selector": selector, "action": { "kind": "set_value", "value": value },
    }));
    let reply = change(&frame, "Δ / 87");
    assert!(is_ok(&reply), "{reply}");
    assert!(!is_ok(&change(&frame, "repeat")));
    assert_eq!(session.world.fake(|fake| fake.done.clone()), [(WINDOW, field.runtime_id, Do::SetValue("Δ / 87".into()))]);
    looked(&session);
    let fresh = frame_of(&session).expect("fresh look");
    assert!(is_ok(&change(&fresh, "north")));
    assert_eq!(session.world.fake(|fake| fake.done.len()), 2);
}

/// Exercise the real forwarded request and lease over the platform, independently
/// of the controller's earlier denials. Only the provider and clock are simulated.
#[test]
fn a_windows_pattern_uses_the_hosts_lease_and_the_resolved_control_once() {
    let world = Arc::new(World::new());
    let door = Door::new(world.clone());
    let picked = door.pick(WINDOW as u32).expect("listed");
    let lease = "edit-session";
    door.arm(THREAD, lease, &picked, true, 60).expect("armed");
    let look = || door.call(&relay_for(lease, "preview"))["evidence"]["frame"].clone();
    let make = |frame: &Value, action: Value| {
        let request = Request::parse(&json!({
            "v": 1, "op": "act", "lease": lease, "window": picked.window,
            "generation": picked.generation, "frame": frame, "selector": { "ref": "3" }, "action": action,
        })).expect("valid host request");
        let facts = LeaseFacts {
            id: lease.into(), thread: THREAD.into(), window: picked.window.clone(), generation: picked.generation.clone(),
            frame: request.frame.clone(), scope: Scope::Window, authority: Authority::Do, left_ms: 60_000, paused: false,
        };
        let host = Host {
            thread: THREAD.into(), caller: Caller::Agent, now_ms: 0, lease: Some(facts),
            target: Some(json!({ "ref": "3", "role": "Edit", "name": world.fake(|fake| fake.element_mut(3).name.clone()), "secure": false, "enabled": true })),
        };
        forwarded(&request, &host)
    };
    let act = |call: &Value| Response::of(&door.windows_action(call).expect("Windows pattern"));
    let first = look();
    // A bare forwarded target has no one-use screen decision. The host
    // must not even schedule a highlight, including for an offered pattern.
    let scroll = make(&first, json!({ "kind": "scroll", "lines": -1 }));
    let before = world.ops();
    assert!(!act(&scroll).ok);
    assert_eq!(world.ops(), before);
    let focus = make(&first, json!({ "kind": "focus" }));
    let mut other = focus.clone();
    other["host"]["thread"] = json!("foreign");
    assert!(!act(&other).ok);
    // Even a coherent claim from another assistant must fail at the
    // platform's binding, independently of the forwarded envelope.
    other["host"]["lease"]["thread"] = other["host"]["thread"].clone();
    assert!(!act(&other).ok);
    let mut wrong = focus.clone();
    wrong["host"]["target"]["ref"] = json!("2");
    assert!(!act(&wrong).ok);
    let mut renamed = focus.clone();
    renamed["host"]["target"]["name"] = json!("another field");
    assert!(!act(&renamed).ok);
    let mut secret = focus.clone();
    secret["host"]["target"]["secure"] = json!(true);
    assert!(!act(&secret).ok);
    let mut paused = focus.clone();
    paused["host"]["lease"]["paused"] = json!(true);
    assert!(!act(&paused).ok);
    let mut expired = focus.clone();
    expired["host"]["lease"]["left_ms"] = json!(0);
    assert!(!act(&expired).ok);
    let mut old_generation = focus.clone();
    old_generation["generation"] = json!("replaced");
    assert!(!act(&old_generation).ok);
    let mut agent = focus.clone();
    agent["host"]["caller"] = json!(Caller::Bot.word());
    assert!(!act(&agent).ok);
    let mut view = focus.clone();
    view["host"]["lease"]["authority"] = json!(Authority::View.word());
    assert!(!act(&view).ok);
    world.nothing_was_done();
    assert!(act(&focus).ok);
    assert!(!act(&focus).ok);
    let set = |frame: &Value| make(frame, json!({ "kind": "type", "text": "東京 🚲" }));
    let old = set(&look());
    world.fake(|fake| fake.element_mut(3).patterns.read_only = true);
    assert!(!act(&old).ok);
    world.fake(|fake| fake.element_mut(3).patterns.read_only = false);
    let next = set(&look());
    assert!(!act(&old).ok);
    let done = act(&next);
    assert!(done.ok, "{done:?}");
    assert!(!done.to_value().to_string().contains("東京"));
    assert!(!act(&next).ok);
    let stopped = set(&look());
    door.revoke();
    assert!(!act(&stopped).ok);
    assert_eq!(world.fake(|fake| fake.done.clone()), [(WINDOW, vec![42, 3], Do::Focus), (WINDOW, vec![42, 3], Do::SetValue("東京 🚲".into()))]);
}

#[test]
fn an_edit_requires_the_guard_and_a_changed_payload_cannot_redeem_a_ticket() {
    let guard = |call: &Value| {
        if call["op"] == "act" && call["host"]["approval"].is_null() {
            Response::no(Code::NeedsApproval, "confirm this change").to_value()
        } else {
            Response::yes("allowed").to_value()
        }
    };
    let session = opened_with(World::new(), Arc::new(guard));
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("consent");
    looked(&session);
    let frame = frame_of(&session).expect("frame");
    let edit = |value: &str| said(&session, &json!({
        "op": "act", "frame": frame, "selector": { "id": "3" }, "action": { "kind": "set_value", "value": value },
    }));
    assert_eq!(code_of(&edit("original")), "needs_approval");
    let controller = session.live.controller();
    let pending = || controller.state(THREAD).asking.expect("pending edit").id;
    let first = pending();
    assert!(controller.approve("unrelated", &first).is_err());
    controller.approve(THREAD, &first).expect("one simulated decision");
    assert_eq!(code_of(&edit("another")), "needs_approval");
    session.world.nothing_was_done();
    let second = pending();
    assert_ne!(first, second);
    controller.decline(THREAD, &second).expect("decline");
    assert!(!is_ok(&edit("another")));
    session.world.nothing_was_done();
}

#[test]
fn a_refresh_during_show_preserves_its_new_observation_and_a_stop_cancels_the_edit() {
    use super::seams::Cut;
    let world = Arc::new(World::new());
    let door = Arc::new(Door::new(world.clone()));
    let picked = door.pick(WINDOW as u32).expect("listed");
    let lease = "edit-race";
    door.arm(THREAD, lease, &picked, true, 60).expect("armed");
    let read = relay_for(lease, "preview");
    let edit = |seen: &Value| {
        let mut step = relay_for(lease, "act");
        step["frame"] = seen["evidence"]["frame"].clone();
        step["selector"] = json!({ "ref": 3 });
        step["expected"] = json!({ "role": "Edit", "label": world.fake(|fake| fake.element_mut(3).name.clone()) });
        step["action"] = json!("set_value");
        step["text"] = json!("revised");
        step
    };
    let old = edit(&door.call(&read));
    let fresh = Arc::new(Mutex::new(Value::Null));
    let saved = fresh.clone();
    let busy = door.clone();
    world.seams.begin();
    world.seams.cut(Cut::Place("gate:show:after", 0), Box::new(move || *saved.locked() = busy.call(&read)));
    assert!(!is_ok(&door.call(&old)));
    world.seams.end();
    world.nothing_was_done();
    let next = edit(&fresh.locked());
    assert!(is_ok(&door.call(&next)));
    let last = edit(&door.call(&relay_for(lease, "preview")));
    let stop = door.clone();
    world.seams.begin();
    world.seams.cut(Cut::Place("gate:show:after", 0), Box::new(move || stop.revoke()));
    assert!(!is_ok(&door.call(&last)));
    world.seams.end();
    assert_eq!(world.fake(|fake| fake.done.len()), 1);
    assert_eq!(door.standing(), Standing::Revoked);
}

#[test]
fn the_edit_stops_before_dispatch_when_show_answers_for_another_window() {
    fn switched(request: &Value, mut reply: Value) -> Value {
        if request["op"] == "show" {
            reply["evidence"]["window"] = json!(mail_token());
        }
        reply
    }
    let session = lent(Authority::Do);
    looked(&session);
    *session.world.lie.locked() = Some(switched);
    let response = said(&session, &json!({
        "op": "act", "frame": frame_of(&session), "selector": { "id": "3" },
        "action": { "kind": "set_value", "value": "new description" },
    }));
    assert!(!is_ok(&response));
    assert_eq!(session.door.standing(), Standing::Revoked);
    assert!(!session.world.ops().iter().any(|op| op == "act"));
    session.world.nothing_was_done();
}

#[test]
fn a_press_that_reorders_the_controls_requires_a_fresh_edit_and_a_unique_peer() {
    let session = lent(Authority::Do);
    looked(&session);
    let old = frame_of(&session).expect("before press");
    let (button, input) = session.world.fake(|fake| (fake.element_mut(2).clone(), fake.element_mut(3).clone()));
    let press = said(&session, &json!({
        "op": "act", "frame": old, "selector": { "role": button.role, "name": button.name },
        "action": { "kind": "press" },
    }));
    assert!(is_ok(&press), "{press}");
    session.world.fake(|fake| {
        let children = &mut fake.tree_mut(WINDOW).roots[0].children;
        children.reverse();
        let mut peer = input.clone();
        peer.runtime_id.push(-27);
        children.insert(0, peer);
    });
    let text = "虹 · ς";
    let write = |frame: &str| said(&session, &json!({
        "op": "act", "frame": frame, "selector": { "role": input.role, "name": input.name },
        "action": { "kind": "set_value", "value": text },
    }));
    assert!(!is_ok(&write(&old)));
    looked(&session);
    let crowded = frame_of(&session).expect("new peers");
    assert!(!is_ok(&write(&crowded)));
    session.world.fake(|fake| {
        fake.tree_mut(WINDOW).roots[0].children.remove(0);
        fake.element_mut(3).focused = true;
        assert_eq!(fake.done.len(), 1);
    });
    looked(&session);
    let fresh = frame_of(&session).expect("unique selection");
    assert!(!is_ok(&write(&crowded)));
    let reply = write(&fresh);
    assert!(is_ok(&reply), "{reply}");
    assert!(!is_ok(&write(&fresh)));
    assert_eq!(session.world.fake(|fake| fake.done.clone()), [
        (WINDOW, button.runtime_id, Do::Invoke), (WINDOW, input.runtime_id, Do::SetValue(text.into())),
    ]);
}

#[cfg(all(windows, feature = "windows-automation"))]
#[test]
fn scroll_requires_one_persons_review_for_this_direction_thread_and_frame() {
    use super::super::backend::Vertical;
    use crate::screen::attended_host::policy::{GuardPolicy, Sight};
    struct Foreground;
    impl Sight for Foreground {
        fn selected(&self) -> Option<String> { Some(THREAD.into()) }
        fn foreground(&self) -> bool { true }
    }
    let policy = GuardPolicy::new(Arc::new(Foreground));
    let session = opened_with(World::new(), policy.clone());
    let controller = session.live.controller();
    policy.attach(&controller);
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("consent");
    let field = session.world.fake(|fake| {
        let field = fake.element_mut(3);
        field.patterns.vertical = Vertical::read(36.25);
        field.clone()
    });
    let step = |frame: &str, direction: &str| said(&session, &json!({
        "op": "act", "frame": frame, "selector": { "role": field.role, "name": field.name },
        "action": { "kind": "scroll", "value": direction },
    }));
    let ask = || controller.state(THREAD).asking.expect("pending scroll").id;
    looked(&session);
    let old = frame_of(&session).expect("observation");
    assert_eq!(code_of(&step(&old, "up")), "needs_approval");
    let ticket = ask();
    assert!(controller.approve("other-thread", &ticket).is_err());
    controller.approve(THREAD, &ticket).expect("simulated screen decision");
    assert_eq!(code_of(&step(&old, "down")), "needs_approval");
    controller.decline(THREAD, &ask()).expect("decline");
    assert!(!is_ok(&step(&old, "down")));
    session.world.nothing_was_done();
    for direction in ["up", "down"] {
        looked(&session);
        let frame = frame_of(&session).expect("fresh frame");
        assert_eq!(code_of(&step(&frame, direction)), "needs_approval");
        controller.approve(THREAD, &ask()).expect("one step");
        let answer = step(&frame, direction);
        assert!(is_ok(&answer), "{answer}");
        assert!(!is_ok(&step(&frame, direction)));
    }
    assert_eq!(session.world.fake(|fake| fake.done.clone()), [
        (WINDOW, field.runtime_id.clone(), Do::Scroll(-1)), (WINDOW, field.runtime_id, Do::Scroll(1)),
    ]);
}
