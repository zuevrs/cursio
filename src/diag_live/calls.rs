//! The console of the Diagnostics page (b1708; Rex's Open Diagnostics has a console for its API): a person types one request to the session server as the server reads it, in JSON, sends it and
//! reads what came back, with how long it took. It is a way to look, never to change: only the requests that ask a question are sent (`allowed`: a list of the panes, the explanation of the
//! agent states, the runs of the automations, the plugins and their tools), and every other request, a kind that says something to a pane, ends one, starts one or changes a plugin or a
//! schedule, is refused with its name before anything is sent. A request that the server could not read is refused here too, with the reader's own words about where. What came back is made
//! safe before it is shown: a key or a token that a program said is taken out, and a reply that is too long is cut.
//!
//! The calls that were made stay in a short list (`Book`), newest first, each with its state: waiting, answered or failed.

use crate::wire::{Reply, Request};
use std::collections::VecDeque;
use std::time::Duration;

/// The most bytes of a request that is read; a longer text is not one that a person wants to send.
pub const MOST_REQUEST: usize = 2_000;

/// How many calls the list keeps: the oldest goes when one more is made.
pub const MOST_CALLS: usize = 20;

/// The most bytes of a reply that are kept to be shown.
pub const MOST_REPLY: usize = 20_000;

/// Why a text was not sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing was typed.
    Empty,
    /// More than `MOST_REQUEST` bytes.
    TooLong,
    /// The server does not read it as a request: where, in the reader's own words.
    NotARequest(String),
    /// A request that is read, and is not one that the console sends: the name of its kind.
    NotAllowed(String),
}

/// A template of the console: the word on its button and the request it puts in the line.
pub struct Template {
    pub label: &'static str,
    pub probe: &'static str,
    request: fn() -> Request,
}

impl Template {
    /// The request as JSON, as the server reads it: what the button puts in the line.
    pub fn text(&self) -> String {
        serde_json::to_string(&(self.request)()).unwrap_or_default()
    }
}

/// The requests that a button puts in the line, every one of them allowed. (A `static`, so that a control may name the one it belongs to.)
pub static TEMPLATES: [Template; 5] = [
    Template { label: tr_const!("Panes"), probe: "diagnostics-console-template-list", request: || Request::List },
    Template { label: tr_const!("Explain"), probe: "diagnostics-console-template-explain", request: || Request::Explain { pane: None, waiting_from: None, waiting_on: Vec::new() } },
    Template { label: tr_const!("Runs"), probe: "diagnostics-console-template-runs", request: || Request::Runs { news: false } },
    Template { label: tr_const!("Plugins"), probe: "diagnostics-console-template-plugins", request: || Request::PluginList },
    Template { label: tr_const!("Tools"), probe: "diagnostics-console-template-tools", request: || Request::PluginListTools },
];

/// The name of a request's kind, as the wire writes it: `List`, `Runs`.
pub fn name_of(request: &Request) -> String {
    match serde_json::to_value(request) {
        Ok(serde_json::Value::String(name)) => name,
        Ok(serde_json::Value::Object(map)) => map.keys().next().cloned().unwrap_or_default(),
        _ => String::new(),
    }
}

/// Whether the console sends this kind of request. Anything that is not named here is refused, so that a kind that a later build adds is not sent until it is put here on purpose. Both forms of
/// `Runs` only read: it is `ReadRuns` that marks a run as read, and that one is refused. An `Explain` reads only while it does not say which pane waits (`waiting_from`): with that it is what
/// `cursio wait` says, and the server notes the wait and tells the agent of that pane that the pane it waited for is over.
pub fn allowed(request: &Request) -> bool {
    match request {
        Request::List | Request::PluginList | Request::PluginListTools | Request::Runs { .. } => true,
        Request::Explain { waiting_from, .. } => waiting_from.is_none(),
        _ => false,
    }
}

/// The first sentence of what the reader said, without the list of every word it could have read instead.
fn where_it_failed(said: &str) -> String {
    let cut = said.split(", expected").next().unwrap_or(said);
    let cut = cut.split(" expected one of").next().unwrap_or(cut);
    crate::window_log::tidy(cut, 120)
}

/// A typed text as a request, or why it is not one to send. A bare kind (`List`) is read as the word it is, and a text that is JSON is read as the server reads it.
pub fn read(text: &str) -> Result<Request, Refusal> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Refusal::Empty);
    }
    if text.len() > MOST_REQUEST {
        return Err(Refusal::TooLong);
    }
    let bare = text.chars().all(|ch| ch.is_ascii_alphanumeric());
    let json = if bare { format!("\"{text}\"") } else { text.to_string() };
    let request: Request = serde_json::from_str(&json).map_err(|error| Refusal::NotARequest(where_it_failed(&error.to_string())))?;
    if allowed(&request) { Ok(request) } else { Err(Refusal::NotAllowed(name_of(&request))) }
}

/// What the server answered, as the console shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// False for the server's own `Error`.
    pub ok: bool,
    /// The words of an error, or none.
    pub why: String,
    /// The reply as lines of JSON, safe to show.
    pub text: String,
}

/// A reply as the console keeps it: JSON in lines, a key or a token taken out, cut at `MOST_REPLY`.
pub fn answer_of(reply: &Reply) -> Answer {
    let (ok, why) = match reply {
        Reply::Error { message, .. } => (false, crate::window_log::tidy(message, 200)),
        _ => (true, String::new()),
    };
    let text = serde_json::to_string_pretty(reply).unwrap_or_else(|_| "?".to_string());
    let text = crate::report::redact(&text);
    let kept = crate::graphemes::head_bytes(&text, MOST_REPLY);
    let text = if kept.len() < text.len() { format!("{kept}\n\u{2026}") } else { text };
    Answer { ok, why, text }
}

/// Puts the request to the session server of this computer and waits for its answer: a call that may take as long as the server's own limits (fifteen seconds), so it is made on a thread of its own and
/// never while the page is drawn. It never starts a server. The error is what a person is told when the server cannot be reached.
pub fn send(request: &Request) -> Result<Answer, String> {
    let mut line = crate::server::Line::open(false).map_err(|error| crate::control::server_words(&error))?;
    let reply = line.call(request).map_err(|error| crate::control::server_words(&error))?;
    Ok(answer_of(&reply))
}

/// Where a call stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Sent, and no answer yet.
    Pending,
    /// The server answered, after this long.
    Answered { took: Duration },
    /// The server answered with an error, or could not be reached: why.
    Failed { why: String },
}

/// How long a call took, as the page says it: whole milliseconds.
pub fn took_words(took: Duration) -> String {
    crate::elapsed::millis(took.as_millis().min(i64::MAX as u128) as i64)
}

/// The line that the event stream is given when a request is sent. A line a source writes ends with its line break, as the lines of the window's log do.
pub fn sent_line(name: &str) -> String {
    format!("{name} sent to the session server\n")
}

/// The line that the event stream is given when a call is over: it was answered, or it was not.
pub fn over_line(name: &str, state: &State) -> String {
    match state {
        State::Pending => format!("{name} is waiting for the server\n"),
        State::Answered { took } => format!("{name} answered in {}\n", took_words(*took)),
        State::Failed { why } => format!("{name} failed: {why}\n"),
    }
}

/// One call that was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub id: u64,
    /// When it was sent, in whole seconds since 1970.
    pub unix: i64,
    /// The kind of the request: `List`.
    pub name: String,
    /// The request that was sent, as the wire writes it: one line.
    pub sent: String,
    pub state: State,
    /// The reply, made safe (`answer_of`); none while it is out, and for a call that could not be made.
    pub reply: String,
}

/// The calls that were made, newest first.
pub struct Book {
    next: u64,
    records: VecDeque<Record>,
}

impl Default for Book {
    fn default() -> Book {
        Book::new()
    }
}

impl Book {
    pub const fn new() -> Book {
        Book { next: 1, records: VecDeque::new() }
    }

    /// A call is made: it is the newest, waiting. Where the list is full the oldest goes. Its number tells it from the others.
    pub fn start(&mut self, unix: i64, name: String, sent: &str) -> u64 {
        let id = self.next;
        self.next += 1;
        if self.records.len() >= MOST_CALLS {
            self.records.pop_back();
        }
        let sent = crate::window_log::tidy(sent, MOST_REQUEST);
        self.records.push_front(Record { id, unix, name, sent, state: State::Pending, reply: String::new() });
        id
    }

    /// The call `id` has its answer. A call that is gone from the list (it was the oldest and more came) or that has its answer already is left as it is.
    pub fn finish(&mut self, id: u64, state: State, reply: String) {
        if let Some(record) = self.records.iter_mut().find(|record| record.id == id && record.state == State::Pending) {
            record.state = state;
            record.reply = reply;
        }
    }

    /// Lets every call go that is over; a call that waits stays, for its answer has a place to go to.
    pub fn clear(&mut self) {
        self.records.retain(|record| record.state == State::Pending);
    }

    /// The calls, the newest first.
    pub fn list(&self) -> Vec<Record> {
        self.records.iter().cloned().collect()
    }

    pub fn get(&self, id: u64) -> Option<&Record> {
        self.records.iter().find(|record| record.id == id)
    }

    /// Whether a call waits for its answer.
    pub fn pending(&self) -> bool {
        self.records.iter().any(|record| record.state == State::Pending)
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_kind_and_a_json_text_are_read_as_the_server_reads_them() {
        assert_eq!(read("List"), Ok(Request::List));
        assert_eq!(read("  \"List\"  "), Ok(Request::List));
        assert_eq!(read("PluginListTools"), Ok(Request::PluginListTools));
        assert_eq!(read("{\"Runs\":{\"news\":false}}"), Ok(Request::Runs { news: false }));
        assert_eq!(read("{\"Explain\":{}}"), Ok(Request::Explain { pane: None, waiting_from: None, waiting_on: Vec::new() }));
        assert_eq!(read("{\"Explain\":{\"pane\":3}}"), Ok(Request::Explain { pane: Some(3), waiting_from: None, waiting_on: Vec::new() }));
    }

    #[test]
    fn nothing_typed_a_text_that_is_too_long_and_a_text_that_is_no_request_are_refused_with_a_reason() {
        assert_eq!(read(""), Err(Refusal::Empty));
        assert_eq!(read("   \n"), Err(Refusal::Empty));
        assert_eq!(read(&"x".repeat(MOST_REQUEST + 1)), Err(Refusal::TooLong));
        for text in ["{", "[1,2]", "42", "{\"Nonsense\":{}}", "Lisst", "List List", "\"List\" trailing"] {
            assert!(matches!(read(text), Err(Refusal::NotARequest(_))), "{text:?} is no request: {:?}", read(text));
        }
    }

    #[test]
    fn what_the_reader_said_is_one_short_line_without_the_list_of_every_kind() {
        let Err(Refusal::NotARequest(said)) = read("Lisst") else { panic!("not refused") };
        assert!(said.contains("Lisst"), "{said}");
        assert!(!said.contains("Shutdown"), "the list of the kinds that could have been read is not said: {said}");
        assert!(!said.contains('\n') && said.len() <= 125, "{said}");
    }

    #[test]
    fn the_event_lines_of_a_call_name_it_and_say_how_it_ended() {
        let took = Duration::from_millis(12);
        let sent = sent_line("List");
        let answered = over_line("List", &State::Answered { took });
        let failed = over_line("Runs", &State::Failed { why: "no session server is running".to_string() });
        let waiting = over_line("Runs", &State::Pending);
        for line in [&sent, &answered, &failed, &waiting] {
            assert!(line.ends_with('\n') && line.matches('\n').count() == 1, "a line of the stream ends with its line break: {line:?}");
        }
        assert!(sent.starts_with("List") && answered.starts_with("List") && failed.starts_with("Runs") && waiting.starts_with("Runs"));
        assert!(answered.contains(&took_words(took)), "{answered:?}");
        assert!(failed.contains("no session server is running"), "{failed:?}");
        let all: std::collections::BTreeSet<&String> = [&sent, &answered, &failed, &waiting].into_iter().collect();
        assert_eq!(all.len(), 4, "each of the four says a thing of its own");
    }

    #[test]
    fn a_request_that_changes_anything_is_refused_with_its_name_and_never_sent() {
        for (text, name) in [
            ("Shutdown", "Shutdown"),
            ("{\"Close\":{\"pane\":1}}", "Close"),
            ("{\"CloseSubtree\":{\"pane\":1}}", "CloseSubtree"),
            ("{\"Restart\":{\"pane\":1}}", "Restart"),
            ("{\"RunSchedule\":{\"name\":\"nightly\"}}", "RunSchedule"),
            ("{\"ReadRuns\":{\"ids\":[1]}}", "ReadRuns"),
            ("{\"Adopt\":{\"pane\":1,\"parent\":2}}", "Adopt"),
            ("{\"Manager\":{\"pane\":1,\"on\":true}}", "Manager"),
            ("{\"Palette\":{\"colors\":[]}}", "Palette"),
            ("{\"PluginSetEnabled\":{\"id\":\"x\",\"enabled\":true}}", "PluginSetEnabled"),
            ("PluginOutdated", "PluginOutdated"),
        ] {
            assert_eq!(read(text), Err(Refusal::NotAllowed(name.to_string())), "{text}");
        }
    }

    /// A plain `Explain` reads and is sent. One that says which pane waits (`waiting_from`) is what `cursio wait` tells the server, and the server answers it by noting the wait and by telling
    /// that pane's agent that the pane it waited for is over: it changes what the server holds and what an agent is told, which the console never does.
    #[test]
    fn an_explain_that_says_which_pane_waits_changes_the_server_and_is_refused_and_a_plain_one_is_sent() {
        for text in [
            "{\"Explain\":{\"pane\":3,\"waiting_from\":1}}",
            "{\"Explain\":{\"pane\":3,\"waiting_from\":1,\"waiting_on\":[3]}}",
            "{\"Explain\":{\"waiting_from\":1,\"waiting_on\":[3,4]}}",
        ] {
            assert_eq!(read(text), Err(Refusal::NotAllowed("Explain".to_string())), "{text}");
        }
        for text in ["{\"Explain\":{}}", "{\"Explain\":{\"pane\":3}}", "{\"Explain\":{\"pane\":3,\"waiting_on\":[3]}}"] {
            assert!(read(text).is_ok(), "{text}: {:?}", read(text));
        }
    }

    #[test]
    fn the_name_of_a_kind_is_the_word_the_wire_writes() {
        assert_eq!(name_of(&Request::List), "List");
        assert_eq!(name_of(&Request::Runs { news: true }), "Runs");
        assert_eq!(name_of(&Request::Close { pane: 3 }), "Close");
    }

    #[test]
    fn every_template_is_a_request_the_console_sends() {
        for template in &TEMPLATES {
            let text = template.text();
            assert!(read(&text).is_ok(), "{}: {:?}", template.probe, read(&text));
        }
        let probes: std::collections::BTreeSet<&str> = TEMPLATES.iter().map(|template| template.probe).collect();
        assert_eq!(probes.len(), TEMPLATES.len(), "a probe is one control");
    }

    #[test]
    fn an_answer_is_json_in_lines_with_a_token_taken_out_and_an_error_says_why() {
        let said = answer_of(&Reply::Text { pane: 1, text: "line one\nAuthorization: Bearer abcdefghijklmnop0123456789".to_string() });
        assert!(said.ok && said.why.is_empty());
        assert!(said.text.contains('\n'), "pretty JSON has lines: {}", said.text);
        assert!(!said.text.contains("abcdefghijklmnop0123456789"), "{}", said.text);
        let bad = answer_of(&Reply::Error { message: "no pane 9\nsecond line".to_string(), pane: None });
        assert!(!bad.ok);
        assert_eq!(bad.why, "no pane 9");
    }

    #[test]
    fn a_reply_that_is_too_long_is_cut_at_a_whole_letter_and_says_so() {
        let long = answer_of(&Reply::Text { pane: 1, text: "\u{43f}".repeat(MOST_REPLY) });
        assert!(long.text.len() <= MOST_REPLY + 4, "{} bytes", long.text.len());
        assert!(long.text.ends_with('\u{2026}'), "a cut says so");
    }

    #[test]
    fn the_book_keeps_the_newest_first_and_lets_the_oldest_go_when_it_is_full() {
        let mut book = Book::new();
        let first = book.start(1, "List".to_string(), "\"List\"");
        for number in 0..MOST_CALLS {
            book.start(2 + number as i64, "List".to_string(), "\"List\"");
        }
        assert_eq!(book.len(), MOST_CALLS);
        assert!(book.get(first).is_none(), "the oldest went");
        assert_eq!(book.list()[0].unix, 1 + MOST_CALLS as i64, "the newest is first");
    }

    #[test]
    fn a_call_is_waiting_until_it_has_its_answer_once() {
        let mut book = Book::new();
        let id = book.start(5, "Runs".to_string(), "{\"Runs\":{\"news\":false}}");
        assert!(book.pending());
        assert_eq!(book.get(id).map(|record| &record.state), Some(&State::Pending));
        book.finish(id, State::Answered { took: Duration::from_millis(12) }, "{}".to_string());
        assert!(!book.pending());
        let record = book.get(id).expect("a record");
        assert_eq!(record.state, State::Answered { took: Duration::from_millis(12) });
        assert_eq!(record.reply, "{}");
        book.finish(id, State::Failed { why: "late".to_string() }, "other".to_string());
        assert_eq!(book.get(id).map(|record| record.reply.as_str()), Some("{}"), "a second answer is no answer");
    }

    #[test]
    fn an_answer_for_a_call_that_is_gone_changes_nothing_and_clear_keeps_the_calls_that_wait() {
        let mut book = Book::new();
        let over = book.start(1, "List".to_string(), "List");
        book.finish(over, State::Failed { why: "no server".to_string() }, String::new());
        let waits = book.start(2, "List".to_string(), "List");
        book.finish(777, State::Answered { took: Duration::ZERO }, "x".to_string());
        assert_eq!(book.len(), 2);
        book.clear();
        assert_eq!(book.len(), 1, "a call that is over goes");
        assert!(book.get(waits).is_some() && book.pending());
        assert!(book.get(over).is_none());
    }

    #[test]
    fn what_was_sent_is_kept_as_one_line_and_a_request_of_the_greatest_length_is_kept_whole() {
        let mut book = Book::new();
        let id = book.start(1, "Runs".to_string(), "{\n  \"Runs\": {\n    \"news\": false\n  }\n}");
        assert_eq!(book.get(id).map(|record| record.sent.as_str()), Some("{"), "only the first line is the line of the list");
        let whole = format!("\"{}\"", "x".repeat(MOST_REQUEST - 2));
        let id = book.start(2, "Runs".to_string(), &whole);
        assert_eq!(book.get(id).map(|record| record.sent.as_str()), Some(whole.as_str()));
    }
}
