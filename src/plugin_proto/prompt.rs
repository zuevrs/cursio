//! What a plugin asks a person (`ui.input`, `ui.pick`, b2918): the words of the question, the list to choose from, and what comes back.
//!
//! A plugin that needs a word from the person (a command that wants an argument, a task that needs to know which one of several) sends the host a request and waits for its answer, as
//! it waits for any other: the answer is a result, or an error whose `code` is one of six reasons (`PromptReason`). The question is drawn in the one search of every window that can
//! draw it, one question at a time, and the first window that answers is the answer; the others close theirs.
//!
//! Everything a plugin says here is cut and made plain on the way in (`PromptSpec::read`), so that the windows are told a question that is already fit to be shown, and what a window
//! says back is held to what was asked (`PromptSpec::answer`): a plugin never gets an id that it did not offer.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// How long a question waits for an answer when the plugin gives no `timeout`, in seconds.
pub const TIMEOUT_DEFAULT: u64 = 300;
/// The longest a question may wait, in seconds: a larger `timeout` is held to this.
pub const TIMEOUT_MOST: u64 = 3600;
/// How many items a list may have.
pub const ITEMS_MOST: usize = 2000;
/// The longest title, subtitle, placeholder and confirm word, in characters: what is longer is cut with an ellipsis.
pub const WORDS_MOST: usize = 200;
/// The longest `detail` of an item, in characters.
pub const DETAIL_MOST: usize = 400;
/// The longest id of an item, in characters. An id is the plugin's own word and is never cut: a longer one is refused.
pub const ID_MOST: usize = 200;
/// The most that a typed answer or a preset `value` holds, in characters.
pub const TEXT_MOST: usize = 4096;
/// The longest name of an icon, in characters.
const ICON_MOST: usize = 40;

/// Why a question ended with no answer: the six words that a plugin reads in the `code` of the error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptReason {
    /// The person closed the question, in a window, without an answer.
    Cancelled,
    /// The time ran out (`timeout`) and no one answered.
    Timeout,
    /// No window is attached to the server, so there is no one to ask.
    NoClient,
    /// Windows are attached but none of them is new enough to draw a question, or the plugin is of a kind that cannot wait for one.
    Unsupported,
    /// Another question is open: one at a time.
    Busy,
    /// A window sent an answer that does not fit the question.
    Failed,
}

impl PromptReason {
    /// All six, in the order that the documents list them: what a test reads.
    #[cfg(test)]
    pub const ALL: [PromptReason; 6] =
        [PromptReason::Cancelled, PromptReason::Timeout, PromptReason::NoClient, PromptReason::Unsupported, PromptReason::Busy, PromptReason::Failed];

    /// The word of the protocol: the `code` of the error that a plugin is answered with.
    pub fn word(self) -> &'static str {
        match self {
            PromptReason::Cancelled => "cancelled",
            PromptReason::Timeout => "timeout",
            PromptReason::NoClient => "no_client",
            PromptReason::Unsupported => "unsupported",
            PromptReason::Busy => "busy",
            PromptReason::Failed => "failed",
        }
    }

    /// The sentence that goes with the word, for a plugin's log.
    pub fn sentence(self) -> &'static str {
        match self {
            PromptReason::Cancelled => "the person closed the question",
            PromptReason::Timeout => "no one answered in time",
            PromptReason::NoClient => "no window is attached to ask",
            PromptReason::Unsupported => "no window here can draw a question, or this plugin cannot wait for one",
            PromptReason::Busy => "another question is open",
            PromptReason::Failed => "the answer did not fit the question",
        }
    }
}

/// One row of a list to choose from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptItem {
    /// What the answer names it by: the plugin's own word, never shown as it is when there is a title.
    pub id: String,
    #[serde(default)]
    pub title: String,
    /// The quiet line under the title.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subtitle: String,
    /// More words, after the subtitle on the quiet line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// The name of a picture (`check`, `folder`, ...): a name that is not known is a plain one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// The row is ticked (or, with one answer, lit) to begin with.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub selected: bool,
    /// A line that is only read: it is no choice, the keys do not stop on it, and it answers nothing. The window draws it as a line over the rows (the facts of an Automation that an agent asks for). A
    /// window of an older build lists it as a row; taking that row is an answer that is not a yes, so nothing is done.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
    /// With one answer, ⌘↵ takes this row whichever row the keys are on, and ↵ takes the row that is lit: the line under the rows says what each key does. A plugin's list has none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quick: bool,
}

/// What `ui.pick` adds to a question: the list, and whether one or many may be taken and whether words of the person's own may stand in place of an item.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickSpec {
    pub items: Vec<PromptItem>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multiple: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_other: bool,
}

/// A question as the plugin asked it and as a window is told it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptSpec {
    /// What is asked: one line.
    pub title: String,
    /// What the line says while it is empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub placeholder: String,
    /// What the line holds to begin with: for `ui.pick` it is what is typed in the search of the list.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub value: String,
    /// What Enter does, in a word or two (`Rename`): the hint says it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub confirm: String,
    /// How many seconds the question waits for an answer: already held to `TIMEOUT_MOST`.
    #[serde(default)]
    pub timeout: u64,
    /// Set for `ui.pick`: the list. A question with none is a line of text (`ui.input`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<PickSpec>,
}

/// What a person gave, as a window says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PromptAnswer {
    /// The line of `ui.input`.
    Text { value: String },
    /// The rows taken in `ui.pick`, by id, and the words typed in place of a row when the question allowed them.
    Picked {
        #[serde(default)]
        ids: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
    /// The person closed the question: Esc, or the card was taken by something else.
    Cancelled,
}

/// A plain one-line text for a person to read, cut to `most` characters (`program_status::shown`).
fn words(object: &serde_json::Map<String, Value>, key: &str, most: usize) -> Result<String, String> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(text)) => Ok(crate::program_status::shown(text, most)),
        Some(_) => Err(format!("`{key}` is a string")),
    }
}

/// A text that stays as it was written but for what cannot be on one line (a control character is a space), cut to `TEXT_MOST` characters between whole clusters.
fn line_of(text: &str) -> String {
    let flat: String = text.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    crate::graphemes::head(&flat, TEXT_MOST).to_string()
}

fn flag(object: &serde_json::Map<String, Value>, key: &str) -> Result<bool, String> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(on)) => Ok(*on),
        Some(_) => Err(format!("`{key}` is true or false")),
    }
}

impl PromptItem {
    fn read(at: usize, raw: &Value) -> Result<PromptItem, String> {
        let number = at + 1;
        match raw {
            // A word alone is a row that says itself.
            Value::String(text) => {
                let id = text.trim();
                if id.is_empty() {
                    return Err(format!("item {number} is empty"));
                }
                if id.chars().count() > ID_MOST {
                    return Err(format!("the id of item {number} is longer than {ID_MOST} characters"));
                }
                Ok(PromptItem { id: id.to_string(), title: crate::program_status::shown(id, WORDS_MOST), ..PromptItem::default() })
            }
            Value::Object(object) => {
                let id = match object.get("id") {
                    Some(Value::String(id)) if !id.trim().is_empty() => id.trim().to_string(),
                    _ => return Err(format!("item {number} has no `id`, a string")),
                };
                if id.chars().count() > ID_MOST {
                    return Err(format!("the id of item {number} is longer than {ID_MOST} characters"));
                }
                let title = words(object, "title", WORDS_MOST).map_err(|why| format!("item {number}: {why}"))?;
                let title = if title.is_empty() { crate::program_status::shown(&id, WORDS_MOST) } else { title };
                let subtitle = words(object, "subtitle", WORDS_MOST).map_err(|why| format!("item {number}: {why}"))?;
                let detail = words(object, "detail", DETAIL_MOST).map_err(|why| format!("item {number}: {why}"))?;
                let icon = words(object, "icon", ICON_MOST).map_err(|why| format!("item {number}: {why}"))?;
                let selected = flag(object, "selected").map_err(|why| format!("item {number}: {why}"))?;
                Ok(PromptItem { id, title, subtitle, detail, icon, selected, ..PromptItem::default() })
            }
            _ => Err(format!("item {number} is a string or an object with an `id`")),
        }
    }

    /// The quiet line under the title: the subtitle, then the detail.
    pub fn quiet_line(&self) -> String {
        match (self.subtitle.is_empty(), self.detail.is_empty()) {
            (true, true) => String::new(),
            (false, true) => self.subtitle.clone(),
            (true, false) => self.detail.clone(),
            (false, false) => format!("{} \u{b7} {}", self.subtitle, self.detail),
        }
    }
}

impl PromptSpec {
    /// Reads the parameters of `ui.input` (`pick` false) or `ui.pick` (`pick` true). What is wrong is said in a sentence that names it, for the plugin's `bad_params`.
    pub fn read(pick: bool, params: &Value) -> Result<PromptSpec, String> {
        let Some(object) = params.as_object() else {
            return Err("the parameters are an object with a `title`".to_string());
        };
        let title = words(object, "title", WORDS_MOST)?;
        if title.is_empty() {
            return Err("missing string parameter `title`, the question".to_string());
        }
        let timeout = match object.get("timeout") {
            None | Some(Value::Null) => TIMEOUT_DEFAULT,
            Some(Value::Number(seconds)) => match seconds.as_f64() {
                Some(seconds) if seconds >= 1.0 => (seconds.ceil() as u64).min(TIMEOUT_MOST),
                _ => return Err("`timeout` is a number of seconds, 1 or more".to_string()),
            },
            Some(_) => return Err("`timeout` is a number of seconds, 1 or more".to_string()),
        };
        let value = match object.get("value") {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(text)) => line_of(text),
            Some(_) => return Err("`value` is a string".to_string()),
        };
        let pick = if pick {
            let multiple = flag(object, "multiple")?;
            let allow_other = flag(object, "allow_other")?;
            let items = match object.get("items") {
                Some(Value::Array(list)) => list,
                _ => return Err("missing array parameter `items`, the list to choose from".to_string()),
            };
            if items.len() > ITEMS_MOST {
                return Err(format!("`items` has {} items (at most {ITEMS_MOST} allowed)", items.len()));
            }
            if items.is_empty() && !allow_other {
                return Err("`items` is empty: with nothing to choose from the person can only type, and `allow_other` is off".to_string());
            }
            let mut read = Vec::with_capacity(items.len());
            let mut seen = std::collections::HashSet::new();
            for (at, raw) in items.iter().enumerate() {
                let item = PromptItem::read(at, raw)?;
                if !seen.insert(item.id.clone()) {
                    return Err(format!("two items have the id `{}`", crate::program_status::shown(&item.id, 40)));
                }
                read.push(item);
            }
            Some(PickSpec { items: read, multiple, allow_other })
        } else {
            None
        };
        Ok(PromptSpec {
            title,
            placeholder: words(object, "placeholder", WORDS_MOST)?,
            value,
            confirm: words(object, "confirm", WORDS_MOST)?,
            timeout,
            pick,
        })
    }

    /// What a plugin is answered when `given` is what a window said: the result for a question that was answered, or the reason that it was not. The answer is held to the question: an id
    /// that was not offered is dropped, one answer only is taken when many were not allowed, and typed words only when the question allowed them.
    pub fn answer(&self, given: &PromptAnswer) -> Result<Value, PromptReason> {
        match (given, &self.pick) {
            (PromptAnswer::Cancelled, _) => Err(PromptReason::Cancelled),
            (PromptAnswer::Text { value }, None) => Ok(json!({ "value": line_of(value) })),
            (PromptAnswer::Picked { ids, text }, Some(pick)) => {
                let mut taken: Vec<&str> = Vec::new();
                for id in ids {
                    if pick.items.iter().any(|item| item.id == *id) && !taken.contains(&id.as_str()) {
                        taken.push(id);
                    }
                }
                if !pick.multiple {
                    taken.truncate(1);
                }
                let text = text.as_deref().map(line_of).filter(|text| pick.allow_other && !text.trim().is_empty());
                let mut result = json!({ "ids": taken });
                if let Some(text) = text {
                    result["text"] = Value::String(text);
                }
                Ok(result)
            }
            // A window that says text to a list, or a list to a line, is not the window that was told the question.
            _ => Err(PromptReason::Failed),
        }
    }
}

#[cfg(test)]
#[path = "prompt_tests.rs"]
mod tests;
