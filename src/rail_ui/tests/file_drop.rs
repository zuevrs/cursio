//! Files dragged over the rail and let go on a tile: the tile under them takes the lit square and the shell is told once for each change (its bubble says what
//! letting go does), letting go says whose tile it was and the paths, and the card puts the paths in its reply as words that nobody has sent. A tile whose card has
//! no reply listens to none of it. The drag is the toolkit's own (`FileDropEvent`, as the tab strip's drop tests make it), so the windows are the ones a real drag
//! reaches; what the pointer loop of the shell does while a drag is on is read from the code and told in the report.

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ExternalPaths, FileDropEvent, PlatformInput};
use std::path::PathBuf;

/// A pill over `agents`, in a window of its size, and what the pill told whoever listens, in order.
fn pill_of(agents: Vec<Agent>, open: Option<usize>, cx: &mut gpui_kit::TestAppContext) -> (Entity<RailState>, Rc<RefCell<Vec<RailEvent>>>, AnyWindowHandle) {
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        card: open.map(|at| plain_card(agents[at].clone())),
        agents: agents.clone(),
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let events: Rc<RefCell<Vec<RailEvent>>> = Rc::new(RefCell::new(Vec::new()));
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &RailEvent, _| events.borrow_mut().push(event.clone())).detach();
        let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|cx| Pill::new(state.clone(), cx))).expect("a window");
        handle
    });
    cx.update_window(handle, |_, window, cx| {
        let (w, h) = rail::rail_size(agents.len());
        window.resize(gpui_kit::size(px(w as f32), px(h as f32)));
        window.bounds_changed(cx);
    })
    .unwrap();
    (state, events, handle)
}

/// What the pill draws now.
fn seen_now(cx: &mut gpui_kit::TestAppContext, handle: AnyWindowHandle) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget_named("rail-");
        window.render_frame(cx);
        drawn(window, cx, &["rail-slot-1"])
    })
    .unwrap()
}

/// The middle of what was drawn under `name`, in the window's points.
fn middle(seen: &Seen, name: &str) -> gpui_kit::Point<gpui_kit::Pixels> {
    let (x, y) = centre_of(seen, name);
    gpui_kit::point(px(x), px(y))
}

fn centre_of(seen: &Seen, name: &str) -> (f32, f32) {
    let at = seen.of(name);
    (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0)
}

/// Each step of a drag is an update of its own: what is emitted reaches whoever listens when the update is over.
fn step(cx: &mut gpui_kit::TestAppContext, handle: AnyWindowHandle, event: FileDropEvent) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(PlatformInput::FileDrop(event), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

fn files(names: &[&str]) -> ExternalPaths {
    ExternalPaths(names.iter().map(PathBuf::from).collect::<Vec<_>>().into())
}

fn said(events: &Rc<RefCell<Vec<RailEvent>>>) -> Vec<RailEvent> {
    events.borrow().iter().filter(|event| matches!(event, RailEvent::Dropping(_) | RailEvent::Drop(..))).cloned().collect()
}

#[gpui_kit::test]
fn files_over_a_tile_that_takes_them_light_it_and_say_so_once_for_each_change(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    rail::clear_slot_controls();
    let (_state, events, handle) = pill_of(vec![agent(1, Look::Working), agent(2, Look::Idle), agent(3, Look::Done)], None, cx);
    let seen = seen_now(cx, handle);
    assert!(!seen.has("rail-lit"), "no card is open and nothing is over a tile: none is lit");
    // Onto the second tile: it is lit at once and the shell is told which it is, once.
    step(cx, handle, FileDropEvent::Entered { position: middle(&seen, "rail-slot-2"), paths: files(&["/tmp/shot.png"]) });
    assert_eq!(said(&events), [RailEvent::Dropping(Some(1))]);
    let lit = seen_now(cx, handle);
    assert!(lit.has("rail-lit"), "the tile under the files has the lit square");
    assert!((lit.of("rail-lit")[1] - lit.of("rail-slot-2")[1]).abs() < 0.5, "{:?} on {:?}", lit.of("rail-lit"), lit.of("rail-slot-2"));
    // A move within it says nothing more.
    let (x, y) = centre_of(&seen, "rail-slot-2");
    step(cx, handle, FileDropEvent::Pending { position: gpui_kit::point(px(x), px(y + 3.0)) });
    assert_eq!(said(&events), [RailEvent::Dropping(Some(1))]);
    // Onto the next: it is said, and the first lets go of the square.
    step(cx, handle, FileDropEvent::Pending { position: middle(&seen, "rail-slot-3") });
    assert_eq!(said(&events), [RailEvent::Dropping(Some(1)), RailEvent::Dropping(Some(2))]);
    // The square glides from tile to tile as it does for a card that is open, so it is looked at when it has come.
    widgets::advance_clock(Duration::from_millis(600));
    let moved = seen_now(cx, handle);
    assert!((moved.of("rail-lit")[1] - moved.of("rail-slot-3")[1]).abs() < 0.5, "the square is on the third tile now: {:?}", moved.of("rail-lit"));
    // Onto the glass of the margin, off every tile: it is said that none is over.
    step(cx, handle, FileDropEvent::Pending { position: gpui_kit::point(px(2.0), px(2.0)) });
    assert_eq!(said(&events).last(), Some(&RailEvent::Dropping(None)));
    assert!(!seen_now(cx, handle).has("rail-lit"), "off the tiles none is lit");
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn files_that_leave_the_rail_with_no_move_over_the_glass_are_told_to_the_shell_by_the_next_frame(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    rail::clear_slot_controls();
    let (_state, events, handle) = pill_of(vec![agent(1, Look::Working), agent(2, Look::Idle)], None, cx);
    let seen = seen_now(cx, handle);
    step(cx, handle, FileDropEvent::Entered { position: middle(&seen, "rail-slot-1"), paths: files(&["/tmp/a"]) });
    assert_eq!(said(&events), [RailEvent::Dropping(Some(0))]);
    // The pointer went out of the window with the files: the toolkit says only that they left, and draws the window again.
    step(cx, handle, FileDropEvent::Exited);
    assert_eq!(said(&events), [RailEvent::Dropping(Some(0)), RailEvent::Dropping(None)], "a leaving tile is told the next frame");
    assert!(!seen_now(cx, handle).has("rail-lit"), "the square is gone with the files");
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_square_goes_to_the_tile_the_files_are_over_and_back_to_the_open_card_when_they_go(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    rail::clear_slot_controls();
    let (_state, _events, handle) = pill_of(vec![agent(1, Look::Done), agent(2, Look::Done), agent(3, Look::Done)], Some(0), cx);
    let seen = seen_now(cx, handle);
    assert!((seen.of("rail-lit")[1] - seen.of("rail-slot-1")[1]).abs() < 0.5, "the open card's tile is lit to begin with");
    step(cx, handle, FileDropEvent::Entered { position: middle(&seen, "rail-slot-3"), paths: files(&["/tmp/a"]) });
    widgets::advance_clock(Duration::from_millis(600));
    let over = seen_now(cx, handle);
    assert!((over.of("rail-lit")[1] - over.of("rail-slot-3")[1]).abs() < 0.5, "the files take the square from the open card's tile: {:?}", over.of("rail-lit"));
    step(cx, handle, FileDropEvent::Exited);
    widgets::advance_clock(Duration::from_millis(600));
    let back = seen_now(cx, handle);
    assert!((back.of("rail-lit")[1] - back.of("rail-slot-1")[1]).abs() < 0.5, "and give it back when they go: {:?}", back.of("rail-lit"));
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn files_let_go_on_a_tile_are_said_with_the_agent_and_their_paths_in_the_order_they_came(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    rail::clear_slot_controls();
    let (_state, events, handle) = pill_of(vec![agent(1, Look::Working), agent(2, Look::Idle)], None, cx);
    let seen = seen_now(cx, handle);
    let at = middle(&seen, "rail-slot-2");
    let dropped = files(&["/tmp/shot.png", "/tmp/My Folder"]);
    step(cx, handle, FileDropEvent::Entered { position: at, paths: dropped });
    step(cx, handle, FileDropEvent::Pending { position: at });
    step(cx, handle, FileDropEvent::Submit { position: at });
    let said = said(&events);
    assert_eq!(
        said.iter().find(|event| matches!(event, RailEvent::Drop(..))),
        Some(&RailEvent::Drop((None, 2), vec![PathBuf::from("/tmp/shot.png"), PathBuf::from("/tmp/My Folder")])),
        "{said:?}"
    );
    // The drop is the drag's end: the square and the bubble let go by the next frame, and the card (not here) is what the shell opens.
    assert_eq!(said.last(), Some(&RailEvent::Dropping(None)), "{said:?}");
    assert!(!seen_now(cx, handle).has("rail-lit"));
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn a_tile_whose_card_has_no_reply_listens_to_no_drag_and_no_drop(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    rail::clear_slot_controls();
    let outside = Agent {
        outside: Some(rail::Outside { host: "iTerm".into(), cwd: None, resume: None, quiet_secs: None }),
        ..agent(2, Look::Done)
    };
    let gone = Agent {
        gone: Some(rail::Gone { last_seen_secs: Some(60), agents: 1, waiting: 0, why: None, stuck: false }),
        ..agent(3, Look::Error)
    };
    let (_state, events, handle) = pill_of(vec![agent(1, Look::Working), outside, gone], None, cx);
    let seen = seen_now(cx, handle);
    for (name, pane) in [("rail-slot-2", 2), ("rail-slot-3", 3)] {
        let at = middle(&seen, name);
        step(cx, handle, FileDropEvent::Entered { position: at, paths: files(&["/tmp/a"]) });
        step(cx, handle, FileDropEvent::Pending { position: at });
        assert!(said(&events).is_empty(), "tile {pane} lights nothing and says nothing: {:?}", said(&events));
        assert!(!seen_now(cx, handle).has("rail-lit"), "tile {pane} is not lit");
        step(cx, handle, FileDropEvent::Submit { position: at });
        assert!(said(&events).iter().all(|event| !matches!(event, RailEvent::Drop(..))), "a drop on tile {pane} is no drop: {:?}", said(&events));
    }
    // The first tile takes it, as before.
    let at = middle(&seen, "rail-slot-1");
    step(cx, handle, FileDropEvent::Entered { position: at, paths: files(&["/tmp/a"]) });
    assert_eq!(said(&events).first(), Some(&RailEvent::Dropping(Some(0))));
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_paths_of_a_drop_go_into_the_reply_as_words_with_the_keyboard_there_and_nothing_is_sent(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let live = plain_card(Agent { message: Some("Working".into()), ..agent(1, Look::Working) });
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents: vec![live.agent.clone()],
        card: Some(live.clone()),
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let events: Rc<RefCell<Vec<RailEvent>>> = Rc::new(RefCell::new(Vec::new()));
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &RailEvent, _| events.borrow_mut().push(event.clone())).detach();
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx))).expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&live) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        window.render_frame(cx);
        assert!(!view.read(cx).has_reply(cx), "the reply is empty to begin with");
        let paths = [PathBuf::from("/tmp/shot.png"), PathBuf::from("/tmp/My Folder")];
        view.update(cx, |card, cx| card.drop_paths(&paths, window, cx));
        assert_eq!(view.read(cx).field.read(cx).text(), "/tmp/shot.png \"/tmp/My Folder\" ");
        assert!(view.read(cx).typing(window, cx), "the keyboard is in the reply, for what the person writes next");
        assert!(view.read(cx).has_reply(cx), "so a click elsewhere does not put the card away with the paths in it");
        // A second drop goes after what is there, with no word run into a path.
        view.update(cx, |card, cx| card.type_text("what is this", window, cx));
        view.update(cx, |card, cx| card.drop_paths(&[PathBuf::from("/tmp/two.png")], window, cx));
        assert_eq!(view.read(cx).field.read(cx).text(), "/tmp/shot.png \"/tmp/My Folder\" what is this /tmp/two.png ");
        // A drop of no path changes nothing.
        view.update(cx, |card, cx| card.drop_paths(&[], window, cx));
        assert_eq!(view.read(cx).field.read(cx).text(), "/tmp/shot.png \"/tmp/My Folder\" what is this /tmp/two.png ");
    })
    .unwrap();
    assert!(
        events.borrow().iter().all(|event| !matches!(event, RailEvent::Reply(..) | RailEvent::Choose(..) | RailEvent::Answer(..))),
        "nothing was sent: {:?}",
        events.borrow()
    );
    rail::clear_slot_controls();
}
