use super::*;

fn cold() -> Rig {
    let mut rig = Rig::armed(true);
    let form = rig.fixture.trees.get_mut(&FIXTURE_WINDOW).unwrap();
    let mut zoom = button("", (101.0, 101.0, 18.0, 18.0));
    zoom.subrole = Some("AXZoomButton".into());
    zoom.enabled = Some(false);
    zoom.children.push(AxNode { role: "AXGroup".into(), ..AxNode::default() });
    form.push(zoom);
    rig
}

#[test]
fn the_first_tree_includes_delayed_window_controls_but_a_later_change_still_stops_the_press() {
    let mut rig = cold();
    rig.fixture.during_first_look = Some(Box::new(|mac| {
        let group = &mut mac.trees.get_mut(&FIXTURE_WINDOW).unwrap().last_mut().unwrap().children[0];
        group.children.push(AxNode { role: "AXGroup".into(), ..AxNode::default() });
    }));
    let frame = rig.frame();
    // The new references must survive one complete traversal.
    assert_eq!(rig.fixture.trees_read.get(), 3);
    assert_eq!(rig.frame(), frame);
    assert_eq!(rig.fixture.trees_read.get(), 4);
    rig.fixture.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children[3].title = "Replace".into();
    let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
    assert_eq!(code(&rig.ask(request)), "stale_frame");
    assert!(rig.fixture.pressed.is_empty());
}

#[test]
fn an_ordinary_tree_is_read_once_and_a_permanently_empty_group_is_bounded() {
    let mut ordinary = Rig::armed(true);
    ordinary.frame();
    assert_eq!(ordinary.fixture.trees_read.get(), 1);
    let mut rig = cold();
    let first = rig.frame();
    assert_eq!(rig.frame(), first);
    assert_eq!(rig.fixture.trees_read.get(), 3);
    assert!(rig.fixture.pressed.is_empty());
}

#[test]
fn the_next_visible_control_is_in_the_first_preview_after_a_press() {
    let mut rig = Rig::armed(true);
    let frame = rig.frame();
    let press = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
    assert_eq!(rig.ask(press.clone())["ok"], true);
    assert_eq!(code(&rig.ask(press)), "stale_frame");
    rig.fixture.during_first_look = Some(Box::new(|mac| {
        let form = &mut mac.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0];
        form.children.insert(0, node("AXGroup", "", (110., 110., 10., 10.)));
        form.children[4].title = "Continue".into();
    }));
    let frame = rig.frame();
    let next = rig.request("act", json!({ "frame": frame, "selector": { "ref": 6 }, "action": "press" }));
    assert_eq!(rig.ask(next)["ok"], true);
    assert_eq!(rig.fixture.pressed, [(FIXTURE_WINDOW, vec![0, 3]), (FIXTURE_WINDOW, vec![0, 4])]);
    assert_eq!(rig.fixture.pressed_objects[1].2, "Continue");
}

#[test]
fn changes_during_the_path_walk_cannot_redirect_a_press() {
    let changes: [Change; 4] = [
        Box::new(|mac: &mut Fixture| mac.sibling_focused = true),
        Box::new(|mac| mac.displays[0].scale = 1.5),
        Box::new(|mac| { mac.started.insert(FIXTURE_PID, FIXTURE_STARTED + 1); }),
        Box::new(|mac| { mac.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children.pop(); }),
    ];
    for change in changes {
        let mut rig = Rig::armed(true);
        rig.fixture.while_the_path_is_walked = Some(change);
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], false);
        assert!(rig.fixture.pressed.is_empty());
    }
}

#[test]
fn display_order_is_irrelevant_but_each_scale_and_thread_are_bound() {
    let mut rig = Rig::armed(true);
    rig.fixture.displays.push(Display { id: 92, x: -1280., y: 0., width: 1280., height: 900., scale: 1.25 });
    let frame = rig.frame();
    rig.fixture.displays.reverse();
    assert_eq!(rig.frame(), frame);
    let mut press = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
    press["thread"] = json!("thread-2");
    assert_eq!(code(&rig.ask(press.clone())), "context_mismatch");
    press["thread"] = json!("thread-1");
    rig.fixture.displays[0].scale = 2.;
    assert_eq!(code(&rig.ask(press)), "stale_frame");
    assert!(rig.fixture.pressed.is_empty());
    assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
}

#[test]
fn a_changing_confirmation_is_refused_and_the_next_unbound_read_recovers() {
    let mut rig = cold();
    rig.fixture.during_first_look = Some(Box::new(|mac| {
        mac.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children.pop();
        mac.during_first_look = Some(Box::new(|mac| {
            mac.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children.pop();
        }));
    }));
    let preview = rig.request("preview", json!({}));
    assert_eq!(code(&rig.ask(preview)), "stale_frame");
    assert!(rig.fixture.pressed.is_empty());
    let frame = rig.frame();
    rig.fixture.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children[3].title = "Replace".into();
    let bound = rig.request("preview", json!({ "frame": frame, "selector": { "ref": 5 } }));
    assert_eq!(code(&rig.ask(bound)), "stale_frame");
    assert!(rig.fixture.pressed.is_empty());
    assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
}

#[test]
fn the_last_walk_rechecks_sensitive_focus_monitor_permission_and_interior_cover() {
    let changes: [Change; 3] = [
        Box::new(|mac| mac.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children[2].focused = true),
        Box::new(|mac| mac.watch_works = false),
        Box::new(|mac| mac.put_in_front(90, (149., 250., 5., 8.), 1.)),
    ];
    for change in changes {
        let mut rig = Rig::armed(true);
        rig.fixture.while_the_path_is_walked = Some(change);
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], false);
        assert!(rig.fixture.pressed.is_empty());
        rig.fixture.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children[2].focused = false;
        rig.fixture.watch_works = true;
        rig.fixture.windows.retain(|w| w.id == FIXTURE_WINDOW);
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
        assert_eq!(rig.fixture.pressed.len(), 1);
    }
}

#[test]
fn resizing_without_reflow_requires_another_observation() {
    let mut rig = Rig::armed(true);
    let frame = rig.frame();
    rig.fixture.windows[0].width += 20.;
    let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
    assert_eq!(code(&rig.ask(request)), "stale_frame");
    assert!(rig.fixture.pressed.is_empty());
    assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
}

#[test]
fn access_lost_after_delivery_keeps_the_stop_and_the_first_receipt() {
    let mut rig = Rig::armed(true);
    let selector = json!({ "role": "AXButton", "label": save_of(&mut rig.fixture).label() });
    assert_eq!(rig.act(selector.clone())["ok"], true);
    let frame = rig.frame();
    let request = rig.request("act", json!({ "frame": frame, "selector": selector, "action": "press" }));
    rig.fixture.after_delivery = Some(Box::new(|mac| mac.control = false));
    let reply = rig.ask(request.clone());
    assert_eq!(reply["ok"], false);
    assert_eq!(code(&reply), Refusal::NoAccess.code());
    assert_ne!(reply["reason"], Refusal::NoAccess.words());
    assert_eq!(code(&rig.ask(request.clone())), Refusal::NoAccess.code());
    rig.fixture.control = true;
    assert_eq!(code(&rig.ask(request)), Refusal::Stale.code());
    assert_eq!(rig.fixture.pressed.len(), 2);
    assert_eq!(rig.act(selector)["ok"], true);
}

#[test]
fn a_lost_reply_cannot_repeat_delivery_with_the_same_reference() {
    let mut rig = Rig::armed(true);
    let frame = rig.frame();
    rig.fixture.reply_lost = true;
    let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
    assert_eq!(code(&rig.ask(request.clone())), "platform");
    rig.fixture.reply_lost = false;
    assert_eq!(code(&rig.ask(request)), "stale_frame");
    assert_eq!(rig.fixture.pressed.len(), 1);
    assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    assert_eq!(rig.fixture.pressed.len(), 2);
}

#[test]
fn a_warm_read_recovers_roots_and_disambiguates_only_within_the_requested_role() {
    let mut rig = Rig::armed(true);
    rig.frame();
    rig.fixture.trees.get_mut(&FIXTURE_WINDOW).unwrap().clear();
    rig.fixture.during_first_look = Some(Box::new(|mac| {
        let mut roots = form();
        let children = &mut roots[0].children;
        for index in [0, 3, 5] {
            children[index].title = "資料   Δ".into();
        }
        mac.trees.insert(FIXTURE_WINDOW, roots);
    }));
    let frame = rig.frame();
    let selector = json!({ "role": "AXButton", "label": "資料 Δ" });
    let press = rig.request("act", json!({ "frame": frame, "selector": selector, "action": "press" }));
    assert_eq!(code(&rig.ask(press)), "ambiguous");
    assert!(rig.fixture.pressed.is_empty());
    let mut chosen = selector;
    chosen["nth"] = json!(1);
    assert_eq!(rig.act(chosen)["ok"], true);
    assert_eq!(rig.fixture.pressed, [(FIXTURE_WINDOW, vec![0, 5])]);
}

#[test]
fn a_state_change_during_dispatch_requires_a_fresh_choice() {
    let mut rig = Rig::armed(true);
    let control = save_of(&mut rig.fixture);
    control.role = "AXCheckBox".into();
    control.value = Some("0".into());
    let frame = rig.frame();
    rig.fixture.while_the_path_is_walked = Some(Box::new(|mac| {
        save_of(mac).value = Some("1".into());
    }));
    let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
    assert_eq!(code(&rig.ask(request.clone())), "stale_frame");
    assert_eq!(code(&rig.ask(request)), "stale_frame");
    assert!(rig.fixture.pressed.is_empty());
    assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    assert_eq!(rig.fixture.pressed.len(), 1);
}

#[test]
fn equal_display_names_cannot_hide_a_replacement_at_the_same_path() {
    let mut rig = Rig::armed(true);
    let control = save_of(&mut rig.fixture);
    control.title = "北  مساء".into();
    let label = control.label();
    let frame = rig.frame();
    let replacement = save_of(&mut rig.fixture);
    replacement.description = std::mem::take(&mut replacement.title);
    assert_eq!(replacement.label(), label);
    let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
    assert_eq!(code(&rig.ask(request)), "stale_frame");
    assert!(rig.fixture.pressed.is_empty());
    assert_eq!(rig.act(json!({ "role": "AXButton", "label": label }))["ok"], true);
}

#[test]
fn a_field_changed_after_delivery_is_confirmed_before_reporting_the_result() {
    let mut rig = Rig::armed(true);
    assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    let before = rig.fixture.trees_read.get();
    rig.fixture.during_first_look = Some(Box::new(|mac| {
        mac.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children[1].value = Some("Δ".into());
        mac.during_first_look = Some(Box::new(|mac| {
            mac.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children[1].value = Some("Δλ".into());
        }));
    }));
    let preview = rig.request("preview", json!({}));
    assert_eq!(code(&rig.ask(preview)), "stale_frame");
    assert_eq!(rig.fixture.trees_read.get() - before, 3);
    rig.frame();
    assert_eq!(rig.fixture.pressed.len(), 1);
}

#[test]
fn a_rebuilt_panel_across_a_screen_gap_requires_a_visible_target_after_the_move() {
    let mut rig = Rig::armed(true);
    rig.fixture.displays[0].width = 171.;
    rig.fixture.displays.push(Display { id: 73, x: 174., y: -60., width: 1200., height: 900., scale: 1. });
    rig.fixture.move_window(FIXTURE_WINDOW, 220.);
    assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    rig.fixture.during_first_look = Some(Box::new(|mac| {
        save_of(mac).title = "Arrange".into();
    }));
    let frame = rig.frame();
    rig.fixture.move_window(FIXTURE_WINDOW, -220.);
    let press = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
    assert_eq!(code(&rig.ask(press)), Refusal::OffScreen.code());
    assert_eq!(code(&rig.show(json!({ "ref": 5 }))), Refusal::OffScreen.code());
    assert!(highlight_in(&rig.session, &rig.fixture).is_none());
    assert_eq!(rig.fixture.pressed.len(), 1);
    rig.fixture.move_window(FIXTURE_WINDOW, 240.);
    assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    assert_eq!(rig.fixture.pressed_objects[1].2, "Arrange");
}
