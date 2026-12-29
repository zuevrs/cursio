//! The questions that Cursio's own tool `ask_user_question` (`mcp::ask`) puts to the person (build88 h4, and build90 q1 for the hold).
//!
//! A call comes in at the Thread's door (`mcp_http`) on a thread of its own, and cannot touch the engine, which is a state machine that one
//! thread drives. So the call hands its questions to the engine as an event (`Ev::ToolAsk`), by the channel that the agent's own lines come by, and
//! waits for the answer on a channel of its own. The engine shows the card that the questions of other agents are (`question_pending`), under an id
//! that no agent made up (`cursio-ask-N`). When the person answers, what would have been sent to the agent under that id is the call's answer
//! instead (`route_tool_replies`): it is never a line of the agent's. A card that is taken away (the turn is stopped, or the call is taken back)
//! answers the call with the words of why there is no answer, and an answer is never made up for one.
//!
//! The door ends a call that waits for a client that gives calls up after a minute (dsh does) at its HOLD (`mcp_http::HOLD`), and the question is
//! not given up with it. The call asks the engine to let it go (`Ev::ToolAskHold`), and the engine, which alone knows whether the person has
//! answered, ends the call with `Said::Pending` and keeps the question: the card stays on the screen, the very same one, and it is HELD under the
//! content of the questions (`ask::held_key`). The agent was asked to call again with the same arguments: that call ATTACHES to the held question
//! (no second card, and another hold to wait) or, if the person answered in between, is given the answer at once (`Kept`). A held question ends when
//! the person answers or skips (its call is given the answer), when the turn ends or is stopped, when the agent ends, when a call comes that asks
//! something else (the agent did not come back for this one), and when no call has come for `UNATTENDED`.
//!
//! The tool that asks for a secret (`request_secret`, `mcp::secret`, b2752) comes by the same door and is held the same way: its call is an event of its own
//! (`Ev::ToolSecret`, `secret_ask.rs`), its card is the card of a secret for each name, and what is answered to the call is what was stored, by name (`Said::Stored`).

use super::*;
use crate::mcp::ask::{self, Answer, Question, Said};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// What the id of a question of the tool starts with: no agent's request has it, and the replies that go under it are the tool's own. An agent that
/// makes a request under such an id is refused at the door (`Engine::agent`), because its answer would be given to a call of the tool, and its request
/// would be taken away in place of the card that has the id (`take_card_away`).
pub(super) const ID_PREFIX: &str = "cursio-ask-";

/// How often a call that waits for the person looks whether it was taken back, and whether its hold is over.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// How long a question stays on the screen with no call at it, and an answer is kept for a call that does not come: the agent was asked to call
/// again, which a model does in seconds, so three minutes is for a slow turn, and no card is left for good.
pub(super) const UNATTENDED: Duration = Duration::from_secs(180);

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

/// A call that waits for the answer of a question: its number (the one `Ev::ToolAskHold` and `Ev::ToolAskGone` name) and the way back to it.
struct Attached {
    id: u64,
    reply: Sender<Result<Said, String>>,
}

/// What the engine keeps of a question that waits: the questions as they were put, to give the person's answer to the call in their words, and
/// the call that waits for it, if one does.
pub(super) struct Waiting {
    /// What a call that is the first asked again has in common with it (`ask::held_key`).
    key: String,
    questions: Vec<Question>,
    /// The call that waits for the answer. None while the question is HELD: its call was let go at the hold, and the agent is to call again.
    call: Option<Attached>,
    /// The hold has ended a call of it before: it is a question that the agent was asked to come back for, and a call of it that is taken back
    /// leaves it held. One that was never held has its card taken away with its call, as it was before there was a hold.
    held_before: bool,
    /// Since when no call waits for it (the clock of the engine), to give it up when none comes.
    unattended_since: Option<Duration>,
    /// The request for secrets that the card is of (`request_secret`): what the person gives is written to its file by `secrets_said` and the call is answered
    /// with the names. None for a question, whose `questions` are what its answer is read against; a request has none.
    pub(super) secret: Option<crate::mcp::secret::Request>,
}

/// An answer of the person that came while no call waited: kept for the call that takes the question up, which is given it at once.
pub(super) struct Kept {
    key: String,
    said: Said,
    since: Duration,
}

/// The asker that the Thread's door is given (`Wish::asker`): it sends the questions to the engine and waits for what the person gives.
#[derive(Debug)]
pub(super) struct ThreadAsker {
    events: Sender<Ev>,
    next: AtomicU64,
    /// What the card of the agent says of its own question tool of one mode (`own_question_tool`), read once when the door is opened.
    one_mode: Option<ask::OneModeTool>,
    /// Whether the tool that asks a question is the Thread's to serve: not for an agent that asks its own (`takes_questions`), which is given the tool that asks for a secret alone.
    questions: bool,
}

impl ask::Asker for ThreadAsker {
    fn own_question_tool(&self) -> Option<ask::OneModeTool> {
        self.one_mode
    }

    fn takes_questions(&self) -> bool {
        self.questions
    }

    fn ask(&self, questions: &[Question], cancel: &crate::mcp::Cancel, hold: Option<Duration>) -> Result<Said, String> {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (reply, answer) = mpsc::channel();
        self.events.send(Ev::ToolAsk(ToolAsk { id, questions: questions.to_vec(), reply })).map_err(|_| OVER.to_string())?;
        self.wait_for(id, &answer, cancel, hold)
    }

    fn takes_secrets(&self) -> bool {
        true
    }

    fn secrets(&self, request: &crate::mcp::secret::Request, cancel: &crate::mcp::Cancel, hold: Option<Duration>) -> Result<Said, String> {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (reply, answer) = mpsc::channel();
        self.events.send(Ev::ToolSecret(super::secret_ask::ToolSecret { id, request: request.clone(), reply })).map_err(|_| OVER.to_string())?;
        self.wait_for(id, &answer, cancel, hold)
    }
}

impl ThreadAsker {
    /// Waits for what the engine answers to the call `id`, as every call of the door does: it looks whether the call was taken back, and whether its hold is over.
    fn wait_for(&self, id: u64, answer: &mpsc::Receiver<Result<Said, String>>, cancel: &crate::mcp::Cancel, hold: Option<Duration>) -> Result<Said, String> {
        let (began, mut let_go) = (Instant::now(), false);
        loop {
            match answer.recv_timeout(LOOK_EVERY) {
                Ok(said) => return said,
                Err(RecvTimeoutError::Timeout) if cancel.load(Ordering::SeqCst) => {
                    // The client went, or cancelled the call: the engine is told, and decides whether the card goes with it.
                    let _ = self.events.send(Ev::ToolAskGone(id));
                    return Err(CANCELLED.to_string());
                }
                Err(RecvTimeoutError::Timeout) if !let_go && hold.is_some_and(|hold| began.elapsed() >= hold) => {
                    // The hold is over. The engine knows whether the person answered in the meantime: it ends this call with the answer if so,
                    // and with `Said::Pending` if not, in the one order that its events come in, so that an answer is never lost between the two.
                    let_go = true;
                    let _ = self.events.send(Ev::ToolAskHold(id));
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

    /// Who the door of this Thread puts the tool's questions and requests for secrets to: the Thread, where the agent's card says it has no question tool of its own.
    /// An agent that says in `initialize` that it asks its own (OpenCode 2, the unified Cursor Agent) is given the Thread for the tool that asks for a secret alone: its model hears of one question tool,
    /// its own. None for every other agent (it has its own tool, and is given none), and for a Thread that is not listened to.
    pub(super) fn thread_asker(&self) -> Option<Arc<dyn ask::Asker>> {
        let events = self.events.clone()?;
        let card = self.vendor().filter(|card| card.lacks_question_tool)?;
        Some(Arc::new(ThreadAsker { events, next: AtomicU64::new(0), one_mode: card.acp_quirks.question_tool_in_one_mode(), questions: !self.asks_itself }))
    }

    /// A call of the tool came: its questions are shown as one card, or the call is answered with the words of why they are not. A call that
    /// asks what a held question asks (or what the person answered while none waited) is the agent coming back, and takes that up instead.
    pub(super) fn tool_ask(&mut self, ask: ToolAsk, out: &mut Vec<Out>) {
        let ToolAsk { id, questions, reply } = ask;
        let key = ask::held_key(&questions);
        let Some(reply) = self.door_call(id, &key, reply, out) else {
            return;
        };
        let who = self.who.clone();
        let queries: Vec<Query> = questions.iter().map(|question| query_of(&who, question)).collect();
        let card = format!("{ID_PREFIX}{id}");
        let (chat_id, kept) = (self.next_ask(), vec![None; queries.len()]);
        let pending = self.question_pending(json!(card), ask::NAME, queries, 0, kept, chat_id);
        self.tool_asks.insert(card, Waiting { key, questions, call: Some(Attached { id, reply }), held_before: false, unattended_since: None, secret: None });
        self.asks.push_back(pending);
        self.queued(out);
    }

    /// A call of the tool that asks for a secret came (`Ev::ToolSecret`, b2752): a card for each name, one after the other, or the call is answered with the words of why
    /// not. The call that is the first asked again takes up the card that is held for it, as a question's does (`door_call`).
    pub(super) fn tool_secret(&mut self, ask: super::secret_ask::ToolSecret, out: &mut Vec<Out>) {
        let super::secret_ask::ToolSecret { id, request, reply } = ask;
        let key = crate::mcp::secret::held_key(&request);
        let Some(reply) = self.door_call(id, &key, reply, out) else {
            return;
        };
        let card = format!("{ID_PREFIX}{id}");
        let chat_id = self.next_ask();
        let pending = self.secret_pending(json!(card), &request, chat_id);
        self.tool_asks.insert(card, Waiting { key, questions: Vec::new(), call: Some(Attached { id, reply }), held_before: false, unattended_since: None, secret: Some(request) });
        self.asks.push_back(pending);
        self.queued(out);
    }

    /// What a call at the door has in common whether it asks a question or for a secret, up to the card: it is refused while the turn is being stopped, given
    /// the answer that the person gave while none waited, attached to the card that is held for it, or refused where nobody is there to answer or too much
    /// waits already. What is given back is the way back to the call, when a card is to be made for it; none when the call was answered or taken up here.
    pub(super) fn door_call(
        &mut self,
        id: u64,
        key: &str,
        reply: Sender<Result<Said, String>>,
        out: &mut Vec<Out>,
    ) -> Option<Sender<Result<Said, String>>> {
        let refuse = |reply: &Sender<Result<Said, String>>, why: &str| {
            let _ = reply.send(Err(why.to_string()));
        };
        // A call that comes while the turn is being stopped is for a turn that is over, as a request for a permission is.
        if self.cancelling.is_some() {
            refuse(&reply, CANCELLED);
            return None;
        }
        // The person answered while no call waited: the call that comes back is given the answer at once.
        if let Some(at) = self.kept_asks.iter().position(|kept| kept.key == key) {
            let kept = self.kept_asks.remove(at);
            let _ = reply.send(Ok(kept.said));
            return None;
        }
        // The question is held, and the card is on the screen: the call waits for it, another hold long.
        if let Some(waiting) = self.tool_asks.values_mut().find(|waiting| waiting.call.is_none() && waiting.key == key) {
            waiting.call = Some(Attached { id, reply });
            waiting.unattended_since = None;
            return None;
        }
        // It is another question: what was held for an agent that did not come back is given up, and this one is asked.
        self.end_held(true, out);
        if !self.opts.interactive {
            refuse(&reply, NOBODY);
            let shown = self.look.dim("  \u{b7} not asked: nobody is here to answer");
            self.line(out, Block::Tool, &shown);
            return None;
        }
        if self.asks.len() >= super::asks::MOST_WAITING_ASKS {
            refuse(&reply, TOO_MANY);
            return None;
        }
        Some(reply)
    }

    /// The call was let go at the hold: the door's HOLD is over and the person has not answered (an answer that came first has ended the call
    /// already, and there is nothing to let go). The call is ended with `Said::Pending`, and the question stays as it is, held for the call that
    /// the agent was asked to make again.
    pub(super) fn tool_ask_hold(&mut self, id: u64) {
        let now = self.now;
        let Some(waiting) = self.tool_asks.values_mut().find(|waiting| waiting.call.as_ref().is_some_and(|call| call.id == id)) else {
            return;
        };
        let Some(call) = waiting.call.take() else {
            return;
        };
        waiting.held_before = true;
        waiting.unattended_since = Some(now);
        let _ = call.reply.send(Ok(Said::Pending));
    }

    /// The call was taken back (the client went, or cancelled it). Where the question has been held, only the call is over: the question
    /// stays for the call that the agent was asked to make again, and is given up if none comes (`expire_tool_asks`). Where it has not, its card
    /// is taken away, and the person is told that the agent stopped waiting.
    pub(super) fn tool_ask_gone(&mut self, id: u64, out: &mut Vec<Out>) {
        let (now, door_open) = (self.now, self.doorway.is_open());
        let Some((card, waiting)) = self.tool_asks.iter_mut().find(|(_, waiting)| waiting.call.as_ref().is_some_and(|call| call.id == id)) else {
            return;
        };
        // A door that is shut holds nothing: the calls that it took back were the last of the question.
        if waiting.held_before && door_open {
            waiting.call = None;
            waiting.unattended_since = Some(now);
            return;
        }
        let card = card.clone();
        self.take_card_away(&card, out);
    }

    /// The card of a question of the tool is taken away, and its call, if one waits, is no longer waited for: the person is told that the agent
    /// stopped waiting. The one that was drawn gives its place to the next.
    fn take_card_away(&mut self, card: &str, out: &mut Vec<Out>) {
        if self.tool_asks.remove(card).is_none() {
            return;
        }
        let Some(at) = self.asks.iter().position(|pending| pending.id.as_str() == Some(card)) else {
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

    /// Gives up what is held for an agent that does not come back: the questions that no call waits for lose their cards, and the answers that
    /// no call came for are dropped. `say` is whether the person is told of an answer that was not read (not for a Stop, which they gave).
    pub(super) fn end_held(&mut self, say: bool, out: &mut Vec<Out>) {
        let held: Vec<String> = self.tool_asks.iter().filter(|(_, waiting)| waiting.call.is_none()).map(|(card, _)| card.clone()).collect();
        for card in held {
            self.take_card_away(&card, out);
        }
        self.drop_kept_answers(say, out);
    }

    /// Drops the answers that were kept for a call that did not come, and says so once when `say`: the person gave an answer that nobody read.
    pub(super) fn drop_kept_answers(&mut self, say: bool, out: &mut Vec<Out>) {
        if std::mem::take(&mut self.kept_asks).is_empty() || !say {
            return;
        }
        self.say_answer_not_read(out);
    }

    /// Tells the person that an answer of theirs was not read, as one line and one note.
    fn say_answer_not_read(&mut self, out: &mut Vec<Out>) {
        let words = "your answer was not read: the agent did not ask again";
        let shown = self.look.dim(&format!("  \u{b7} {words}"));
        self.line(out, Block::Tool, &shown);
        self.window(out, chat::Event::Note { text: words.to_string(), bad: false });
    }

    /// What was held for an agent that did not come back in `UNATTENDED` is given up: a question loses its card, an answer is dropped. Each answer is
    /// kept from when it was given, so only the ones that have waited that long go, and the person is told once of them; the others stay for the agent.
    pub(super) fn expire_tool_asks(&mut self, out: &mut Vec<Out>) {
        if self.tool_asks.is_empty() && self.kept_asks.is_empty() {
            return;
        }
        let now = self.now;
        let over = |since: Duration| now.saturating_sub(since) >= UNATTENDED;
        let stale: Vec<String> = self
            .tool_asks
            .iter()
            .filter(|(_, waiting)| waiting.call.is_none() && waiting.unattended_since.is_some_and(over))
            .map(|(card, _)| card.clone())
            .collect();
        for card in stale {
            self.take_card_away(&card, out);
        }
        let before = self.kept_asks.len();
        self.kept_asks.retain(|kept| !over(kept.since));
        if self.kept_asks.len() < before {
            self.say_answer_not_read(out);
        }
    }

    /// What the engine would have sent to the agent under the id of a question of the tool is the answer of the call that waits for it, and
    /// is not sent: the question was never a request of the agent's. The call's end is not given here but as an item of the list, `Out::Answer`,
    /// where the line stood.
    pub(super) fn route_tool_replies(&mut self, out: &mut Vec<Out>) {
        if self.tool_asks.is_empty() {
            return;
        }
        let mut kept = Vec::with_capacity(out.len());
        // What the person is told of a request for secrets that was answered (`secrets_said`): after the rest of what this event made, never before.
        let mut told = Vec::new();
        for item in std::mem::take(out) {
            if let Out::Agent(line) = &item
                && let Some(answer) = self.answers_a_call(line, &mut told)
            {
                // The call's end takes the place of the line in the list: what stands before it, a Stop's `session/cancel` for one, is handed to the agent
                // first. The call was answered here, in the middle of working out the Stop, and an agent could read the end of its call before the cancel.
                kept.extend(answer);
                continue;
            }
            kept.push(item);
        }
        kept.append(&mut told);
        *out = kept;
    }

    /// None where this line is not the reply to a question of the tool. Where it is, the call that waits for it is answered by the item that this gives
    /// for the list to put in the line's place (`Out::Answer`), and where none waits (the question is held), the person's answer is kept for the call that
    /// comes and there is no item.
    fn answers_a_call(&mut self, line: &str, told: &mut Vec<Out>) -> Option<Option<Out>> {
        if !line.contains(ID_PREFIX) {
            return None;
        }
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return None;
        };
        let card = message.get("id").and_then(Value::as_str).filter(|id| id.starts_with(ID_PREFIX))?;
        if message.get("method").is_some() {
            return None;
        }
        let waiting = self.tool_asks.remove(card)?;
        let outcome = message.get("result").and_then(|result| result.get("outcome"));
        let said = match (&waiting.secret, outcome.and_then(|outcome| outcome.get("outcome")).and_then(Value::as_str)) {
            // The values that were typed are written to the file here, and only the names that were written come out.
            (Some(request), _) => self.secrets_said(request, &message, told),
            (None, Some("answered")) => answers_of(&waiting.questions, outcome.and_then(|outcome| outcome.get("answers"))),
            // The person went by every question: no answer, and not an error.
            (None, Some("skipped")) => Ok(Said::Skipped),
            (None, _) => Err(CANCELLED.to_string()),
        };
        match waiting.call {
            Some(call) => Some(Some(Out::Answer { reply: call.reply, said })),
            // Nobody waits: what the person gave is kept for the agent that comes back. A card that was taken away is no answer to keep.
            None => {
                if let Ok(said @ (Said::Answers(_) | Said::Skipped | Said::Stored { .. })) = said {
                    self.kept_asks.push(Kept { key: waiting.key, said, since: self.now });
                }
                Some(None)
            }
        }
    }
}
