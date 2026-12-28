use super::*;
use WindowChoice::*;
use crate::screen::attended::{fake::{Element, Fake}, rig::Rig};

fn control(role: &str, name: &str) -> Target {
    Target { role: role.into(), name: name.into(), secure: false, rect: None }
}

#[test]
fn fresh_handles_preserve_identity_across_mixed_blocks() {
    let list = [("1", control("Button", "Load")), ("2", control("AXScrollArea", "Results"))];
    let field = ("3".into(), control("Edit", "Title"));
    let steps = vec![Press(1), Wait { ms: 50 }, Scroll { target: 2, delta: -1 }];
    let mut queue = block::bind(steps, "", &[], &list, Some(&field)).unwrap();
    let moved = [("7", list[1].1.clone()), ("8", list[0].1.clone())];
    assert_eq!(queue.pop_front().unwrap().resolve(&moved, None), Some(Press(2)));
    assert_eq!(queue.pop_front().unwrap().resolve(&moved, None), Some(Wait { ms: 50 }));
    assert_eq!(queue.pop_front().unwrap().resolve(&moved, None), Some(Scroll { target: 1, delta: -1 }));
    let step = || Scroll { target: 2, delta: 1 };
    let other = [("2", control("AXScrollArea", "Another"))];
    assert!(block::bind(vec![step()], "", &[], &list, None).unwrap().pop_front().unwrap().resolve(&other, None).is_none());
    let keys = || PressKey { chord: vec!["Ctrl".into(), "S".into()] };
    let mut queue = block::bind(vec![TypeText("Sky".into()), keys()], "Sky", &[], &list, Some(&field)).unwrap();
    assert_eq!(queue.pop_front().unwrap().resolve(&list, Some(&field)), Some(TypeText("Sky".into())));
    let changed = ("3".into(), control("Edit", "Account"));
    assert!(queue.pop_front().unwrap().resolve(&list, Some(&changed)).is_none());
    for steps in [vec![Wait { ms: 49 }], vec![Wait { ms: 3001 }], vec![Press(2)],
        vec![Scroll { target: 1, delta: 1 }], vec![Scroll { target: 2, delta: 2 }],
        vec![step(), step(), step(), step()], vec![PressKey { chord: vec!["cmd".into(), "q".into()] }]] {
        assert!(block::bind(steps, "", &[], &list, Some(&field)).is_none());
    }
}

#[test]
fn only_the_owner_can_inspect_the_exact_outstanding_review() {
    let mut secret = control("Edit", "Password");
    let action = Action::Type("do not display".into());
    assert!(crate::screen::attended::Review::new(&secret, "type", &action).preview.is_none());
    secret.name = "Title".into();
    secret.secure = true;
    assert!(crate::screen::attended::Review::new(&secret, "type", &action).preview.is_none());
    let rig = Rig::over(Fake::new("Notes").with_element(Element::new("Edit", "Title")));
    let grant = rig.grant("owner", Authority::Do);
    rig.needs_approval_for(&["Title"]);
    let seen = rig.look("owner", &grant);
    for (action, kind, expected) in [(json!({"kind":"type","text":"Blue  sky"}), "type", "Blue  sky"),
        (json!({"kind":"key","keys":["ctrl+s"]}), "key", "ctrl+s")] {
        let reply = rig.act("owner", &grant, &seen["frame"], json!({"role":"Edit","name":"Title"}), action);
        assert_eq!(reply["ok"], false);
        let state = rig.controller.state("owner");
        let review = state.review.unwrap();
        assert_eq!((review.kind, review.target.as_str(), review.preview.as_deref()), (kind, "Title", Some(expected)));
        assert!(rig.controller.state("other").review.is_none());
        assert!(!format!("{review:?}").contains(expected));
        rig.controller.decline("owner", &state.asking.unwrap().id).unwrap();
        assert!(rig.controller.state("owner").review.is_none());
    }
}

#[test]
fn the_controller_spends_each_review_once_and_stops_on_a_failed_readback() {
    use crate::screen::attended::{Adapter, Door};
    use crate::screen::attended_agent::{Attended, Through, Origin, mcp};
    for landed in [true, false] {
        let fake = Arc::new(Fake::new("Notes").with_element(Element::new("AXTextField", "Title")).with_keys());
        let backend = fake.clone();
        let controller = Arc::new(Controller::new(Arc::new(move |call: &Value| {
            let mut answer = backend.handle(call);
            if call["op"] == "preview" && answer["ok"] == true {
                let value = if landed && !backend.typed().is_empty() { "Sky" } else { "" };
                answer["tree"] = json!({"role":"window","children":[
                    {"ref":"e4","role":"AXTextField","name":"Title","focused":true,"value":value}
                ]});
                if call.get("selector").is_some() { answer["evidence"]["target"]["ref"] = "e4".into(); }
            }
            if call["op"] == "act" && answer["ok"] == true { answer["evidence"]["verified"] = true.into(); }
            answer
        })).with_guard(Arc::new(|_: &Value| Response::yes("allowed").to_value())));
        controller.look_after_steps(Duration::ZERO);
        controller.thread_began("owner").unwrap();
        let grant = controller.grant("owner", "w1", Scope::Window, Authority::Do, 60_000).unwrap();
        let door = Arc::new(Door::new(controller.clone()));
        door.bind("owner", true);
        let agent = Attended::new();
        agent.connect(Through(door));
        agent.bind("owner", "codex", &json!({"protocolVersion":1,"agentCapabilities":{"mcpCapabilities":{"http":true}}}), Origin::Person).unwrap();
        let mark = mcp::mark_of(&grant.lease);
        let host = mcp::Host { thread:"owner".into(), lease:grant.lease, window:Some(grant.window), generation:grant.generation };
        let weak = Arc::downgrade(&controller);
        let reviews = Arc::new(Mutex::new(Vec::new()));
        let log = reviews.clone();
        controller.subscribe(move |event| {
            if let Event::Approval { id, .. } = event {
                let core = weak.upgrade().unwrap();
                log.locked().push(core.state("owner").review.unwrap().kind);
                core.approve("owner", id).unwrap();
            }
        });
        let result = controller.follow_window_goal("owner", &mark, "Use Sky for the heading", Arc::new(AtomicBool::new(false)),
            Some(&mut |_, _| Some((Block(vec![TypeText("Sky".into()), Wait { ms: 50 }, PressKey { chord: vec!["Tab".into()] }]), true))),
            |args| controller.delegated_call("owner", args, || mcp::call_with(&agent, &host, args)));
        assert_eq!(fake.typed().len(), 1);
        assert_eq!(fake.keyed().len(), usize::from(landed));
        if landed {
            assert_eq!(result, Some(SpokenResult::Pressed(3)));
            assert_eq!(*reviews.locked(), ["type", "wait", "key"]);
        } else {
            assert!(result.is_none());
            assert_eq!(*reviews.locked(), ["type"]);
        }
    }
}
