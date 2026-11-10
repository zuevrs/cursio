//! A Thread opened on a session that an Escape on the agent's own screen cut short (`build230`, item 5). The agent tells such a session again as it
//! was: what the person said, what the agent said, and a call that began and never ended, because the turn was cut inside it. The replay has no
//! footer to say that (`ChatLog::history`), and nothing of it runs in this program, so the call is not at work: it was a wheel that turned for good
//! in the Thread, and the step that the tab list says the agent is at (`Doing`, `activity::of_items`), over a Thread that stands idle.

use super::*;

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A call as an agent tells it when it begins: the one that was cut had `sleep 300` for its title.
fn began(id: &str, title: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None }
}

fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn states_of_calls(log: &ChatLog) -> Vec<ToolState> {
    log.items.iter().filter_map(|item| if let Item::Tool(tool) = item { Some(tool.state) } else { None }).collect()
}

#[test]
fn a_call_that_the_replay_left_open_is_not_at_work_in_a_thread_opened_after_the_screens_own_escape_and_one_of_a_turn_lived_here_is() {
    // The session as the agent replays it: the message, a start of the answer, and the command that was running when the Escape came.
    let mut log = told(vec![user("run it"), Event::Said { text: "Running it.".into(), fresh: true }, began("x0", "sleep 300")]);
    assert_eq!(states_of_calls(&log), [ToolState::Running], "the replay tells the call as begun, and says no more of it");
    log.apply(Event::Resumed { loaded: true, told: 3 });
    assert_eq!(states_of_calls(&log), [ToolState::Stopped], "the turn it was in is over, as the rest of the replay is: nothing of it runs here");
    assert!(log.working.is_none(), "the Thread stands idle");
    assert_eq!(log.doing().now, None, "and the line that the tab list says of what the agent is at says no step");
    assert_eq!(log.doing().act_words(), None);
    // A word of the agent's own that comes later is still the one that is taken.
    log.apply(Event::ToolEnded { id: "x0".into(), title: "sleep 300".into(), ok: true, details: Vec::new(), stopped: false });
    assert_eq!(states_of_calls(&log), [ToolState::Done]);
    // A turn that is lived here goes on as it always did: its call is at work, and what the replay left stays what it was.
    let mut log = told(vec![user("run it"), began("x0", "sleep 300"), Event::Resumed { loaded: true, told: 2 }]);
    log.apply(user("and now this"));
    log.apply(Event::Started);
    log.apply(began("y0", "ls"));
    assert_eq!(states_of_calls(&log), [ToolState::Stopped, ToolState::Running]);
    assert!(log.doing().act_words().is_some_and(|words| words.contains("ls")), "the step of the turn that goes on is the one that is said");
}
