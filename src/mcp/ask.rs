//! The tool that puts a question to the person (`ask_user_question`, build88 h4): what it takes, what it answers, and who is asked.
//!
//! Cursio gives it to an agent whose card says that it has no question tool of its own (`VendorSpec::lacks_question_tool`; dsh's ACP profile has
//! none: its model called a tool that was not there, was told `unknown tool` and went on without the answer). It is listed by the door that the
//! Thread opens for such an agent (`mcp_http`), the one way in that leads back to the Thread. `cursio mcp` runs on its own, away from the
//! Thread, and has no one to ask, so it never lists this tool. The question reaches the person as the card that the questions of other agents
//! are, and the call waits for the person for as long as the turn runs.

use super::Cancel;
use serde_json::{Value, json};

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
}

/// Who a question is put to. The Thread's engine is one: it shows the card, and gives back what the person gave.
pub trait Asker: Send + Sync + std::fmt::Debug {
    /// Puts the questions to the person and waits for them. `cancel` is raised when the call is taken back (the client hung up, or said that
    /// it cancels it): an asker that sees it takes its questions away from the person and answers with the words of why there is no answer.
    fn ask(&self, questions: &[Question], cancel: &Cancel) -> Result<Said, String>;
}

/// The tool, as `tools/list` shows it.
pub fn listed() -> Value {
    json!({
        "name": NAME,
        "title": "Ask the person",
        "description": "Ask the person you are working with one or more questions and wait for their answers. Use it when a decision or a fact is \
            theirs to give and you cannot find it out yourself: which of several ways to take, what they prefer, what a name or a value should be. \
            Give each question a short id, the question as a full sentence, and 2 to 4 answers to choose from, each with a short label and a line \
            on what it means. The person may also write an answer of their own. The call returns after they have answered; do not call it for what \
            you can read in the project.",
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
pub(super) fn call(asker: &dyn Asker, arguments: &Value, cancel: &Cancel) -> Value {
    let questions = match questions_of(arguments) {
        Ok(questions) => questions,
        Err(words) => return super::said(&format!("{NAME}: {words}"), true),
    };
    match asker.ask(&questions, cancel) {
        Ok(Said::Answers(answers)) => super::said(&answers_text(&answers), false),
        Ok(Said::Skipped) => super::said(SKIPPED, false),
        Err(words) => super::said(&format!("{NAME}: {words}"), true),
    }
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
fn optional(given: Option<&Value>, most: usize) -> Option<String> {
    match given {
        None | Some(Value::Null) => Some(String::new()),
        Some(Value::String(text)) => Some(clean(text)).filter(|text| text.chars().count() <= most),
        Some(_) => None,
    }
}
