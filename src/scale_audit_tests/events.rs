//! The events that a Thread is told, made at the sizes of a long day: one turn of thousands of calls, a day of short turns, a session that comes
//! back from its file (the preview and then the replay of all of it). The rows of the log (`thread.rs`) and of the window (`thread_view.rs`, which
//! lives under `chat_ui::window_tests` and is reached by a `#[path]` line there) tell them to what they measure.

use super::input;
use crate::chat::{Detail, Event, How, PreviewRow};
use crate::testkit::mutate::Rng;

pub(crate) fn user(text: String) -> Event {
    Event::User { text, queued: false, files: Vec::new() }
}

pub(crate) fn hello(ready: bool) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/work/project".into(), ready, session: Some("s-1".into()) }
}

pub(crate) fn began(id: &str, title: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "read".into(), parent: None, agent: None, args: None }
}

pub(crate) fn ended(id: &str, title: &str, details: Vec<Detail>) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false }
}

/// A tool call with its result of a few lines of what it printed, each with its own id.
pub(crate) fn call(rng: &mut Rng, id: String, number: usize) -> [Event; 2] {
    let title = format!("Read {}", input::path(rng, number));
    let lines = input::output_lines(rng, 3).into_iter().map(Detail::Output).collect();
    [began(&id, &title), ended(&id, &title, lines)]
}

/// ONE turn that does `calls` things before it ends: a thought, a call and its result, now and then a few words. A long run of an agent on a
/// large task is one turn of hundreds or thousands of calls. With `asks` each call is one that the agent asks leave for (the title of the call is
/// the title of the ask, as the agent's adapter words them) and the person answers.
pub(crate) fn one_turn(rng: &mut Rng, calls: usize, asks: bool) -> Vec<Event> {
    let mut events = vec![hello(true), user(input::sentence(rng, 0)), Event::Started];
    for number in 0..calls {
        events.push(Event::Thought { text: input::sentence(rng, number) });
        let id = format!("toolu_{number}");
        let [began, ended] = call(rng, id.clone(), number);
        let title = format!("Run cargo test {number}");
        events.push(match began {
            Event::ToolBegan { id, kind, parent, agent, args, .. } if asks => Event::ToolBegan { id, title: title.clone(), kind, parent, agent, args },
            other => other,
        });
        if asks {
            events.push(Event::Ask {
                id: number as u64,
                what: crate::chat::AskKind::Permission,
                title: title.clone(),
                details: vec![Detail::Output(format!("$ cargo test {number}"))],
                offers: vec!["Allow".to_string(), "Reject".to_string()],
                shape: crate::chat::Shape::default(),
            });
            events.push(Event::Answered { id: number as u64, label: Some("Allow".to_string()), ok: true });
        }
        events.push(ended);
        if number % 4 == 3 {
            events.push(Event::Said { text: input::sentence(rng, number), fresh: true });
        }
    }
    events.push(Event::Done { how: How::Fine, words: "Worked".into(), secs: 3600 });
    events
}

/// `turns` turns of a day: what the person asked, a thought, two calls, an answer with some Markdown, and the end of the turn.
pub(crate) fn many_turns(rng: &mut Rng, turns: usize) -> Vec<Event> {
    let mut events = vec![hello(true)];
    for turn in 0..turns {
        events.push(user(input::sentence(rng, turn)));
        events.push(Event::Started);
        events.push(Event::Working { doing: Some("Reading the files".into()), secs: 1 });
        events.push(Event::Thought { text: input::sentence(rng, turn) });
        for at in 0..2 {
            events.extend(call(rng, format!("toolu_{turn}_{at}"), turn));
        }
        events.push(Event::Said { text: input::markdown(rng, 3), fresh: true });
        events.push(Event::Done { how: How::Fine, words: "Worked".into(), secs: 40 });
    }
    events
}

/// A session that comes back from its file: the preview of its last eight exchanges (the window's own rows, shown at once), the agent's
/// replay of ALL `exchanges` (a person's message, a call and its result, an answer: four updates each), and what the agent says when it is up.
/// The three parts are apart because the window hears the replay while it shows the preview and the last part is the swap.
pub(crate) fn session_back(rng: &mut Rng, exchanges: usize) -> (Vec<Event>, Vec<Event>, Vec<Event>) {
    let first = exchanges.saturating_sub(8);
    let rows = (first..exchanges)
        .flat_map(|n| [PreviewRow { user: true, text: input::sentence(rng, n), at: None }, PreviewRow { user: false, text: input::sentence(rng, n), at: None }])
        .collect();
    let preview = vec![Event::Reset, hello(false), Event::Preview { rows }];
    let mut replay = vec![Event::Loading { total: exchanges as u64 * 4 }];
    for n in 0..exchanges {
        replay.push(user(input::sentence(rng, n)));
        replay.extend(call(rng, format!("toolu_{n}"), n));
        replay.push(Event::Said { text: input::sentence(rng, n), fresh: true });
    }
    (preview, replay, vec![hello(true), Event::Resumed { loaded: true, told: 0 }])
}
