use super::*;

#[test]
fn local_review_tracks_only_the_live_question() {
    let mut ui = Ui::new();
    let scope = Scope::Window { id: 27, app: "Notes".into(), title: "Plan".into() };
    ui.choose("owner", Recipient { agent: "Codex".into(), computer: None }, scope, Asked::Person).unwrap();
    ui.intend(Intent::Share).unwrap();
    ui.apply(Event::Granted { frame: None });
    let target = Target { selector: String::new(), label: "Title".into(), action: "type".into(), rect: Rect::default() };
    ui.apply(Event::Asks(Ask { id: 7, kind: AskKind::Target, target }));
    let review = crate::screen::attended::Review { target: "Title".into(), kind: "type", preview: Some("Snow  day".into()) };
    ui.set_review(Some(review.clone()));
    assert_eq!(ui.pending_review(), Some(&review));
    assert!(ui.live().unwrap().asking.as_ref().unwrap().target.action.contains("Snow  day"));
    ui.apply(Event::Unasked(7));
    assert!(ui.pending_review().is_none());
}
