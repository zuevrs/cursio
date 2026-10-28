//! The questions that Cursio's own tool `ask_user_question` (`mcp::ask`) puts to the person (build88 h4).
//!
//! A call comes in at the Thread's door (`mcp_http`) on a thread of its own, and cannot touch the engine, which is a state machine that one
//! thread drives. So the call hands its questions to the engine as an event (`Ev::ToolAsk`), by the channel that the agent's own lines come by, and
//! waits for the answer on a channel of its own. The engine shows the card that the questions of other agents are (`question_pending`), under an id
//! that no agent made up (`cursio-ask-N`). When the person answers, what would have been sent to the agent under that id is the call's answer
//! instead (`route_tool_replies`): it is never a line of the agent's. A card that is taken away (the turn is stopped, or the call is taken back)
//! answers the call with the words of why there is no answer, and an answer is never made up for one.

use super::*;
use crate::mcp::ask::{self, Answer, Question, Said};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

/// What the id of a question of the tool starts with: no agent's request has it, and the replies that go under it are the tool's own.
const ID_PREFIX: &str = "cursio-ask-";

/// How often a call that waits for the person looks whether it was taken back.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// What the call is told when there is no answer, in the words that its agent can read.
const CANCELLED: &str = "cancelled (the turn was stopped before the person answered)";
const NOBODY: &str = "nobody is here to answer: this Thread runs with no person at it";
const OVER: &str = "this Thread has ended, so nobody is left to answer";
const TOO_MANY: &str = "too many questions are waiting for the person already";
const NOT_WHOLE: &str = "the answers did not come whole";

/// A question that the tool puts, on its way to the engine: what it asks, and the way back to the call that waits for its answer.
#[derive(Debug)]
pub struct ToolAsk {
    pub(super) id: u64,
    pub(super) questions: Vec<Question>,
    pub(super) reply: Sender<Result<Said, String>>,
}

/// What the engine keeps of a question that waits: the questions as they were put, to give the person's answer to the call in their words.
pub(super) struct Waiting {
    questions: Vec<Question>,
    reply: Sender<Result<Said, String>>,
}

/// The asker that the Thread's door is given (`Wish::asker`): it sends the questions to the engine and waits for what the person gives.
#[derive(Debug)]
pub(super) struct ThreadAsker {
    events: Sender<Ev>,
    next: AtomicU64,
}

impl ask::Asker for ThreadAsker {
    fn ask(&self, questions: &[Question], cancel: &crate::mcp::Cancel) -> Result<Said, String> {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (reply, answer) = mpsc::channel();
        self.events.send(Ev::ToolAsk(ToolAsk { id, questions: questions.to_vec(), reply })).map_err(|_| OVER.to_string())?;
        loop {
            match answer.recv_timeout(LOOK_EVERY) {
                Ok(said) => return said,
                Err(RecvTimeoutError::Timeout) if cancel.load(Ordering::SeqCst) => {
                    // The client went, or cancelled the call: the card is taken away from the person.
                    let _ = self.events.send(Ev::ToolAskGone(id));
                    return Err(CANCELLED.to_string());
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(OVER.to_string()),
            }
        }
    }
}

/// A question of the tool as the card of a question is made of it: the agent's words, and a head that says whose question it is.
fn query_of(who: &str, question: &Question) -> Query {
    let head = if question.header.is_empty() { format!("{who} asks") } else { format!("{who} asks \u{b7} {}", question.header) };
    Query {
        id: question.id.clone(),
        prompt: question.question.clone(),
        // The ids of the rows are their places, and the words are the label with what it means: the person decides by both.
        options: question
            .options
            .iter()
            .enumerate()
            .map(|(at, option)| {
                let shown = if option.about.is_empty() { option.label.clone() } else { format!("{}: {}", option.label, option.about) };
                (at.to_string(), shown)
            })
            .collect(),
        multi: question.multi,
        title: Some(head),
    }
}

/// What the person gave, in the tool's words: the labels of the rows they chose and the words of their own, for each question in its place.
fn answers_of(questions: &[Question], given: Option<&Value>) -> Result<Said, String> {
    let list = given.and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    if list.len() != questions.len() {
        return Err(NOT_WHOLE.to_string());
    }
    let answers = questions
        .iter()
        .zip(list)
        .map(|(question, entry)| Answer {
            id: question.id.clone(),
            selected: entry
                .get("selectedOptionIds")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|id| id.as_str()?.parse::<usize>().ok())
                .filter_map(|at| question.options.get(at))
                .map(|option| option.label.clone())
                .collect(),
            custom: entry.get("freeformText").and_then(Value::as_str).map(str::to_string),
        })
        .collect();
    Ok(Said::Answers(answers))
}

impl Engine {
    /// Tells the engine where the calls of the tool arrive (the engine's own event channel): without it a Thread has no one to give to its door.
    pub fn listen_for_tools(&mut self, events: Sender<Ev>) {
        self.events = Some(events);
    }

    /// Who the door of this Thread puts the tool's questions to: the Thread, where the agent's card says it has no question tool of its own.
    /// None for every other agent (it has its own tool, and is given none), and for a Thread that is not listened to.
    pub(super) fn thread_asker(&self) -> Option<Arc<dyn ask::Asker>> {
        let events = self.events.clone()?;
        self.vendor().filter(|card| card.lacks_question_tool)?;
        Some(Arc::new(ThreadAsker { events, next: AtomicU64::new(0) }))
    }

    /// A call of the tool came: its questions are shown as one card, or the call is answered with the words of why they are not.
    pub(super) fn tool_ask(&mut self, ask: ToolAsk, out: &mut Vec<Out>) {
        let ToolAsk { id, questions, reply } = ask;
        let refuse = |why: &str| {
            let _ = reply.send(Err(why.to_string()));
        };
        // A call that comes while the turn is being stopped is for a turn that is over, as a request for a permission is.
        if self.cancelling.is_some() {
            return refuse(CANCELLED);
        }
        if !self.opts.interactive {
            refuse(NOBODY);
            let shown = self.look.dim("  \u{b7} not asked: nobody is here to answer");
            self.line(out, Block::Tool, &shown);
            return;
        }
        if self.asks.len() >= super::asks::MOST_WAITING_ASKS {
            return refuse(TOO_MANY);
        }
        let who = self.who.clone();
        let queries: Vec<Query> = questions.iter().map(|question| query_of(&who, question)).collect();
        let key = format!("{ID_PREFIX}{id}");
        let (chat_id, kept) = (self.next_ask(), vec![None; queries.len()]);
        let pending = self.question_pending(json!(key), ask::NAME, queries, 0, kept, chat_id);
        self.tool_asks.insert(key, Waiting { questions, reply });
        self.asks.push_back(pending);
        self.queued(out);
    }

    /// The call was taken back (the client went, or cancelled it): its card is taken away, and the person is told that the agent stopped waiting.
    pub(super) fn tool_ask_gone(&mut self, id: u64, out: &mut Vec<Out>) {
        let key = format!("{ID_PREFIX}{id}");
        if self.tool_asks.remove(&key).is_none() {
            return;
        }
        let Some(at) = self.asks.iter().position(|pending| pending.id.as_str() == Some(key.as_str())) else {
            return;
        };
        if at == 0 {
            let erase = self.asks[0].choice.erase();
            self.put(out, &erase);
            self.page.fresh = true;
        }
        let Some(pending) = self.asks.remove(at) else {
            return;
        };
        self.window(out, chat::Event::Answered { id: pending.chat_id, label: None, ok: false });
        let shown = self.look.dim("  \u{b7} not answered: the agent stopped waiting");
        self.line(out, Block::Tool, &shown);
        if at == 0 {
            self.on_to_the_next_ask(out);
        } else if let Some(front) = self.asks.front() {
            // The one that is drawn is told that one fewer waits behind it.
            let told = self.ask_event(front);
            self.window(out, told);
        }
    }

    /// What the engine would have sent to the agent under the id of a question of the tool is the answer of the call that waits for it, and
    /// is not sent: the question was never a request of the agent's.
    pub(super) fn route_tool_replies(&mut self, out: &mut Vec<Out>) {
        if self.tool_asks.is_empty() {
            return;
        }
        let mut kept = Vec::with_capacity(out.len());
        for item in std::mem::take(out) {
            if let Out::Agent(line) = &item
                && self.answers_a_call(line)
            {
                continue;
            }
            kept.push(item);
        }
        *out = kept;
    }

    /// Whether this line is the reply to a question of the tool; if it is, the call that waits for it is answered.
    fn answers_a_call(&mut self, line: &str) -> bool {
        if !line.contains(ID_PREFIX) {
            return false;
        }
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return false;
        };
        let Some(key) = message.get("id").and_then(Value::as_str).filter(|id| id.starts_with(ID_PREFIX)) else {
            return false;
        };
        if message.get("method").is_some() {
            return false;
        }
        let Some(waiting) = self.tool_asks.remove(key) else {
            return false;
        };
        let outcome = message.get("result").and_then(|result| result.get("outcome"));
        let said = match outcome.and_then(|outcome| outcome.get("outcome")).and_then(Value::as_str) {
            Some("answered") => answers_of(&waiting.questions, outcome.and_then(|outcome| outcome.get("answers"))),
            // The person went by every question: no answer, and not an error.
            Some("skipped") => Ok(Said::Skipped),
            _ => Err(CANCELLED.to_string()),
        };
        let _ = waiting.reply.send(said);
        true
    }
}
