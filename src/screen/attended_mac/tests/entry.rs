use super::*;

fn write(rig: &mut Rig, frame: &str, text: &str) -> Value {
    let request = rig.request("act", json!({
        "frame": frame, "selector": { "ref": 3 }, "action": { "kind": "type", "text": text }
    }));
    rig.ask(request)
}

fn input(mac: &mut Fixture) -> &mut AxNode {
    &mut mac.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children[1]
}

#[test]
fn a_confirmed_replacement_retires_the_old_button_and_requires_another_look() {
    let mut rig = Rig::armed(true);
    for text in ["ж日\u{1f9e9}", "e\u{301}  海\tع"] {
        let frame = rig.frame();
        let answer = write(&mut rig, &frame, text);
        assert_eq!(answer["ok"], true, "{answer}");
        assert_eq!(answer["evidence"]["acted"]["verified"], true);
        assert_eq!(answer["evidence"]["acted"]["element"]["ref"], 3);
        assert_eq!(input(&mut rig.fixture).value.as_deref(), Some(text));
        assert!(!answer.to_string().contains(text));
        assert!(!rig.fixture.log.iter().any(|line| line.contains(text)));
        let old = rig.request("act", json!({"frame":frame, "selector":{"ref":5}, "action":"press"}));
        assert_eq!(code(&rig.ask(old)), "stale_frame");
        assert_eq!(rig.act(json!({"ref":5}))["ok"], true);
    }
    assert_eq!(rig.fixture.pressed.len(), 2);
}

#[test]
fn a_change_before_delivery_blocks_the_edit_and_a_new_look_recovers() {
    let changes: [Change; 6] = [
        Box::new(|m| input(m).focused = true),
        Box::new(|m| input(m).subrole = Some("AXSecureTextField".into())),
        Box::new(|m| input(m).role = "AXButton".into()),
        Box::new(|m| m.control = false),
        Box::new(|m| m.secure = None),
        Box::new(|m| m.watch_works = false),
    ];
    for change in changes {
        let mut rig = Rig::armed(true);
        let old = input(&mut rig.fixture).clone();
        let frame = rig.frame();
        rig.fixture.while_the_path_is_walked = Some(change);
        assert_eq!(write(&mut rig, &frame, "\u{1f350}")["ok"], false);
        assert_eq!(input(&mut rig.fixture).value, old.value);
        *input(&mut rig.fixture) = old;
        rig.fixture.control = true;
        rig.fixture.secure = Some(false);
        rig.fixture.watch_works = true;
        let fresh = rig.frame();
        assert_eq!(write(&mut rig, &fresh, "東京")["ok"], true);
    }
}

#[test]
fn a_partial_effect_does_not_approve_a_following_click_or_a_resend() {
    let changes: [Change; 6] = [
        Box::new(|m| input(m).value = Some("x".into())),
        Box::new(|m| input(m).focused = true),
        Box::new(|m| input(m).subrole = Some("AXSecureTextField".into())),
        Box::new(|m| m.control = false),
        Box::new(|m| m.secure = Some(true)),
        Box::new(|m| m.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children.swap(1, 2)),
    ];
    for change in changes {
        let mut rig = Rig::armed(true);
        let frame = rig.frame();
        rig.fixture.after_delivery = Some(change);
        assert_eq!(code(&write(&mut rig, &frame, "λ\u{1f6b2}")), "unconfirmed");
        rig.fixture.control = true;
        rig.fixture.secure = Some(false);
        assert_eq!(code(&write(&mut rig, &frame, "λ\u{1f6b2}")), "stale_frame");
        assert!(rig.fixture.pressed.is_empty());
    }
}

#[test]
fn edits_are_bound_to_the_approved_thread_and_live_reference() {
    let mut rig = Rig::armed(true);
    let frame = rig.frame();
    let mut request = rig.request("act", json!({
        "frame":frame, "selector":{"ref":3}, "action":{"kind":"type","text":"тест"}
    }));
    request["thread"] = json!("unrelated");
    assert_eq!(rig.ask(request)["ok"], false);
    let a = "\u{1f642}".repeat(MOST_ELEMENT_TEXT + 2);
    input(&mut rig.fixture).value = Some(a.clone());
    let reviewed = rig.frame();
    input(&mut rig.fixture).value = Some(format!("{a}β"));
    assert_eq!(code(&write(&mut rig, &reviewed, "γ")), "stale_frame");
    assert_eq!(input(&mut rig.fixture).value, Some(format!("{a}β")));
    let latest = rig.frame();
    let answer = write(&mut rig, &latest, &"茶".repeat(crate::screen::attended::MOST_TEXT));
    assert_eq!(answer["ok"], true, "{answer}");
}

fn staged_link(stage: Arc<Stage>) -> impl Fn(&str, Option<&str>, Option<Value>, Option<Value>) -> Value {
    use crate::screen::attended::{self, Adapter as _, Authority, Caller, Host, LeaseFacts};

    let picked = stage.pick(STAGE_WINDOW).unwrap();
    let target = Target::Window { window: picked.window.clone(), generation: picked.generation.clone() };
    stage.arm(Grant { thread: "local".into(), lease: "session".into(), target, acts: true, seconds: 180 }).unwrap();
    let link = attended::Mac::new({
        let stage = stage.clone();
        move |request: &Value| stage.call(request)
    });
    link.seat("local", "one");
    move |op: &str, frame: Option<&str>, target: Option<Value>, action: Option<Value>| {
        let lease = LeaseFacts {
            id: "session".into(), thread: "local".into(), window: picked.window.clone(), generation: picked.generation.clone(),
            frame: frame.map(str::to_owned), scope: attended::Scope::Window, authority: Authority::Do, left_ms: 1000, paused: false,
        };
        let host = Host { thread: "local".into(), caller: Caller::Agent, now_ms: 2, lease: Some(lease), target };
        let mut ask = json!({"v":1,"op":op,"lease":"session","window":picked.window,"generation":picked.generation,"host":host.to_value()});
        if let Some(frame) = frame {
            ask["frame"] = frame.into();
            ask["selector"] = json!({"ref": "3"});
        }
        if let Some(action) = action { ask["action"] = action }
        link.handle(&ask)
    }
}

#[test]
fn the_real_mac_link_uses_the_controller_lookup_and_only_accepts_the_same_receipt() {
    let call = staged_link(Arc::new(Stage::new()));
    let seen = call("preview", None, None, None);
    let frame = seen["frame"].as_str().unwrap();
    let found = call("preview", Some(frame), None, None);
    let target = found["evidence"]["target"].clone();
    assert_eq!(target["ref"], "3");
    let edit = json!({"kind":"type","text":"東京 \u{1fa81}"});
    let mut wrong = target.clone();
    wrong["ref"] = json!("4");
    assert_eq!(call("act", Some(frame), Some(wrong), Some(edit.clone()))["ok"], false);
    let result = call("act", Some(frame), Some(target.clone()), Some(edit));
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(result["evidence"]["target"], target);
    assert_eq!(result["evidence"]["verified"], true);
    let next = call("preview", None, None, None);
    assert_eq!(next["ok"], true, "{next}");
    assert_ne!(next["frame"], frame);
    assert_ne!(next["tree"], seen["tree"]);
}

#[test]
fn consecutive_edits_replace_the_named_values_then_allow_a_separate_button() {
    let mut rig = Rig::armed(true);
    let mut extra = input(&mut rig.fixture).clone();
    extra.role = "AXTextArea".into();
    extra.title.clear();
    extra.description.clear();
    extra.value = Some(String::new());
    extra.frame = Some((120., 305., 180., 40.));
    rig.fixture.trees.get_mut(&FIXTURE_WINDOW).unwrap().push(extra);
    for (role, text) in [("AXTextField", "海"), ("AXTextArea", "ü\nひら")] {
        let frame = rig.frame();
        let request = rig.request("preview", json!({}));
        let reply = rig.ask(request);
        let tree = reply["tree"].as_str().unwrap();
        let id = tree.lines().filter_map(|line| line.trim_start().strip_prefix('[')?.split_once("] "))
            .find(|(_, body)| body.split_whitespace().next() == Some(role)).unwrap().0.parse::<usize>().unwrap();
        let edit = rig.request("act", json!({
            "frame":frame, "selector":{"ref":id}, "action":{"kind":"type","text":text}
        }));
        let result = rig.ask(edit);
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(result["evidence"]["acted"]["element"]["ref"], id);
    }
    assert_eq!(input(&mut rig.fixture).value.as_deref(), Some("海"));
    let area = rig.fixture.trees[&FIXTURE_WINDOW].last().unwrap();
    assert_eq!(area.value.as_deref(), Some("ü\nひら"));
    assert_eq!(rig.act(json!({"ref":5}))["ok"], true);
    assert_eq!(rig.fixture.pressed.len(), 1);
}

fn scroll_request(rig: &Rig, frame: &str, lines: i64) -> Value {
    rig.request("act", json!({
        "frame": frame, "selector": {"ref": 3}, "action": {"kind":"scroll","lines":lines}
    }))
}

#[test]
fn scroll_is_scoped_to_the_approved_thread_area_and_current_look() {
    let mut rig = Rig::armed(true);
    *input(&mut rig.fixture) = node("AXScrollArea", "", (134., 144., 215., 80.));
    let frame = rig.frame();
    let valid = scroll_request(&rig, &frame, -2);
    for lines in [json!(0), json!(i64::MIN), json!(3.5), json!("1"), json!(crate::screen::attended::MOST_LINES + 1)] {
        let mut bad = valid.clone();
        bad["action"]["lines"] = lines;
        assert_eq!(rig.ask(bad)["ok"], false);
    }
    for (key, value) in [
        ("thread", json!("different")), ("op", json!("replay")), ("scope", json!("display")),
        ("selector", json!({"ref":5})), ("selector", json!({"role":"AXScrollArea","label":"x"})),
        ("action", json!({"kind":"scroll","lines":1,"x":7})),
    ] {
        let mut bad = valid.clone();
        bad[key] = value;
        assert_eq!(rig.ask(bad)["ok"], false);
    }
    assert!(input(&mut rig.fixture).value.is_none());
    let reply = rig.ask(valid.clone());
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["evidence"]["acted"]["verified"], true);
    assert_eq!(reply["evidence"]["acted"]["lines"], -2);
    assert_eq!(code(&rig.ask(valid)), "stale_frame");
    let next = rig.frame();
    let reverse = scroll_request(&rig, &next, 4);
    assert_eq!(rig.ask(reverse)["ok"], true);
    assert!(rig.fixture.pressed.is_empty());
}

#[test]
fn scroll_rechecks_protection_and_forgets_an_uncertain_step() {
    let mut rig = Rig::armed(true);
    *input(&mut rig.fixture) = node("AXScrollArea", "Index", (130., 150., 188., 65.));
    for secure in [None, Some(true)] {
        let frame = rig.frame();
        rig.fixture.while_the_path_is_walked = Some(Box::new(move |m| m.secure = secure));
        let request = scroll_request(&rig, &frame, 3);
        assert_eq!(rig.ask(request)["ok"], false);
        assert!(input(&mut rig.fixture).value.is_none());
        rig.fixture.secure = Some(false);
    }
    let frame = rig.frame();
    rig.fixture.after_delivery = Some(Box::new(|m| input(m).focused = true));
    let request = scroll_request(&rig, &frame, 3);
    assert_eq!(code(&rig.ask(request.clone())), "unconfirmed");
    input(&mut rig.fixture).focused = false;
    assert_eq!(code(&rig.ask(request)), "stale_frame");
    let next = rig.frame();
    let request = scroll_request(&rig, &next, -1);
    assert_eq!(rig.ask(request)["ok"], true);
}

#[test]
fn scroll_through_the_mac_link_binds_the_reference_and_the_receipt() {
    let stage = Arc::new(Stage::new());
    *input(&mut stage.run().1) = node("AXScrollArea", "Results", (135., 145., 205., 90.));
    let call = staged_link(stage.clone());
    let seen = call("preview", None, None, None);
    let frame = seen["frame"].as_str().unwrap();
    let found = call("preview", Some(frame), None, None);
    let target = found["evidence"]["target"].clone();
    assert_eq!(target["ref"], "3");
    let action = json!({"kind":"scroll","lines":-3});
    let mut wrong = target.clone();
    wrong["ref"] = json!("4");
    assert_eq!(call("act", Some(frame), Some(wrong), Some(action.clone()))["ok"], false);
    let done = call("act", Some(frame), Some(target.clone()), Some(action));
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["evidence"]["target"], target);
    assert_eq!(done["evidence"]["verified"], true);
    assert_eq!(input(&mut stage.run().1).value.as_deref(), Some("-3"));
}

#[test]
fn a_sibling_window_or_password_taking_focus_during_the_walk_prevents_scroll() {
    let changes: [Change; 3] = [
        Box::new(|m| m.sibling_focused = true),
        Box::new(|m| m.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children[2].focused = true),
        Box::new(|m| m.front = None),
    ];
    for change in changes {
        let mut rig = Rig::armed(true);
        *input(&mut rig.fixture) = node("AXScrollArea", "Sections", (132., 150., 182., 72.));
        let frame = rig.frame();
        rig.fixture.while_the_path_is_walked = Some(change);
        let request = scroll_request(&rig, &frame, -4);
        assert_eq!(rig.ask(request)["ok"], false);
        assert!(input(&mut rig.fixture).value.is_none());
    }
}
