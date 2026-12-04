//! The secrets that Cursio's own tool `request_secret` (`mcp::secret`) asks the person for (b2752).
//!
//! A call comes in at the Thread's door like a call of `ask_user_question` (`tool_ask`): an event (`Ev::ToolAsk`), a card under an id of its own
//! (`cursio-ask-N`), and an answer that is the call's and never a line to the agent. What differs is the card and where the answer goes.
//!
//! The card is the form of a secret that an agent's own form of one is (`elicit::Field::secret`): a hidden line for each name, asked one after the other,
//! kept out of every row (`chat::KEPT_PRIVATE`), and with a note that says what is true of THIS one: the value is written to the dotenv file of the
//! Thread's folder and the agent is not shown it (`elicit::Form::secret_to`). What the person types goes from the window to this engine in one message
//! and from here to the file in the one place that sees it, `secrets_said`, which is given the line that the form's answer would have been for an agent.
//! The call is answered with the names that were stored or the words of why not. A value is in no event, no row, no note and no error of this engine, and
//! the `Said` that goes back to the door has none.

use super::*;
use crate::mcp::ask::Said;
use crate::mcp::secret::Request;
use std::sync::mpsc::Sender;

/// What the call is told when the card was closed before the values were given (the person went away from it, or the turn was stopped).
const CANCELLED: &str = "cancelled: the card was closed before the values were given, so nothing was stored";

/// What the call is told when the answer came in a shape that no card of this kind gives.
const NOT_WHOLE: &str = "the values did not come whole, so nothing was stored";

/// A request for secrets on its way to the engine: what it asks, and the way back to the call that waits for the answer (the call is the one of `tool_ask`'s door,
/// with an id that `Ev::ToolAskGone` and `Ev::ToolAskHold` name).
#[derive(Debug)]
pub struct ToolSecret {
    pub(super) id: u64,
    pub(super) request: Request,
    pub(super) reply: Sender<Result<Said, String>>,
}

impl Engine {
    /// The card of a request: one hidden line for each name, in the order that the agent gave them, asked one after the other. The question is the
    /// name; the head over it says who asks and, where the agent said it, what for.
    pub(super) fn secret_pending(&self, id: Value, request: &Request, chat_id: u64) -> Pending {
        let head = if request.reason.is_empty() {
            format!("{} asks for a secret", self.who)
        } else {
            format!("{} asks for a secret: {}", self.who, request.reason)
        };
        let fields = request
            .names
            .iter()
            .map(|name| elicit::Field {
                key: name.clone(),
                title: name.clone(),
                note: Some(head.clone()),
                notes: Vec::new(),
                kind: Kind::Text { default: None, fewest: None, most: None },
                other: None,
                pictures: Vec::new(),
                spare: None,
                secret: true,
                optional: false,
            })
            .collect();
        let form = elicit::Form { message: String::new(), fields, pictures: Vec::new(), later: false, secret_to: Some(request.file.clone()), asked_as: None };
        self.field_pending(id, form, 0, serde_json::Map::new(), Stage::Field, chat_id)
    }

    /// What the call of `request` is answered with, from `message`: the reply that the card's answer made under the id of the card. The person's values
    /// are read here, written to the file and dropped; the `Said` that comes out holds the names and the file. `notes` is told what the person is told:
    /// that they were stored and in which file, or why not.
    pub(super) fn secrets_said(&mut self, request: &Request, message: &Value, notes: &mut Vec<Out>) -> Result<Said, String> {
        let result = message.get("result");
        match result.and_then(|result| result.get("action")).and_then(Value::as_str) {
            Some("accept") => {}
            // The person said no: nothing is stored, and the tool says so in its own words.
            Some("decline") => return Ok(Said::Skipped),
            _ => return Err(CANCELLED.to_string()),
        }
        let given = result.and_then(|result| result.get("content")).and_then(Value::as_object);
        let mut pairs: Vec<(String, String)> = Vec::with_capacity(request.names.len());
        for name in &request.names {
            let Some(value) = given.and_then(|given| given.get(name)).and_then(Value::as_str) else {
                return self.secrets_failed(NOT_WHOLE.to_string(), notes);
            };
            pairs.push((name.clone(), crate::dotenv::cleaned(value).to_string()));
        }
        // What cannot be a line of the file is said by the name of the one that cannot, and never by what it was.
        if let Some((name, why)) = pairs.iter().find_map(|(name, value)| crate::dotenv::refuses_value(value).map(|why| (name, why))) {
            return self.secrets_failed(format!("the value of {name} was not stored, because {why}; nothing was written"), notes);
        }
        match crate::dotenv::write(&self.opts.cwd, &request.file, &pairs) {
            Ok(written) => {
                let names = written.names.join(", ");
                let lines = written.lines;
                let words = format!("Stored {names} in {}, which has {lines} line{} now.", request.file, if lines == 1 { "" } else { "s" });
                self.window(notes, chat::Event::Note { text: words.clone(), bad: false });
                let shown = self.look.dim(&format!("  \u{b7} {words}"));
                self.line(notes, Block::Tool, &shown);
                Ok(Said::Stored { file: request.file.clone(), names: written.names })
            }
            Err(words) => self.secrets_failed(words, notes),
        }
    }

    /// The call ends with an error that says why, and the person is told the same words as a failure that stays in the Thread.
    fn secrets_failed(&mut self, words: String, notes: &mut Vec<Out>) -> Result<Said, String> {
        self.window(notes, chat::Event::Note { text: words.clone(), bad: true });
        let shown = self.look.dim(&format!("  \u{b7} not stored: {}", cut(&words, self.room())));
        self.line(notes, Block::Tool, &shown);
        Err(words)
    }
}
