use super::*;

#[test]
fn a_slow_first_read_spends_the_lease_and_a_new_pick_recovers() {
    let world = Arc::new(World::new());
    let door = Door::new(world.clone());
    world.fake(|fake| fake.on_read = Some(Box::new(|fake, _| fake.now += 1000)));
    let picked = door.pick(WINDOW as u32).expect("listed");
    assert!(door.arm(THREAD, "slow", &picked, true, 1).is_err());
    assert_eq!(door.standing(), Standing::Idle);
    world.fake(|fake| fake.on_read = None);
    let next = door.pick(WINDOW as u32).expect("picked again");
    door.arm(THREAD, "next", &next, true, 1).expect("fresh consent");
    world.fake(|fake| fake.now += 1000);
    assert_eq!(door.standing(), Standing::Revoked);
    assert_eq!(world.lease("next").expect("binding").0, "revoked");
    world.nothing_was_done();
}

#[test]
fn a_preview_that_outlives_consent_never_returns_a_tree() {
    let world = Arc::new(World::new());
    let door = Door::new(world.clone());
    let picked = door.pick(WINDOW as u32).expect("listed");
    door.arm(THREAD, "slow", &picked, true, 1).expect("armed");
    world.fake(|fake| fake.on_read = Some(Box::new(|fake, _| fake.now += 1000)));
    let reply = door.call(&relay_for("slow", "preview"));
    assert_eq!(code_of(&reply), "expired");
    assert!(reply.get("tree").is_none());
    assert_eq!(door.standing(), Standing::Revoked);
    world.nothing_was_done();
}

#[test]
fn a_new_pick_invalidates_the_previous_window_before_any_lease_is_made() {
    let world = Arc::new(World::new());
    let door = Door::new(world.clone());
    let notes = WINDOW as u32;
    let picked = door.pick(notes).expect("listed");
    let mail = OTHER as u32;
    let mut other = door.pick(mail).expect("second window");
    other.window = picked.window;
    assert!(door.arm(THREAD, "wrong", &other, true, 60).is_err());
    assert_eq!(door.standing(), Standing::Idle);
    world.nothing_was_done();
}

#[test]
fn two_presses_need_two_frames_of_the_same_thread() {
    let world = Arc::new(World::new());
    let door = Door::new(world.clone());
    let picked = door.pick(WINDOW as u32).expect("listed");
    door.arm(THREAD, "steps", &picked, true, 60).expect("armed");
    let request = |op: &str, extra: Value| {
        let mut request = relay_for("steps", op);
        request.as_object_mut().expect("request").extend(extra.as_object().expect("fields").clone());
        request
    };
    let preview = door.call(&request("preview", json!({})));
    let frame = preview["evidence"]["frame"].as_str().expect("a frame");
    let press = request("act", json!({ "frame": frame, "selector": { "ref": 2 }, "action": "press" }));
    let reply = door.call(&press);
    assert!(is_ok(&reply), "{reply}");
    assert!(!is_ok(&door.call(&press)));
    let second = door.call(&request("preview", json!({})));
    let next = second["evidence"]["frame"].as_str().expect("fresh frame");
    assert_ne!(frame, next);
    assert!(!is_ok(&door.call(&press)));
    let mut again = press.clone();
    again["frame"] = json!(next);
    let mut foreign = again.clone();
    foreign["thread"] = json!("another-thread");
    assert!(!is_ok(&door.call(&foreign)));
    assert!(is_ok(&door.call(&again)));
    assert_eq!(world.fake(|fake| fake.done.clone()), [(WINDOW, vec![42, 2], Do::Invoke), (WINDOW, vec![42, 2], Do::Invoke)]);
}

#[test]
fn a_focus_only_control_needs_a_new_look_before_it_can_be_pressed() {
    let world = Arc::new(World::new());
    let door = super::super::platform::Looks::new(world.clone());
    let offer = world.fake(|fake| door.offer(fake, 12));
    let ticket = offer.windows.iter().find(|window| window.title == "Notes").expect("listed").id;
    let picked = door.pick(ticket).expect("picked");
    door.arm(THREAD, "patterns", &picked, true, 60).expect("armed");
    let press = |preview: &Value| {
        let mut request = relay_for("patterns", "act");
        request["frame"] = preview["evidence"]["frame"].clone();
        request["selector"] = json!({ "ref": 2 });
        request["action"] = json!("press");
        request
    };
    world.fake(|fake| fake.element_mut(2).patterns.invoke = false);
    let look = relay_for("patterns", "preview");
    let old = press(&door.call(&look));
    let before = world.ops();
    world.fake(|fake| fake.element_mut(2).patterns.invoke = true);
    assert!(!is_ok(&door.call(&old)));
    assert_eq!(world.ops(), before);
    world.nothing_was_done();

    let fresh = press(&door.call(&look));
    let result = door.call(&fresh);
    assert!(is_ok(&result), "{result}");
    assert_eq!(result["evidence"]["acted"]["element"]["ref"], json!(2));
    assert!(is_ok(&door.call(&relay_for("patterns", "pause"))));
    let resume = relay_for("patterns", "resume");
    assert!(!is_ok(&door.call(&resume)));
    door.allow_resume();
    assert!(is_ok(&door.call(&resume)));
    assert!(!is_ok(&door.call(&fresh)));
    assert!(is_ok(&door.call(&press(&door.call(&look)))));
    door.revoke();
    door.allow_resume();
    assert!(!is_ok(&door.call(&resume)));
    assert!(!is_ok(&door.call(&look)));
    assert!(door.pick(ticket).is_err());
    assert_eq!(world.fake(|fake| fake.done.len()), 2);
}

#[test]
fn foreground_is_bound_to_the_ticket_and_never_resumes_a_pause() {
    let world = Arc::new(World::new());
    let platform = super::super::platform::Looks::new(world.clone());
    let offer = world.fake(|fake| platform.offer(fake, 12));
    let ticket = offer.windows.iter().find(|window| window.pid == 2000).expect("listed").id;
    let picked = platform.pick(ticket).expect("picked");
    platform.arm(THREAD, "observe", &picked, false, 60).expect("view");
    assert!(platform.bring_forward().is_err());
    platform.disarm();
    let picked = platform.pick(ticket).expect("picked again");
    platform.arm(THREAD, "focus", &picked, true, 60).expect("armed");
    assert_eq!(platform.lent_app_in_front(), Some(true));
    world.fake(|fake| fake.raise(OTHER));
    assert_eq!(platform.lent_app_in_front(), Some(false));
    assert!(platform.bring_forward().is_err());
    assert_eq!(world.fake(|fake| fake.front), Some(OTHER));
    assert!(is_ok(&platform.call(&relay_for("focus", "pause"))));
    world.fake(|fake| fake.raise(WINDOW));
    assert!(platform.bring_forward().is_ok());
    assert!(matches!(platform.standing(), Standing::Paused(_)));
    assert!(!is_ok(&platform.call(&relay_for("focus", "resume"))));
    platform.allow_resume();
    assert!(is_ok(&platform.call(&relay_for("focus", "resume"))));
    world.fake(|fake| fake.windows.retain(|window| window.hwnd != WINDOW));
    assert_eq!(platform.lent_app_in_front(), Some(false));
    assert!(platform.bring_forward().is_err());
    world.nothing_was_done();
}

#[test]
fn a_relay_label_is_bound_to_the_observed_peers_and_focus() {
    let world = Arc::new(World::new());
    let door = Door::new(world.clone());
    let picked = door.pick(WINDOW as u32).expect("listed");
    door.arm(THREAD, "peers", &picked, true, 60).expect("armed");
    world.fake(|fake| fake.element_mut(3).focused = true);
    let look = relay_for("peers", "preview");
    let press = |preview: &Value| {
        let mut request = relay_for("peers", "act");
        request["frame"] = preview["evidence"]["frame"].clone();
        request["selector"] = json!({ "role": "Button", "label": "Save" });
        request["action"] = json!("press");
        request
    };
    let preview = door.call(&look);
    let mut invalid = press(&preview);
    invalid["selector"]["nth"] = json!(-1);
    assert_eq!(code_of(&door.call(&invalid)), "bad_request");
    assert!(preview["tree"].as_str().expect("outline").lines().any(|line| line.ends_with(" focused")));
    world.fake(|fake| fake.element_mut(5).name = "Save".into());
    assert!(!is_ok(&door.call(&press(&preview))));
    let two = door.call(&look);
    assert_eq!(code_of(&door.call(&press(&two))), "ambiguous");
    let mut second = press(&two);
    second["selector"]["nth"] = json!(1);
    world.fake(|fake| fake.element_mut(1).children.swap(0, 3));
    assert!(!is_ok(&door.call(&second)));
    let fresh = press(&door.call(&look));
    world.fake(|fake| fake.element_mut(3).focused = false);
    assert!(!is_ok(&door.call(&fresh)));
    world.nothing_was_done();
    let mut chosen = press(&door.call(&look));
    chosen["selector"]["nth"] = json!(0);
    assert!(is_ok(&door.call(&chosen)));
    assert_eq!(world.fake(|fake| fake.done.clone()), [(WINDOW, vec![42, 5], Do::Invoke)]);
}
