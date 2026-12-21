//! The side questions of omp (`/btw`). omp's RPC answers one apart from the session's turns: the bridge sends `btw`, `btw_cancel` and `get_btw_history` (`omp_rpc.rs`) and
//! tells the engine what omp says as four updates, which this reads for the window's panel: `btw_record` (the topic as it is, on every change of its life), `btw_delta` (words of
//! the answer that is being written), `omp_btw_history` (the topics omp keeps) and `omp_btw_refused` (a question omp did not take). None of it is the Thread's: no row is made
//! of a question or an answer, and nothing is kept to be told to a window that comes later, because omp keeps the topics (`Input::ReadBtw` asks for them again).
//!
//! Everything omp says is bounded here before it is told (`chat::btw`): the id of a topic is omp's pattern or the record is let go of, the words keep their lines and lose
//! what moves a cursor, and a topic is told one question at a time so that no event is more than a window takes.

use super::*;
use crate::chat::btw as side;

/// What a Thread that has no side questions of omp says to the one that asks: one of another agent, and one of omp that was not started over omp's own protocol (it
/// fell back to ACP), which has no `btw`.
const NOT_OMP: &str = tr_const!("omp's side questions are not available in this Thread.");
/// What an omp before 18.6.3 is said to have, in place of its own word for a command it does not know. 18.6.3 is the first published release whose wire has `btw` (the header of
/// `src/vendors/fixtures/omp_wire_frames.txt` names it by a bisection of the published schemas), and a test keeps the sentence and that header the same.
const OLD_OMP: &str = tr_const!("This omp has no side questions. They came with omp 18.6.3.");

/// Whether omp's refusal of a command is the one it gives for a command it has not got (`Unknown command: btw`): that is an omp before 18.6.3.
fn is_unknown_command(error: &str) -> bool {
    error.to_ascii_lowercase().contains("unknown command")
}

/// The time of a record, in milliseconds since 1970: a whole number, or one that a program that writes numbers as decimals wrote with a fraction.
fn millis(value: Option<&Value>) -> Option<u64> {
    let value = value?;
    value.as_u64().or_else(|| value.as_f64().filter(|millis| *millis >= 0.0 && millis.is_finite()).map(|millis| millis as u64))
}

/// One question of a record: its words, how far it has come and why it failed. A word of status that omp has added since is read as an answer that ended, so that what it
/// wrote is shown and nothing is said to be at work for ever.
fn turn_of(n: usize, row: &Value) -> side::Turn {
    let status = text(row, "status").and_then(side::Status::named).unwrap_or(side::Status::Complete);
    side::Turn {
        n,
        question: side::clean(text(row, "question").unwrap_or_default(), side::MOST_QUESTION),
        answer: side::clean(text(row, "answer").unwrap_or_default(), side::MOST_ANSWER),
        status,
        why: text(row, "error").and_then(side::why_of),
    }
}

/// The questions of a record as omp's `btw_record` says it: the record itself is the opening question and `followUps` are the questions that went on from it, in order. The
/// newest `MOST_TURNS` are the ones that are told, each with its number.
fn turns_of(record: &Value) -> Vec<side::Turn> {
    let mut turns = vec![turn_of(0, record)];
    if let Some(follow_ups) = record.get("followUps").and_then(Value::as_array) {
        turns.extend(follow_ups.iter().enumerate().map(|(at, row)| turn_of(at + 1, row)));
    }
    let skipped = turns.len().saturating_sub(side::MOST_TURNS);
    turns.split_off(skipped)
}

impl Engine {
    /// A side question from the window: sent to omp, which answers it from the session as it stands. A topic that it goes on from is named by omp's own id, and nothing that is not
    /// one is sent. Where the Thread is not one of omp's own protocol the window is told so at once, for no answer would come.
    pub(super) fn ask_btw(&mut self, question: String, topic: Option<String>, out: &mut Vec<Out>) {
        let question = side::clean(question.trim(), side::MOST_QUESTION);
        let question = question.trim();
        if question.is_empty() {
            return;
        }
        // The way a Thread's omp was started never changes in the Thread (it falls back to ACP once, before the session begins), so asking again is refused the same way: the refusal lasts.
        if !self.opts.omp_rpc {
            self.window(out, chat::Event::BtwRefused { topic, why: tr!(NOT_OMP).to_string(), lasting: true });
            return;
        }
        if topic.as_deref().is_some_and(|id| !side::is_id(id)) {
            self.window(out, chat::Event::BtwRefused { topic: None, why: tr!("That topic is gone.").to_string(), lasting: false });
            return;
        }
        out.push(Out::Agent(notice("omp/btw", json!({"question": question, "recordId": topic}))));
    }

    /// The answer that is being written is stopped: omp ends it and keeps what was written (`btw_cancel`).
    pub(super) fn cancel_btw(&mut self, topic: Option<String>, out: &mut Vec<Out>) {
        if !self.opts.omp_rpc {
            return;
        }
        let topic = topic.filter(|id| side::is_id(id));
        out.push(Out::Agent(notice("omp/btw_cancel", json!({"recordId": topic}))));
    }

    /// The panel was opened: omp lists the topics it keeps for the session.
    pub(super) fn read_btw(&mut self, out: &mut Vec<Out>) {
        if self.opts.omp_rpc {
            out.push(Out::Agent(notice("omp/btw_history", json!({}))));
        } else {
            self.window(out, chat::Event::BtwHistory { order: Vec::new(), why: Some(tr!(NOT_OMP).to_string()), lasting: true });
        }
    }

    /// A record that omp told, as the window is told its questions. A record whose id is not omp's pattern is let go of.
    fn tell_record(&mut self, record: &Value, out: &mut Vec<Out>) -> Option<String> {
        let id = text(record, "id").filter(|id| side::is_id(id))?.to_string();
        let at = millis(record.get("createdAt"));
        for turn in turns_of(record) {
            let at = at.filter(|_| turn.n == 0);
            self.window(out, chat::Event::BtwTurn { topic: id.clone(), turn: turn.n, question: turn.question, answer: turn.answer, status: turn.status, why: turn.why, at });
        }
        Some(id)
    }

    /// `btw_record`: the topic as it is.
    pub(super) fn btw_record_told(&mut self, update: &Value, out: &mut Vec<Out>) {
        if let Some(record) = update.get("record") {
            self.tell_record(record, out);
        }
    }

    /// `btw_delta`: words of the answer that is being written.
    pub(super) fn btw_delta_told(&mut self, update: &Value, out: &mut Vec<Out>) {
        let (Some(topic), Some(delta)) = (text(update, "recordId").filter(|id| side::is_id(id)), text(update, "delta")) else { return };
        let words = side::clean(delta, side::MOST_ANSWER);
        if !words.is_empty() {
            self.window(out, chat::Event::BtwDelta { topic: topic.to_string(), text: words });
        }
    }

    /// `omp_btw_history`: the topics omp keeps, newest first, each told by its questions and then the order of them; or why omp could not list them.
    pub(super) fn btw_history_told(&mut self, update: &Value, out: &mut Vec<Out>) {
        let mut order = Vec::new();
        if let Some(records) = update.get("records").and_then(Value::as_array) {
            for record in records.iter().take(side::MOST_TOPICS) {
                if let Some(id) = self.tell_record(record, out) {
                    order.push(id);
                }
            }
        }
        // An omp that has no list says so in its own word for an unknown command, which is no reason to show: the sentence of the question that it refuses says it.
        let why = text(update, "error").filter(|error| !is_unknown_command(error)).and_then(side::why_of);
        self.window(out, chat::Event::BtwHistory { order, why, lasting: false });
    }

    /// `omp_btw_refused`: omp did not take the question. An omp before 18.6.3 has no `btw` and says so in a sentence of its own, and the refusal is told as one that LASTS: that program
    /// answered for itself (the word is the live process's, not a guess from the version of some copy on the disk, which may be another file than the one that was started), so the same
    /// question asked of it again is refused the same way, and only a program that begins anew can take it. Another reason is told as omp worded it, and may be asked again.
    pub(super) fn btw_refused_told(&mut self, update: &Value, out: &mut Vec<Out>) {
        let topic = text(update, "recordId").filter(|id| side::is_id(id)).map(str::to_string);
        let error = text(update, "error").unwrap_or_default();
        let lasting = is_unknown_command(error);
        let why = if lasting {
            tr!(OLD_OMP).to_string()
        } else {
            match side::why_of(error) {
                Some(why) => tr_f!("omp did not take the question: {why}", why = why),
                None => tr!("omp did not take the question.").to_string(),
            }
        };
        self.window(out, chat::Event::BtwRefused { topic, why, lasting });
    }
}
