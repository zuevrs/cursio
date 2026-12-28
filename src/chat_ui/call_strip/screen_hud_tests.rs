use crate::chat_ui::call_screen::{floating_hud, thread_hud};
use crate::screen::attended::Review;
use crate::screen::attended_ui::{self as share, Ask, AskKind, Event, Intent, Reach, Ui};

fn sharing() -> Ui {
    let mut ui = Ui::new();
    let scope = share::Scope::Window { id: 7, app: "Notes".into(), title: "Plan".into() };
    ui.choose("one", share::Recipient { agent: "Agent".into(), computer: None }, scope, share::Asked::Person).unwrap();
    ui.intend(Intent::Share).unwrap();
    ui.apply(Event::Granted { frame: None });
    ui.strip_is(true);
    ui
}

#[test]
fn standalone_and_voice_use_the_same_live_state_and_a_call_cannot_inherit_another_share() {
    let mut ui = sharing();
    let command = ui.window_call_offer("one").unwrap();
    assert!(thread_hud(&ui, "two", None).is_none());
    assert_eq!(thread_hud(&ui, "one", None).unwrap().status, floating_hud(&ui).unwrap().status);
    assert!(ui.bind_window_call("one", &command, 12));
    ui.apply(Event::Reach(Reach::Work));
    assert!(thread_hud(&ui, "one", None).is_none());
    assert!(thread_hud(&ui, "one", Some(13)).is_none());
    ui.begin_steps("one", 3).unwrap();
    ui.begin_calm("one", 7).unwrap();
    let combined = thread_hud(&ui, "one", Some(12)).unwrap();
    assert!(combined.settling);
    assert_eq!(combined.status, floating_hud(&ui).unwrap().status);
    ui.apply(Event::Paused(share::PauseWhy::Typing));
    let interrupted = thread_hud(&ui, "one", Some(12)).unwrap();
    assert!(interrupted.warn && !interrupted.settling);
    assert!(ui.finish_call_share("one", 12).is_some());
    assert!(thread_hud(&ui, "one", Some(12)).is_none());
    assert!(floating_hud(&ui).is_none());
}

#[test]
fn review_is_local_to_the_question_and_protected_actions_have_no_preview() {
    let mut ui = sharing();
    ui.apply(Event::Reach(Reach::Work));
    let ask = |id, kind| Ask { id, kind, target: share::Target {
        label: "Destination".into(), action: "type".into(), selector: "private-selector".into(), rect: Default::default(),
    }};
    for (kind, preview) in [("type", "Snow  day"), ("key", "Control Shift Z"), ("wait", "500 ms")] {
        ui.apply(Event::Asks(ask(1, AskKind::Target)));
        ui.set_review(Some(Review { target: "Destination".into(), kind, preview: Some(preview.into()) }));
        let hud = floating_hud(&ui).unwrap();
        assert!(hud.status.contains(preview) && hud.status.contains("Destination"));
        assert!(!hud.status.contains("private-selector"));
        ui.apply(Event::Unasked(1));
        assert!(!floating_hud(&ui).unwrap().status.contains(preview));
    }
    ui.apply(Event::Asks(ask(2, AskKind::Manual(share::Manual::Password))));
    ui.set_review(Some(Review { target: "Destination".into(), kind: "type", preview: Some("private value".into()) }));
    let hud = floating_hud(&ui).unwrap();
    assert!(!hud.status.contains("Destination") && !hud.status.contains("private value"));
}

#[test]
fn a_warning_survives_the_end_of_the_counter_but_not_the_share() {
    let mut ui = sharing();
    ui.apply(Event::Reach(Reach::Work));
    let batch = ui.begin_steps("one", 1).unwrap();
    ui.apply(Event::Worked(share::Done { label: "Title".into(), action: "type".into(), came: Some(share::Came::Unseen) }));
    ui.end_steps(batch);
    assert!(thread_hud(&ui, "one", None).unwrap().warn);
    assert!(thread_hud(&ui, "one", Some(15)).unwrap().warn);
    ui.intend(Intent::Stop).unwrap();
    assert!(floating_hud(&ui).is_none());
}

#[test]
fn opposite_scroll_reviews_differ_and_a_late_withdrawal_keeps_the_current_question() {
    let mut ui = sharing();
    ui.apply(Event::Reach(Reach::Work));
    let mut ask = |id, delta: &str| {
        let target = share::Target { label: "List".into(), action: "scroll".into(), selector: String::new(), rect: Default::default() };
        ui.apply(Event::Asks(Ask { id, kind: AskKind::Target, target }));
        ui.set_review(Some(Review { target: "List".into(), kind: "scroll", preview: Some(delta.into()) }));
        floating_hud(&ui).unwrap().status
    };
    let up = ask(1, "-1");
    let down = ask(2, "1");
    assert_ne!(up, down);
    ui.apply(Event::Unasked(1));
    assert_eq!(floating_hud(&ui).unwrap().status, down);
    ui.apply(Event::Covered);
    ui.apply(Event::Unasked(2));
    assert!(floating_hud(&ui).unwrap().warn);
}
