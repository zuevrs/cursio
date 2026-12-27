//! A result that a Thread showed and that a telling of its session took out (`workspace/delegate.rs`, `delegate_restore_results`): the rows that the window makes for a Thread (`ChatLog::put`) are no part of the
//! session that the agent tells again (a window that finds the link to its pane again, a Cursio that starts again), so the results of the tasks that the Thread handed out are put back from the records that kept them,
//! once, at the end of the Thread once its rows stand still, and no conversation says them aloud again (`Workspace::voice_helper_news`, `delegate_put_back`). Only the Thread of the assistant that handed the work out
//! from that very conversation gets them. A real window of GPUI's test platform; the records are files of the test's own; the agents that do the work are stand-ins (`Wires`), so that no agent is started, no account is
//! read and nothing is sent anywhere.

use super::*;
use crate::testkit::steps::wait;
use crate::wire::AgentState;

const TITLE: &str = "Check the parser";
const WORDS: &str = "Three inputs fail: the empty one, the long one and the odd one.";

/// Time goes by for the looks that the window makes at the Threads of its tasks and at the rows of a Thread that was told again.
fn looks(cx: &mut TestAppContext, world: &World) {
    for _ in 0..4 {
        settle(cx, world.handle);
    }
}

/// Exactly the time that the window lets go by between two of its looks, so that each call is one look.
fn one_look(cx: &mut TestAppContext) {
    wait(cx, WATCH_EVERY);
}

/// The Thread of the work in `pane` says `words` and ends its turn well, as its session would tell it, and the window looks at it as it does while a task is at work: the result is kept in the records and
/// the doors of the work (stand-ins that write down what they are told) are told it.
fn work_ends(cx: &mut TestAppContext, world: &World, pane: PaneId, words: &str) {
    hears(cx, world, pane, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]);
    settle(cx, world.handle);
    settle(cx, world.handle);
    hears(cx, world, pane, &[Event::Said { text: words.into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 2 }]);
    looks(cx, world);
}

/// The result that the records keep of the task `op`, as the door of the window shows it in the Thread that handed the work out: one row, under the key of its notice.
fn shown(cx: &mut TestAppContext, world: &World, op: &str) -> Result<String, Failed> {
    let op = op.to_string();
    with(cx, world.handle, &world.ws, move |ws, _, cx| ws.delegate_row_for_test(&op, cx))
}

/// The words that the records keep of the result of the task `op`.
fn kept_words(world: &World, op: &str) -> String {
    task_of(world, op).report.expect("the task has a result").text
}

/// The results that the Thread in `pane` shows: the name, the state and the words of each row.
fn results_in(cx: &mut TestAppContext, world: &World, pane: PaneId) -> Vec<(String, AgentState, String)> {
    items_of(cx, world, pane)
        .into_iter()
        .filter_map(|item| match item {
            Item::Report { name, state, said, .. } => Some((name, state, said)),
            _ => None,
        })
        .collect()
}

/// What the session of a Thread tells, with no time going by.
fn feed(cx: &mut TestAppContext, world: &World, pane: PaneId, events: &[Event]) {
    let terminal = cx.update(|cx| world.ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(events, cx)));
}

/// The session of the Thread in `pane` is told again from its beginning, as it is when the window finds the link to its pane again: it says its conversation `session` once more and tells the turn that it
/// holds, and nothing that the window made for the Thread is in it. No time goes by, so no look was made at the rows yet.
fn told_again(cx: &mut TestAppContext, world: &World, pane: PaneId, session: &str) {
    let hello = Event::Hello { who: "Claude Code".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some(session.to_string()) };
    let mut told = vec![Event::Reset, hello];
    told.extend(turn(0));
    feed(cx, world, pane, &told);
}

/// One turn that the session tells: what the person said, and what the agent answered.
fn turn(number: u32) -> Vec<Event> {
    vec![
        Event::User { text: format!("question {number}"), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: format!("answer {number}"), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 1 },
    ]
}

/// Cursio starts again: the window knows nothing of what it looked at or after, and the records are what there is.
fn start_again(cx: &mut TestAppContext, world: &World) {
    cx.update(|cx| {
        world.ws.update(cx, |ws, _| {
            let (stores, doors, health) = (ws.delegate.stores.clone(), ws.delegate.doors.clone(), ws.delegate.health.clone());
            let mut fresh = Delegate::new(stores.people.clone());
            fresh.stores = stores;
            fresh.doors = doors;
            fresh.health = health;
            ws.delegate = fresh;
        })
    });
}

/// What a conversation with the Thread of `pane` is told at a beat, when it knows the events with the keys `seen`: the keys of what it knows now, and what is news.
fn news(cx: &mut TestAppContext, world: &World, pane: PaneId, seen: &[u64]) -> (Vec<u64>, Vec<(u64, String)>) {
    cx.update(|cx| world.ws.read(cx).voice_helper_news(pane, seen, cx))
}

#[gpui_kit::test]
fn a_result_that_a_telling_of_the_session_took_out_of_the_thread_comes_back_from_the_records_once_at_its_end(cx: &mut TestAppContext) {
    let world = world(cx, "restored-replay");
    let op = begin_by_press(cx, &world, TITLE);

    // A task at work has no result: a telling of the session puts nothing back.
    told_again(cx, &world, MINE, &world.session());
    looks(cx, &world);
    assert!(results_in(cx, &world, MINE).is_empty(), "a task that is not over has nothing to put back");

    // The work ends, the result is told to the conversation, and the Thread shows it as one row.
    work_ends(cx, &world, CHILD, WORDS);
    let kept = task_of(&world, &op);
    assert!(kept.phase == Phase::Ended && matches!(kept.delivery, Delivery::Delivered { .. }), "the result was told to the conversation: {:?} {:?}", kept.phase, kept.delivery);
    let words = kept_words(&world, &op);
    assert!(words.contains("Three inputs fail"), "the records keep the Thread's own words: {words}");
    shown(cx, &world, &op).expect("the Thread that handed the work out is open");
    let row = (TITLE.to_string(), AgentState::Done, words.clone());
    assert_eq!(results_in(cx, &world, MINE), [row.clone()], "the Thread shows the result as one row");

    // The session is told again from its beginning: the row that the window made goes with the telling, and is not put back before the rows have stood still.
    told_again(cx, &world, MINE, &world.session());
    assert!(results_in(cx, &world, MINE).is_empty(), "the session has no such row");
    looks(cx, &world);
    assert_eq!(results_in(cx, &world, MINE), [row.clone()], "the result is back, once, from what the records kept");
    let items = items_of(cx, &world, MINE);
    assert!(matches!(items.last(), Some(Item::Report { .. })), "it stands at the end of the Thread");

    // The records were only read: nothing was told again through the doors and nothing about the delivery changed.
    assert_eq!(world.wires.told().len(), 1, "the one notice that told it first: {:?}", world.wires.told());
    assert_eq!(task_of(&world, &op).delivery, kept.delivery, "what the records say of the delivery is what it was");

    // Each telling takes the row out, and each time it is put back once.
    for _ in 0..2 {
        told_again(cx, &world, MINE, &world.session());
        looks(cx, &world);
        assert_eq!(results_in(cx, &world, MINE), [row.clone()], "once, however often the session is told");
    }
    assert_eq!(world.wires.told().len(), 1, "and still nothing was told through the doors");
}

#[gpui_kit::test]
fn a_result_comes_back_when_cursio_starts_again_and_its_thread_is_told_the_session_with_none_of_the_rows_the_window_made(cx: &mut TestAppContext) {
    let world = world(cx, "restored-start");
    let op = begin_by_press(cx, &world, TITLE);
    work_ends(cx, &world, CHILD, WORDS);
    shown(cx, &world, &op).expect("the Thread that handed the work out is open");
    let kept = task_of(&world, &op);
    let words = kept_words(&world, &op);

    // Cursio starts again: the window knows nothing of the row that it showed, and the Thread is told its session.
    start_again(cx, &world);
    told_again(cx, &world, MINE, &world.session());
    assert!(results_in(cx, &world, MINE).is_empty(), "the session has no row that the window made");
    looks(cx, &world);
    assert_eq!(results_in(cx, &world, MINE), [(TITLE.to_string(), AgentState::Done, words.clone())], "the result is there again, from the records alone");
    assert_eq!(task_of(&world, &op).delivery, kept.delivery, "the records are what they were");
    assert_eq!(world.wires.told().len(), 1, "nothing was told through the doors again");

    // A notice that comes late with the key of that result is the row that was put back.
    shown(cx, &world, &op).expect("the same notice is the same row");
    assert_eq!(results_in(cx, &world, MINE).len(), 1, "a notice that comes late adds no row");
}

#[gpui_kit::test]
fn a_notice_that_comes_late_or_twice_after_a_telling_is_the_row_that_is_put_back_and_adds_none(cx: &mut TestAppContext) {
    let world = world(cx, "restored-late");
    let op = begin_by_press(cx, &world, TITLE);
    work_ends(cx, &world, CHILD, WORDS);
    let receipt = shown(cx, &world, &op).expect("the Thread that handed the work out is open");

    // The session is told again and the same notice comes before the rows stand still: it is the one that was shown, which is gone, so it is known and makes no row of its own.
    told_again(cx, &world, MINE, &world.session());
    assert_eq!(shown(cx, &world, &op).expect("the same notice is the same row"), receipt, "it is answered as it was");
    assert!(results_in(cx, &world, MINE).is_empty(), "the row that went with the telling is not made by a late notice");
    looks(cx, &world);
    assert_eq!(results_in(cx, &world, MINE).len(), 1, "it is put back from the records, once");

    // A notice that comes after that, and a look that finds the row standing, add none.
    assert_eq!(shown(cx, &world, &op).expect("the same notice is the same row"), receipt);
    assert_eq!(results_in(cx, &world, MINE).len(), 1, "a notice that comes after the row was put back is that row");
    let put = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_restore_results(MINE, cx));
    assert_eq!(put, 0, "a result that the Thread shows is not made again");
    assert_eq!(results_in(cx, &world, MINE).len(), 1);
}

#[gpui_kit::test]
fn a_result_is_put_back_only_in_the_thread_of_the_assistant_that_handed_the_work_out_from_that_very_conversation(cx: &mut TestAppContext) {
    let world = world(cx, "restored-scope");
    let op = begin_by_press(cx, &world, TITLE);
    work_ends(cx, &world, CHILD, WORDS);
    shown(cx, &world, &op).expect("the Thread that handed the work out is open");

    // A Thread that is no assistant's is told its session again: it has none of the results of Mira's work.
    let other = format!("{}-other", world.tag);
    told_again(cx, &world, OTHER, &other);
    looks(cx, &world);
    assert!(results_in(cx, &world, OTHER).is_empty(), "a Thread that handed nothing out gets nothing");

    // Another assistant has that Thread: it is the Thread of Ivy and none of Mira's results are Ivy's.
    let elsewhere = crate::os_fs::canonical(crate::testkit::scratch::fresh_project("restored-ivy")).expect("the Project is there");
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.assistant_thread_for_test(OTHER, "Ivy", &elsewhere, None, cx));
    told_again(cx, &world, OTHER, &other);
    looks(cx, &world);
    assert!(results_in(cx, &world, OTHER).is_empty(), "the Thread of another assistant gets none of the results of Mira's work: {:?}", results_in(cx, &world, OTHER));

    // Mira's Thread, told another conversation that nothing ties to it, gets nothing either, and gets the result when its own conversation is told again.
    told_again(cx, &world, MINE, "a-conversation-that-no-assistant-has");
    looks(cx, &world);
    assert!(results_in(cx, &world, MINE).is_empty(), "a conversation that is not the one that handed the work out has no result of it");
    told_again(cx, &world, MINE, &world.session());
    looks(cx, &world);
    assert_eq!(results_in(cx, &world, MINE).len(), 1, "the conversation that handed the work out has it");
    assert!(results_in(cx, &world, OTHER).is_empty(), "and nothing of it went to the other Thread meanwhile");
    assert!(results_in(cx, &world, CHILD).is_empty() && results_in(cx, &world, SECOND).is_empty(), "nor to the Threads of the work");
}

#[gpui_kit::test]
fn only_results_that_were_told_come_back_each_for_its_own_task_in_the_order_that_they_were_told(cx: &mut TestAppContext) {
    let world = world(cx, "restored-order");
    begin_by_press(cx, &world, "First check");
    begin_by_press(cx, &world, "Second check");

    // Two tasks at work: nothing is told yet, so nothing comes back.
    told_again(cx, &world, MINE, &world.session());
    looks(cx, &world);
    assert!(results_in(cx, &world, MINE).is_empty(), "tasks at work have no results");

    // Each ends in its own Thread, one after the other.
    work_ends(cx, &world, CHILD, "The first is done.");
    work_ends(cx, &world, SECOND, "The second is done.");
    told_again(cx, &world, MINE, &world.session());
    looks(cx, &world);
    let back = results_in(cx, &world, MINE);
    assert_eq!(back.iter().map(|(name, ..)| name.as_str()).collect::<Vec<_>>(), ["First check", "Second check"], "each for its own task, in the order that they ended: {back:?}");
    assert!(back[0].2.contains("The first is done.") && back[1].2.contains("The second is done."), "in the words of each: {back:?}");
}

#[gpui_kit::test]
fn the_results_are_put_back_after_the_rows_that_the_session_tells_have_stood_still(cx: &mut TestAppContext) {
    let world = world(cx, "restored-wait");
    let op = begin_by_press(cx, &world, TITLE);
    work_ends(cx, &world, CHILD, WORDS);
    shown(cx, &world, &op).expect("the Thread that handed the work out is open");

    // The session is told again and its rows come in pieces, one more between each two looks: the result is not put back while they come.
    told_again(cx, &world, MINE, &world.session());
    for number in 0..3 {
        feed(cx, &world, MINE, &turn(number));
        one_look(cx);
        assert!(results_in(cx, &world, MINE).is_empty(), "a Thread whose rows still come is not given the result yet (piece {number})");
    }

    // They stop, and the next look finds what the one before it did.
    one_look(cx);
    assert_eq!(results_in(cx, &world, MINE).len(), 1, "the result is put back when the rows stand still");
    let items = items_of(cx, &world, MINE);
    assert!(matches!(items.last(), Some(Item::Report { .. })), "after every row that the session told");
    assert!(items.iter().filter(|item| matches!(item, Item::Report { .. })).count() == 1, "and once");
}

#[gpui_kit::test]
fn a_thread_that_never_stands_still_gets_its_results_at_the_last_look_that_is_waited_for(cx: &mut TestAppContext) {
    let world = world(cx, "restored-busy");
    let op = begin_by_press(cx, &world, TITLE);
    work_ends(cx, &world, CHILD, WORDS);
    shown(cx, &world, &op).expect("the Thread that handed the work out is open");

    // A Thread that goes on working is no Thread whose telling is over: it is waited for a few looks, and then the results are put back as it stands.
    told_again(cx, &world, MINE, &world.session());
    for look in 1..=MOST_SETTLING_LOOKS {
        feed(cx, &world, MINE, &turn(u32::from(look)));
        one_look(cx);
        let back = results_in(cx, &world, MINE).len();
        assert_eq!(back, usize::from(look == MOST_SETTLING_LOOKS), "after look {look} of {MOST_SETTLING_LOOKS}");
    }
}

#[gpui_kit::test]
fn a_result_that_is_put_back_is_no_news_to_a_conversation_that_went_through_the_telling_or_began_after_it(cx: &mut TestAppContext) {
    let world = world(cx, "restored-quiet");
    let op = begin_by_press(cx, &world, TITLE);
    work_ends(cx, &world, CHILD, WORDS);
    let words = kept_words(&world, &op);

    // A conversation begins before the result is shown in the Thread: it is news to it, once.
    let early = cx.update(|cx| world.ws.read(cx).voice_reports(MINE, cx));
    assert!(early.is_empty(), "nothing stands in the Thread yet");
    shown(cx, &world, &op).expect("the Thread that handed the work out is open");
    let (heard, fresh) = news(cx, &world, MINE, &early);
    assert_eq!(fresh.len(), 1, "the end of the task is news: {fresh:?}");
    assert!(news(cx, &world, MINE, &heard).1.is_empty(), "once");

    // The session is told again, and a second conversation begins while the result is not in the Thread.
    told_again(cx, &world, MINE, &world.session());
    let late = cx.update(|cx| world.ws.read(cx).voice_reports(MINE, cx));
    assert!(late.is_empty(), "the Thread shows nothing for a moment");
    looks(cx, &world);
    assert_eq!(results_in(cx, &world, MINE).len(), 1, "the result is back");

    // Neither is told it as news: the first heard it, and the second began before the result came back, which is no news of its own.
    assert!(news(cx, &world, MINE, &heard).1.is_empty(), "a conversation that went through the telling knows what it heard");
    let (known, fresh) = news(cx, &world, MINE, &late);
    assert!(fresh.is_empty(), "a result that was put back is no news to the conversation that began while it was away: {fresh:?}");
    assert_eq!(known.len(), 1, "it is known to it now");
    assert!(news(cx, &world, MINE, &known).1.is_empty(), "and so it stays");

    // A result that comes after, even in the same words, is another row, and is news once.
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.tell_round_for_test(&op, 1, &words, ReportKind::Result, cx)).expect("the end is told");
    assert_eq!(results_in(cx, &world, MINE).len(), 2, "two rows that say the same");
    let (known, fresh) = news(cx, &world, MINE, &known);
    assert_eq!(fresh.len(), 1, "the new one is news, and the one that was put back is not: {fresh:?}");
    assert!(news(cx, &world, MINE, &known).1.is_empty(), "once");
}

/// The same title, answer and state can belong to two independent operations, or even to an ordinary helper.
#[gpui_kit::test]
fn matching_reports_keep_their_own_operation_and_round_across_a_replay(cx: &mut TestAppContext) {
    let world = world(cx, "restored-keys");
    let first = begin_by_press(cx, &world, TITLE);
    let second = begin_by_press(cx, &world, TITLE);
    let a = task_of(&world, &first).id;
    let b = task_of(&world, &second).id;
    assert_ne!(a, b);
    work_ends(cx, &world, CHILD, WORDS);
    work_ends(cx, &world, SECOND, WORDS);
    shown(cx, &world, &first).unwrap();
    shown(cx, &world, &second).unwrap();
    let locate = |cx: &mut TestAppContext, key: String| {
        let view = chat_of(cx, &world, MINE);
        cx.update(|cx| view.update(cx, |chat, cx| chat.show_report(&key, cx)))
    };
    let check = |cx: &mut TestAppContext| {
        let items = items_of(cx, &world, MINE);
        for (key, child) in [(a.report_key(0), CHILD), (b.report_key(0), SECOND)] {
            let at = locate(cx, key).expect("the exact task result");
            assert!(matches!(&items[at], Item::Report { pane, .. } if *pane == child));
        }
    };
    check(cx);
    assert_eq!(locate(cx, a.report_key(1)), None);
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_told_for_test(&first, &a.report_key(1), "Next round.", cx)).unwrap();
    let next = locate(cx, a.report_key(1)).unwrap();
    assert!(matches!(&items_of(cx, &world, MINE)[next], Item::Report { said, .. } if said == "Next round."));
    assert_ne!(locate(cx, a.report_key(0)), Some(next));
    check(cx);

    // Only round zero was persisted. An ordinary helper with identical words must neither claim nor suppress it.
    start_again(cx, &world);
    told_again(cx, &world, MINE, &world.session());
    feed(cx, &world, MINE, &[Event::Report { pane: CHILD, name: TITLE.into(), state: AgentState::Done, said: WORDS.into() }]);
    assert_eq!(locate(cx, a.report_key(0)), None);
    looks(cx, &world);
    check(cx);
    assert_eq!(locate(cx, a.report_key(1)), None);
    assert_eq!(results_in(cx, &world, MINE).len(), 3);
    shown(cx, &world, &first).unwrap();
    shown(cx, &world, &second).unwrap();
    assert_eq!(results_in(cx, &world, MINE).len(), 3);
}

#[test]
fn an_in_flight_receipt_belongs_to_the_writer_and_the_exact_round() {
    let run = crate::assistant_tasks::id::run_token();
    let task = OperationId::fresh(|_| false).unwrap();
    let key = task.report_key(2);
    let shown = HashMap::from([(key.clone(), "row".to_string())]);
    let sending = Delivery::Sending { at: 4, run: run.clone() };
    assert!(has_receipt(&sending, &run, &shown, &key));
    assert!(!has_receipt(&sending, &run, &shown, &task.report_key(3)));
    assert!(!has_receipt(&sending, &crate::assistant_tasks::id::run_token(), &shown, &key));
    assert!(!has_receipt(&Delivery::Owed, &run, &shown, &key));
    assert!(!has_receipt(&Delivery::Dropped { at: 5 }, &run, &shown, &key));
    assert!(!has_receipt(&Delivery::Unproven { at: 5, why: String::new() }, &run, &shown, &key));
}

#[gpui_kit::test]
fn replay_between_showing_the_row_and_saving_its_receipt(cx: &mut TestAppContext) {
    let world = world(cx, "receipt-in-flight");
    let op = begin_by_press(cx, &world, TITLE);
    work_ends(cx, &world, CHILD, WORDS);
    let mut task = task_of(&world, &op);
    let run = cx.update(|cx| world.ws.read(cx).delegate.run.clone());
    // Hold the store at the snapshot the dispatcher has when it calls Parent::tell.
    task.delivery = Delivery::Sending { at: task.changed, run };
    let path = crate::testkit::scratch::fresh("receipt-in-flight").join("tasks.json");
    let doc = serde_json::json!({ "version": 1, "operations": [task] });
    std::fs::write(&path, doc.to_string()).unwrap();
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.delegate.stores.tasks = Tasks::at(path)));

    told_again(cx, &world, MINE, &world.session());
    looks(cx, &world);
    assert!(results_in(cx, &world, MINE).is_empty());
    let turns = |cx: &mut TestAppContext| items_of(cx, &world, MINE).iter()
        .filter(|item| matches!(item, Item::User { .. } | Item::Said(_))).count();
    let before = turns(cx);
    let receipt = shown(cx, &world, &op).unwrap();
    assert_eq!(turns(cx), before);
    for _ in 0..2 {
        told_again(cx, &world, MINE, &world.session());
        looks(cx, &world);
        assert_eq!(results_in(cx, &world, MINE).len(), 1);
        assert_eq!(shown(cx, &world, &op).unwrap(), receipt);
    }
    start_again(cx, &world);
    with(cx, world.handle, &world.ws, |ws, _, cx| assert!(ws.delegate_held(MINE, cx).is_empty()));
}
