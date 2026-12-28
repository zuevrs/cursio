use super::*;

#[test]
fn an_independent_share_survives_a_call_and_never_grants_it_control() {
    let mut ui = share::Ui::new();
    assert!(ui.voice("thread").is_none());
    select(&mut ui, 21, None);
    assert!(!recovery::combined(None, ui.call_of("thread")));
    assert!(!screen_share::authority::eligible(ui.call_of("thread"), Some(42), true));
    assert!(ui.finish_call_share("thread", 42).is_none());
    assert!(ui.live().is_some());
    assert!(screen_share::authority::eligible(ui.call_of("thread"), None, false));
}

fn select(ui: &mut share::Ui, id: u32, call: Option<u64>) {
    let scope = share::Scope::Window { id, app: "Notes".into(), title: "Draft".into() };
    ui.command("thread", share::Command::Select { agent: "Helper".into(), scope, listed: None, call }).unwrap();
    ui.intend(share::Intent::Share).unwrap();
    ui.apply(share::Event::Granted { frame: None });
    ui.strip_is(true);
}

#[test]
fn changing_and_detaching_windows_keeps_the_call_and_rejects_old_commands() {
    let mut ui = share::Ui::new();
    let active = Some(42);
    select(&mut ui, 21, active);
    let old = ui.work_and_front("thread").unwrap();
    let generation = ui.control_stamp().0;
    select(&mut ui, 22, active);
    assert!(recovery::combined(active, ui.call_of("thread")));
    assert!(!recovery::combined(Some(43), ui.call_of("thread")));
    assert!(!recovery::same_share("thread", generation, active, ui.owner(), ui.control_stamp().0, ui.call_of("thread")));
    assert!(ui.command("thread", old).unwrap().is_none());
    assert!(ui.release_window("thread", 42, generation).is_none());
    let now = ui.voice("thread").unwrap();
    assert_eq!(now.access, share::Reach::Look);
    assert!(now.frame.is_none() && now.ring.is_none() && now.asking.is_none());
    assert!(ui.command("thread", share::Command::Stop).unwrap().is_some());
    assert!(ui.live().is_none());
    select(&mut ui, 23, active);
    assert!(recovery::combined(active, ui.call_of("thread")));
}

#[test]
fn reused_frame_ids_cannot_resurrect_a_previous_image() {
    let mut frame = share::Frame { id: "f1".into(), width: 1, height: 1, png: Arc::new(vec![1]), at: None };
    let held = Held {
        generation: 1, frame: frame.id.clone(), png: Arc::downgrade(&frame.png),
        image: Arc::new(Image::from_bytes(ImageFormat::Png, frame.png.to_vec())),
    };
    assert!(held.matches(1, &frame));
    assert!(!held.matches(2, &frame));
    frame.png = Arc::new(vec![2]);
    assert!(!held.matches(1, &frame));
}
