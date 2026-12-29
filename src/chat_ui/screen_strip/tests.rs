use super::*;

#[test]
fn the_drawer_leaves_the_controls_anchored_below_the_window() {
    let area = Frame { x: -1200.0, y: 30.0, w: 1200.0, h: 850.0 };
    let ceiling = 900.0;
    let window = share::Rect::new(-1000.0, 100.0, 800.0, 500.0);
    let bar = dock(window, area, ceiling, strip_height(false));
    assert!(bar.y + bar.h < ceiling - window.y - window.h);
    assert_eq!(bar.x + bar.w / 2.0, window.x + window.w / 2.0);
    let resize = |frame, asking| {
        let next = strip_frame(&flip(frame, ceiling), asking, false, &[flip(area, ceiling)]).unwrap();
        flip(next, ceiling)
    };
    let open = resize(bar, true);
    assert_eq!(open.y, bar.y);
    assert_eq!(resize(open, false), bar);
}

#[test]
fn risky_steps_are_declined_only_for_the_share_that_disabled_prompts() {
    use share::*;
    let mut ui = Ui::new();
    let scope = Scope::Window { id: 1, app: "Canvas".into(), title: "Work".into() };
    ui.choose("north", Recipient { agent: "Helper".into(), computer: None }, scope, Asked::Person).unwrap();
    ui.intend(Intent::Share).unwrap();
    ui.apply(Event::Granted { frame: None });
    ui.apply(Event::Reach(Reach::Work));
    let generation = ui.control_stamp().0;
    let ask = |id, kind| Event::Asks(Ask {
        id, kind, target: Target { selector: String::new(), label: "Send".into(), action: "click".into(),
            rect: Rect::new(1.0, 2.0, 30.0, 20.0) },
    });
    let block = Some((generation, Access::ActBlockRisk));
    ui.apply(ask(1, AskKind::Risky(Risk::Send)));
    assert_eq!(blocked_step(&mut ui, Some((generation, Access::default()))), None);
    assert_eq!(blocked_step(&mut ui, Some((generation + 1, Access::ActBlockRisk))), None);
    assert_eq!(blocked_step(&mut ui, block), Some(Request::Answer { ask: 1, allow: false }));
    assert_eq!(blocked_step(&mut ui, block), None);
    for kind in [AskKind::Manual(Manual::Password), AskKind::Manual(Manual::Protected), AskKind::Target] {
        ui.apply(ask(2, kind));
        assert_eq!(blocked_step(&mut ui, block), None);
        assert_eq!(ui.live().unwrap().asking.as_ref().unwrap().kind, kind);
        ui.apply(Event::Unasked(2));
    }
}
