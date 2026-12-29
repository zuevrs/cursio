use super::*;

fn sharing() -> Ui {
    let mut ui = Ui::new();
    let scope = Scope::Window { id: 7, app: "Notes".into(), title: "Plan".into() };
    ui.choose("one", Recipient { agent: "Agent".into(), computer: None }, scope, Asked::Person).unwrap();
    ui.intend(Intent::Share).unwrap();
    ui.apply(Event::Granted { frame: None });
    ui.apply(Event::Reach(Reach::Work));
    ui
}

#[test]
fn the_strip_follows_confirmed_steps_and_drops_everything_on_takeover() {
    let mut ui = sharing();
    assert!(ui.begin_steps("two", 3).is_none());
    let batch = ui.begin_steps("one", 3).unwrap();
    let calm = ui.begin_calm("one", 7).unwrap();
    let view = ui.hud().unwrap();
    assert_eq!(view.badge, Badge::Settling);
    assert_eq!(view.step, Some((1, 3)));
    assert!(view.escape_twice);
    ui.end_calm(calm);
    ui.apply(Event::Worked(Done { label: "Save".into(), action: "press".into(), came: None }));
    assert_eq!(ui.hud().unwrap().step, Some((2, 3)));
    ui.apply(Event::Paused(PauseWhy::Typing));
    ui.end_steps(batch);
    assert_eq!(ui.hud().unwrap().badge, Badge::Takeover);
    assert_eq!(ui.hud().unwrap().step, None);
    ui.apply(Event::Ended(EndWhy::Person));
    assert!(ui.hud().is_none());
}

#[test]
fn a_protected_review_never_exposes_the_target_or_an_older_highlight() {
    let mut ui = sharing();
    let rect = Rect::new(1., 2., 30., 40.);
    ui.apply(Event::Marked(Highlight { rect, label: "Save".into(), says: String::new(), doing: false }));
    assert_eq!(ui.hud().unwrap().control, Some(("Save".into(), rect)));
    let target = Target { selector: "hidden".into(), label: "private".into(), action: "type".into(), rect };
    ui.apply(Event::Asks(Ask { id: 1, kind: AskKind::Manual(Manual::Password), target }));
    let view = ui.hud().unwrap();
    assert_eq!(view.badge, Badge::Review);
    assert_eq!(view.control, None);
    assert_eq!(view.review, Some(AskKind::Manual(Manual::Password)));
    ui.apply(Event::Paused(PauseWhy::Person));
    assert_eq!(ui.hud().unwrap().badge, Badge::Paused(PauseWhy::Person));
    assert_eq!(ui.hud().unwrap().review, None);
}
