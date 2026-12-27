use super::{Authority, DelegatedTurn, Grant, Signal};
use serde_json::json;
use std::sync::Arc;
use crate::unpoisoned::Locked as _;
use crate::screen::attended::{fake::{Element, Fake}, rig::Rig};
use std::sync::atomic::{AtomicBool, Ordering};

const OWNER: &str = "speaker";

fn start(rig: &Rig, grant: &Grant, words: &str) -> DelegatedTurn {
    let mark = crate::screen::attended_agent::mcp::mark_of(&grant.lease);
    rig.controller.delegate_voice(OWNER, Some(&mark), words, Arc::new(AtomicBool::new(false))).unwrap()
}

fn press(rig: &Rig, grant: &Grant, name: &str) -> bool {
    let seen = rig.look(OWNER, grant);
    assert_eq!(seen["ok"], true, "{seen}");
    rig.click(OWNER, grant, &seen["frame"], name)["ok"] == true
}

#[test]
fn the_actual_button_sequence_stops_at_the_last_name_even_with_fresh_frames() {
    let rig = Rig::over(Fake::new("Fixture").with_element(Element::new("button", "Meridian"))
        .with_element(Element::new("button", "Tidal Pool")).with_element(Element::new("button", "Orchid")));
    let grant = rig.grant(OWNER, Authority::Do);
    let turn = start(&rig, &grant, "Press buttons Meridian, «Tidal Pool» and Orchid");
    for name in ["Meridian", "Tidal Pool", "Orchid"] {
        assert!(press(&rig, &grant, name));
    }
    assert!(!press(&rig, &grant, "Save"));
    drop(turn);
    assert!(!press(&rig, &grant, "Delete"));
    assert_eq!(rig.fake.clicks(), ["Meridian", "Tidal Pool", "Orchid"]);
    rig.controller.agent_works(OWNER, false);
    rig.controller.talked(OWNER);
    assert!(press(&rig, &grant, "Save"));
}

#[test]
fn the_first_failed_step_retires_the_tail_and_a_fresh_turn_can_retry() {
    let rig = Rig::new();
    let grant = rig.grant(OWNER, Authority::Do);
    for title in ["Delete", "Save"] {
        let _turn = start(&rig, &grant, "Press button Save then press button Delete");
        assert!(press(&rig, &grant, "Save"));
        if title == "Delete" {
            assert!(press(&rig, &grant, title));
            assert!(!press(&rig, &grant, "Save"));
        } else {
            assert!(!press(&rig, &grant, title));
            assert!(!press(&rig, &grant, "Delete"));
        }
    }
    let _turn = start(&rig, &grant, "Press button Save");
    assert!(!press(&rig, &grant, "Delete"));
    assert!(!press(&rig, &grant, "Save"));
    let _again = start(&rig, &grant, "Press button Save");
    assert!(press(&rig, &grant, "Save"));
}

#[test]
fn policy_delay_cannot_outlive_a_cancel_or_spend_the_step_in_a_new_lease() {
    let rig = Rig::new();
    let grant = rig.grant(OWNER, Authority::Do);
    let mark = crate::screen::attended_agent::mcp::mark_of(&grant.lease);
    let cancelled = Arc::new(AtomicBool::new(false));
    let _turn = rig.controller.delegate_voice(OWNER, Some(&mark), "Press button Save", cancelled.clone()).unwrap();
    let frame = rig.look(OWNER, &grant)["frame"].clone();
    *rig.during.locked() = Some(Arc::new(move || cancelled.store(true, Ordering::Release)));
    assert_eq!(rig.click(OWNER, &grant, &frame, "Save")["ok"], false);
    *rig.during.locked() = None;
    assert!(rig.fake.clicks().is_empty());
    let _fresh = start(&rig, &grant, "Press button Save");
    rig.controller.signal(Signal::ManualInput);
    rig.controller.resume(OWNER).unwrap();
    assert!(!press(&rig, &grant, "Save"));
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn a_handle_cannot_disambiguate_twins_and_a_read_remains_a_read() {
    let rig = Rig::over(Fake::new("Fixture").with_element(Element::new("button", "SAVE")));
    let grant = rig.grant(OWNER, Authority::Do);
    let _turn = start(&rig, &grant, "Press button Save");
    let frame = rig.look(OWNER, &grant)["frame"].clone();
    let reply = rig.act(OWNER, &grant, &frame, json!({"ref":"e0"}), json!({"kind":"click"}));
    assert_eq!(reply["ok"], false);
    assert!(rig.fake.clicks().is_empty());
    assert_eq!(rig.look(OWNER, &grant)["ok"], true);
}

#[test]
fn the_spoken_title_does_not_replace_the_persons_yes() {
    let rig = Rig::new();
    let grant = rig.grant(OWNER, Authority::Do);
    rig.needs_approval_for(&["Save"]);
    let _turn = start(&rig, &grant, "Click button Save");
    let frame = rig.look(OWNER, &grant)["frame"].clone();
    assert_eq!(rig.click(OWNER, &grant, &frame, "Save")["ok"], false);
    assert!(rig.fake.clicks().is_empty());
    let question = rig.question().unwrap();
    rig.controller.approve(OWNER, &question).unwrap();
    assert_eq!(rig.click(OWNER, &grant, &frame, "Save")["ok"], true);
    assert!(!press(&rig, &grant, "Delete"));
}

#[test]
fn an_old_owner_cannot_carry_authority_across_a_lease_change() {
    let rig = Rig::new();
    let old = rig.grant(OWNER, Authority::Do);
    let _turn = start(&rig, &old, "Press button Save");
    rig.controller.signal(Signal::WindowGone);
    let other = rig.grant("peer", Authority::Do);
    let seen = rig.look("peer", &other);
    assert_eq!(rig.click("peer", &other, &seen["frame"], "Delete")["ok"], true);
    rig.controller.signal(Signal::WindowGone);
    let new = rig.grant(OWNER, Authority::Do);
    assert!(!press(&rig, &new, "Save"));
    let old_mark = crate::screen::attended_agent::mcp::mark_of(&old.lease);
    assert!(rig.controller.delegate_voice(OWNER, Some(&old_mark), "Press button Save", Arc::new(AtomicBool::new(false))).is_none());
    let _retry = start(&rig, &new, "Press button Save");
    assert!(press(&rig, &new, "Save"));
}

#[test]
fn an_error_before_the_adapter_submits_an_act_does_not_allow_a_fallback() {
    let rig = Rig::new();
    let grant = rig.grant(OWNER, Authority::Do);
    let _turn = start(&rig, &grant, "Press button Save");
    rig.controller.delegated_call(OWNER, &json!({"op":"act","button":"unknown"}), || json!({"isError":true}));
    assert!(!press(&rig, &grant, "Save"));
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn the_same_frame_delivered_concurrently_spends_the_click_once() {
    let rig = Rig::new();
    let grant = rig.grant(OWNER, Authority::Do);
    let _turn = start(&rig, &grant, "Press button Save");
    let frame = rig.look(OWNER, &grant)["frame"].clone();
    let ready = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let click = || {
            ready.wait();
            rig.click(OWNER, &grant, &frame, "Save")["ok"] == true
        };
        let other = scope.spawn(click);
        assert_ne!(click(), other.join().unwrap());
    });
    assert_eq!(rig.fake.clicks(), ["Save"]);
    assert!(!press(&rig, &grant, "Delete"));
}

#[test]
fn a_list_stops_on_uncertainty_and_cannot_move_to_the_next_turn() {
    for replace in [false, true] {
        let rig = Rig::new();
        let grant = rig.grant(OWNER, Authority::Do);
        let turn = start(&rig, &grant, "Select Save and Delete");
        let titles = ["Save".to_string(), "Delete".to_string()];
        let mut next = None;
        let mut requests = Vec::new();
        let answer = rig.controller.press_list(OWNER, &grant.lease, &titles, |step| {
            let name = step["button"].as_str().unwrap();
            requests.push(name.to_string());
            assert!(press(&rig, &grant, name));
            if replace {
                rig.controller.agent_works(OWNER, false);
                rig.controller.talked(OWNER);
                next = Some(start(&rig, &grant, "Press button Delete"));
                assert!(!press(&rig, &grant, "Delete"));
            }
            json!({"isError":false,"content":[{"type":"text","text":"{}"}]})
        });
        assert!(answer.is_some());
        assert_eq!(requests, ["Save"]);
        if !replace { assert!(!press(&rig, &grant, "Delete")); }
        assert_eq!(rig.fake.clicks(), ["Save"]);
        assert!(turn.report().is_none());
    }
}

#[test]
fn verified_actions_finish_one_spoken_list_and_do_not_replay() {
    let rig = Rig::over(Fake::new("Fixture").with_element(Element::new("button", "Night")).with_element(Element::new("button", "Day")));
    let grant = rig.grant(OWNER, Authority::Do);
    let titles = ["Night".to_string(), "Day".to_string()];
    assert!(rig.controller.press_list(OWNER, &grant.lease, &titles, |_| unreachable!()).is_none());
    let turn = start(&rig, &grant, "Choose Night then Day");
    let reply = rig.controller.press_list(OWNER, &grant.lease, &titles, |step| {
        assert!(press(&rig, &grant, step["button"].as_str().unwrap()));
        let body = json!({"ok":true,"evidence":{"next":"check_goal","result":{"status":"changed","effect":"replaced"}}});
        json!({"isError":false,"content":[{"type":"text","text":body.to_string()}]})
    });
    assert!(reply.is_some());
    assert!(turn.report().is_some());
    assert_eq!(rig.fake.clicks(), ["Night", "Day"]);
    assert!(rig.controller.press_list(OWNER, &grant.lease, &titles, |_| unreachable!()).is_none());
}

#[test]
fn a_window_handoff_uses_observed_controls_and_never_treats_a_message_as_an_effect() {
    for (confirmed, missing) in [(false, false), (true, false), (true, true)] {
        let rig = Rig::over(Fake::new("Studio").with_element(Element::new("button", "draft"))
            .with_element(Element::new("button", "proof")));
        let grant = rig.grant(OWNER, Authority::Do);
        let mark = crate::screen::attended_agent::mcp::mark_of(&grant.lease);
        let run = |words: &str| rig.controller.follow_spoken_controls(
            OWNER, &mark, words, Arc::new(AtomicBool::new(false)), |step| {
                if step["op"] == "preview" {
                    assert_eq!(rig.look(OWNER, &grant)["ok"], true);
                    return json!({"isError":false});
                }
                let name = step["button"].as_str().unwrap();
                rig.controller.delegated_call(OWNER, step, || {
                    assert!(press(&rig, &grant, name));
                    let body = if confirmed {
                        json!({"ok":true,"evidence":{"next":"check_goal","result":{"status":"changed","effect":"replaced"}}})
                    } else { json!({"ok":true,"message":"Done"}) };
                    json!({"isError":false,"content":[{"type":"text","text":body.to_string()}]})
                })
            });
        use super::SpokenResult;
        assert_eq!(run("Choose draft or proof"), None);
        assert_eq!(run("Choose missing then proof"), Some(SpokenResult::NeedsTitle(0)));
        assert!(rig.fake.clicks().is_empty());
        // A missing second control can now request clarification with the verified prefix.
        if missing {
            assert_eq!(run("Choose draft then archive"), Some(SpokenResult::NeedsTitle(1)));
            assert_eq!(rig.fake.clicks(), ["draft"]);
            assert!(!press(&rig, &grant, "proof"));
            continue;
        }
        assert_eq!(run("Choose draft then proof"), confirmed.then_some(SpokenResult::Pressed(2)));
        if confirmed {
            assert_eq!(rig.fake.clicks(), ["draft", "proof"]);
        } else {
            assert_eq!(rig.fake.clicks(), ["draft"]);
        }
    }
}

#[test]
fn an_adviser_proposes_each_step_but_cannot_grant_it_or_skip_a_changed_window() {
    for case in ["approve", "refuse", "pause", "abort", "unverified"] {
        let rig = Rig::over(Fake::new("Calendar").with_element(Element::new("button", "weekday"))
            .with_element(Element::new("button", "weekend")));
        let grant = rig.grant(OWNER, Authority::Do);
        let mark = crate::screen::attended_agent::mcp::mark_of(&grant.lease);
        let flag = Arc::new(AtomicBool::new(false));
        let weak = Arc::downgrade(&rig.controller);
        let cancelled = flag.clone();
        let questions = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = questions.clone();
        rig.controller.subscribe(move |event| {
            if let super::Event::Approval { id, .. } = event {
                let controller = weak.upgrade().unwrap();
                count.fetch_add(1, Ordering::SeqCst);
                match case {
                    "refuse" => controller.decline(OWNER, id).unwrap(),
                    "pause" => { controller.signal(Signal::ManualInput); }
                    "abort" => cancelled.store(true, Ordering::SeqCst),
                    _ => controller.approve(OWNER, id).unwrap(),
                };
            }
        });
        let result = rig.controller.follow_window_goal(OWNER, &mark, "Set the availability for the entire week",
            flag, Some(&mut |used, names| {
                let title = match used.len() { 0 => "weekday", 1 => "weekend", _ => panic!("unnecessary model call after the last verified press") };
                names.iter().position(|v| v == title).map(|i| (crate::screen::attended::WindowChoice::Press(i + 1), used.len() == 1 || case == "unverified"))
            }), |args| {
                if args["op"] == "preview" {
                    assert_eq!(rig.look(OWNER, &grant)["ok"], true);
                    return json!({"isError":false});
                }
                let name = args["button"].as_str().unwrap();
                rig.controller.delegated_call(OWNER, args, || {
                    assert!(press(&rig, &grant, name));
                    let effect = if case == "unverified" { "unknown" } else { "replaced" };
                    let answer = json!({"ok":true,"evidence":{"next":"check_goal","result":{"status":"changed","effect":effect}}});
                    json!({"isError":false,"content":[{"type":"text","text":answer.to_string()}]})
                })
            });
        assert_eq!(questions.load(Ordering::SeqCst), if case == "approve" { 2 } else { 1 }, "{case}");
        assert_eq!(result, (case == "approve").then_some(super::SpokenResult::Pressed(2)), "{case}");
        match case {
            "approve" => assert_eq!(rig.fake.clicks(), ["weekday", "weekend"]),
            "unverified" => assert_eq!(rig.fake.clicks(), ["weekday"]),
            _ => assert!(rig.fake.clicks().is_empty()),
        }
    }
}
