//! Work that an assistant hands over while a spoken conversation is on in its Thread, from the door of the shell to the press on the card: the line that `cursio assistant hand` puts to the door (`hand PANE KEY`)
//! is answered by the shell (`Shell::door_answer`), which says whether a conversation is on in the Thread that asked, the window makes the card (`workspace/delegate.rs`), the Thread draws it (`chat_ui/delegate.rs`),
//! and only a press on the button of the card hands the work over. The conversation is the real engine with stand-ins for the microphone, the voice and the clock (`Scene`), the window is GPUI's test platform with
//! the Threads of assistants in it, and what the conversation does (ends, stands still, hears late) leaves a card where it was. The tests of `workspace/delegate/tests/spoken.rs` hold the window's side of it alone.
//!
//! What stands in for the real thing: the line is given to `door_answer` and not carried by the socket of the door, the request is a file that the test writes where the command would (`assistant_hand::put`), the
//! agents that do the work are `Wires` of `workspace/delegate/tests.rs` (they write down what they were asked, begin nothing and send nothing), and a press is delivered to the control of the card by its name through
//! the window's own input path, not by a native pointer. Not run here: a native window, the socket and the command, a model, any sound, a real agent, and the bridge door that a window has.

use super::*;
use crate::assistant_grants::record::Grant;
use crate::assistant_tasks::phase::Phase as TaskPhase;
use crate::assistant_tasks::record::Operation;
use crate::chat_ui::DelegateOffer;
use crate::open_door::Said;
use crate::shell::settings_window_tests::settle;
use gpui_kit::test::TestWindowExt as _;
use std::path::Path;

/// What the person says to have the work done, and what they say to give their yes aloud.
pub(super) const ASKS: &str = "ask Codex to check the parser";
pub(super) const YES: &str = "yes, hand it over";

/// The folder of a Project of an assistant, made new, as the disk names it, with a file in it that the work reads. It is named `tag`, so that two Projects of one test are told apart by their names.
pub(super) fn project(tag: &str) -> PathBuf {
    let root = crate::testkit::scratch::fresh(tag).join(tag);
    std::fs::create_dir_all(root.join("src")).expect("a folder");
    std::fs::write(root.join("src/parser.rs"), "fn parse() {}\n").expect("a file");
    crate::os_fs::canonical(&root).expect("the Project is there")
}

/// What the assistant's tool leaves at the door (`cursio assistant hand`), and the key that the door is told it by.
fn left_at_the_door(root: &Path, title: &str) -> String {
    crate::testkit::assistants::leave_offer(&crate::assistant_hand::Request {
        title: title.to_string(),
        statement: format!("{title}: run it on the odd inputs and say which of them cannot be read."),
        passages: vec![crate::assistant_hand::Passage { source: "the failing log".to_string(), text: "unexpected token at line 4".to_string() }],
        files: vec!["src/parser.rs".to_string()],
        access: "read".to_string(),
        folder: Some(root.to_string_lossy().into_owned()),
        press: None,
    })
    .expect("the request is left at the door")
}

/// The window of the scene keeps its assistants, tasks and yes's in files of the test's own and begins nothing.
pub(super) fn records_in(s: &Scene, cx: &mut TestAppContext) {
    ask(cx, &s.o, |shell, _, cx| shell.local().update(cx, |workspace, _| workspace.delegate_on_records_for_test()));
}

pub(super) fn project_hello(s: &Scene, pane: PaneId, root: &Path) -> Event {
    Event::Hello {
        who: s.who.clone(),
        cwd: root.to_string_lossy().into_owned(),
        ready: true,
        session: Some(synthetic_session(&s.who, s.number * 10 + pane)),
    }
}

/// The Thread in `pane` is the Thread of the assistant `name` of the Project at `root`; `model` is what a person chose for the agent that does its work.
pub(super) fn assistant_in(s: &Scene, cx: &mut TestAppContext, pane: PaneId, name: &str, root: &Path, model: Option<&str>) {
    s.agent_says(cx, pane, vec![project_hello(s, pane, root)]);
    let (name, root, model) = (name.to_string(), root.to_path_buf(), model.map(str::to_string));
    ask(cx, &s.o, move |shell, _, cx| {
        shell.local().update(cx, |workspace, cx| workspace.assistant_thread_for_test(pane, &name, &root, model.as_deref(), cx));
    });
}

/// The assistant's tool asks at the door of the shell, from the Thread in `pane`, with the line that the command puts to the door (`hand PANE KEY`), and the door says what came of it in the line that goes back.
pub(super) fn the_tool_asks(s: &Scene, cx: &mut TestAppContext, pane: PaneId, root: &Path, title: &str) -> Said {
    let line = crate::open_door::question(&crate::open_door::Asked::Hand { pane, key: left_at_the_door(root, title) });
    let answer = Rc::new(RefCell::new(String::new()));
    let told = answer.clone();
    ask(cx, &s.o, move |shell, window, cx| {
        *told.borrow_mut() = shell.door_answer(&line, window, cx);
    });
    Said::read(&answer.take())
}

/// The card that the Thread in `pane` is shown, as the Thread reads it from the window.
pub(super) fn card_in(s: &Scene, cx: &mut TestAppContext, pane: PaneId) -> Option<DelegateOffer> {
    s.o.shell.read_with(cx, |shell, cx| {
        let chat = shell.local().read(cx).voice_chat_to_stop(pane)?;
        chat.read(cx).delegate_shown(cx)
    })
}

/// What the records hold of the work that was handed over, oldest first.
pub(super) fn tasks_of(s: &Scene, cx: &mut TestAppContext) -> Vec<Operation> {
    s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).delegate_tasks_for_test())
}

/// The yes that the records hold for the task `op`, if they hold one: a yes is for that task and no other, and says whose it is (`Grant::by`).
pub(super) fn grant_of(s: &Scene, cx: &mut TestAppContext, op: &str) -> Option<Grant> {
    s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).delegate_grants_for_test()).into_iter().find(|grant| grant.operation.to_string() == op)
}

pub(super) fn task_of(s: &Scene, cx: &mut TestAppContext, op: &str) -> Operation {
    tasks_of(s, cx).into_iter().find(|task| task.id.to_string() == op).expect("the task is kept")
}

/// Whether a task is written down and waits for a yes: no Thread was begun for it.
pub(super) fn waits(task: &Operation) -> bool {
    matches!(task.phase, TaskPhase::Proposed | TaskPhase::Waiting) && task.child.is_none()
}

/// A press on the middle of the control of this name of the card that the Thread in front draws, down and up through the window's own input path, and what the window does about it. The frame is drawn
/// again a few times before it is said that the control is not there: another test that clears the registry between two frames can take a name away.
pub(super) fn press_card(s: &Scene, cx: &mut TestAppContext, name: &str) {
    // A CLI request may arrive between frames. Deliver pending view notifications
    // before looking for a control in the resulting frame.
    cx.run_until_parked();
    settle(cx, &s.o);
    let mut at = None;
    for _ in 0..6 {
        s.o.handle
            .update(cx, |_, window, cx| {
                window.render_frame(cx);
                crate::probe::forget_named("chat-delegate");
                window.render_frame(cx);
            })
            .expect("the window is open");
        at = crate::probe::centre(name);
        if at.is_some() {
            break;
        }
    }
    let (x, y) = at.unwrap_or_else(|| panic!("{name} is not drawn:\n{}", crate::probe::all()));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    s.o.handle
        .update(cx, |_, window, cx| {
            use gpui_kit::InputEvent as _;
            window.dispatch_event(
                gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
                cx,
            );
            window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    cx.run_until_parked();
    for _ in 0..3 {
        settle(cx, &s.o);
    }
}

/// The person asks at the microphone's menu of the Thread in `pane`, at `ms`, which is the Thread's own: the Thread is in front.
pub(super) fn begin_at(s: &Scene, cx: &mut TestAppContext, pane: PaneId, hands_free: bool, ms: u64) {
    s.set_time(ms);
    s.go_to(cx, pane);
    ask(cx, &s.o, move |shell, window, cx| {
        let workspace = shell.local();
        shell.begin_call(&workspace, pane, hands_free, window, cx);
    });
}

/// A completed utterance goes to the Thread as words and nothing else; the assistant's tool asks while the agent is at work; the agent answers and the answer is said; the person says yes aloud and ends the
/// conversation. Nothing that was said is a press: the card is where it was at each step, and the press on its button, which comes last, hands the work over once.
#[gpui_kit::test]
fn a_helper_asked_for_aloud_waits_for_the_press_on_its_card_through_the_whole_conversation_and_is_handed_over_once_by_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let root = project("hand-aloud");
    records_in(&s, cx);
    assistant_in(&s, cx, PANE, "Mira", &root, Some("gpt-5.5"));
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, ASKS);
    assert_eq!(spoken(), vec![ASKS.to_string()], "the words went to the Thread of the assistant, once");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    assert_eq!(s.phase(cx), Phase::Waiting, "the agent is at work");

    let Said::Offered(op) = the_tool_asks(&s, cx, PANE, &root, "Check the parser") else { panic!("a request that waits for a press is offered, and never begun") };
    let offer = card_in(&s, cx, PANE).expect("the card stands over the field of the Thread that asked");
    assert_eq!((offer.op.as_str(), offer.recipient.as_str(), offer.model.as_deref(), offer.project.as_str()), (op.as_str(), "Mira", Some("gpt-5.5"), "hand-aloud"), "the card names who, with which model, and where");
    assert!(offer.spoken, "it says that a conversation was on, so that only its press hands it over");
    assert!(tasks_of(&s, cx).len() == 1 && tasks_of(&s, cx).iter().all(waits), "the task is written down and waits");

    // The agent answers: the answer is said aloud once, and the card is no part of it.
    s.a_turn(cx, Agent::Claude, ASKS, "The card is on your screen. Press Hand to Codex when you want it done.");
    s.at(cx, 3000);
    assert_eq!(s.voice.borrow().said.len(), 1, "the answer is said once");
    s.voice_ends(cx, 9000);
    assert_eq!(card_in(&s, cx, PANE).map(|now| now.op), Some(op.clone()), "the card waits");

    // The person says yes aloud: the words go to the Thread as words, and they are no press.
    s.talk(cx, 10_000, 11_500, YES);
    assert_eq!(spoken(), vec![ASKS.to_string(), YES.to_string()], "the yes went to the Thread as words");
    assert!(tasks_of(&s, cx).iter().all(waits), "a yes in speech hands nothing over");
    assert_eq!(card_in(&s, cx, PANE).map(|now| now.op), Some(op.clone()), "and the card still waits for its press");

    // The conversation ends: the card is where it was, and is still the only thing that hands the work over.
    s.press(cx, 12_000, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None, "the conversation is over");
    assert_eq!(card_in(&s, cx, PANE).map(|now| (now.op, now.spoken)), Some((op.clone(), true)), "the card is as it was");
    assert!(tasks_of(&s, cx).iter().all(waits), "nothing was begun by the end");

    press_card(&s, cx, "chat-delegate-go");
    let tasks = tasks_of(&s, cx);
    assert_eq!(tasks.len(), 1, "one task in all");
    assert!(tasks[0].child.is_some() && !waits(&tasks[0]), "the press began it: {:?}", tasks[0].phase);
    assert_eq!((tasks[0].executor.model.as_deref(), tasks[0].title.as_str()), (Some("gpt-5.5"), "Check the parser"), "with the model that was chosen, for the work that the card named");
    assert!(card_in(&s, cx, PANE).is_none(), "the card is gone");
    assert_eq!((s.voice.borrow().said.len(), spoken().len()), (1, 2), "nothing was said aloud but the answer, and no more words went to a Thread");
}

#[gpui_kit::test]
fn leaving_a_voice_offer_for_later_and_reopening_it_keeps_the_same_decision(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let root = project("hand-recover");
    records_in(&s, cx);
    assistant_in(&s, cx, PANE, "Mira", &root, None);
    s.begin(cx, false);
    let Said::Offered(op) = the_tool_asks(&s, cx, PANE, &root, "Check the parser") else { panic!("expected an offer") };
    s.press(cx, 1000, CallPanelEvent::End);
    let before = card_in(&s, cx, PANE).expect("pending after the call");
    press_card(&s, cx, "chat-delegate-later");
    assert!(card_in(&s, cx, PANE).is_none());
    assert!(waits(&task_of(&s, cx, &op)));
    press_card(&s, cx, "assistant-space-open-thread");
    press_card(&s, cx, "chat-foot-chip-agents");
    press_card(&s, cx, "chat-delegate-show-0");
    let recovered = card_in(&s, cx, PANE).expect("reopened for review");
    assert_eq!((recovered.op, recovered.digest), (op.clone(), before.digest));
    assert!(tasks_of(&s, cx).iter().all(waits));
    press_card(&s, cx, "chat-delegate-go");
    assert_eq!(tasks_of(&s, cx).len(), 1);
    assert!(task_of(&s, cx, &op).child.is_some());
}

/// Two assistants are called Mira, one in each of two Projects, each in a Thread of its own. The conversation is with the first and stands still when the person goes to the second; the last words of the
/// recognizer come late and are nobody's; a conversation of the second that begins after the first ended is not spoken to by what the first's recognizer says late. Each card hands over its own work, in its own
/// Project, with its own model, to its own Thread, and a card that was not pressed waits as it was.
#[gpui_kit::test]
fn a_late_transcript_after_the_recipient_changed_reaches_no_assistant_of_the_same_name_and_each_card_hands_over_its_own(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.thread(cx, OTHER);
    let (here, there) = (project("hand-a"), project("hand-b"));
    records_in(&s, cx);
    assistant_in(&s, cx, PANE, "Mira", &here, None);
    assistant_in(&s, cx, OTHER, "Mira", &there, Some("gpt-5.5"));

    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    let first = s.mic.borrow().last();
    s.hears(YES);
    s.at(cx, 1100);
    s.go_to(cx, OTHER);
    s.at(cx, 1200);
    // Switching recipients on screen does not end capture. Pause explicitly
    // to exercise a late transcript from a retired microphone.
    assert_eq!(s.phase(cx), Phase::Listening);
    s.press(cx, 1250, CallPanelEvent::Pause);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Person));
    s.said(YES);
    s.at(cx, 1400);
    assert!(spoken().is_empty(), "the last words come late and go to no Thread: not to the one the conversation is with, and not to the one in front, whose assistant has the same name");

    // Both assistants ask. The conversation is with the Thread of the first, which it stands still in; the second asks from a Thread that no conversation is with.
    let a = the_tool_asks(&s, cx, PANE, &here, "Check the parser in A");
    let b = the_tool_asks(&s, cx, OTHER, &there, "Check the lexer in B");
    let (Said::Offered(a), Said::Offered(b)) = (a, b) else { panic!("both wait for a press") };
    let front = card_in(&s, cx, OTHER).expect("the card of the Thread in front");
    assert_eq!((front.op.as_str(), front.recipient.as_str(), front.project.as_str(), front.model.as_deref(), front.spoken), (b.as_str(), "Mira", "hand-b", Some("gpt-5.5"), false));
    let behind = card_in(&s, cx, PANE).expect("the card of the Thread behind");
    assert_eq!((behind.op.as_str(), behind.recipient.as_str(), behind.project.as_str(), behind.model.as_deref(), behind.spoken), (a.as_str(), "Mira", "hand-a", None, true));

    // The press on the card in front hands over what that card showed, to the Thread that asked, and nothing else.
    press_card(&s, cx, "chat-delegate-go");
    let (task_a, task_b) = (task_of(&s, cx, &a), task_of(&s, cx, &b));
    assert!(waits(&task_a), "the card that was not pressed waits as it was: {:?}", task_a.phase);
    assert!(task_b.child.is_some(), "the one that was pressed was begun: {:?}", task_b.phase);
    assert_eq!((task_b.title.as_str(), task_b.executor.model.as_deref()), ("Check the lexer in B", Some("gpt-5.5")));
    assert!(Path::new(&task_b.folder).ends_with("hand-b"), "in the Project of the assistant that asked: {}", task_b.folder);
    assert_eq!(task_b.caller.thread, synthetic_session("Claude Code", s.number * 10 + OTHER), "to the Thread that asked");
    assert_ne!(task_a.caller.thread, task_b.caller.thread, "the two are of two Threads");
    assert_eq!((s.phase(cx), s.seat_is(cx)), (Phase::Paused(Pause::Person), Some(PANE)), "the conversation stood still through all of it");

    // The first conversation ends and one begins with the Thread in front. A last word of the first recognizer still comes, and it is nobody's.
    s.press(cx, 5000, CallPanelEvent::End);
    begin_at(&s, cx, OTHER, true, 6000);
    s.press(cx, 6100, CallPanelEvent::Listen);
    s.mic.borrow_mut().events.push(MicEvent::Heard(first, Heard::Said(YES.to_string())));
    s.at(cx, 6300);
    assert!(spoken().is_empty(), "what the conversation that was over says late goes to no Thread, and not to the one of the same name that the next one is with");
    let Said::Offered(c) = the_tool_asks(&s, cx, OTHER, &there, "Check the tokens in B") else { panic!("it waits for a press") };
    assert_eq!(card_in(&s, cx, OTHER).map(|now| (now.op, now.spoken)), Some((c.clone(), true)), "asked while this conversation is with its Thread, it says so");
    assert!(waits(&task_of(&s, cx, &a)) && waits(&task_of(&s, cx, &c)), "and nothing was begun by what was said");
    assert_eq!(tasks_of(&s, cx).iter().filter(|task| task.child.is_some()).count(), 1, "one Thread in all, the one that was pressed");
}

/// The person is saying yes when the assistant asks to hand work over and the agent asks a question of its own; the words are kept, since a yes in speech answers neither; the person ends the conversation.
/// What comes late (the last words, a beat) answers nothing, presses nothing and says nothing aloud, and a conversation that begins after it does not send the kept words again.
#[gpui_kit::test]
fn ending_the_conversation_while_a_question_and_a_card_wait_leaves_both_as_they_were_and_nothing_late_answers_presses_or_is_said(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let root = project("hand-end");
    records_in(&s, cx);
    assistant_in(&s, cx, PANE, "Mira", &root, None);
    s.begin(cx, false);
    s.key(cx, 1000, true);
    s.hears(YES);
    s.at(cx, 1200);
    let Said::Offered(op) = the_tool_asks(&s, cx, PANE, &root, "Check the parser") else { panic!("a request that waits for a press is offered") };
    s.agent_says(cx, PANE, vec![Event::Started, fixtures::ask(8)]);
    s.at(cx, 1600);
    s.key(cx, 2000, false);
    s.said(YES);
    s.at(cx, 2100);
    assert!(spoken().is_empty(), "the words did not go");
    assert_eq!(s.answers_told(), 0, "and the question was not answered");
    assert!(s.an_ask_waits(cx, PANE), "it waits for the person");
    assert!(s.snapshot(cx).kept.is_some(), "the words are kept for the person");
    assert!(tasks_of(&s, cx).iter().all(waits), "and the card was not said yes to");

    // The person ends the conversation, and then what comes late comes.
    s.press(cx, 2500, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None, "the conversation is over");
    s.said(YES);
    s.at(cx, 3000);
    s.at(cx, 9000);
    assert!(spoken().is_empty(), "nobody is left to hear it");
    assert_eq!(s.answers_told(), 0, "nothing answered the question");
    assert!(s.voice.borrow().said.is_empty(), "nothing was said aloud: no announcement, no replay");
    assert!(s.an_ask_waits(cx, PANE), "the question still waits for the person");
    assert!(tasks_of(&s, cx).iter().all(waits), "nothing was handed over");
    assert_eq!(card_in(&s, cx, PANE).map(|now| (now.op, now.spoken)), Some((op.clone(), true)), "the card is as it was");

    // A conversation that begins later does not send the words that were kept, or say anything of the card.
    begin_at(&s, cx, PANE, false, 30_000);
    s.at(cx, 31_000);
    assert!(s.snapshot(cx).kept.is_none(), "the words that were kept went with the conversation that was ended");
    assert!(spoken().is_empty() && s.voice.borrow().said.is_empty(), "nothing is sent and nothing is said");
    assert_eq!(s.answers_told(), 0);
    assert!(tasks_of(&s, cx).iter().all(waits));
}

/// The person says yes in a hands-free conversation and the yes waits out its pause while the assistant's request is on the screen; the person drops the yes, and then the agent's question returns and the
/// recognizer's last words come. None of it answers the question, presses the card or says anything aloud: the words that were dropped are nobody's, and the card waits for its own press.
#[gpui_kit::test]
fn a_yes_that_was_dropped_before_a_question_returned_is_said_to_no_one_and_the_card_still_waits_for_its_press(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let root = project("hand-drop");
    records_in(&s, cx);
    assistant_in(&s, cx, PANE, "Mira", &root, None);
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    s.hears(YES);
    s.at(cx, 1500);
    s.at(cx, 2800);
    assert_eq!(s.phase(cx), Phase::Pending, "the yes waits out its pause");
    let Said::Offered(op) = the_tool_asks(&s, cx, PANE, &root, "Check the parser") else { panic!("a request that waits for a press is offered") };
    let id = s.mic.borrow().last();
    s.press(cx, 3000, CallPanelEvent::CancelPhrase);
    assert!(s.mic.borrow().cancelled.contains(&id), "the microphone was let go of");
    assert_eq!(s.phase(cx), Phase::Idle, "nothing waits to go");

    // The question returns, and the last words of the recognizer come after it.
    s.agent_says(cx, PANE, vec![Event::Started, fixtures::ask(8)]);
    s.at(cx, 3400);
    s.said(YES);
    s.at(cx, 9000);
    assert!(s.an_ask_waits(cx, PANE), "the question waits for the person");
    assert!(spoken().is_empty(), "the yes that was dropped went to no Thread");
    assert_eq!(s.answers_told(), 0, "and it answered nothing");
    assert!(s.voice.borrow().said.is_empty(), "nothing was said aloud");
    assert!(tasks_of(&s, cx).iter().all(waits), "the card was not said yes to");
    assert_eq!(card_in(&s, cx, PANE).map(|now| (now.op, now.spoken)), Some((op, true)), "and it is as it was");
}
