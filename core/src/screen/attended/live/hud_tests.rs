use super::{Steps, readback, ui};
use crate::screen::attended::WindowChoice::*;
use serde_json::json;
use ui::{Came, Done, Event, PauseWhy, Reach, hud::Badge};

fn open(id: u32) {
    ui::with(|strip| {
        let scope = ui::Scope::Window { id, app: "Notes".into(), title: "Plan".into() };
        strip.choose("one", ui::Recipient { agent: "Agent".into(), computer: None }, scope, ui::Asked::Person).unwrap();
        strip.intend(ui::Intent::Share).unwrap();
        strip.apply(Event::Granted { frame: None });
        strip.apply(Event::Reach(Reach::Work));
    });
}

fn worked(action: &str, came: Came) {
    ui::with(|strip| strip.apply(Event::Worked(Done { label: "Title".into(), action: action.into(), came: Some(came) })));
}

#[test]
fn blocks_keep_their_count_across_nested_dispatches_and_fresh_observations() {
    ui::reset();
    open(7);
    for (choices, kinds) in [
        (vec![Press(1), TypeText("Notes".into()), Wait { ms: 100 }], vec!["click", "type", "wait"]),
        (vec![Scroll { target: 1, delta: -1 }, PressKey { chord: vec!["Tab".into()] }], vec!["scroll", "key"]),
    ] {
        let batch = Steps::advised("one", &Block(choices));
        for (index, kind) in kinds.iter().enumerate() {
            let inner = Steps::begin("one", 1);
            let calm = ui::with(|strip| strip.begin_calm("one", 7).unwrap());
            let hud = ui::with(|strip| strip.hud().unwrap());
            assert_eq!(hud.step, Some((index + 1, kinds.len())));
            assert_eq!(hud.badge, Badge::Settling);
            ui::with(|strip| strip.end_calm(calm));
            worked(kind, Came::Changed);
            drop(inner);
            assert_eq!(ui::with(|strip| strip.hud().unwrap().step), Some(((index + 2).min(kinds.len()), kinds.len())));
        }
        drop(batch);
        assert!(ui::with(|strip| strip.hud().unwrap().step.is_none()));
    }
}

#[test]
fn physical_input_interrupts_settling_and_late_guards_cannot_clear_a_new_window() {
    ui::reset();
    open(7);
    let batch = Steps::begin("one", 3);
    let calm = ui::with(|strip| strip.begin_calm("one", 7).unwrap());
    ui::with(|strip| {
        strip.apply(Event::Paused(PauseWhy::Typing));
        let hud = strip.hud().unwrap();
        assert_eq!(hud.badge, Badge::Takeover);
        assert!(hud.step.is_none());
        assert!(strip.begin_calm("one", 7).is_none());
        strip.apply(Event::Ended(ui::EndWhy::Person));
    });
    open(8);
    let _next = Steps::begin("one", 2);
    drop(batch);
    ui::with(|strip| {
        assert!(strip.begin_calm("one", 7).is_none());
        let next = strip.begin_calm("one", 8).unwrap();
        strip.end_calm(calm);
        assert_eq!(strip.hud().unwrap().badge, Badge::Settling);
        assert_eq!(strip.hud().unwrap().step, Some((1, 2)));
        strip.end_calm(next);
    });
}

#[test]
fn scoped_readback_overrides_a_native_redraw_and_cannot_follow_a_replacement() {
    ui::reset();
    open(7);
    let answer = json!({"ok":true,"evidence":{"next":"stop_unverified","result":{"status":"changed","effect":"unverified"}}});
    let reply = json!({"isError":true,"content":[{"type":"text","text":answer.to_string()}]});
    let returned = readback("one", || {
        worked("click", Came::Changed);
        reply.clone()
    });
    assert_eq!(returned, reply);
    ui::with(|strip| {
        assert!(strip.unverified());
        assert!(strip.changed_button("one").1.is_none());
        assert_eq!(strip.voice("one").unwrap().done.unwrap().came, Some(Came::Unseen));
    });
    worked("type", Came::Changed);
    assert!(!ui::with(|strip| strip.unverified()));
    worked("type", Came::Unseen);
    assert!(ui::with(|strip| strip.unverified()));
    readback("one", || {
        ui::with(|strip| strip.apply(Event::Ended(ui::EndWhy::Person)));
        open(8);
        reply
    });
    assert!(!ui::with(|strip| strip.unverified()));
}

#[test]
fn a_spoken_dispatch_without_confirmation_warns_only_under_its_original_grant() {
    ui::reset();
    open(7);
    let receipt = json!({"ok":false,"evidence":{"sent":true,"verified":false}});
    readback("one", || receipt.clone());
    assert!(ui::with(|strip| strip.unverified()));
    ui::with(|strip| strip.apply(Event::Reach(Reach::Work)));
    assert!(!ui::with(|strip| strip.unverified()));
    readback("one", || {
        ui::with(|strip| strip.apply(Event::Reach(Reach::Work)));
        receipt
    });
    assert!(!ui::with(|strip| strip.unverified()));
}
