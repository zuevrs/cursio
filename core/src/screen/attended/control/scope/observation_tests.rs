//! Only the native window is simulated. The controller, selector, readback,
//! agent adapter and spoken turn all use their normal dispatch paths.
use super::*;
use crate::screen::attended::{Door, fake::{Element, Fake}};
use crate::screen::attended_agent::{Attended, Origin, Through, mcp};

const ORDER: &str = "open Settings and enable Dark Mode";

#[derive(Clone, Copy, PartialEq)]
enum Page { Off, On, Unknown, Duplicate, Stuck, OtherWindow, OtherControl }

fn run(words: &str, button: &str, switch: &'static str, page: Page, authority: Authority) -> (Option<SpokenResult>, Vec<String>) {
    let inspect = SpokenResult::is_inspection(words);
    let fake = Arc::new(Fake::new("Studio"));
    for label in ["Save", "Delete", "Name", "Password"] { fake.without(label); }
    let label = if page == Page::OtherControl { "Night Shift" } else { "Dark Mode" };
    fake.add(if inspect { Element::new(switch, label) } else { Element::new(button, "Settings") });
    let backend = fake.clone();
    let controller = Arc::new(Controller::new(Arc::new(move |call: &Value| {
        let mut reply = backend.handle(call);
        if call["op"] == "act" && reply["ok"] == true && backend.clicks() == ["Settings"] {
            backend.without("Settings");
            backend.add(Element::new(switch, label));
            if page == Page::Duplicate { backend.add(Element::new(switch, label)); }
            if page == Page::OtherWindow { backend.move_to("other"); }
        }
        if call["op"] == "preview" && reply["ok"] == true {
            let on = page == Page::On || page != Page::Stuck && backend.clicks().len() == 2;
            for node in reply["tree"]["children"].as_array_mut().unwrap() {
                if node["role"] == switch && page != Page::Unknown { node["checked"] = on.into(); }
            }
            if let Some(selector) = call.get("selector") {
                reply["evidence"]["target"]["ref"] = selector["ref"].clone();
            }
        }
        reply
    })).with_guard(Arc::new(|_: &Value| Response::yes("allowed").to_value())));
    controller.look_after_steps(Duration::ZERO);
    controller.thread_began("owner").unwrap();
    let grant = controller.grant("owner", "w1", Scope::Window, authority, 60_000).unwrap();
    let door = Arc::new(Door::new(controller.clone()));
    door.bind("owner", true);
    let agent = Attended::new();
    agent.connect(Through(door));
    agent.bind("owner", "codex", &json!({"protocolVersion":1,"agentCapabilities":{"mcpCapabilities":{"http":true}}}), Origin::Person).unwrap();
    let mark = mcp::mark_of(&grant.lease);
    let host = mcp::Host { thread:"owner".into(), lease:grant.lease, window:Some(grant.window), generation:grant.generation };
    let result = controller.follow_spoken_controls("owner", &mark, words, Arc::default(), |args| {
        if authority == Authority::View { assert_eq!(args, &json!({"op":"preview"})); }
        controller.delegated_call("owner", args, || mcp::call_with(&agent, &host, args))
    });
    (result, fake.clicks())
}

#[test]
fn settings_reveals_a_switch_and_the_adapter_verifies_the_requested_state() {
    for (button, switch) in [("AXButton", "AXSwitch"), ("Button", "CheckBox")] {
        for words in [ORDER, "Откройте настройки и включите тёмный режим"] {
            let (result, clicks) = run(words, button, switch, Page::Off, Authority::Do);
            assert_eq!(clicks, ["Settings", "Dark Mode"], "{result:?}");
            assert_eq!(result, Some(SpokenResult::Verified(2)));
            let (result, clicks) = run(words, button, switch, Page::On, Authority::Do);
            assert_eq!(clicks, ["Settings"]);
            assert_eq!(result, Some(SpokenResult::AlreadySet("Dark Mode".into())));
        }
    }
}

#[test]
fn an_uncertain_transition_or_toggle_never_repeats_a_press() {
    for page in [Page::Unknown, Page::Duplicate, Page::OtherWindow, Page::OtherControl, Page::Stuck] {
        let (result, clicks) = run(ORDER, "AXButton", "AXSwitch", page, Authority::Do);
        assert!(!matches!(result, Some(SpokenResult::Verified(_) | SpokenResult::AlreadySet(_))));
        if page == Page::Stuck { assert_eq!(clicks, ["Settings", "Dark Mode"]); }
        else { assert_eq!(clicks, ["Settings"]); }
    }
}

#[test]
fn a_view_lease_can_answer_but_cannot_open_settings() {
    for words in ["what is currently enabled?", "Что сейчас включено?"] {
        let (result, clicks) = run(words, "Button", "CheckBox", Page::On, Authority::View);
        assert_eq!(result, Some(SpokenResult::Enabled(vec!["Dark Mode".into()])));
        assert!(clicks.is_empty());
    }
    assert_eq!(run(ORDER, "Button", "CheckBox", Page::Off, Authority::View), (None, vec![]));
}
