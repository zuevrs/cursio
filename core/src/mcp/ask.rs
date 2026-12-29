//! The tool that puts a question to the person (`ask_user_question`, build88 h4): what it takes, what it answers, and who is asked.
//!
//! Cursio gives it to an agent whose card says that it has no question tool of its own (`VendorSpec::lacks_question_tool`; dsh's ACP profile has
//! none: its model called a tool that was not there, was told `unknown tool` and went on without the answer). It is listed by the door that the
//! Thread opens for such an agent (`mcp_http`), the one way in that leads back to the Thread. `cursio mcp` runs on its own, away from the
//! Thread, and has no one to ask, so it never lists this tool. The question reaches the person as the card that the questions of other agents
//! are, and the call waits for the person for as long as the turn runs. An agent may have a question tool of its own in one mode and none in
//! another (Codex's `request_user_input` is its Plan mode's), so the words that a model reads for the tool say which tool is whose: where the
//! card names the tool and its mode they say so (`listed_for`, fix193 t1), and where it does not they say to use its own first (`listed`).
//!
//! A client gives up a call that waits too long (dsh does at 60 s: its call is cut and its model is told an error), so the door gives a call a
//! HOLD (`mcp_http::HOLD`). A question that is still unanswered when the hold ends is not given up: the call ends with a RESULT that asks the agent
//! to call the tool again with the same questions (`PENDING`), the question stays on the person's screen as the very same card, and the next call
//! that has the same content (`held_key`) takes it up where it was left. An answer that comes while no call waits is kept for that next call.

use super::Cancel;
use serde_json::{Value, json};
use std::time::Duration;

/// The name of the tool.
pub const NAME: &str = "ask_user_question";

/// How many questions one call may put, and how many answers one question may offer: a card that holds a hundred rows is no card, so what is
/// over is told to the agent, never cut quietly.
pub const MOST_QUESTIONS: usize = 8;
pub const MOST_OPTIONS: usize = 12;
/// How long the words are, in letters: the id of a question, the header over it, the question, an answer's label and what is said of it.
const MOST_ID: usize = 64;
const MOST_HEADER: usize = 40;
const MOST_QUESTION: usize = 600;
const MOST_LABEL: usize = 120;
const MOST_ABOUT: usize = 240;

/// What the call returns when the person goes by every question without answering one: a tool result, not an error, for the person chose it.
const SKIPPED: &str = "{\"answers\":[],\"skipped\":true}";

/// What a call returns when the hold of the door ended and the person has not answered yet: a tool result, not an error, for nothing went wrong.
/// The question stays on the person's screen. The words tell the agent what to do, and what not to: another question would close this one.
pub const PENDING: &str = "{\"answers\":[],\"pending\":true,\"call_again\":true,\"note\":\"The person has not answered yet. Call ask_user_question again with the same arguments to go on waiting; do not ask anything else meanwhile.\"}";

/// What a call of this tool is told if its asker answered with the values of a request for secrets: a fault of the asker, never of the agent.
const NOT_A_QUESTION: &str = "the answer was not one of a question";

/// One answer that a question offers: the words to choose it by, and a line of what it means.
#[derive(Debug, Clone, PartialEq)]
pub struct Opt {
    pub label: String,
    pub about: String,
}

/// One question, as the tool takes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub id: String,
    /// A word or two over the question (the card's head).
    pub header: String,
    pub question: String,
    pub options: Vec<Opt>,
    /// More than one answer may be chosen.
    pub multi: bool,
}

/// What the person gave to one question: the labels of the answers they chose, and the words of their own.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub id: String,
    pub selected: Vec<String>,
    pub custom: Option<String>,
}

/// What came of putting the questions to the person.
#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    /// An answer for each question, in the order they were put.
    Answers(Vec<Answer>),
    /// The person went by them: no answer, and not an error.
    Skipped,
    /// The hold ended and the person has not answered: the question is kept as it is, and the agent is asked to call again (`PENDING`).
    Pending,
    /// The person gave the values of a request for secrets (`secret::NAME`) and they were written to `file`: the NAMES that were stored, and never a value. The
    /// answer of `ask_user_question` is never this; the answer of `request_secret` is nothing else when it is one.
    Stored { file: String, names: Vec<String> },
}

/// A question tool that an agent has of its own in ONE of its modes only, as its card says it (`VendorAcpQuirks::question_tool_in_one_mode`,
/// fix193 t1, b817): Codex has `request_user_input` in its Plan mode and none in its Default mode. A model in the Default mode that is told
/// `use your question tool` takes the words for the tool that is not there and writes its question in a paragraph (a real Codex did, three runs
/// of three on 2026-11-04), so the words of this tool say which tool is whose, in which mode (`listed_for`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OneModeTool {
    /// What the agent's model calls its own tool.
    pub tool: &'static str,
    /// The one mode that has it, in the agent's own word (`Plan`): the words say `the Plan mode`.
    pub mode: &'static str,
}

/// Who a question is put to. The Thread's engine is one: it shows the card, and gives back what the person gave.
pub trait Asker: Send + Sync + std::fmt::Debug {
    /// The question tool that the agent of this Thread has of its own in one mode only, where its card says so: what the words of this tool say of
    /// which tool is whose. None where the card says nothing of the kind (dsh), and for an asker that is not a Thread's: the words are the
    /// ones that were always there.
    fn own_question_tool(&self) -> Option<OneModeTool> {
        None
    }

    /// Puts the questions to the person and waits for them. `cancel` is raised when the call is taken back (the client hung up, or said that
    /// it cancels it): an asker that sees it takes the call away from the question, which the person goes on seeing for a while (a call that is
    /// given the same questions again takes it up), and answers with the words of why this call has no answer.
    ///
    /// `hold` is how long the call may wait before it ends with `Said::Pending`: the door gives one, so that a client that gives up a call
    /// after a minute is never the one to end it. None waits for as long as the turn runs, as a call always did.
    fn ask(&self, questions: &[Question], cancel: &Cancel, hold: Option<Duration>) -> Result<Said, String>;

    /// Whether this asker puts questions to the person (`NAME`). The Thread's engine does, except for an agent that asks its own (OpenCode 2 and the unified Cursor Agent put
    /// their questions as a request that the card shows): its model is told of one question tool, its own, and this one is neither listed nor served for it. The tool that
    /// asks for a secret is a matter of its own (`takes_secrets`), so such an agent has that one alone.
    fn takes_questions(&self) -> bool {
        true
    }

    /// Whether this asker can put a request for secrets to the person (`secret::NAME`) and write what they give to a file of the project: the Thread's engine
    /// can, for a Thread whose door is listened to. The tool is listed only where it can.
    fn takes_secrets(&self) -> bool {
        false
    }

    /// Puts the request for secrets to the person and waits, as `ask` does for questions: the answer is `Said::Stored` with the names that were written, or
    /// `Said::Skipped` when the person said no, or `Said::Pending` at the end of the hold. What the person typed is written to the file by the asker and goes
    /// nowhere else, so that no value is ever in what comes back.
    fn secrets(&self, request: &super::secret::Request, cancel: &Cancel, hold: Option<Duration>) -> Result<Said, String> {
        let _ = (request, cancel, hold);
        Err("this server cannot ask the person for a secret".to_string())
    }
}

/// The tool, as `tools/list` shows it where the agent's card says nothing of a question tool of one mode: the words that were always there. The
/// Thread's address asks `listed_for` (it has the card's word), so only the tests that pin the old words ask for this one.
#[cfg(any(test, test_support))]
pub fn listed() -> Value {
    listed_for(None)
}

/// The words that say which question tool is whose. An agent that has one of its own in every mode is never given this tool, so the words are
/// for one that has none, or one in one mode only: where the card says which tool and which mode (`one_mode`) the words name both, send a model
/// that is in that mode to its own tool and every other mode to this one, and say that this is the answer to `use your question tool` (the
/// model of a real Codex took that for the tool that was not there). Where the card says nothing, the words are the old ones, and they send a
/// model to a tool of its own first, wherever it has one.
fn whose_tool(one_mode: Option<&OneModeTool>) -> String {
    match one_mode {
        None => "If you have a question tool of your own that asks the person (for example AskUserQuestion or request_user_input), use that one: \
            this tool is only for when you have none. "
            .to_string(),
        Some(OneModeTool { tool, mode }) => format!(
            "{tool} is your own question tool in the {mode} mode only: there, use that one. In every other mode you have no question tool of \
            your own, and this is the question tool: use it when the person tells you to use a question tool, and whenever you want to put them \
            a question, instead of writing the question in your answer. "
        ),
    }
}

/// The tool, as `tools/list` shows it for an agent whose card says `one_mode` of its own question tool.
pub fn listed_for(one_mode: Option<&OneModeTool>) -> Value {
    json!({
        "name": NAME,
        "title": "Ask the person",
        "description": format!(
            "Ask the person you are working with one or more questions and wait for their answers. {}\
            Use it when a decision or a fact is theirs to give and you cannot find it out yourself: which of several ways to take, what they \
            prefer, what a name or a value should be. Give each question a short id, the question as a full sentence, and 2 to 4 answers to \
            choose from, each with a short label and a line on what it means. The person may also write an answer of their own. The call returns \
            after they have answered; do not call it for what you can read in the project.",
            whose_tool(one_mode)
        ),
        "inputSchema": {
            "type": "object",
            "properties": {
                "questions": {
                    "type": "array",
                    "description": "The questions, up to 8; the person sees them one after the other.",
                    "minItems": 1,
                    "maxItems": MOST_QUESTIONS,
                    "items": {
                        "type": "object",
                        "properties": {
                            "id": {"type": "string", "description": "A short name of the question; the answer carries it."},
                            "question": {"type": "string", "description": "The question, as a full sentence."},
                            "header": {"type": "string", "description": "One or two words shown over the question."},
                            "options": {
                                "type": "array",
                                "description": "The answers to choose from, up to 12.",
                                "minItems": 1,
                                "maxItems": MOST_OPTIONS,
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "label": {"type": "string", "description": "The answer, in a few words."},
                                        "description": {"type": "string", "description": "A line on what choosing it means."}
                                    },
                                    "required": ["label"]
                                }
                            },
                            "multiSelect": {"type": "boolean", "description": "True when the person may choose more than one answer."}
                        },
                        "required": ["id", "question", "options"]
                    }
                }
            },
            "required": ["questions"]
        },
        "annotations": {
            "title": "Ask the person",
            "readOnlyHint": true,
            "destructiveHint": false,
            "idempotentHint": false,
            "openWorldHint": false,
        },
    })
}

/// The call, as the server answers it: the questions are read (and refused in words that say what to mend), put to `asker`, and what comes is
/// said as the tool's result. An answer is `{"answers": [{"id", "selected": [labels], "custom": words}]}`; the person's own words are
/// `custom`, and there is none when they gave none.
pub(super) fn call(asker: &dyn Asker, arguments: &Value, cancel: &Cancel, hold: Option<Duration>) -> Value {
    let questions = match questions_of(arguments) {
        Ok(questions) => questions,
        Err(words) => return super::said(&format!("{NAME}: {words}"), true),
    };
    match asker.ask(&questions, cancel, hold) {
        Ok(Said::Answers(answers)) => super::said(&answers_text(&answers), false),
        Ok(Said::Skipped) => super::said(SKIPPED, false),
        Ok(Said::Pending) => super::said(PENDING, false),
        // The answer of a request for secrets is never the answer of a question: said as the fault that it is, and with no word of what it held.
        Ok(Said::Stored { .. }) => super::said(&format!("{NAME}: {NOT_A_QUESTION}"), true),
        Err(words) => super::said(&format!("{NAME}: {words}"), true),
    }
}

/// What two calls have in common when the second is the first asked again: the id of each question, its words, the label of each option and
/// whether more than one may be chosen, all as the tool read them (so a stray control sign or a space at an end does not make two calls). What is
/// not in it: the header over a question and what is said of an option. A model that words those a little otherwise when it calls again still
/// means the same question, and the person has the card they have been looking at.
pub fn held_key(questions: &[Question]) -> String {
    let listed: Vec<Value> = questions
        .iter()
        .map(|question| {
            let labels: Vec<&str> = question.options.iter().map(|option| option.label.as_str()).collect();
            json!([question.id, question.question, labels, question.multi])
        })
        .collect();
    Value::Array(listed).to_string()
}

/// What the agent is told of the answers: one line of JSON.
pub fn answers_text(answers: &[Answer]) -> String {
    let listed: Vec<Value> = answers
        .iter()
        .map(|answer| {
            let mut entry = json!({"id": answer.id, "selected": answer.selected});
            if let Some(words) = &answer.custom {
                entry["custom"] = json!(words);
            }
            entry
        })
        .collect();
    json!({"answers": listed}).to_string()
}

/// The questions that a call carries, or the words of what is wrong with them, said to the agent that made the call. Nothing is cut quietly:
/// a question that is too long is refused, so that what the person reads is what the agent wrote.
pub fn questions_of(arguments: &Value) -> Result<Vec<Question>, String> {
    let Some(list) = arguments.get("questions").and_then(Value::as_array) else {
        return Err("it needs `questions`, a list of questions, each with an id, the question and its options".to_string());
    };
    if list.is_empty() {
        return Err("it needs at least one question".to_string());
    }
    if list.len() > MOST_QUESTIONS {
        return Err(format!("it takes up to {MOST_QUESTIONS} questions at a time, and {} were given", list.len()));
    }
    let mut questions: Vec<Question> = Vec::new();
    for (at, item) in list.iter().enumerate() {
        let number = at + 1;
        let Some(item) = item.as_object() else {
            return Err(format!("question {number} is not an object with an id, the question and its options"));
        };
        let id = words(item.get("id"), MOST_ID).ok_or_else(|| format!("question {number} needs an `id`, a short name of up to {MOST_ID} letters"))?;
        if questions.iter().any(|before| before.id == id) {
            return Err(format!("two questions have the id `{id}`; each needs its own"));
        }
        let question = words(item.get("question"), MOST_QUESTION)
            .ok_or_else(|| format!("question `{id}` needs `question`, the words to ask (up to {MOST_QUESTION} letters)"))?;
        let header = optional(item.get("header"), MOST_HEADER)
            .ok_or_else(|| format!("the `header` of question `{id}` is not words of up to {MOST_HEADER} letters"))?;
        let Some(offered) = item.get("options").and_then(Value::as_array) else {
            return Err(format!("question `{id}` needs `options`, the answers to choose from"));
        };
        if offered.is_empty() {
            return Err(format!("question `{id}` has no options to choose from; give it 2 to 4 answers"));
        }
        if offered.len() > MOST_OPTIONS {
            return Err(format!("question `{id}` has {} options and the most is {MOST_OPTIONS}", offered.len()));
        }
        let mut options: Vec<Opt> = Vec::new();
        for (place, option) in offered.iter().enumerate() {
            let label = words(option.get("label"), MOST_LABEL)
                .ok_or_else(|| format!("option {} of question `{id}` needs a `label` of up to {MOST_LABEL} letters", place + 1))?;
            if options.iter().any(|before| before.label == label) {
                return Err(format!("question `{id}` has two options named `{label}`; each needs its own words"));
            }
            let about = optional(option.get("description"), MOST_ABOUT)
                .ok_or_else(|| format!("the `description` of option `{label}` of question `{id}` is not words of up to {MOST_ABOUT} letters"))?;
            options.push(Opt { label, about });
        }
        let multi = ["multiSelect", "multi_select", "allowMultiple"].iter().any(|key| item.get(*key).and_then(Value::as_bool) == Some(true));
        questions.push(Question { id, header, question, options, multi });
    }
    Ok(questions)
}

/// Words that were given, made safe to show: nothing that moves the cursor or changes the colours on a screen (a control sign other than a
/// line break is taken out), and trimmed.
fn clean(text: &str) -> String {
    text.chars().filter(|sign| !sign.is_control() || *sign == '\n').collect::<String>().trim().to_string()
}

/// Words that must be there: none at all when what was given is not text, is empty once it is clean, or is longer than `most` letters.
fn words(given: Option<&Value>, most: usize) -> Option<String> {
    let text = clean(given?.as_str()?);
    (!text.is_empty() && text.chars().count() <= most).then_some(text)
}

/// Words that may be left out: empty where they are, and none at all (an error) where they are not text or are longer than `most` letters.
pub(super) fn optional(given: Option<&Value>, most: usize) -> Option<String> {
    match given {
        None | Some(Value::Null) => Some(String::new()),
        Some(Value::String(text)) => Some(clean(text)).filter(|text| text.chars().count() <= most),
        Some(_) => None,
    }
}
