//! A request that was asked for in speech stays pending until the card that stands for it is pressed, as a real window carries it: the shell says whether a conversation is on (`Shell::hand_asked`), the
//! window makes the card (`Workspace::hand_asked`), the Thread draws it and tells the window what was pressed (`chat_ui/delegate.rs`), and only that press hands the work over, once. The earlier tests of this
//! folder say a yes by an event; these press the buttons of the card by their names, and they are about the one case where being spoken matters: a rule that a person made, which covers every written request and
//! never a spoken one.
//!
//! What stands in for the real thing here: the window is GPUI's test platform (a click is delivered to the control by its name, not by a native pointer), the assistant's tool is a request file that the door reads once
//! (`assistant_hand`, in the test home), "a conversation is on" is the `spoken` that the shell gives the door (the conversation itself is stood in for in `shell/call/tests/handover.rs`), and the agents that do the work
//! are `Wires`, which write down what they were asked. Not run by these: a native window's pointer and keys, the bridge door that a window has (`Bridge`), a model, and any sound.

use super::*;

mod one_run;
mod toggles;

const TITLE: &str = "Check the parser";
/// A line of the passage that goes along, and that a person leaves out in the tests that do.
const LEFT_OUT: &str = "unexpected token at line 4";

/// What the assistant's tool leaves at the door (`cursio assistant hand`): the words of the task, a passage of the Thread and a file of the project to read.
fn request(title: &str, press: Option<&str>) -> crate::assistant_hand::Request {
    crate::assistant_hand::Request {
        title: title.to_string(),
        statement: "Run the parser on the odd inputs and say which of them it cannot read.".to_string(),
        passages: vec![crate::assistant_hand::Passage { source: "the failing log".to_string(), text: format!("{LEFT_OUT}\nunexpected token at line 9") }],
        files: vec!["src/parser.rs".to_string()],
        access: "read".to_string(),
        folder: None,
        press: press.map(str::to_string),
    }
}

/// The request reaches the window while a conversation is on in the Thread: the shell says so (`spoken`) and the window makes the card. Says what the door answered.
fn ask_aloud(cx: &mut TestAppContext, world: &World, title: &str, press: Option<&str>) -> Said {
    let key = crate::testkit::assistants::leave_offer(&request(title, press)).expect("the request is left at the door");
    let said = with(cx, world.handle, &world.ws, |ws, window, cx| ws.hand_asked(MINE, &key, true, window, cx));
    for _ in 0..2 {
        settle(cx, world.handle);
    }
    said
}

/// A request asked for in speech: the task that its card stands for.
fn card_asked_aloud(cx: &mut TestAppContext, world: &World, title: &str) -> String {
    match ask_aloud(cx, world, title, None) {
        Said::Offered(op) => op,
        other => panic!("a request in speech waits for a press, it is never begun: {other:?}"),
    }
}

/// A press of the pointer on a control of the card that stands over the field, as a hand makes it, and what the window does about it.
fn press_control(cx: &mut TestAppContext, world: &World, name: &str) {
    click(cx, world.handle, "chat-delegate", name);
    for _ in 0..3 {
        settle(cx, world.handle);
    }
}

/// What waits for a yes over the Thread of Mira, oldest first, as the Thread is told.
fn waiting(cx: &mut TestAppContext, world: &World) -> Vec<DelegateOffer> {
    let told = cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx));
    told.offers.clone()
}

/// A rule that a person made: the first handoff is said yes to, and the question of a rule that follows is answered `Allow`. One Thread was begun, by that yes.
fn with_a_rule(cx: &mut TestAppContext, world: &World) {
    propose(cx, world, proposal("Check the lexer", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    yes(cx, world);
    let keep = cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx)).keep.clone().expect("the question of a rule stands apart");
    press(cx, world, DelegateAct::Keep { grant: keep.grant });
    assert_eq!(world.stores.grants.read().rules().len(), 1, "a rule that a person made stands");
    assert_eq!(world.wires.begun().len(), 1, "and one Thread was begun, by the yes that it was made from");
}

#[gpui_kit::test]
fn a_rule_gives_its_yes_to_a_request_in_speech_and_the_window_keeps_it_pending_for_a_press(cx: &mut TestAppContext) {
    let world = world(cx, "spoken-pending");
    with_a_rule(cx, &world);
    let op = card_asked_aloud(cx, &world, "Check the tokens");
    for _ in 0..3 {
        settle(cx, world.handle);
    }

    let offer = card(cx, &world).expect("its card stands over the field of the Thread that asked");
    assert_eq!((offer.op.as_str(), offer.spoken), (op.as_str(), true), "and says that only its press hands it over");
    assert_eq!(world.wires.begun().len(), 1, "nothing was begun for it, whatever a rule says");
    let task = task_of(&world, &op);
    assert!(matches!(task.phase, Phase::Proposed | Phase::Waiting), "its task waits: {:?}", task.phase);

    // The boundary that the window holds: the yes of the rule is in the records for this task already (the grants give it to every request that a rule covers), and what keeps the task from being begun is
    // the window, which begins what a rule covers only where it was not asked for in speech.
    let grants = world.stores.grants.read();
    let grant = grants.grants().iter().find(|grant| grant.operation.to_string() == op).expect("a yes is kept for it").clone();
    drop(grants);
    assert!(matches!(grant.state, GrantState::Given) && matches!(grant.by, Some(By::Rule { .. })), "the rule gave it: {:?} by {:?}", grant.state, grant.by);
}

#[gpui_kit::test]
fn one_press_on_the_card_of_a_spoken_request_hands_over_what_the_card_showed_once_and_nothing_else_does(cx: &mut TestAppContext) {
    let model = crate::assistants::record::Seat { agent: "codex".to_string(), model: Some("gpt-5.5".to_string()) };
    let world = world_with(cx, "spoken-press", model);
    open_mira(cx, &world);
    with_a_rule(cx, &world);
    let op = card_asked_aloud(cx, &world, TITLE);
    let offer = card(cx, &world).expect("its card stands");
    let project = world.root.file_name().expect("a folder name").to_string_lossy().into_owned();
    assert_eq!((offer.recipient.as_str(), offer.agent.as_str(), offer.model.as_deref(), offer.project.as_str()), ("Mira", "Codex", Some("gpt-5.5"), project.as_str()), "who answers, who does it, with which model, and where");

    // What is said while the card stands is no press: the agent answers, the Thread goes on, and the card is as it was.
    hears(cx, &world, MINE, &[Event::Said { text: "I asked Codex to look at it.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }]);
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    assert_eq!(world.wires.begun().len(), 1, "nothing was begun by what was said");
    assert_eq!(card(cx, &world).map(|now| now.op), Some(op.clone()), "the card stands as it did");

    press_control(cx, &world, "chat-delegate-go");
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 2, "one more Thread, begun by the press");
    let one = &begun[1];
    assert_eq!(
        (one.agent.as_str(), one.model.as_deref(), one.access, one.folder.as_path(), one.name.as_str()),
        ("codex", Some("gpt-5.5"), Access::Read, world.root.as_path(), TITLE),
        "the agent, the model, the right, the project and the name that the card showed"
    );
    assert!(one.first_message.contains("Run the parser on the odd inputs") && one.first_message.contains(LEFT_OUT) && one.first_message.contains("src/parser.rs"), "what the card said goes: {}", one.first_message);
    assert!(!one.first_message.contains("hunter2-never-sent"), "what a secret holds never goes: {}", one.first_message);
    assert_eq!(task_of(&world, &op).phase, Phase::Running, "the task runs in the Thread that was made");
    assert!(card(cx, &world).is_none_or(|now| now.op != op), "the card of what was begun is gone");

    // The same press again (a repeated event, a second tap) is the same start.
    press(cx, &world, DelegateAct::Approve { key: offer.key.clone(), op: offer.op.clone(), digest: offer.digest.clone() });
    assert_eq!(world.wires.begun().len(), 2, "no second Thread");
    assert_eq!(tasks_kept(&world), 2, "and no second task");
}

#[gpui_kit::test]
fn a_part_left_out_of_a_spoken_request_leaves_one_card_and_only_what_it_shows_is_handed_over(cx: &mut TestAppContext) {
    let world = world(cx, "spoken-leave");
    open_mira(cx, &world);
    with_a_rule(cx, &world);
    let op = card_asked_aloud(cx, &world, TITLE);
    let first = card(cx, &world).expect("its card stands");
    assert_eq!(first.op, op);

    press_control(cx, &world, "chat-delegate-details");
    press_control(cx, &world, "chat-delegate-leave-p0");
    let second = card(cx, &world).expect("the card stands again, made from what is chosen");
    let standing = waiting(cx, &world);
    assert_eq!(standing.iter().map(|one| one.op.as_str()).collect::<Vec<_>>(), [second.op.as_str()], "the preview that was shown before is taken back, and no second card stands under the new one: {standing:?}");
    assert_eq!(second.key, first.key, "it is the same card");
    assert_ne!(second.op, first.op, "of a preview that is made again");
    assert!(second.spoken, "and still of a request in speech: only its press hands it over");
    assert!(second.pieces.iter().any(|piece| piece.id == "p0" && piece.out), "the passage is a row of the card, left out");
    assert_eq!(world.wires.begun().len(), 1, "no start came of leaving something out");

    // A late press on the card that was on the screen before hands nothing over.
    press(cx, &world, DelegateAct::Approve { key: first.key.clone(), op: first.op.clone(), digest: first.digest.clone() });
    assert_eq!(world.wires.begun().len(), 1, "a yes to what is not shown any more hands nothing over");

    // The press on what stands hands over what stands: the brief without the passage, and once.
    press_control(cx, &world, "chat-delegate-go");
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 2, "one more Thread");
    let one = &begun[1];
    assert!(one.first_message.contains("Run the parser on the odd inputs") && one.first_message.contains("src/parser.rs"), "the words and the file go: {}", one.first_message);
    assert!(!one.first_message.contains(LEFT_OUT), "what was left out does not go: {}", one.first_message);
    assert!(waiting(cx, &world).is_empty(), "nothing is left to say yes to");
}

#[gpui_kit::test]
fn not_handing_over_a_spoken_request_takes_it_back_also_where_a_rule_gave_its_yes(cx: &mut TestAppContext) {
    let world = world(cx, "spoken-no");
    open_mira(cx, &world);
    with_a_rule(cx, &world);
    let op = card_asked_aloud(cx, &world, TITLE);
    let before = items_of(cx, &world, MINE).len();

    press_control(cx, &world, "chat-delegate-details");
    press_control(cx, &world, "chat-delegate-no");
    let standing = waiting(cx, &world);
    assert!(standing.is_empty(), "the card is gone, and none stands in its place: {standing:?}");
    let task = task_of(&world, &op);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "the task is taken back, and it says so");
    assert_eq!(world.wires.begun().len(), 1, "nothing was begun by a no");
    assert_eq!(items_of(cx, &world, MINE).len(), before, "the Thread has no new row");
}

#[gpui_kit::test]
fn a_press_that_did_not_hold_leaves_a_card_that_a_second_press_hands_over_once(cx: &mut TestAppContext) {
    let world = world(cx, "spoken-stale");
    open_mira(cx, &world);
    let op = card_asked_aloud(cx, &world, TITLE);
    let first = card(cx, &world).expect("its card stands");
    assert_eq!(first.op, op);

    // The file that the task was to read is taken away between the look and the press.
    std::fs::remove_file(world.root.join("src/parser.rs")).expect("the file goes");
    press_control(cx, &world, "chat-delegate-go");
    assert!(world.wires.begun().is_empty(), "nothing was handed over for a yes that was given to something else");
    let now = card(cx, &world).expect("the card stands again, from what is true now");
    assert_ne!(now.op, first.op, "it is another preview");
    assert!(now.spoken, "of the same request in speech: only a press hands it over");
    assert!(now.notice.as_deref().is_some_and(|notice| notice.contains("changed")), "and it says why: {:?}", now.notice);

    // The person reads it and presses its button: a press of its own, on what stands now.
    press_control(cx, &world, "chat-delegate-go");
    assert_eq!(world.wires.begun().len(), 1, "a person who says yes to what stands now hands it over");
    press(cx, &world, DelegateAct::Approve { key: now.key.clone(), op: now.op.clone(), digest: now.digest.clone() });
    assert_eq!(world.wires.begun().len(), 1, "once");
    assert_eq!(task_of(&world, &now.op).phase, Phase::Running);
}

#[gpui_kit::test]
fn the_same_request_asked_again_is_the_same_card_and_the_same_start(cx: &mut TestAppContext) {
    let world = world(cx, "spoken-asked-again");
    open_mira(cx, &world);
    with_a_rule(cx, &world);
    let first = ask_aloud(cx, &world, TITLE, Some("press-1"));
    let Said::Offered(op) = first else { panic!("a request in speech waits for a press: {first:?}") };
    let again = ask_aloud(cx, &world, TITLE, Some("press-1"));
    assert!(matches!(&again, Said::Offered(same) if *same == op), "the same request is the same card: {again:?}");
    assert_eq!(tasks_kept(&world), 2, "one task for it, and the one that the rule was made from");
    assert_eq!(waiting(cx, &world).len(), 1, "one card");
    assert_eq!(world.wires.begun().len(), 1, "and nothing was begun by asking");

    press_control(cx, &world, "chat-delegate-go");
    assert_eq!(world.wires.begun().len(), 2, "the press began it");
    let late = ask_aloud(cx, &world, TITLE, Some("press-1"));
    assert!(!matches!(late, Said::Offered(_)), "asked once more after it was begun it is no card again: {late:?}");
    assert_eq!(world.wires.begun().len(), 2, "no second Thread");
    assert_eq!(tasks_kept(&world), 2, "and no second task");
    assert!(waiting(cx, &world).is_empty(), "no card stands for it");
}
