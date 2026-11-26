//! The event stream of the Diagnostics page (b1708; Rex's Open Diagnostics has one for its server): the last things that happened to this window, kept in memory for the page to
//! show and written nowhere. A source says one line and what kind it is (`record`); the stream keeps the last `MOST`, the oldest going first, and each line is made safe the way a
//! line of the window's own log is (`window_log::tidy`: one line, no control character, cut at a whole letter), so that nothing a program printed can break the page or hide in it.
//! The page reads the list (`recent`), empties it (`clear`) and copies it (`text`, with the secrets and the home folder taken out as `Copy report` does it).
//!
//! The sources: `window_log::note` (what the window's own log says: a sleep, a wake, a hang), `session::tell` (a link to a server came up, is being mended or is stuck), the workspace's
//! reading of a pane's status (an agent says how it is) and the console's calls (`calls`).

use std::collections::VecDeque;

/// How many events are kept: when one more comes, the oldest goes.
pub const MOST: usize = 300;

/// The most bytes of the words of one event.
pub const MOST_WORDS: usize = 240;

/// Where an event comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// What the window's own log says.
    Window,
    /// A link to a session server changed.
    Link,
    /// An agent in a pane said how it is.
    Agent,
    /// A request that a person put to the session server in the console.
    Call,
}

impl Kind {
    /// The word that a line of the stream starts with. It is a name, as a log level is, and is not translated.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Window => "window",
            Kind::Link => "link",
            Kind::Agent => "agent",
            Kind::Call => "call",
        }
    }

    /// The kind that a word names, as `key` says it: for the step of a script that puts an event in the stream.
    #[cfg(feature = "offscreen")]
    pub fn of(word: &str) -> Option<Kind> {
        [Kind::Window, Kind::Link, Kind::Agent, Kind::Call].into_iter().find(|kind| kind.key() == word)
    }
}

/// One thing that happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// When, in whole seconds since 1970.
    pub unix: i64,
    pub kind: Kind,
    /// What happened, as one safe line.
    pub words: String,
}

/// The events kept.
pub struct Ring {
    events: VecDeque<Event>,
}

impl Ring {
    pub const fn new() -> Ring {
        Ring { events: VecDeque::new() }
    }

    /// Keeps `event` as the newest; where there are `MOST` already the oldest goes.
    pub fn add(&mut self, event: Event) {
        if self.events.len() >= MOST {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    /// Lets every event go.
    pub fn clear(&mut self) {
        self.events.clear();
    }

    /// The events, the oldest first.
    pub fn list(&self) -> Vec<Event> {
        self.events.iter().cloned().collect()
    }
}

/// The stream of the process: every source writes to it and the page reads it. In a test it is one for each thread (a test runs on a thread of its own), so that a test that records and empties
/// is not undone by another that runs beside it.
#[cfg(not(test))]
fn with<R>(use_it: impl FnOnce(&mut Ring) -> R) -> R {
    static STREAM: std::sync::Mutex<Ring> = std::sync::Mutex::new(Ring::new());
    use_it(&mut STREAM.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

#[cfg(test)]
fn with<R>(use_it: impl FnOnce(&mut Ring) -> R) -> R {
    thread_local! {
        static STREAM: std::cell::RefCell<Ring> = const { std::cell::RefCell::new(Ring::new()) };
    }
    STREAM.with(|stream| use_it(&mut stream.borrow_mut()))
}

/// What a source says as the words of an event: one line, no control character, a key or a token that a program may have said taken out before the line is cut (so that a cut never leaves
/// the front of one), and cut at a whole letter to `MOST_WORDS` bytes. Words with nothing in them are no event.
pub fn safe(words: &str) -> Option<String> {
    let whole = crate::window_log::tidy(words, 4 * MOST_WORDS);
    Some(crate::window_log::tidy(&crate::report::redact(&whole), MOST_WORDS)).filter(|words| !words.is_empty())
}

/// Something happened, now.
pub fn record(kind: Kind, words: &str) {
    record_at(unix_now(), kind, words);
}

/// Something happened at `unix`.
pub fn record_at(unix: i64, kind: Kind, words: &str) {
    if let Some(words) = safe(words) {
        with(|stream| stream.add(Event { unix, kind, words }));
    }
}

/// The events, the oldest first.
pub fn recent() -> Vec<Event> {
    with(|stream| stream.list())
}

/// Lets every event go.
pub fn clear() {
    with(|stream| stream.clear());
}

/// Now, in whole seconds since 1970.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// The time of day of an event on the wall clock of `zone`, as the page says it: `12:03:41`.
pub fn clock(zone: &crate::zone::Zone, unix: i64) -> String {
    let at = zone.civil(unix);
    format!("{:02}:{:02}:{:02}", at.hour, at.minute, at.second)
}

/// The events as one text for an issue, a line each and the oldest first: the day and the time on the wall clock of this computer, the kind, the words. A key or a token that a program
/// may have said is taken out, and the home folder is written `~` (`report::redact`, `report::hide_home`).
pub fn text(events: &[Event], home: &str) -> String {
    let zone = crate::zone::Zone::local();
    let mut out = String::new();
    for event in events {
        let at = zone.civil(event.unix);
        out.push_str(&format!("{:04}-{:02}-{:02} {}  {:<6} {}\n", at.year, at.month, at.day, clock(&zone, event.unix), event.kind.key(), event.words));
    }
    crate::report::hide_home(&crate::report::redact(&out), home)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(unix: i64, kind: Kind, words: &str) -> Event {
        Event { unix, kind, words: words.to_string() }
    }

    #[test]
    fn a_stream_keeps_the_last_most_events_and_lets_the_oldest_go() {
        let mut ring = Ring::new();
        for number in 0..MOST + 5 {
            ring.add(event(number as i64, Kind::Window, &format!("n{number}")));
        }
        let list = ring.list();
        assert_eq!(list.len(), MOST);
        assert_eq!(list.first().map(|first| first.words.as_str()), Some("n5"), "the five oldest went");
        assert_eq!(list.last().map(|last| last.words.as_str()), Some(format!("n{}", MOST + 4).as_str()), "the newest is last");
    }

    #[test]
    fn emptying_the_stream_lets_every_event_go_and_an_empty_stream_stays_empty() {
        let mut ring = Ring::new();
        ring.clear();
        assert!(ring.list().is_empty());
        ring.add(event(1, Kind::Link, "up"));
        ring.add(event(2, Kind::Link, "down"));
        ring.clear();
        assert!(ring.list().is_empty());
        ring.clear();
        assert!(ring.list().is_empty(), "an empty list stays as it is");
    }

    #[test]
    fn what_a_program_said_is_made_one_safe_line_before_it_is_kept() {
        assert_eq!(safe("one line").as_deref(), Some("one line"));
        assert_eq!(safe("first\nsecond").as_deref(), Some("first"), "only the first line is the event");
        assert_eq!(safe("a\u{1b}[31mred\u{7}\tb").as_deref(), Some("a [31mred b"), "a control character is a space and the rest is the program's own text");
        assert_eq!(safe("  spaced   out  ").as_deref(), Some("spaced out"));
        assert_eq!(safe(""), None);
        assert_eq!(safe("\n\n"), None);
        assert_eq!(safe(" \t "), None, "blanks are no event");
    }

    #[test]
    fn a_key_or_a_token_that_a_program_said_is_taken_out_before_the_event_is_kept() {
        let token = "abcdefghijklmnopqrstuvwxyz0123456789";
        let kept = safe(&format!("the program said Bearer {token} and went on")).expect("words");
        assert!(!kept.contains(token), "{kept}");
        assert!(kept.starts_with("the program said") && kept.ends_with("and went on"), "the rest of the line stays as it was: {kept}");
        let header = safe(&format!("the header said Authorization: Bearer {token}")).expect("words");
        assert!(!header.contains(token), "a header's value is taken out too: {header}");
    }

    #[test]
    fn long_words_are_cut_at_a_whole_letter_and_say_so() {
        let long = "\u{43f}".repeat(MOST_WORDS);
        let kept = safe(&long).expect("words");
        assert!(kept.ends_with('\u{2026}'), "a cut says it was cut: {kept}");
        assert!(kept.len() <= MOST_WORDS + '\u{2026}'.len_utf8(), "{} bytes", kept.len());
        assert!(std::str::from_utf8(kept.as_bytes()).is_ok());
        let fits = "x".repeat(MOST_WORDS);
        assert_eq!(safe(&fits).as_deref(), Some(fits.as_str()), "words that fit are kept whole");
    }

    #[test]
    fn the_kinds_have_four_different_words() {
        let words: std::collections::BTreeSet<&str> = [Kind::Window, Kind::Link, Kind::Agent, Kind::Call].into_iter().map(Kind::key).collect();
        assert_eq!(words.len(), 4);
    }

    #[cfg(feature = "offscreen")]
    #[test]
    fn a_word_names_its_kind_back_and_another_word_names_none() {
        for kind in [Kind::Window, Kind::Link, Kind::Agent, Kind::Call] {
            assert_eq!(Kind::of(kind.key()), Some(kind));
        }
        assert_eq!(Kind::of("Window"), None, "the words are written as the stream writes them");
        assert_eq!(Kind::of(""), None);
    }

    #[test]
    fn what_is_recorded_is_read_back_oldest_first_and_emptied_by_clear() {
        assert!(recent().is_empty(), "a test starts with its own empty stream");
        record_at(10, Kind::Link, "first");
        record_at(11, Kind::Agent, "second");
        record(Kind::Call, "   ");
        let all = recent();
        assert_eq!(all.iter().map(|event| event.words.as_str()).collect::<Vec<_>>(), ["first", "second"], "blanks are no event");
        assert_eq!(all[1].kind, Kind::Agent);
        clear();
        assert!(recent().is_empty());
    }

    #[test]
    fn the_text_for_an_issue_has_a_line_each_with_the_kind_the_home_folder_as_a_tilde_and_no_token() {
        let events = [
            event(1_700_000_000, Kind::Agent, "claude in pane 3 works in /Users/zed/project"),
            event(1_700_000_060, Kind::Window, "the header said Authorization: Bearer abcdefghijklmnopqrstuvwxyz0123456789"),
        ];
        let text = text(&events, "/Users/zed");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("agent") && lines[0].contains("claude in pane 3 works in ~/project"), "{}", lines[0]);
        assert!(lines[1].contains("window"), "{}", lines[1]);
        assert!(!text.contains("abcdefghijklmnopqrstuvwxyz0123456789"), "a token is taken out: {text}");
        assert!(!text.contains("/Users/zed"), "the home folder is written ~: {text}");
        assert!(lines[0].starts_with("20"), "a line starts with the day: {}", lines[0]);
    }

    #[test]
    fn the_clock_of_an_event_is_the_time_of_day_on_the_zone_given() {
        let utc = crate::zone::Zone::utc();
        assert_eq!(clock(&utc, 0), "00:00:00");
        assert_eq!(clock(&utc, 3_661), "01:01:01");
        assert_eq!(clock(&utc, 86_399), "23:59:59");
        assert_eq!(clock(&utc, 86_400), "00:00:00", "the next day starts again");
    }
}
