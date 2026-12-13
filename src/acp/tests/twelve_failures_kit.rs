//! The twelve ways an agent fails, held against what a Thread tells of each: the cells that the table of every agent is made of (`twelve_failures_seven.rs`).
//!
//! A person meets an agent's failure as one line of plain words, the one button that mends it, and what the program said behind `more`; and the Thread must not look alive when the turn is dead and
//! must keep what the person said. The twelve are: (1) not signed in at the start, (2) the sign-in runs out in the middle of a turn, (3) a quota or a plan's limit, (4) a rate limit with a wait,
//! (5) the model that was chosen is gone, (6) the network is down or the provider answers 5xx, (7) the context is too long, (8) a call of a tool fails and the agent goes on, (9) the agent's program
//! ends in the middle of a turn, (10) the agent says what is not JSON or breaks the protocol, (11) the agent speaks another version than the card knows, (12) the folder is gone or may not be read.
//!
//! A cell is run through the engine as a window hears it, by a stand-in that sends the frames: no agent runs. The words of a provider are the rows of `chat_states/error_shapes/` (the files that the
//! table of the Thread's words is pinned with); where an agent has said its own words on a wire that was recorded, its table says so. A cell is one of: a line that the Thread says, `n/a` with its reason,
//! or `pinned` where a test of another file holds it (and the cell checks that the test is still there). The table is printed, and every red cell fails the test together with the others.

use super::dialect_helpers::{ends_turn, say, thread_of};
use super::*;
use crate::chat::{Item, ToolState};
use crate::testkit::small::log_of;
use crate::thread_states::ended::{Why, ended_details_in, ended_from_log, start_buttons, stopped_line};
use crate::thread_states::errors_form::{Cause, cause_of, parts_of, status_in};
use crate::thread_states::{DeadEnd, DeadEndButton, Plain, clean_error_words, plain_error, program_version_line, says_too_old_program, words};
use crate::vendors::VendorId;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

/// What the person says, and the one time that an agent is sent it.
pub(super) const MESSAGE: &str = "fix the build";

/// What an agent says of its work before the provider fails the turn in the middle of it.
const MIDWAY: &str = "I will begin with the build.";

/// The files of what providers say, one for each provider, and of what the computer's network says (`chat_states/error_shapes/`).
const SHAPES: [(&str, &str); 11] = [
    ("anthropic", include_str!("../../chat_states/error_shapes/anthropic.tsv")),
    ("openai", include_str!("../../chat_states/error_shapes/openai.tsv")),
    ("google", include_str!("../../chat_states/error_shapes/google.tsv")),
    ("xai", include_str!("../../chat_states/error_shapes/xai.tsv")),
    ("zai", include_str!("../../chat_states/error_shapes/zai.tsv")),
    ("moonshot", include_str!("../../chat_states/error_shapes/moonshot.tsv")),
    ("openrouter", include_str!("../../chat_states/error_shapes/openrouter.tsv")),
    ("local_router", include_str!("../../chat_states/error_shapes/local_router.tsv")),
    ("codex", include_str!("../../chat_states/error_shapes/codex.tsv")),
    ("deepseek", include_str!("../../chat_states/error_shapes/deepseek.tsv")),
    ("socket", include_str!("../../chat_states/error_shapes/socket.tsv")),
];

/// The providers whose models an agent that takes the models of several of them may have.
pub(super) const ANY: &[&str] = &["anthropic", "openai", "google", "xai", "zai", "moonshot", "openrouter", "local_router"];

/// What the network says when it is down: the sentences of the computer's own sockets, and of a router that is on the same computer and is not answering.
pub(super) const NETWORK: &[&str] = &["socket", "local_router"];

/// The rows of `cause` in the files of `topics`: the file each is from, and what was said (`<NL>` is a line break).
fn said_as(cause: &str, topics: &[&str]) -> Vec<(&'static str, String)> {
    let mut rows = Vec::new();
    for (topic, text) in SHAPES {
        if !topics.contains(&topic) {
            continue;
        }
        for line in text.lines().map(|line| line.trim_end_matches('\r')).filter(|line| !line.starts_with('#')) {
            if let Some((name, said)) = line.split_once('\t')
                && name == cause
            {
                rows.push((topic, said.replace("<NL>", "\n")));
            }
        }
    }
    rows
}

// ---- where an agent puts the words of a failure

/// What a provider cell reads and where it puts it: the files of `topics` have the rows, and each of `wires` is a place where the agent puts the words of a turn that failed.
#[derive(Clone, Copy)]
pub(super) struct Put<'a> {
    topics: &'a [&'a str],
    wires: &'a [Wire],
}

/// A place on the wire where an agent puts what failed its turn.
#[derive(Clone, Copy)]
pub(super) struct Wire {
    pub name: &'static str,
    /// The `error` of the failed prompt, from the words of the provider.
    pub error: fn(&str) -> Value,
    /// What the agent says as its answer before it fails the turn, for an agent whose words of the failure are in its answer; none for one that says them in the error.
    pub answer: fn(&str) -> Option<String>,
}

/// An agent that says nothing before the error.
pub(super) fn no_answer(_said: &str) -> Option<String> {
    None
}

fn in_message(said: &str) -> Value {
    json!({"code": -32603, "message": said})
}

fn in_details(said: &str) -> Value {
    json!({"code": -32603, "message": "Internal error", "data": {"details": said}})
}

/// The words as the error's own message, which is where most agents put them.
pub(super) const IN_MESSAGE: Wire = Wire { name: "the message", error: in_message, answer: no_answer };
/// The words under the protocol's own `Internal error`, as `data.details`.
pub(super) const IN_DETAILS: Wire = Wire { name: "data.details", error: in_details, answer: no_answer };

// ---- the Thread, and the day

/// An agent as a window starts a Thread of it.
#[derive(Clone, Copy)]
pub(super) struct Agent {
    pub vendor: VendorId,
    /// Whether the window speaks omp's own protocol to it (omp over rpc), as it does by default.
    pub rpc: bool,
}

impl Agent {
    pub(super) const fn of(vendor: VendorId) -> Agent {
        Agent { vendor, rpc: false }
    }

    fn options(self) -> Options {
        Options { omp_rpc: self.rpc, ..thread_of(self.vendor) }
    }

    fn name(self) -> &'static str {
        self.vendor.spec().display_name
    }
}

fn on() -> bool {
    true
}

fn off() -> bool {
    false
}

/// A Thread of `vendor` as the window starts it, up, and told `MESSAGE`, with the switch that sends a failed turn again by itself as `resend` says: a failure that is wrongly read as one that may pass
/// shows as a second send. Every event that the window was told so far comes with it.
pub(super) fn at_work(agent: Agent, resend: bool) -> (Talk, Vec<chat::Event>) {
    at_work_with(agent, resend, false)
}

/// The same, with the watch on the agent's silence that a window keeps (`watches_waits`) when `watched` is true: it has to be on before the turn begins, for a turn counts its silence from its first moment.
fn at_work_with(agent: Agent, resend: bool, watched: bool) -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(agent.options());
    talk.engine.tries_again_by(if resend { on } else { off }, None);
    if watched {
        talk.engine.watches_waits();
    }
    talk.up();
    let mut told = talk.heard();
    say(&mut talk, MESSAGE);
    told.extend(talk.heard());
    (talk, told)
}

/// The provider fails what the agent sends it, again and again, as one that is down does: each request of the turn is failed with `error` (after `answer`, where the agent says its words in its answer), and
/// the clock goes on a second at a time until the agent sends the request again (every wait of the tries lies inside forty seconds) or the turn is over. What the window was told on the way.
pub(super) fn fails_each_time(talk: &mut Talk, answer: Option<&str>, error: &Value) -> Vec<chat::Event> {
    let mut told = Vec::new();
    for _ in 0..6 {
        if let Some(answer) = answer {
            talk.update(said(answer));
        }
        let id = last_prompt(talk);
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": error}));
        told.extend(talk.heard());
        if !dones(&told).is_empty() {
            break;
        }
        let sent = prompts_sent(talk).len();
        for _ in 0..40 {
            talk.later(Duration::from_secs(1));
            talk.ev(Ev::Tick);
            if prompts_sent(talk).len() > sent {
                break;
            }
        }
        told.extend(talk.heard());
    }
    told
}

/// One turn that ended as a failure, as the window was told of it.
pub(super) struct Failed {
    pub told: Vec<chat::Event>,
    /// The words that the turn ended with.
    pub said: String,
    pub plain: Plain,
    pub log: chat::ChatLog,
    /// How many times the message was sent, and how many tries were told.
    pub prompts: usize,
    pub tries: usize,
}

/// A turn of `vendor` that `drive` makes the agent fail, and what became of it: an error if it did not end once, and as a failure.
pub(super) fn fail_turn(agent: Agent, resend: bool, drive: impl FnOnce(&mut Talk) -> Vec<chat::Event>) -> Result<Failed, String> {
    let (mut talk, mut told) = at_work(agent, resend);
    told.extend(drive(&mut talk));
    let ends = dones(&told);
    let [(how, said)] = ends.as_slice() else {
        return Err(format!("the turn had {} ends, not one: {ends:?}", ends.len()));
    };
    if *how != chat::How::Failed {
        return Err(format!("the turn ended as {how:?}: {said:?}"));
    }
    let said = said.clone();
    let tries = told.iter().filter(|event| matches!(event, chat::Event::Retrying { left: Some(_), .. })).count();
    let log = log_of(told.clone());
    Ok(Failed { plain: plain_error(&said), said, log, prompts: prompts_sent(&talk).len(), tries, told })
}

impl Failed {
    /// What every failed turn owes the person, whatever the cause: a line of words and not of a code, a Thread that is not at work over a turn that is over, and the message still in it with a way
    /// to say it again.
    pub(super) fn owes(&self) -> Result<(), String> {
        let line = &self.plain.line;
        if line.trim().is_empty() {
            return Err(format!("the line is empty: {:?}", self.said));
        }
        if let Some(raw) = ["{", "}", "-32", "Internal error", "panicked", "Traceback", "RUST_BACKTRACE", "\n"].iter().find(|raw| line.contains(**raw)) {
            return Err(format!("the line holds {raw:?}: {line:?}"));
        }
        if self.log.working.is_some() || self.log.retrying.is_some() {
            return Err("the Thread looks at work over a turn that is over".to_string());
        }
        if !self.log.items.iter().any(|item| matches!(item, Item::User { text, .. } if text == MESSAGE)) {
            return Err("what the person said is not in the Thread".to_string());
        }
        match self.log.retry() {
            Some(retry) if retry.text == MESSAGE => Ok(()),
            other => Err(format!("the way to say it again is {other:?}")),
        }
    }
}

// ---- what the Thread tells of a cause

/// What a Thread must tell of a failed turn: the cause as the table of the Thread's words reads it, in the sentence and with the one button that the table has for it.
#[derive(Clone, Copy, Debug)]
pub(super) enum Tells {
    Cause(Cause),
    /// The limit of a plan, or of the credit behind the model.
    Plan,
    /// A limit of rate: it lifts by itself.
    Rate,
    /// A balance that is used up, for an agent whose card reads the status that its provider answered with: a limit of the plan where the provider's words say a 402, and the balance where they say none.
    ByItsStatus,
}

impl Tells {
    /// What is told of the failure that a provider said `words` of: the way that depends on the words is settled by them, and the others are what they are.
    fn of(self, words: &str) -> Tells {
        match self {
            Tells::ByItsStatus if status_in(words) == Some(402) => Tells::Plan,
            Tells::ByItsStatus => Tells::Cause(Cause::NoBalance),
            other => other,
        }
    }

    /// Whether a turn that fails so may be sent again by itself: only the service's own failures.
    fn may_retry(self) -> bool {
        matches!(self, Tells::Cause(Cause::Busy | Cause::Lost | Cause::TimedOut | Cause::NoAddress))
    }

    /// The words that the Thread tells and the button, when `plain` is what the Thread made of what the turn ended with.
    pub(super) fn check(self, ended_with: &str, plain: &Plain) -> Result<String, String> {
        let said = clean_error_words(ended_with);
        let parts = parts_of(said);
        let cause = cause_of(&parts);
        let want = match self {
            Tells::Cause(cause) => cause,
            Tells::Plan | Tells::Rate => Cause::Limit,
            Tells::ByItsStatus => unreachable!("`of` settles it by the words before a cell is checked"),
        };
        if cause != want {
            return Err(format!("read as {cause:?}, not {want:?}: {said:?}"));
        }
        let line_is_right = match self {
            Tells::Plan => plain.line.starts_with(words::PLAN_LIMIT),
            Tells::Rate => plain.line.starts_with(words::RATE_LIMIT),
            Tells::Cause(cause) => plain.line == cause.line(&parts),
            Tells::ByItsStatus => unreachable!("`of` settles it by the words before a cell is checked"),
        };
        if !line_is_right {
            return Err(format!("the line is {:?}: {said:?}", plain.line));
        }
        if plain.action != Some(want.action()) {
            return Err(format!("the button is {:?}, not {:?}: {said:?}", plain.action, want.action()));
        }
        let button = plain.action.as_ref().map_or_else(String::new, |action| action.label().to_string());
        Ok(format!("{} / {button}", plain.line))
    }
}

// ---- the table

/// The cells of one agent's table, in the order that they were made.
pub(super) struct Matrix {
    agent: &'static str,
    rows: Vec<(u8, &'static str, Result<String, String>)>,
}

/// The words of what a cell that panicked said.
fn panic_words(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|words| (*words).to_string()))
        .unwrap_or_else(|| "something that is no text".to_string())
}

/// The text of a test file (its path from `src/acp/`), for a cell that says another file holds it: None where the file is not there.
fn source_of(file: &str) -> Option<String> {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/acp").join(file)).ok()
}

impl Matrix {
    pub(super) fn new(agent: &'static str) -> Matrix {
        Matrix { agent, rows: Vec::new() }
    }

    /// A cell that is run: what it returns is what the Thread says, or why the cell is red. A cell that panics is red with the words of the panic, and the others are run all the same.
    pub(super) fn cell(&mut self, n: u8, failure: &'static str, run: impl FnOnce() -> Result<String, String>) {
        let result = match catch_unwind(AssertUnwindSafe(run)) {
            Ok(result) => result,
            Err(panic) => Err(format!("panicked: {}", panic_words(panic.as_ref()))),
        };
        self.rows.push((n, failure, result));
    }

    /// A failure that this agent cannot produce, and why.
    pub(super) fn not_applicable(&mut self, n: u8, failure: &'static str, why: &'static str) {
        self.rows.push((n, failure, Ok(format!("n/a: {why}"))));
    }

    /// A cell that a test of another file holds (`file` is its path from `src/acp/`), where the cell is red if that test is not there any more.
    pub(super) fn pinned(&mut self, n: u8, failure: &'static str, file: &'static str, test: &'static str) {
        let held = source_of(file).is_some_and(|text| text.contains(&format!("fn {test}(")));
        let result = if held { Ok(format!("pinned: {file}: {test}")) } else { Err(format!("{file} has no test {test}")) };
        self.rows.push((n, failure, result));
    }

    /// A cell for which a provider says the rows of `cause` of the files of `put.topics`, in each of `put.wires`, and the Thread must tell each as `tells`.
    pub(super) fn provider_says(&mut self, n: u8, failure: &'static str, agent: Agent, cause: &str, tells: Tells, put: Put<'_>) {
        let Put { topics, wires } = put;
        self.cell(n, failure, || {
            let rows = said_as(cause, topics);
            if rows.is_empty() {
                return Err(format!("no row of {cause} in {topics:?}"));
            }
            let mut told = String::new();
            for (topic, said) in &rows {
                let tells = tells.of(said);
                for wire in wires {
                    let (error, own) = ((wire.error)(said), (wire.answer)(said));
                    // An agent that says the words of the failure in its answer has said something before it fails; one that does not is also failed after it said something of its work, as a sign-in that
                    // runs out or a limit that is met in the middle of a turn does.
                    let midways: &[bool] = if own.is_some() { &[false] } else { &[false, true] };
                    for &midway in midways {
                        let answer = own.clone().or_else(|| midway.then(|| MIDWAY.to_string()));
                        let place = if midway { "in the middle of a turn" } else { "at the start of a turn" };
                        let here = format!("{topic}, in {}, {place}", wire.name);
                        let failed = fail_turn(agent, true, |talk| fails_each_time(talk, answer.as_deref(), &error)).map_err(|why| format!("{here}: {why}"))?;
                        failed.owes().map_err(|why| format!("{here}: {why}"))?;
                        if !tells.may_retry() && (failed.prompts != 1 || failed.tries != 0) {
                            return Err(format!("{here}: sent {} times and {} tries told, for the same answer again", failed.prompts, failed.tries));
                        }
                        told = tells.check(&failed.said, &failed.plain).map_err(|why| format!("{here}: {why}"))?;
                    }
                }
            }
            Ok(format!("{told}   ({} rows of {cause} in {} places)", rows.len(), wires.len()))
        });
    }

    /// The cells of the twelve that are what a provider says (2 to 7): the words of `providers` for what a model's provider says and `NETWORK` for what the network says, each put in every one of `wires`,
    /// where this agent puts the words of a turn that failed.
    pub(super) fn provider_cells(&mut self, agent: Agent, providers: &[&str], wires: &[Wire]) {
        self.provider_cells_told(agent, providers, wires, &[("the balance of the provider is used up", Tells::Cause(Cause::NoBalance), wires)]);
    }

    /// `provider_cells`, for an agent that tells the balance of a provider that is used up in more than one way, by the wire that carries it: each way is the cell's name, what the Thread must tell, and the wires
    /// that it holds for (an agent whose card reads the status that the provider answered with tells it as that card does, and the same words in a place with no status are read by the words).
    pub(super) fn provider_cells_told(&mut self, agent: Agent, providers: &[&str], wires: &[Wire], balance: &[(&'static str, Tells, &[Wire])]) {
        let (of_providers, of_network) = (Put { topics: providers, wires }, Put { topics: NETWORK, wires });
        self.provider_says(2, "the sign-in runs out in a turn", agent, "signed_out", Tells::Cause(Cause::SignedOut), of_providers);
        self.provider_says(3, "a quota or a plan's limit", agent, "plan_limit", Tells::Plan, of_providers);
        for &(failure, tells, held_in) in balance {
            self.provider_says(3, failure, agent, "no_balance", tells, Put { topics: providers, wires: held_in });
        }
        self.provider_says(4, "a rate limit, when the agent gives up", agent, "rate_limit", Tells::Rate, of_providers);
        self.provider_says(5, "the model that was chosen is gone", agent, "no_model", Tells::Cause(Cause::NoModel), of_providers);
        self.provider_says(6, "the provider answers 5xx", agent, "busy", Tells::Cause(Cause::Busy), of_providers);
        self.provider_says(6, "the network is down", agent, "lost", Tells::Cause(Cause::Lost), of_network);
        self.provider_says(6, "the provider does not answer in time", agent, "timed_out", Tells::Cause(Cause::TimedOut), of_network);
        self.provider_says(6, "the name of the provider has no address", agent, "no_address", Tells::Cause(Cause::NoAddress), of_network);
        self.provider_says(7, "the context is too long", agent, "too_long", Tells::Cause(Cause::TooLong), of_providers);
        self.pinned(
            7,
            "what was typed behind a failed turn waits for the person",
            "tests/failed_turn_queue.rs",
            "a_turn_that_fails_leaves_the_messages_that_waited_waiting_and_the_thread_says_so_once",
        );
    }

    /// The cells of the twelve that no agent's own words change: its program ends in the middle of a turn (with 1, and with the 130 and 137 of a program that was interrupted or killed), what is no
    /// protocol, another version of the protocol, and the folder that is gone. The call that fails (8) is the caller's, for an agent that says its calls in frames of its own.
    pub(super) fn engine_cells(&mut self, agent: Agent) {
        self.cell(9, "the program ends in a turn (1, 130, 137)", || {
            let mut told = Vec::new();
            for code in [1, 130, 137] {
                told.push(dies_at_work(agent, code)?);
            }
            Ok(told.join("; "))
        });
        self.cell(10, "what is no protocol", || breaks_the_protocol(agent));
        self.pinned(10, "the recorded wires of the agents, made bad by machine", "tests/chaos/mod.rs", "damaged_wires_keep_every_hold");
        self.cell(11, "another version of the protocol", || speaks_another_version(agent));
        self.pinned(
            11,
            "a program above the versions its card was tried on says one quiet line on its own page",
            "../settings_ui/window_tests/agent_list_newer_word.rs",
            "a_ready_agent_above_the_range_of_its_card_has_one_quiet_line_on_its_page_and_its_line_of_the_list_says_how_it_stands",
        );
        self.cell(12, "the folder of the Thread is gone", || the_folder_is_gone(agent));
        self.pinned(
            12,
            "a turn that fails because the folder is gone",
            "tests/folder_removed.rs",
            "a_turn_that_fails_because_the_folder_was_removed_under_it_says_the_folder_and_not_the_shell_of_the_agent",
        );
        // The folder that is there and that the program may not read is the other half of the twelfth: it is told at the start, and after the words of an agent that ended with its refusal.
        self.pinned(
            12,
            "a folder that may not be read, told at the start",
            "tests/closed_folder.rs",
            "a_folder_that_may_not_be_read_is_said_before_the_agent_is_asked_for_a_session_and_the_start_goes_on",
        );
        self.pinned(
            12,
            "the agent ends with the refusal of that folder",
            "tests/closed_folder.rs",
            "a_turn_that_fails_with_the_refusal_of_the_folder_is_told_the_sentence_once",
        );
    }

    /// Prints the table, and fails with every red cell in it.
    pub(super) fn finish(self) {
        let mut table = format!("\n{}: the twelve failures\n", self.agent);
        let mut red = Vec::new();
        for (n, failure, result) in &self.rows {
            match result {
                Ok(says) => table.push_str(&format!("{n:>2}  {failure:<46} {says}\n")),
                Err(why) => {
                    table.push_str(&format!("{n:>2}  {failure:<46} RED: {why}\n"));
                    red.push(*n);
                }
            }
        }
        println!("{table}");
        assert!(red.is_empty(), "{table}\nred cells: {red:?}");
    }
}

// ---- the cells that are the same for every agent

/// The program of the agent ends with `code` in the middle of a turn: the Thread is told it is gone, the turn that was cut has its one end, nothing looks alive, and the band says whose it is and the code.
pub(super) fn dies_at_work(agent: Agent, code: i32) -> Result<String, String> {
    let (mut talk, mut told) = at_work(agent, true);
    talk.update(said("I will begin with the build."));
    told.extend(talk.heard());
    talk.ev(Ev::Gone(Some(code)));
    told.extend(talk.heard());
    if talk.exit.is_none() {
        return Err("the run does not end with the agent".to_string());
    }
    let log = log_of(told);
    if !log.over || log.working.is_some() {
        return Err(format!("the Thread is told that the agent is gone: {}, and it is at work: {}", log.over, log.working.is_some()));
    }
    let ends = log.items.iter().filter(|item| matches!(item, Item::Footer { .. })).count();
    if ends != 1 {
        return Err(format!("the turn that was cut has {ends} ends"));
    }
    if !log.items.iter().any(|item| matches!(item, Item::User { text, .. } if text == MESSAGE)) {
        return Err("what the person said is not in the Thread".to_string());
    }
    let ended = ended_from_log(&log, None);
    if ended.code != Some(code) || ended.why != Why::Stopped {
        return Err(format!("the band reads the end as {ended:?}"));
    }
    let line = stopped_line(agent.name(), &ended, &ended_details_in(&log));
    if !line.contains(&code.to_string()) || !line.contains(agent.name()) {
        return Err(format!("the band does not say whose it is and the code: {line:?}"));
    }
    Ok(format!("{code}: {line}"))
}

/// An agent that says what is not the protocol: a line that is no JSON, a request of a method that nobody has, an answer to nothing and an update with nothing in it. The request is refused by its id, nothing
/// of it ends the turn or is shown, the turn that is at work goes on to its end; and an agent that says nothing else does not look alive for ever.
pub(super) fn breaks_the_protocol(agent: Agent) -> Result<String, String> {
    let (mut talk, mut told) = at_work(agent, false);
    talk.ev(Ev::Noise("{\"jsonrpc\": \"2.0\", \"method\": ".to_string()));
    talk.hears(json!({"jsonrpc": "2.0", "id": 901, "method": "x/never_a_method", "params": {}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 9999, "result": {}}));
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1"}}));
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": {"sessionUpdate": 7}}}));
    told.extend(talk.heard());
    if !talk.sent.iter().any(|sent| sent["id"] == 901 && sent["error"]["code"] == -32601) {
        return Err(format!("the request of a method that nobody has is not refused by its id: {:?}", talk.sent));
    }
    if !dones(&told).is_empty() || talk.exit.is_some() {
        return Err(format!("what is no protocol ended the turn or the run: {told:?}"));
    }
    if told.iter().any(|event| matches!(event, chat::Event::Said { .. } | chat::Event::Thought { .. } | chat::Event::ToolBegan { .. })) {
        return Err(format!("what is no protocol is shown as the agent's: {told:?}"));
    }
    talk.update(said("Still here."));
    ends_turn(&mut talk, "end_turn");
    told.extend(talk.heard());
    if dones(&told).iter().map(|(how, _)| *how).collect::<Vec<_>>() != [chat::How::Fine] {
        return Err(format!("the turn that went on did not end well: {:?}", dones(&told)));
    }
    // An agent that says nothing but lines that make no sense is not at work for ever: the window is told, once, after the two minutes.
    let (mut talk, _) = at_work_with(agent, false, true);
    for second in 0..140 {
        talk.ev(Ev::Noise(format!("{{\"jsonrpc\": \"2.0\", \"method\": {second}")));
        talk.later(Duration::from_secs(1));
        talk.ev(Ev::Tick);
    }
    let silences = talk.heard().iter().filter(|event| matches!(event, chat::Event::Silent { secs: Some(_) })).count();
    if silences != 1 {
        return Err(format!("an agent that says only garbage was told as silent {silences} times"));
    }
    Ok("the request is refused, the garbage is shown to nobody, and a silence is told once".to_string())
}

/// A call of a tool fails and the agent goes on: the call's row is told as failed with the tool's own words, the turn ends well, and no failure is told of the turn.
pub(super) fn a_tool_fails_and_the_agent_goes_on(agent: Agent) -> Result<String, String> {
    a_call_fails_and_the_agent_goes_on(agent, |talk| {
        talk.update(call("t1", "Run the tests", "execute", "in_progress"));
        talk.update(json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed",
            "content": [{"type": "content", "content": {"type": "text", "text": "error: could not compile `app`"}}],
        }));
    })
}

/// The same, for the frames of the agent's own that `calls` say: one call that fails with the words `error: could not compile` in them.
pub(super) fn a_call_fails_and_the_agent_goes_on(agent: Agent, calls: impl FnOnce(&mut Talk)) -> Result<String, String> {
    let (mut talk, mut told) = at_work(agent, true);
    calls(&mut talk);
    talk.update(said("That did not build, so I fixed the import."));
    ends_turn(&mut talk, "end_turn");
    told.extend(talk.heard());
    let log = log_of(told);
    let Some(tool) = log.items.iter().find_map(|item| if let Item::Tool(tool) = item { Some(tool) } else { None }) else {
        return Err("no row for the call".to_string());
    };
    if tool.state != ToolState::Failed {
        return Err(format!("the call is told as {:?}", tool.state));
    }
    if !format!("{:?}", tool.details).contains("could not compile") {
        return Err(format!("the row of the failed call does not hold the tool's own words: {:?}", tool.details));
    }
    if log.failed_last() || log.working.is_some() {
        return Err("a call that failed made the turn a failure, or left it at work".to_string());
    }
    Ok("the call's row says it failed, with its words; the turn ends well".to_string())
}

/// The agent answers `initialize` with another version of the protocol than Cursio's, and with none: the Thread says in plain words, with the agent's name, whether it is too old or newer than this Cursio
/// knows (the two are told apart, and a program that said no version is told as the older), the Thread is over, and the page of the agents, where the floor and the way to update are, is offered.
pub(super) fn speaks_another_version(agent: Agent) -> Result<String, String> {
    let name = agent.name();
    let mut lines = Vec::new();
    for theirs in [Some(2_u64), Some(0), None] {
        let mut talk = Talk::new(agent.options());
        talk.ev(Ev::Start);
        let mut result = json!({"agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": []});
        if let Some(theirs) = theirs {
            result["protocolVersion"] = json!(theirs);
        }
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": result}));
        let told = talk.heard();
        let said_words = told.iter().find_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None });
        let Some(said_words) = said_words else {
            return Err(format!("version {theirs:?}: no note says what happened: {told:?}"));
        };
        if !says_too_old_program(&said_words) {
            return Err(format!("version {theirs:?}: the words are not read as a program of another version: {said_words:?}"));
        }
        let line = program_version_line(name, &said_words).unwrap_or_default();
        if line.trim().is_empty() || !line.contains(name) {
            return Err(format!("version {theirs:?}: the line does not say whose it is: {line:?}"));
        }
        if !told.iter().any(|event| matches!(event, chat::Event::Over)) {
            return Err(format!("version {theirs:?}: the Thread is not told that it is over"));
        }
        let ways = start_buttons(DeadEnd::DidNotOpen, name, &said_words, true, false, false, true);
        if !ways.contains(&DeadEndButton::OpenAgents) {
            return Err(format!("version {theirs:?}: the page of the agents is not offered: {ways:?}"));
        }
        lines.push(line);
    }
    if lines[0] == lines[1] {
        return Err(format!("a program that is newer is told as one that is older: {:?}", lines[0]));
    }
    if lines[1] != lines[2] {
        return Err(format!("a program that said no version is not told as the older: {:?} and {:?}", lines[2], lines[1]));
    }
    Ok(format!("{} / {}", lines[0], words::OPEN_AGENTS))
}

/// The folder of the Thread is gone, and an agent that works in it fails: a message is not sent to an agent that has nowhere to work, it is given back to the field, and the Thread says what happened
/// and what to do; the failure that the agent says of the shell that could not start is the folder's.
pub(super) fn the_folder_is_gone(agent: Agent) -> Result<String, String> {
    let dir = crate::testkit::scratch::fresh("failure-table-folder");
    let mut talk = Talk::new(Options { cwd: dir.clone(), ..agent.options() });
    talk.up();
    talk.heard();
    std::fs::remove_dir_all(&dir).map_err(|error| format!("the stand-in folder: {error}"))?;
    say(&mut talk, MESSAGE);
    let told = talk.heard();
    if !prompts_sent(&talk).is_empty() {
        return Err("a message was sent to an agent that has no folder to work in".to_string());
    }
    let notes: Vec<String> = told.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None }).collect();
    let [note] = notes.as_slice() else {
        return Err(format!("{} red notes, not one: {notes:?}", notes.len()));
    };
    let named = dir.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    if named.is_empty() || !note.contains(&named) {
        return Err(format!("the note does not name the folder that is gone ({named:?}): {note:?}"));
    }
    if !told.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts == &[MESSAGE.to_string()])) {
        return Err(format!("what the person typed is not given back to the field: {told:?}"));
    }
    Ok(note.lines().next().unwrap_or_default().to_string())
}
