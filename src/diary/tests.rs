//! The diary of the window (b2577): what it keeps, how much, and the text it makes of it.
use super::*;

/// 22:13:20 UTC on 14 November 2023.
const AT: i64 = 1_700_000_000;

fn thread_seat(keyboard: Keyboard) -> Seat {
    Seat { tab: 2, pane: 4, kind: Kind::Thread, agent: Some("claude"), keyboard, far: false }
}

fn moment(version: &str, seat: Option<Seat>) -> Now<'_> {
    Now { version, windows_build: None, at: AT + 120, front: true, tabs: 3, panes: 5, seat }
}

#[test]
fn the_text_is_the_version_the_moment_and_the_events_oldest_first() {
    let mut diary = Diary::default();
    diary.front(AT, true);
    diary.seat(AT + 2, thread_seat(Keyboard::InPane));
    diary.keys(AT + 10, 1, 0);
    diary.keys(AT + 11, 1, 1);
    diary.keys(AT + 12, 1, 1);
    diary.agent(AT + 30, 4, Some("claude"), AgentState::Working);
    diary.agent(AT + 90, 4, Some("claude"), AgentState::Done);
    diary.ended(AT + 100, 4, Some("claude"), 0);
    let text = report(&moment("Cursio 0.1.0-alpha.5 (build 0123abc), macOS 15.6, arm64", Some(thread_seat(Keyboard::InPane))), &diary.entries());
    assert_eq!(
        text,
        "Cursio 0.1.0-alpha.5 (build 0123abc), macOS 15.6, arm64\n\
         Copied 2023-11-14 22:15:20Z\n\
         Window: in front, 3 tabs, 5 panes\n\
         Keyboard: tab 2, pane 4, a Thread with claude, in the pane\n\
         Last 6 events, oldest first (UTC):\n\
         22:13:20Z  the window came to the front\n\
         22:13:22Z  the keyboard went to tab 2, pane 4, a Thread with claude, in the pane\n\
         22:13:32Z  3 keys reached the window, 2 edits reached a line or a Terminal\n\
         22:13:50Z  claude in pane 4: working\n\
         22:14:50Z  claude in pane 4: done\n\
         22:15:00Z  claude in pane 4 ended with code 0"
    );
}

#[test]
fn a_window_that_has_nothing_noted_and_no_tab_says_so_in_four_lines() {
    let text = report(&Now { version: "v", windows_build: None, at: AT, front: false, tabs: 0, panes: 0, seat: None }, &[]);
    assert_eq!(text, "v\nCopied 2023-11-14 22:13:20Z\nWindow: at the back, 0 tabs, 0 panes\nKeyboard: no pane (the window has no tab)\nNo events yet.");
}

#[test]
fn the_build_of_windows_is_a_line_where_there_is_one_and_none_where_there_is_not() {
    let with = |build| report(&Now { windows_build: build, ..moment("v", None) }, &[]);
    assert!(with(Some(26200)).contains("\nWindows build 26200\n"));
    assert!(!with(Some(0)).contains("Windows build"), "a system that does not say has no line");
    assert!(!with(None).contains("Windows build"));
}

#[test]
fn where_the_keyboard_is_is_said_four_ways_and_a_far_window_says_so() {
    let line = |seat: Seat| report(&moment("v", Some(seat)), &[]).lines().find(|line| line.starts_with("Keyboard:")).unwrap().to_string();
    assert_eq!(line(thread_seat(Keyboard::InPane)), "Keyboard: tab 2, pane 4, a Thread with claude, in the pane");
    assert_eq!(line(thread_seat(Keyboard::Tabs)), "Keyboard: tab 2, pane 4, a Thread with claude, in the list of tabs");
    assert_eq!(line(thread_seat(Keyboard::Panel)), "Keyboard: tab 2, pane 4, a Thread with claude, in the panel beside the panes");
    assert!(line(thread_seat(Keyboard::Elsewhere)).ends_with("in no pane (a sheet, a menu, the palette or a card may have it)"));
    let far = Seat { kind: Kind::Terminal, agent: None, far: true, ..thread_seat(Keyboard::InPane) };
    assert_eq!(line(far), "Keyboard: tab 2, pane 4, a Terminal, on another Computer, in the pane");
}

#[test]
fn an_agent_that_is_not_known_by_key_is_told_as_an_agent_and_a_program_as_a_program() {
    let mut diary = Diary::default();
    diary.agent(AT, 7, None, AgentState::Waiting);
    diary.ended(AT + 1, 7, None, 130);
    let text = report(&moment("v", None), &diary.entries());
    assert!(text.contains("an agent in pane 7: waiting\n"), "{text}");
    assert!(text.ends_with("the program in pane 7 ended with code 130"), "{text}");
}

#[test]
fn one_key_is_one_key_not_one_keys() {
    let mut diary = Diary::default();
    diary.keys(AT, 1, 1);
    assert!(report(&moment("v", None), &diary.entries()).ends_with("1 key reached the window, 1 edit reached a line or a Terminal"));
}

#[test]
fn keys_one_after_another_are_one_entry_and_a_pause_begins_another() {
    let mut diary = Diary::default();
    for step in 0..=4 {
        diary.keys(AT + step * RUN_GAP, 1, 0);
    }
    assert_eq!(diary.entries(), [Entry { at: AT + 4 * RUN_GAP, event: Event::Keys { keys: 5, edits: 0 } }], "each key within the gap of the one before joins the run");
    diary.keys(AT + 4 * RUN_GAP + RUN_GAP + 1, 1, 0);
    assert_eq!(diary.entries().len(), 2, "a longer pause is the end of the run");
}

#[test]
fn a_run_of_keys_cannot_push_the_other_events_out() {
    let mut diary = Diary::default();
    for pane in 0..KEPT as u32 - 1 {
        diary.agent(AT, pane, None, AgentState::Working);
    }
    for _ in 0..10_000 {
        diary.keys(AT + 1, 1, 1);
    }
    let entries = diary.entries();
    assert_eq!(entries.len(), KEPT);
    assert_eq!(entries[0].event, Event::Agent { pane: 0, agent: None, state: AgentState::Working }, "the oldest event is still there");
    assert_eq!(entries[KEPT - 1].event, Event::Keys { keys: 10_000, edits: 10_000 });
}

#[test]
fn only_the_newest_thirty_are_kept_oldest_first() {
    let mut diary = Diary::default();
    for pane in 0..40 {
        diary.agent(AT + i64::from(pane), pane, None, AgentState::Done);
    }
    let panes: Vec<u32> = diary.entries().iter().map(|entry| if let Event::Agent { pane, .. } = entry.event { pane } else { u32::MAX }).collect();
    assert_eq!(panes, (10..40).collect::<Vec<u32>>());
}

#[test]
fn the_keyboard_staying_where_it_was_is_not_news_and_a_move_is() {
    let mut diary = Diary::default();
    diary.seat(AT, thread_seat(Keyboard::InPane));
    diary.seat(AT + 1, thread_seat(Keyboard::InPane));
    assert_eq!(diary.entries().len(), 1, "the same place is noted once");
    let later = Seat { agent: None, ..thread_seat(Keyboard::InPane) };
    assert!(diary.is_seat(&later), "which agent is in the pane does not make it another place");
    diary.seat(AT + 2, later);
    assert_eq!(diary.entries().len(), 1);
    diary.seat(AT + 3, thread_seat(Keyboard::Elsewhere));
    diary.seat(AT + 4, Seat { pane: 5, ..thread_seat(Keyboard::Elsewhere) });
    diary.seat(AT + 5, thread_seat(Keyboard::InPane));
    assert_eq!(diary.entries().len(), 4, "the keyboard leaving the pane, a pane of another number, and the way back are three more");
}

#[test]
fn the_window_coming_forward_or_going_back_is_noted_when_it_changes() {
    let mut diary = Diary::default();
    for front in [true, true, false, false, true] {
        diary.front(AT, front);
    }
    let events: Vec<Event> = diary.entries().iter().map(|entry| entry.event).collect();
    assert_eq!(events, [Event::Front(true), Event::Front(false), Event::Front(true)]);
}

#[test]
fn the_times_are_of_the_day_in_utc_and_a_time_before_1970_does_not_break_them() {
    assert_eq!(clock(AT), "22:13:20Z");
    assert_eq!(clock(0), "00:00:00Z");
    assert_eq!(clock(-1), "23:59:59Z");
}

#[test]
fn the_thread_keeps_one_diary_and_clear_empties_it() {
    clear();
    key_reached();
    edit_reached();
    seat(thread_seat(Keyboard::InPane));
    front(true);
    agent(1, Some("codex"), AgentState::Error);
    ended(1, None, 1);
    let events: Vec<Event> = entries().iter().map(|entry| entry.event).collect();
    assert!(matches!(events[0], Event::Keys { keys: 1, edits: 1 }), "the key and the edit that followed are one run: {events:?}");
    assert_eq!(events.len(), 5);
    assert!(is_seat(&thread_seat(Keyboard::InPane)));
    clear();
    assert!(entries().is_empty());
    assert!(!is_seat(&thread_seat(Keyboard::InPane)));
}
