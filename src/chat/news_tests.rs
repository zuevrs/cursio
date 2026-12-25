//! What counts as news of the agent's work (`ChatLog::news`), which the live line reads to know that an agent at work has said and done nothing
//! for a minute (`chat_ui::live_line`, r1 of `fix131`): a word, a thought, a tool that began or ended, and the usage of the context. A heartbeat,
//! the clock of the turn, a note, a setting and the start of a turn are none, so a count that stands still is an agent that is alive and silent
//! (a provider that refuses the requests leaves it so, with its heartbeat going on).

use super::*;

fn at_work() -> ChatLog {
    let mut log = ChatLog::default();
    for event in [Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }] {
        log.apply(event);
    }
    log
}

fn tool_began() -> Event {
    Event::ToolBegan { id: "t1".into(), title: "Read src/main.rs".into(), kind: "read".into(), parent: None, agent: None, args: None }
}

fn tool_ended() -> Event {
    Event::ToolEnded { id: "t1".into(), title: "Read src/main.rs".into(), ok: true, details: Vec::new(), stopped: false }
}

#[test]
fn a_word_a_thought_a_tool_and_the_usage_are_news() {
    let mut log = at_work();
    let before = log.news;
    for (what, event) in [
        ("a word", Event::Said { text: "Looking.".into(), fresh: true }),
        ("a thought", Event::Thought { text: "hm".into() }),
        ("a tool that began", tool_began()),
        ("a tool that ended", tool_ended()),
        ("the usage of the context", Event::Usage { used: 10, size: 200, cost: None }),
    ] {
        let was = log.news;
        log.apply(event);
        assert_eq!(log.news, was + 1, "{what} is news");
    }
    assert_eq!(log.news, before + 5);
}

#[test]
fn a_heartbeat_the_clock_a_note_a_setting_and_the_start_of_a_turn_are_none() {
    let mut log = at_work();
    let before = log.news;
    for (what, event) in [
        ("a heartbeat", Event::Beat),
        ("the clock of the turn", Event::Working { doing: None, secs: 61 }),
        ("the start of a turn", Event::Started),
        ("a note", Event::Note { text: "Connected.".into(), bad: false }),
        ("the settings", Event::Settings { items: Vec::new() }),
    ] {
        log.apply(event);
        assert_eq!(log.news, before, "{what} is no news of the agent's work");
    }
}

#[test]
fn a_minute_of_heartbeats_leaves_the_count_where_it_was() {
    let mut log = at_work();
    log.apply(Event::Said { text: "Looking.".into(), fresh: true });
    let said = log.news;
    let told = log.told;
    for _ in 0..70 {
        log.apply(Event::Beat);
    }
    assert_eq!((log.news, log.told), (said, told), "a beat is dropped before it is counted at all");
}

#[test]
fn the_count_is_kept_when_the_session_is_told_again_from_its_beginning() {
    let mut log = at_work();
    log.apply(Event::Said { text: "Looking.".into(), fresh: true });
    log.apply(tool_began());
    let before = log.news;
    log.apply(Event::Reset);
    assert_eq!(log.news, before, "a count that went back to nought could meet the count that a frame saw before and be taken for no news");
}

#[test]
fn each_telling_of_the_session_from_its_beginning_is_counted_and_a_log_made_anew_begins_from_none() {
    let mut log = at_work();
    assert_eq!(log.replays, 0, "a Thread that was not told again");
    for telling in 1..=3 {
        log.apply(Event::Reset);
        assert_eq!(log.replays, telling, "each telling from the beginning is one more");
    }
    assert_eq!(ChatLog::default().replays, 0, "a Thread that is made anew begins from none");
}

#[test]
fn a_row_that_the_window_made_for_the_thread_goes_with_the_telling_of_the_session() {
    let mut log = at_work();
    log.put(Item::Report { task_key: None, pane: 7, name: "Check the parser".into(), state: crate::wire::AgentState::Done, said: "Two inputs fail.".into() });
    assert!(log.items.iter().any(|item| matches!(item, Item::Report { .. })), "the row of the window stands");
    log.apply(Event::Reset);
    assert!(!log.items.iter().any(|item| matches!(item, Item::Report { .. })), "the session that is told again has no such row, so what made it has to make it again");
}
