//! What the Voice screen decides from the state of a share, with no window in it: how the access control reads, what is said of a step that was taken, and at what size the picture is drawn.

use super::*;

fn voice(access: share::Reach, paused: Option<share::PauseWhy>, asking: Option<share::Ask>) -> share::Voice {
    share::Voice {
        phase: share::Phase::Live,
        agent: "Codex".to_string(),
        scope: Some(share::Scope::Window { id: 7, app: "Notes".to_string(), title: "Shopping list".to_string() }),
        access,
        paused,
        frame: None,
        ring: None,
        done: None,
        asking,
    }
}

fn question() -> share::Ask {
    share::Ask { id: 3, kind: share::AskKind::Work, target: share::Target { selector: String::new(), label: String::new(), action: String::new(), rect: share::Rect::default() } }
}

fn frame(width: u32, height: u32, at: Option<share::Rect>) -> share::Frame {
    share::Frame { id: "f1".to_string(), width, height, png: Arc::new(vec![1]), at }
}

#[test]
fn the_access_control_says_how_far_the_agent_reaches_and_a_pause_or_a_question_comes_first() {
    let says = |voice: share::Voice| access_of(&voice).dot;
    assert_eq!(says(voice(share::Reach::Work, None, None)), Dot::Allowed);
    assert_eq!(says(voice(share::Reach::Look, None, None)), Dot::Quiet);
    // A share that stands still stands still, whatever the agent may do, and so does one that waits for the person's answer.
    assert_eq!(says(voice(share::Reach::Work, Some(share::PauseWhy::Person), None)), Dot::Waiting);
    assert_eq!(says(voice(share::Reach::Look, None, Some(question()))), Dot::Waiting);
    assert_eq!(says(voice(share::Reach::Work, Some(share::PauseWhy::Typing), Some(question()))), Dot::Waiting);

    let words = |voice: share::Voice| access_of(&voice).words;
    let all = [
        words(voice(share::Reach::Work, None, None)),
        words(voice(share::Reach::Look, None, None)),
        words(voice(share::Reach::Work, Some(share::PauseWhy::Person), None)),
        words(voice(share::Reach::Look, None, Some(question()))),
    ];
    assert!(all.iter().all(|said| !said.trim().is_empty()), "every state says something");
    assert_eq!(all.iter().collect::<std::collections::HashSet<_>>().len(), all.len(), "and no two states say the same: {all:?}");
}

#[test]
fn a_step_that_was_taken_names_what_it_was_done_to_whichever_way_it_was_taken() {
    for action in ["click", "press", "type", "key", "scroll", "focus", "drag"] {
        let said = done_words(&share::Done { label: "Add one".to_string(), action: action.to_string(), came: None });
        assert!(said.contains("Add one"), "{action}: {said}");
    }
    let nameless = done_words(&share::Done { label: "  ".to_string(), action: "click".to_string(), came: None });
    assert!(!nameless.trim().is_empty() && !nameless.contains("{what}"), "an element with no name is still said: {nameless}");
}

/// A step that was carried out is not yet a step that did something: what the window came to after it is told apart, and a window that changed says no more than the step does.
#[test]
fn a_step_says_what_the_window_came_to_after_it_and_only_a_window_that_changed_is_checked() {
    let step = |came| share::Done { label: "Add one".to_string(), action: "click".to_string(), came };
    let plain = done_words(&step(None));
    assert_eq!(done_words(&step(Some(share::Came::Changed))), plain, "a window that changed says nothing more than the step");
    let told = [share::Came::Unchanged, share::Came::Gone, share::Came::Unseen].map(|came| done_words(&step(Some(came))));
    for said in &told {
        assert!(said.starts_with(&plain) && said.len() > plain.len() && !said.contains('{'), "the step first, then what it came to: {said}");
    }
    assert_eq!(told.iter().collect::<std::collections::HashSet<_>>().len(), told.len(), "each of the three says its own thing: {told:?}");
    assert_eq!(done_glyph(&step(None)), assets::CHECK);
    assert_eq!(done_glyph(&step(Some(share::Came::Changed))), assets::CHECK);
    for came in [share::Came::Unchanged, share::Came::Gone, share::Came::Unseen] {
        assert_ne!(done_glyph(&step(Some(came))), assets::CHECK, "{came:?} is no check");
    }
}

#[test]
fn a_share_without_a_picture_identifies_the_recipient_and_distinguishes_a_pause() {
    let waits = waiting_words(&voice(share::Reach::Look, None, None));
    let stands = waiting_words(&voice(share::Reach::Look, Some(share::PauseWhy::Person), None));
    assert!(waits.contains("Codex"), "the recipient must be identifiable: {waits}");
    assert_ne!(waits, stands, "a paused share has its own state");
}

#[test]
fn a_share_that_stands_still_says_why_in_the_middle_and_each_reason_is_its_own() {
    let why = [share::PauseWhy::Person, share::PauseWhy::Typing, share::PauseWhy::Speaking, share::PauseWhy::Away, share::PauseWhy::Changed, share::PauseWhy::Agent];
    let said: Vec<String> = why.into_iter().map(|why| waiting_words(&voice(share::Reach::Work, Some(why), None))).collect();
    assert!(said.iter().all(|words| !words.trim().is_empty() && !words.contains('{')), "every reason says something whole: {said:?}");
    assert_eq!(said.iter().collect::<std::collections::HashSet<_>>().len(), said.len(), "and no two reasons say the same: {said:?}");
    let waits = waiting_words(&voice(share::Reach::Work, None, None));
    assert!(said.iter().all(|words| *words != waits), "a paused share has its own state: {said:?}");
}

#[test]
fn the_picture_is_drawn_as_large_as_the_window_was_and_no_larger_and_fits_its_room_in_its_own_proportions() {
    let at = Some(share::Rect::new(100.0, 100.0, 400.0, 200.0));
    // Room enough: the size of the window, in points, whatever the pixels of the picture are.
    assert_eq!(picture_size(&frame(800, 400, at), (900.0, 600.0)), (400.0, 200.0));
    assert_eq!(picture_size(&frame(1200, 600, at), (900.0, 600.0)), (400.0, 200.0), "a sharper picture is no larger");
    // Where the window's size is not known, half the pixels are its points.
    assert_eq!(picture_size(&frame(800, 400, None), (900.0, 600.0)), (400.0, 200.0));

    // Too little room, in either way: smaller, in the same proportions, and never over the room.
    for room in [(200.0, 600.0), (900.0, 50.0), (60.0, 60.0)] {
        let (width, height) = picture_size(&frame(800, 400, at), room);
        assert!(width <= room.0 + 0.001 && height <= room.1 + 0.001, "{room:?}: {width} x {height}");
        assert!((width / height - 2.0).abs() < 0.01, "{room:?}: the proportions are the picture's: {width} x {height}");
    }
    // No room at all leaves a speck and never a nought or a negative.
    let (width, height) = picture_size(&frame(800, 400, at), (0.0, 0.0));
    assert!(width >= 1.0 && height >= 1.0);
}

#[test]
fn the_row_that_brings_the_app_in_front_names_the_app_and_a_screen_or_a_window_with_no_app_has_none() {
    let window = voice(share::Reach::Work, None, None);
    let said = front_words(&window).expect("a window has an app to switch to");
    assert!(said.contains("Notes") && !said.contains('{'), "it names the app, whole: {said}");
    assert!(front_words(&voice(share::Reach::Work, Some(share::PauseWhy::Away), None)).is_some(), "it is there while the share stands still too: that is when it is needed");

    let screen = share::Voice { scope: Some(share::Scope::Display { id: 1, name: "Main display".to_string() }), ..voice(share::Reach::Look, None, None) };
    assert_eq!(front_words(&screen), None, "a screen has no app to bring");
    let nameless = share::Voice { scope: Some(share::Scope::Window { id: 7, app: "  ".to_string(), title: "Shopping list".to_string() }), ..window };
    assert_eq!(front_words(&nameless), None, "an app that has no name is not asked for by a name that is not there");
}

#[test]
fn docking_ignores_history_and_releases_work_after_a_new_turn() {
    let mut rows = vec![Item::Said("```rust\nlet a = 1;\n```".into())];
    assert_eq!(layout::work(&rows, 0), Some(0));
    rows.push(Item::Said("Just a reply".into()));
    assert_eq!(layout::work(&rows, 1), None);
    rows.push(Item::Checkpoint { turn: 1, scope: String::new(), root: String::new(), files: 1 });
    assert_eq!(layout::work(&rows, 1), Some(2));
    rows.push(Item::User { text: "Next".into(), files: Vec::new(), queued: false });
    assert_eq!(layout::work(&rows, 1), None);
}

#[test]
fn a_finished_tool_yields_to_the_call_unless_there_is_a_diff() {
    let mut tool = Tool {
        id: "read".into(), title: String::new(), kind: String::new(), state: ToolState::Running,
        details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None,
    };
    assert!(layout::work(&[Item::Tool(tool.clone())], 0).is_some());
    tool.state = ToolState::Done;
    assert!(layout::work(&[Item::Tool(tool.clone())], 0).is_none());
    tool.details.push(Detail::Added("change".into()));
    assert!(layout::work(&[Item::Tool(tool)], 0).is_some());
}

#[test]
fn questions_and_approvals_give_the_stage_back_when_answered() {
    for what in [AskKind::Permission, AskKind::Question, AskKind::Plan] {
        let mut ask = Box::new(Ask { id: 1, what, title: String::new(), details: Vec::new(), offers: Vec::new(),
            shape: Default::default(), answer: None });
        assert!(layout::work(&[Item::Ask(ask.clone())], 0).is_some());
        ask.answer = Some(chat::Answer { label: None, ok: true });
        assert!(layout::work(&[Item::Ask(ask)], 0).is_none());
    }
}
