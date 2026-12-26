//! What goes between a spoken conversation and the work that an assistant hands over, in both directions (`voice/turns/message.rs`, `workspace/delegate.rs`, `workspace/voice_call.rs`): what a person says and types
//! into one message is a spoken request like any other, whose card only a press answers; a card that is turned down and a request that is asked again hand over once; and the question and the end of a task are said,
//! once, in the conversation that is held with the exact Thread that handed the work out, and never again in the conversation that takes the place of it. Nothing that is said begins, answers or allows anything.
//!
//! What stands in for the real thing: the conversation is the real engine with stand-ins for the microphone, the voice and the clock (`Scene`); the window is GPUI's test platform with the Threads of assistants in it; the
//! agents that do the work are `Wires` (they write down what they were asked, begin nothing and send nothing); the question of a task's Thread and the end of a task come in by the doors that the window has for them
//! (`delegate_report`, `delegate_tell_here`), not from a Thread that a real agent works in; and `cursio assistant status` is `assistant_hand::status_of` on the records of the window. Not run here: real sound, a model, any
//! agent, a native window, the socket and the command, the other Computer.

use super::handover::{ASKS, YES, assistant_in, begin_at, card_in, grant_of, press_card, project, records_in, task_of, tasks_of, the_tool_asks, waits};
use super::*;
use crate::assistant_grants::record::By;
use crate::assistant_hand::Status;
use crate::assistant_tasks::phase::{Outcome as TaskOutcome, Phase as TaskPhase};
use crate::assistant_tasks::record::Delivery;
use crate::chat::Item;
use crate::open_door::Said;
use crate::shell::settings_window_tests::settle;

/// What the field tells after a stroke or a paste that leaves `text` in it with the caret at its end.
fn edited(text: &str) -> CallPanelEvent {
    CallPanelEvent::Edited { text: text.to_string(), caret: text.len(), composing: false }
}

/// What `cursio assistant status` says of the task `op`, read from the records of the window.
fn status_of(s: &Scene, cx: &mut TestAppContext, op: &str) -> Status {
    s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).delegate_status_for_test(op)).expect("the task is in the records")
}

/// The Thread of the task `op` asks `words` and waits for a person to answer, and the window looks at it and writes it down.
fn the_task_asks(s: &Scene, cx: &mut TestAppContext, op: &str, words: &str) {
    let (op, words) = (op.to_string(), words.to_string());
    ask(cx, &s.o, move |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| workspace.delegate_asked_for_test(&op, "1", &words, window, cx));
    });
    // The records are written in the background, and the window makes its copy of them again once they are.
    settle(cx, &s.o);
}

/// The end of the task `op` is told to the Thread that handed it out, as the door of the window tells it, under `key`.
fn the_end_is_told(s: &Scene, cx: &mut TestAppContext, op: &str, key: &str, words: &str) {
    let (op, key, words) = (op.to_string(), key.to_string(), words.to_string());
    ask(cx, &s.o, move |shell, _, cx| {
        shell.local().update(cx, |workspace, cx| {
            let _ = workspace.delegate_told_for_test(&op, &key, &words, cx);
        });
    });
}

/// Whether the Thread in `pane` holds a row of the end of the task named `title`, with all of `words`.
fn has_the_end(s: &Scene, cx: &mut TestAppContext, pane: PaneId, title: &str, words: &str) -> bool {
    s.rows(cx, pane).iter().any(|item| matches!(item, Item::Report { name, said, .. } if name == title && said == words))
}

/// How many rows of the end of the task named `title`, with all of `words`, the Thread in `pane` holds.
fn the_ends_held(s: &Scene, cx: &mut TestAppContext, pane: PaneId, title: &str, words: &str) -> usize {
    s.rows(cx, pane).iter().filter(|item| matches!(item, Item::Report { name, said, .. } if name == title && said == words)).count()
}

/// The Thread of the task `op` ends its turn well and says `words`: the window looks at it, the records keep the result and say that the conversation that handed the task out has it (the doors of the work
/// are stand-ins that take what they are told).
fn the_task_ends(s: &Scene, cx: &mut TestAppContext, op: &str, words: &str) {
    let (op, words) = (op.to_string(), words.to_string());
    ask(cx, &s.o, move |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| workspace.delegate_ended_for_test(&op, &words, window, cx));
    });
    // The records are written in the background, and the window makes its copy of them again once they are.
    settle(cx, &s.o);
}

/// The result that the records keep of the task `op` is shown in the Thread that handed it out, as the door of the window shows it: one row, under the key of its notice, and the same notice again is that row.
fn the_result_is_shown(s: &Scene, cx: &mut TestAppContext, op: &str) {
    let op = op.to_string();
    ask(cx, &s.o, move |shell, _, cx| {
        shell.local().update(cx, |workspace, cx| {
            workspace.delegate_row_for_test(&op, cx).expect("the original Thread accepts the saved notice");
        });
    });
}

#[gpui_kit::test]
fn a_request_that_is_spoken_and_typed_into_one_message_is_a_spoken_request_and_only_the_press_on_its_card_hands_it_over(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let root = project("hand-typed");
    records_in(&s, cx);
    assistant_in(&s, cx, PANE, "Mira", &root, Some("gpt-5.5"));
    s.writes(cx, PANE, "half a sentence");
    let draft = s.draft_in(cx, PANE);
    assert!(draft.contains("half a sentence"), "the field holds what was written: {draft:?}");
    s.begin(cx, false);

    // The person speaks the request, takes it in hand before the key is let go, types what the recognizer cannot know, and sends the whole of it.
    s.key(cx, 1000, true);
    s.hears(ASKS);
    s.at(cx, 1400);
    s.press(cx, 1500, CallPanelEvent::Edit);
    s.said(ASKS);
    s.at(cx, 1700);
    let whole = format!("{ASKS}, the odd inputs first");
    s.press(cx, 1800, edited(&whole));
    s.key(cx, 2000, false);
    s.at(cx, 2500);
    assert!(spoken().is_empty(), "nothing goes by itself");
    assert_eq!(s.draft_in(cx, PANE), draft, "the message that is put together is no part of the ordinary draft, which stands whole");
    s.press(cx, 3000, CallPanelEvent::Send);
    assert_eq!(spoken(), vec![whole.clone()], "one message, as the field showed it");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 3200);
    assert_eq!(s.draft_in(cx, PANE), draft, "sending it leaves the draft whole");

    // The agent begins its turn from the message, and the conversation is over before the assistant's tool asks: the Thread still shows what the turn began from.
    s.agent_says(cx, PANE, vec![Event::User { text: whole.clone(), queued: false, files: Vec::new() }, Event::Started]);
    s.at(cx, 3800);
    s.press(cx, 4000, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None, "the conversation is over");

    let Said::Offered(op) = the_tool_asks(&s, cx, PANE, &root, "Check the parser") else { panic!("a request that waits for a press is offered, and never begun") };
    let offer = card_in(&s, cx, PANE).expect("the card stands over the field of the Thread that asked");
    assert!(offer.spoken, "the words were put together in a conversation, so the card says that only its press hands the work over");
    assert_eq!((offer.op.as_str(), offer.recipient.as_str(), offer.model.as_deref()), (op.as_str(), "Mira", Some("gpt-5.5")), "it names who, and with which model");
    assert!(tasks_of(&s, cx).iter().all(waits), "the task is written down and waits");
    assert_eq!((s.answers_told(), s.stops_told()), (0, 0), "nothing was answered or stopped by any of it");

    // The press hands it over, once, and the draft is whole through all of it.
    press_card(&s, cx, "chat-delegate-go");
    let tasks = tasks_of(&s, cx);
    assert!(tasks.len() == 1 && tasks[0].child.is_some() && !waits(&tasks[0]), "the press began it: {:?}", tasks.iter().map(|task| task.phase).collect::<Vec<_>>());
    assert!(card_in(&s, cx, PANE).is_none(), "the card is gone");
    assert_eq!(s.draft_in(cx, PANE), draft, "the draft stands whole");
}

#[gpui_kit::test]
fn a_card_that_is_turned_down_and_a_request_that_is_asked_again_hand_over_once_by_one_press_and_the_status_says_where_each_stands(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let root = project("hand-twice");
    records_in(&s, cx);
    assistant_in(&s, cx, PANE, "Mira", &root, Some("gpt-5.5"));
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, ASKS);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);

    // The assistant's tool asks while the agent is at work. The task waits for a press, and asking for its status is no more than looking.
    let Said::Offered(first) = the_tool_asks(&s, cx, PANE, &root, "Check the parser") else { panic!("a request that waits for a press is offered") };
    let waiting = status_of(&s, cx, &first);
    assert_eq!((waiting.state, waiting.title.as_str()), ("asked", "Check the parser"), "asked, and not begun: {waiting:?}");
    assert_eq!(status_of(&s, cx, &first), waiting, "looking again says the same");
    assert!(tasks_of(&s, cx).iter().all(waits), "and nothing was begun by looking");

    // The person turns it down on the card: nothing begins, and the task says that it was taken back.
    press_card(&s, cx, "chat-delegate-details");
    press_card(&s, cx, "chat-delegate-no");
    assert!(card_in(&s, cx, PANE).is_none(), "the card is gone");
    let task = task_of(&s, cx, &first);
    assert_eq!((task.phase, task.outcome), (TaskPhase::Ended, Some(TaskOutcome::Withdrawn)), "the task is taken back, and it says so");
    assert!(task.child.is_none(), "nothing was begun by a no");
    assert_eq!(status_of(&s, cx, &first).state, "withdrawn");

    // The request is asked again: a task and a card of their own. The agent answers, and the answer is said aloud.
    let Said::Offered(second) = the_tool_asks(&s, cx, PANE, &root, "Check the parser once more") else { panic!("a new request waits for a press of its own") };
    assert_ne!(first, second, "a task of its own");
    let second_card = card_in(&s, cx, PANE).expect("its card stands");
    assert_eq!((second_card.op.as_str(), second_card.spoken), (second.as_str(), true), "its card names it, and says that it was asked in speech");
    // Before anything is said or pressed, the new request has a yes of its own that nobody gave, bound to the preview that its card shows; the one that was turned down has none that could be given.
    let waiting_yes = grant_of(&s, cx, &second).expect("the new request has a yes that waits for a person");
    assert!(waiting_yes.by.is_none() && waiting_yes.state.is_live() && waiting_yes.preview == second_card.digest, "{waiting_yes:?}");
    assert!(grant_of(&s, cx, &first).is_none_or(|grant| grant.by.is_none() && !grant.state.is_live()), "a request that was turned down has no yes that could be given");
    s.a_turn(cx, Agent::Claude, ASKS, "The card is on your screen. Press Hand to Codex when you want it done.");
    s.at(cx, 3000);
    s.voice_ends(cx, 9000);

    // A yes in speech is words, and it begins nothing and brings nothing back.
    s.talk(cx, 10_000, 11_500, YES);
    assert_eq!(spoken(), vec![ASKS.to_string(), YES.to_string()], "the yes went to the Thread as words");
    let tasks = tasks_of(&s, cx);
    assert!(tasks.iter().all(|task| task.child.is_none()), "no yes in speech began anything: {:?}", tasks.iter().map(|task| task.phase).collect::<Vec<_>>());
    let (turned_down, asked) = (task_of(&s, cx, &first), task_of(&s, cx, &second));
    assert_eq!((turned_down.phase, turned_down.outcome), (TaskPhase::Ended, Some(TaskOutcome::Withdrawn)), "the one that was turned down stays turned down, and no yes brings it back");
    assert!(waits(&asked), "the new request waits for a press of its own: {:?}", asked.phase);
    assert_eq!((status_of(&s, cx, &second).state, status_of(&s, cx, &first).state), ("asked", "withdrawn"), "the new one waits, and the one that was turned down stays turned down");
    assert_eq!(s.answers_told(), 0, "and nothing was answered");
    // The card that stands is the one of the new request, with what it was made with: the press says yes to this task and this preview, and to nothing that a word said since.
    let still = card_in(&s, cx, PANE).expect("the card of the new request still stands after a yes in speech");
    assert_eq!((still.op.as_str(), still.digest.as_str(), still.spoken), (second.as_str(), second_card.digest.as_str(), true), "the same task, the same preview, and still asked in speech");
    let after_the_yes = grant_of(&s, cx, &second).expect("its yes is still there");
    assert!(after_the_yes.by.is_none() && after_the_yes.state.is_live() && after_the_yes.preview == second_card.digest, "no yes in speech gave it, and a rule did not either: {after_the_yes:?}");
    assert!(grant_of(&s, cx, &first).is_none_or(|grant| grant.by.is_none() && !grant.state.is_live()), "and no yes brought the one that was turned down back");

    // The press on the card hands the second request over, once.
    press_card(&s, cx, "chat-delegate-go");
    let begun: Vec<_> = tasks_of(&s, cx).into_iter().filter(|task| task.child.is_some()).collect();
    assert_eq!(begun.len(), 1, "one Thread in all");
    assert_eq!(begun[0].id.to_string(), second, "for the request that the card named");
    assert_eq!((status_of(&s, cx, &second).state, status_of(&s, cx, &first).state), ("running", "withdrawn"));
    assert!(task_of(&s, cx, &first).child.is_none(), "the one that was turned down never had a Thread");
    assert!(card_in(&s, cx, PANE).is_none(), "the card is gone");
    // The yes of the second request is the person's own, to the preview that the card showed, and the first one has none: what the press did is told from a rule that gave the same yes unasked.
    let given = grant_of(&s, cx, &second).expect("the second request has its yes");
    assert_eq!((given.by.clone(), given.preview.as_str()), (Some(By::Person), second_card.digest.as_str()), "{given:?}");
    assert!(grant_of(&s, cx, &first).is_none_or(|grant| grant.by.is_none() && !grant.state.is_live()), "the one that was turned down was given no yes");
}

#[gpui_kit::test]
fn what_a_handed_over_task_asks_and_ends_with_is_said_once_in_the_call_with_the_thread_that_handed_it_out_and_never_again_in_the_call_that_takes_its_place(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.thread(cx, OTHER);
    let (here, there) = (project("return-a"), project("return-b"));
    records_in(&s, cx);
    assistant_in(&s, cx, PANE, "Mira", &here, None);
    assistant_in(&s, cx, OTHER, "Mira", &there, None);
    s.writes(cx, PANE, "a thought that is not finished");
    let draft = s.draft_in(cx, PANE);

    // An assistant of the same name in another Thread has handed a task out, with a press on its own card, before any conversation began.
    s.go_to(cx, OTHER);
    let Said::Offered(b) = the_tool_asks(&s, cx, OTHER, &there, "Check the lexer in B") else { panic!("a request that waits for a press is offered") };
    press_card(&s, cx, "chat-delegate-go");
    assert!(task_of(&s, cx, &b).child.is_some(), "the press began the work of the other Thread");

    // The conversation is with the first Thread. Its assistant hands a task out, and a press on the card begins it.
    s.begin(cx, false);
    let Said::Offered(a) = the_tool_asks(&s, cx, PANE, &here, "Check the parser in A") else { panic!("a request that waits for a press is offered") };
    assert_eq!(card_in(&s, cx, PANE).map(|now| (now.op, now.spoken)), Some((a.clone(), true)), "asked while the conversation is on: only the press hands it over");
    press_card(&s, cx, "chat-delegate-go");
    assert!(task_of(&s, cx, &a).child.is_some(), "the press began it");
    let before = s.heard_aloud().len();

    // The question of the other Thread's task is that Thread's: it is not told in this conversation. The question of this Thread's task is, once, in the task's name and the words of the question.
    the_task_asks(&s, cx, &b, "Which lexer?");
    s.at(cx, 1000);
    s.at(cx, 1700);
    assert_eq!(s.heard_aloud().len(), before, "a question of a task of another Thread is not told here: {:?}", s.heard_aloud());
    the_task_asks(&s, cx, &a, "Which parser?");
    s.at(cx, 2400);
    s.at(cx, 3100);
    let told = s.heard_aloud();
    assert_eq!(told.len(), before + 1, "{told:?}");
    assert!(told[before].starts_with("Check the parser in A") && told[before].contains("Which parser?"), "{:?}", told[before]);
    assert_eq!(s.phase(cx), Phase::Speaking);
    s.voice_ends(cx, 4000);
    s.at(cx, 5000);
    s.at(cx, 6000);
    assert_eq!(s.heard_aloud().len(), before + 1, "once, however long it waits");

    // It was said and answered by nobody: the task still waits for the person in the Thread of the task, and its status says what it asks.
    let status = status_of(&s, cx, &a);
    assert!(status.state == "blocked" && status.asks.iter().any(|line| line.contains("Which parser?")), "{status:?}");
    assert_eq!((s.answers_told(), s.stops_told()), (0, 0), "nothing that was said answered, allowed or stopped anything");

    // The ends. The other Thread's is a row of that Thread and is not told here; this Thread's is said once, and its row holds all of the words.
    let whole = "Two inputs fail: the empty one and the long one. The odd one reads fine.";
    the_end_is_told(&s, cx, &b, "report-b", "The lexer is fine.");
    s.at(cx, 7000);
    s.at(cx, 7700);
    assert_eq!(s.heard_aloud().len(), before + 1, "the end of a task of another Thread is not told here");
    the_end_is_told(&s, cx, &a, "report-a", whole);
    s.at(cx, 8400);
    s.at(cx, 9100);
    let told = s.heard_aloud();
    assert_eq!(told.len(), before + 2, "{told:?}");
    assert!(told[before + 1].starts_with("Check the parser in A") && told[before + 1].contains("Two inputs fail"), "{:?}", told[before + 1]);
    assert!(has_the_end(&s, cx, PANE, "Check the parser in A", whole), "the whole answer is a row of the Thread that handed the work out");
    assert!(has_the_end(&s, cx, OTHER, "Check the lexer in B", "The lexer is fine."), "and the other Thread has its own");
    assert!(!has_the_end(&s, cx, PANE, "Check the lexer in B", "The lexer is fine."), "which is not a row of this one");
    s.voice_ends(cx, 10_000);
    s.at(cx, 11_000);
    s.at(cx, 12_000);
    assert_eq!(s.heard_aloud().len(), before + 2, "once");

    // The conversation is replaced by another with the same Thread. What the first one told, and the question that still waits, are not told in the second.
    s.press(cx, 13_000, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None, "the first conversation is over");
    begin_at(&s, cx, PANE, false, 20_000);
    s.at(cx, 20_700);
    s.at(cx, 21_300);
    let base = s.heard_aloud().len();
    assert_eq!(base, before + 2, "nothing was said when it began");

    // An old result comes in again, late or doubled: it is the row that stands, and it is not read again.
    the_end_is_told(&s, cx, &a, "report-a", whole);
    s.at(cx, 22_000);
    s.at(cx, 22_700);
    assert_eq!(s.heard_aloud().len(), base, "a result that was told is not read again: {:?}", s.heard_aloud());

    // What comes after is news of the right conversation: a follow-up of the task ends, and it is said once.
    the_end_is_told(&s, cx, &a, "report-a2", "The long one fails too: a line is missing at its end.");
    s.at(cx, 23_400);
    s.at(cx, 24_100);
    let told = s.heard_aloud();
    assert_eq!(told.len(), base + 1, "{told:?}");
    assert!(told[base].starts_with("Check the parser in A") && told[base].contains("The long one fails too"), "{:?}", told[base]);
    s.voice_ends(cx, 25_000);
    s.at(cx, 26_000);
    s.at(cx, 27_000);
    assert_eq!(s.heard_aloud().len(), base + 1, "once");

    // None of it touched the person's draft, answered the question, or stopped the work.
    assert_eq!(s.draft_in(cx, PANE), draft, "the draft stands whole");
    assert_eq!((s.answers_told(), s.stops_told()), (0, 0));
    assert_eq!(task_of(&s, cx, &a).phase, TaskPhase::NeedsAnswer, "the question still waits for the person's answer in the Thread of the task");
}

#[gpui_kit::test]
fn a_result_that_goes_from_the_thread_with_a_telling_of_its_session_comes_back_from_the_task_and_no_call_says_it_again(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let root = project("return-again");
    records_in(&s, cx);
    assistant_in(&s, cx, PANE, "Mira", &root, None);
    s.begin(cx, false);
    let Said::Offered(a) = the_tool_asks(&s, cx, PANE, &root, "Check the parser in A") else { panic!("a request that waits for a press is offered") };
    press_card(&s, cx, "chat-delegate-go");
    assert!(task_of(&s, cx, &a).child.is_some(), "the press began it");
    let before = s.heard_aloud().len();

    // The work ends: the records keep the result and say that the conversation has it, the Thread shows it as one row, and the call says it once.
    let whole = "Two inputs fail: the empty one and the long one. The odd one reads fine.";
    // Wires records the start without opening the helper. Finish in its own session
    // and approved folder so the same evidence check as a live turn can run.
    let task = task_of(&s, cx, &a);
    let helper = Event::Hello {
        who: "Codex".into(),
        cwd: root.to_string_lossy().into_owned(),
        ready: true,
        session: Some(task.child.expect("the helper started").native),
    };
    ask(cx, &s.o, move |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| workspace.thread_for_test(OTHER, &[Event::Reset, helper], window, cx));
    });
    the_task_ends(&s, cx, &a, whole);
    let kept = task_of(&s, cx, &a);
    assert_eq!(kept.report.as_ref().map(|report| report.text.as_str()), Some(whole));
    assert_eq!(kept.phase, TaskPhase::Ended, "the task is over");
    assert!(matches!(kept.delivery, Delivery::Delivered { .. }), "and the conversation that handed it out has the result: {:?}", kept.delivery);
    the_result_is_shown(&s, cx, &a);
    assert!(has_the_end(&s, cx, PANE, "Check the parser in A", whole), "the Thread shows the whole answer");
    s.at(cx, 1000);
    s.at(cx, 1700);
    let told = s.heard_aloud();
    assert_eq!(told.len(), before + 1, "{told:?}");
    assert!(told[before].starts_with("Check the parser in A") && told[before].contains("Two inputs fail"), "{:?}", told[before]);
    assert_eq!(s.phase(cx), Phase::Speaking);
    s.voice_ends(cx, 2600);
    s.at(cx, 3200);
    assert_eq!(s.heard_aloud().len(), before + 1, "once");

    // The session of the Thread is told again from its beginning, as it is when the window finds the link to its pane again: the row that the window made is no part of what the agent tells.
    s.agent_says(cx, PANE, vec![Event::Reset, super::handover::project_hello(&s, PANE, &root)]);
    assert_eq!(s.seat_is(cx), Some(PANE), "the conversation goes through the telling");
    assert!(!has_the_end(&s, cx, PANE, "Check the parser in A", whole), "the telling has no row that the window made");
    the_result_is_shown(&s, cx, &a);
    assert_eq!(the_ends_held(&s, cx, PANE, "Check the parser in A", whole), 0, "a duplicate waits for replay to settle");
    s.at(cx, 4000);
    for _ in 0..8 {
        settle(cx, &s.o);
    }
    assert_eq!(the_ends_held(&s, cx, PANE, "Check the parser in A", whole), 1, "the result is back with all of its words, once, from what the task kept");
    s.at(cx, 5000);
    s.at(cx, 5700);
    assert_eq!(s.heard_aloud().len(), before + 1, "a result that comes back is not said again in the call that heard it: {:?}", s.heard_aloud());
    assert_eq!(task_of(&s, cx, &a).delivery, kept.delivery, "the records are what they were: nothing was told to the conversation again");

    // The notice that told it the first time comes again, late: it is the row that stands, and it is not said.
    the_result_is_shown(&s, cx, &a);
    s.at(cx, 6400);
    s.at(cx, 7100);
    assert_eq!(the_ends_held(&s, cx, PANE, "Check the parser in A", whole), 1, "a notice that comes late adds no row");
    assert_eq!(s.heard_aloud().len(), before + 1, "and is not said");

    // A conversation that takes the place of this one begins with the result in the Thread, and does not say it either.
    s.press(cx, 8000, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None, "the first conversation is over");
    begin_at(&s, cx, PANE, false, 20_000);
    s.at(cx, 20_700);
    s.at(cx, 21_300);
    assert_eq!(s.heard_aloud().len(), before + 1, "nothing was said when it began");

    // None of it answered anything or stopped the work.
    assert_eq!((s.answers_told(), s.stops_told()), (0, 0));
}
