//! What a spoken conversation with the Thread of an assistant hears of the work that the Thread handed out (`Workspace::voice_helper_news`, `workspace/voice_call.rs`): the end of a task, which is told to the Thread
//! as one row (`delegate_tell_here`), and the question that the Thread of a task waits for a person to answer (`Delegation::asked`), each of them once, and only in the conversation of the exact Thread that handed the
//! work out. What a conversation knew stays known, so that a Thread that is told again from its beginning, or a conversation that takes the place of another, reads nothing old as news. The window is GPUI's test platform
//! with the stand-in agents of `Wires` (nothing is begun and nothing is sent); the conversation itself, with its voice and its clock, is stood in for in `shell/call/tests/task_reply.rs`, which holds the other half.

use super::*;
use crate::wire::AgentState;

const TITLE: &str = "Check the parser";

/// What a conversation with the Thread of `pane` is told at a beat, when it knows the events with the keys `seen`: the keys of what it knows now, and what is news.
fn news(cx: &mut TestAppContext, world: &World, pane: PaneId, seen: &[u64]) -> (Vec<u64>, Vec<(u64, String)>) {
    cx.update(|cx| world.ws.read(cx).voice_helper_news(pane, seen, cx))
}

/// What a conversation with Mira's Thread knows when it begins.
fn begun(cx: &mut TestAppContext, world: &World) -> Vec<u64> {
    cx.update(|cx| world.ws.read(cx).voice_reports(MINE, cx))
}

/// The end of a task is told to the Thread of Mira as the door of the window tells it, under `key`.
fn told(cx: &mut TestAppContext, world: &World, text: &str, key: &str) -> Result<String, Failed> {
    let (_, caller) = cx.update(|cx| world.ws.read(cx).delegate_caller(MINE, cx)).expect("Mira's Thread");
    let job = TellJob {
        to: caller,
        task: OperationId::fresh(|_| false).expect("an id"),
        title: TITLE.to_string(),
        key: key.to_string(),
        kind: ReportKind::Result,
        text: text.to_string(),
        cut: false,
        link: Link { host: String::new(), agent: "codex".to_string(), thread: "child-1".to_string() },
    };
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&job, cx))
}

/// A question of the Thread of a task, numbered `id` by the agent.
fn question(id: u64, title: &str) -> Event {
    Event::Ask {
        id,
        what: crate::chat::AskKind::Question,
        title: title.into(),
        details: Vec::new(),
        offers: vec!["The first".into(), "The second".into()],
        shape: crate::chat::Shape::default(),
    }
}

/// What the person says in the Thread of the task to answer the question numbered `id`.
fn answer(id: u64) -> Event {
    Event::Answered { id, label: Some("The first".into()), ok: true }
}

/// A helper of the Thread's own agent says how it stopped, as the engine tells it to the Thread.
fn report(helper: u32, name: &str, state: AgentState, said: &str) -> Event {
    Event::Report { pane: helper, name: name.into(), state, said: said.into() }
}

/// Time goes by for the looks that the window makes at the Threads of its tasks, and for what comes of them.
fn looks(cx: &mut TestAppContext, world: &World) {
    for _ in 0..4 {
        settle(cx, world.handle);
    }
}

#[gpui_kit::test]
fn the_end_of_a_task_that_is_told_to_the_thread_is_news_to_its_conversation_once_and_what_stood_there_before_it_is_not(cx: &mut TestAppContext) {
    let world = world(cx, "news-end");
    told(cx, &world, "Two inputs fail.", "report-0").expect("the end is told");

    // A conversation begins with what the Thread holds known to it: that is no news.
    let known = begun(cx, &world);
    assert_eq!(known.len(), 1, "one event stands in the Thread");
    let (known, fresh) = news(cx, &world, MINE, &known);
    assert!(fresh.is_empty(), "what stood there when it began is no news: {fresh:?}");

    // The end of a task that comes while it is on is news, in the words of its row, and once.
    told(cx, &world, "Three inputs fail: the empty one, the long one and the odd one.", "report-1").expect("the end is told");
    let (known, fresh) = news(cx, &world, MINE, &known);
    assert_eq!(fresh.len(), 1, "{fresh:?}");
    assert!(fresh[0].1.starts_with(TITLE) && fresh[0].1.contains("Three inputs fail"), "the task and its words: {:?}", fresh[0].1);
    let (known, again) = news(cx, &world, MINE, &known);
    assert!(again.is_empty(), "the next beat does not tell it again: {again:?}");

    // The same notice again, late or doubled, is the row that stands: nothing more is news.
    told(cx, &world, "Three inputs fail: the empty one, the long one and the odd one.", "report-1").expect("the same notice is the same row");
    assert!(news(cx, &world, MINE, &known).1.is_empty(), "a notice that comes twice is one row and one piece of news");

    // A conversation that takes the place of this one begins from what the Thread holds then, so the end that was heard is not news to it, and the next one is.
    let second = begun(cx, &world);
    assert!(news(cx, &world, MINE, &second).1.is_empty(), "the end that the first conversation heard is not news to the second");
    told(cx, &world, "The long one fails too.", "report-2").expect("the end is told");
    let (_, fresh) = news(cx, &world, MINE, &second);
    assert!(fresh.len() == 1 && fresh[0].1.contains("The long one fails too"), "and what comes after is: {fresh:?}");

    // The Thread that did not hand the work out hears nothing of it.
    assert!(news(cx, &world, OTHER, &[]).1.is_empty(), "a Thread of another agent is told nothing of the work of this one");
}

#[gpui_kit::test]
fn a_question_that_a_task_waits_for_is_news_to_the_conversation_of_the_thread_that_handed_it_out_once_while_it_waits(cx: &mut TestAppContext) {
    let world = world(cx, "news-question");
    let op = begin_by_press(cx, &world, TITLE);
    let known = begun(cx, &world);
    assert!(known.is_empty(), "a task at work has nothing to tell");

    // The Thread of the task asks, and the task waits for a person: the question is news to the conversation, with the task's name and the words of the question, once.
    hears(cx, &world, CHILD, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started, question(1, "Which parser?")]);
    looks(cx, &world);
    assert_eq!(task_of(&world, &op).phase, Phase::NeedsAnswer, "the Thread of the task waits for a person");
    let (known, fresh) = news(cx, &world, MINE, &known);
    assert_eq!(fresh.len(), 1, "its question is news: {fresh:?}");
    assert!(fresh[0].1.starts_with(TITLE) && fresh[0].1.contains("Which parser?"), "{:?}", fresh[0].1);
    assert!(news(cx, &world, MINE, &known).1.is_empty(), "it is told once, however long it waits");

    // A conversation that begins while it waits does not say it as news.
    let late = begun(cx, &world);
    assert_eq!(late.len(), 1, "the question that waits is known to it");
    assert!(news(cx, &world, MINE, &late).1.is_empty(), "what waited before it began is not news");

    // The question is answered in the Thread of the task and the next one comes with the answer: that one is news of its own.
    hears(cx, &world, CHILD, &[answer(1), question(2, "Which input?")]);
    looks(cx, &world);
    let (known, fresh) = news(cx, &world, MINE, &known);
    assert!(fresh.len() == 1 && fresh[0].1.contains("Which input?"), "the next question is told: {fresh:?}");

    // It is answered too and nothing waits: nothing is news, and the task goes on.
    hears(cx, &world, CHILD, &[answer(2)]);
    looks(cx, &world);
    assert_eq!(task_of(&world, &op).phase, Phase::Running, "the task goes on");
    assert!(news(cx, &world, MINE, &known).1.is_empty(), "a question that was answered is not told again");

    // Only the Thread that handed the work out is told: not the Thread of the task, and not another Thread.
    assert!(news(cx, &world, CHILD, &[]).1.is_empty(), "the Thread of the task is told nothing of its own question");
    assert!(news(cx, &world, OTHER, &[]).1.is_empty(), "and a Thread that handed nothing out is told nothing");
}

#[gpui_kit::test]
fn a_thread_that_is_told_again_from_its_beginning_gives_the_conversation_none_of_its_old_events_as_news(cx: &mut TestAppContext) {
    let world = world(cx, "news-replay");
    let builder = || report(90, "builder", AgentState::Done, "Settings page written");
    let reviewer = || report(91, "reviewer", AgentState::Waiting, "Run the tests?");
    hears(cx, &world, MINE, &[builder(), reviewer()]);
    let known = begun(cx, &world);
    assert_eq!(known.len(), 2, "both events stand in the Thread when the conversation begins");

    // The Thread is told again from its beginning, in pieces: the reset and the hello, then each row as it comes. None of what was in the Thread before is news, at any of the pieces.
    let hello = Event::Hello { who: "Claude Code".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some(world.session()) };
    hears(cx, &world, MINE, &[Event::Reset, hello]);
    let (known, fresh) = news(cx, &world, MINE, &known);
    assert!(fresh.is_empty(), "a Thread that holds nothing for a moment tells nothing: {fresh:?}");
    hears(cx, &world, MINE, &[builder()]);
    let (known, fresh) = news(cx, &world, MINE, &known);
    assert!(fresh.is_empty(), "the first piece of the replay is old: {fresh:?}");
    hears(cx, &world, MINE, &[reviewer()]);
    let (known, fresh) = news(cx, &world, MINE, &known);
    assert!(fresh.is_empty(), "so is the second: {fresh:?}");

    // What is new after it is told once.
    hears(cx, &world, MINE, &[report(92, "tester", AgentState::Done, "All green")]);
    let (known, fresh) = news(cx, &world, MINE, &known);
    assert!(fresh.len() == 1 && fresh[0].1.starts_with("tester") && fresh[0].1.contains("All green"), "{fresh:?}");
    assert!(news(cx, &world, MINE, &known).1.is_empty(), "once");

    // A helper that stops for the person in the same words again is one more event, and is told.
    hears(cx, &world, MINE, &[reviewer()]);
    let (_, fresh) = news(cx, &world, MINE, &known);
    assert!(fresh.len() == 1 && fresh[0].1.starts_with("reviewer") && fresh[0].1.contains("Run the tests?"), "the same words again from a helper are another event: {fresh:?}");
}
