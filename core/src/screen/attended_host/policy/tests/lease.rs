//! What the lease itself allows, held against what an agent asks of the policy: pointing is allowed under a lease to look and pressing is not, a display and a lease that is held back
//! are neither pointed at nor pressed, a lease that the policy was never told of is not judged at all, no window of an app that keeps secrets is pointed at under any lease, and the
//! person is asked about money as about money.

use super::*;

/// The facts of an ordinary button, as the controller hands them to the policy once it has found the element.
fn button(name: &str) -> Value {
    json!({ "role": "button", "name": name, "secure": false, "enabled": true })
}

/// A request for `op` of the lease that is lent, written the way an agent writes it, for the button `name`.
fn written(op: &str, grant: &Grant, frame: &Value, name: &str) -> Value {
    let mut request = json!({
        "v": 1, "op": op, "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
        "selector": { "role": "button", "name": name },
    });
    if op == "act" {
        request["action"] = json!({ "kind": "click" });
    }
    request
}

/// What the policy answers when it is asked the way the controller asks it, for a lease that is bent to say what the test needs. The controller would refuse most of these before the
/// policy was asked at all, and this is the second place that says no: what keeps a window safe when the controller is not the only one that looked.
fn asked_of_the_policy(scene: &Scene, request: Value, target: Option<Value>, bend: impl FnOnce(&mut LeaseFacts)) -> Value {
    let mut lease = scene.controller.lease_facts(THREAD).expect("a window is lent to the Thread");
    bend(&mut lease);
    let host = Host { thread: THREAD.to_string(), caller: Caller::Agent, now_ms: scene.now.load(Ordering::SeqCst), lease: Some(lease), target };
    let mut request = request;
    request[attended::HOST_KEY] = host.to_value();
    scene.policy.handle(&request)
}

/// Whether the reply is a no, and the one that the agent is told by that word.
fn refused_as(reply: &Value, word: &str) -> bool {
    reply["ok"] == false && code(reply) == word
}

#[test]
fn a_window_of_an_app_that_keeps_secrets_is_pointed_at_under_no_lease_in_any_language() {
    for app in ["1Password 7", "Keychain Access", "Связка ключей", "Пароли"] {
        for authority in [Authority::View, Authority::Do] {
            let scene = scene(Fake::new(app));
            let grant = scene.lend(authority);
            let frame = scene.frame(&grant);
            let refused = scene.on("show", &grant, &frame, "Save");
            assert!(refused_as(&refused, "protected"), "{app} under {authority:?}: {refused}");
            assert!(scene.fake.shown().is_empty(), "{app} under {authority:?}: nothing was pointed at");
        }
    }

    // An ordinary window is pointed at under a lease to look, and its press stays refused.
    let scene = scene(Fake::new("Fixture"));
    let grant = scene.lend(Authority::View);
    let frame = scene.frame(&grant);
    assert_eq!(scene.on("show", &grant, &frame, "Save")["ok"], true);
    assert_eq!(scene.fake.shown(), vec!["Save".to_string()]);
}

#[test]
fn a_window_that_asks_the_person_to_allow_something_is_asked_about_each_time_in_the_systems_own_words() {
    for app in ["System Settings", "Системные настройки", "Установщик"] {
        let scene = scene(Fake::new(app));
        let grant = scene.lend(Authority::Do);
        let frame = scene.frame(&grant);
        let asked = scene.click(&grant, &frame, "Save");
        assert_eq!(code(&asked), "needs_approval", "{app}: {asked}");
        assert!(scene.fake.clicks().is_empty(), "{app}: nothing was pressed unasked");
        assert!(asked_why(&scene).is_some_and(|why| why.contains("allows")), "{app}: the person is told what it is");
    }
}

#[test]
fn what_pays_is_asked_about_as_money_and_what_allows_as_a_permission() {
    let fake = Fake::new("Fixture").with_element(Element::new("button", "Pay now")).with_element(Element::new("button", "Allow"));
    let scene = scene(fake);
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);

    assert_eq!(code(&scene.click(&grant, &frame, "Pay now")), "needs_approval");
    let why = asked_why(&scene).unwrap_or_default();
    assert!(why.contains("spends money") && why.contains("cannot be taken back"), "{why}");
    assert!(scene.fake.clicks().is_empty(), "nothing was pressed unasked");

    // The person's yes to the payment is for that press, once.
    let id = scene.question().expect("the person is asked about the payment");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");
    assert_eq!(scene.click(&grant, &frame, "Pay now")["ok"], true);
    assert_eq!(scene.fake.clicks(), vec!["Pay now".to_string()]);
    let frame = scene.frame(&grant);
    assert_eq!(code(&scene.click(&grant, &frame, "Pay now")), "needs_approval", "that yes is spent");
    assert_eq!(scene.fake.clicks().len(), 1);

    // A permission is told as a permission, and is asked about as well.
    assert_eq!(code(&scene.click(&grant, &frame, "Allow")), "needs_approval");
    let why = asked_why(&scene).unwrap_or_default();
    assert!(why.contains("allows") && !why.contains("money"), "{why}");
    assert_eq!(scene.fake.clicks().len(), 1, "nothing else was pressed unasked");
}

#[test]
fn a_lease_to_look_points_and_never_presses_and_the_policy_says_the_same_when_it_is_asked_itself() {
    let scene = scene(Fake::new("Fixture"));
    let grant = scene.lend(Authority::View);
    let frame = scene.frame(&grant);

    let pointed = asked_of_the_policy(&scene, written("show", &grant, &frame, "Save"), Some(button("Save")), |_| {});
    assert_eq!(pointed["ok"], true, "{pointed}");
    for op in ["act", "replay"] {
        let refused = asked_of_the_policy(&scene, written(op, &grant, &frame, "Save"), Some(button("Save")), |_| {});
        assert!(refused_as(&refused, "view_only"), "{op}: {refused}");
    }

    // The same lease, lent to work, is the one that is pressed under.
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);
    let done = asked_of_the_policy(&scene, written("act", &grant, &frame, "Save"), Some(button("Save")), |_| {});
    assert_eq!(done["ok"], true, "{done}");
}

#[test]
fn a_lease_that_is_held_back_is_neither_pointed_at_nor_pressed_when_the_policy_is_asked_itself() {
    let scene = scene(Fake::new("Fixture"));
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);

    for op in ["show", "act"] {
        let refused = asked_of_the_policy(&scene, written(op, &grant, &frame, "Save"), Some(button("Save")), |lease| lease.paused = true);
        assert!(refused_as(&refused, "paused"), "{op}: {refused}");
    }

    // Let go, the same ask is done: nothing the held lease was asked left a mark on the policy.
    let done = asked_of_the_policy(&scene, written("act", &grant, &frame, "Save"), Some(button("Save")), |_| {});
    assert_eq!(done["ok"], true, "{done}");
}

#[test]
fn a_display_is_only_looked_at_whatever_the_yes_was_and_whatever_the_agent_says_of_it() {
    let scene = scene(Fake::new("Fixture"));
    scene.controller.thread_began(THREAD).expect("a Thread of the tests has a name");
    let grant = scene.controller.grant(THREAD, "w1", Scope::Display, Authority::Do, 60_000).expect("the person's yes is taken");
    assert!(scene.policy.inner.locked().held.is_none(), "the guard holds no lease for a display, even for one that was lent to work");
    assert!(scene.policy.inner.locked().lent.is_some(), "but the policy knows which lease it is");

    let frame = json!("a-frame");
    for op in ["show", "act"] {
        let mut request = written(op, &grant, &frame, "Save");
        request["scope"] = json!("display");
        let refused = asked_of_the_policy(&scene, request, Some(button("Save")), |_| {});
        assert!(refused_as(&refused, "view_only"), "{op}: {refused}");
    }

    // A request that does not say that it is for the display is not one for this lease, and neither is one that says it is for the window.
    for scope in [None, Some("window")] {
        let mut request = written("act", &grant, &frame, "Save");
        if let Some(scope) = scope {
            request["scope"] = json!(scope);
        }
        let refused = asked_of_the_policy(&scene, request, Some(button("Save")), |_| {});
        assert!(refused_as(&refused, "wrong_window"), "{scope:?}: {refused}");
    }
}

#[test]
fn a_request_cannot_say_that_the_lease_is_for_a_display_to_get_out_of_what_the_lease_is() {
    let scene = scene(Fake::new("Fixture"));
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);

    let mut request = written("act", &grant, &frame, "Save");
    request["scope"] = json!("display");
    let refused = asked_of_the_policy(&scene, request, Some(button("Save")), |_| {});
    assert!(refused_as(&refused, "wrong_window"), "{refused}");

    let mut request = written("act", &grant, &frame, "Save");
    request["scope"] = json!(7);
    let refused = asked_of_the_policy(&scene, request, Some(button("Save")), |_| {});
    assert!(refused_as(&refused, "wrong_window"), "{refused}");

    // What the lease says of itself is what is asked, so a request that says the same is done.
    let mut request = written("act", &grant, &frame, "Save");
    request["scope"] = json!("window");
    assert_eq!(asked_of_the_policy(&scene, request, Some(button("Save")), |_| {})["ok"], true);
}

#[test]
fn a_lease_that_the_policy_was_never_told_of_is_neither_pointed_at_nor_pressed() {
    let fake = Arc::new(Fake::new("Fixture"));
    let eyes = Arc::new(Eyes { thread: Mutex::new(Some(THREAD.to_string())), front: AtomicBool::new(true) });
    // The policy is the controller's guard, and it was never joined to the controller: it hears of no lease.
    let controller = Controller::new(fake.clone()).with_guard(GuardPolicy::new(eyes));
    controller.thread_began(THREAD).expect("a Thread of the tests has a name");
    let grant = controller.grant(THREAD, "w1", Scope::Window, Authority::Do, 60_000).expect("the person's yes is taken");
    let ask = |request: Value| controller.handle(&Asker::new(THREAD, Caller::Agent), &request);
    let seen = ask(json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation }));
    assert_eq!(seen["ok"], true, "{seen}");

    for op in ["show", "act"] {
        let refused = ask(written(op, &grant, &seen["frame"], "Save"));
        assert!(refused_as(&refused, "no_lease"), "{op}: {refused}");
    }
    assert!(fake.shown().is_empty() && fake.clicks().is_empty(), "nothing reached the window");
}

#[test]
fn the_policy_knows_which_window_a_look_was_lent_for_and_forgets_it_with_the_lease() {
    let scene = scene(Fake::new("Keychain Access"));
    let grant = scene.lend(Authority::View);
    {
        let inner = scene.policy.inner.locked();
        let lent = inner.lent.as_ref().map(|lent| (lent.thread.clone(), lent.lease.clone(), lent.app.clone()));
        assert_eq!(lent, Some((THREAD.to_string(), grant.lease.clone(), "Keychain Access".to_string())));
        assert!(inner.held.is_none(), "a look is no right to work");
    }

    // Another lease takes the place of it, and the end of the Thread takes it away.
    let grant = scene.lend(Authority::Do);
    assert_eq!(scene.policy.inner.locked().lent.as_ref().map(|lent| lent.lease.clone()), Some(grant.lease.clone()));
    scene.controller.thread_ended(THREAD);
    assert!(scene.policy.inner.locked().lent.is_none(), "what the person lent is gone with the lease");
    assert!(scene.policy.inner.locked().held.is_none());
}

#[test]
fn changed_window_facts_and_unknown_availability_block_dispatch_until_a_fresh_lookup() {
    let scene = scene(Fake::new("Editor"));
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);
    for op in ["show", "act"] {
        let request = written(op, &grant, &frame, "Save");
        for change in [
            (|lease: &mut LeaseFacts| lease.generation.push('x')) as fn(&mut LeaseFacts),
            |lease| lease.window.push('x'),
            |lease| lease.thread.push('x'),
        ] {
            let reply = asked_of_the_policy(&scene, request.clone(), Some(button("Save")), change);
            assert!(refused_as(&reply, "no_lease"), "{reply}");
        }
        for state in [Value::Null, json!("true"), json!(false)] {
            let mut target = button("Save");
            target["enabled"] = state;
            let reply = asked_of_the_policy(&scene, request.clone(), Some(target), |_| {});
            assert_eq!(reply["ok"], false, "{reply}");
        }
        let reply = asked_of_the_policy(&scene, request, Some(button("Save")), |_| {});
        assert_eq!(reply["ok"], true, "{reply}");
    }
}
