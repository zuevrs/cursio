use super::*;

// ---- what it asks of the user ---------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
    Other,
}

impl Way {
    /// What the protocol calls it, which is what a window is told (`chat::Shape::ways`).
    pub fn word(self) -> &'static str {
        match self {
            Way::AllowOnce => "allow_once",
            Way::AllowAlways => "allow_always",
            Way::RejectOnce => "reject_once",
            Way::RejectAlways => "reject_always",
            Way::Other => "other",
        }
    }
}

/// One of the answers the agent offers to a permission.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub way: Way,
}

/// How many lines of a command that asks to be run are told to a window; `cap` keeps the first few and the last few of them.
const MOST_COMMAND_LINES: usize = 40;

/// A permission the agent asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    /// The call it is about.
    pub call: String,
    pub title: String,
    pub kind: String,
    /// What it is to do, to be looked at before it is allowed.
    pub details: Vec<Detail>,
    pub offers: Vec<Offer>,
    pub pictures: Vec<crate::chat::AskPicture>,
    /// The file that the call is on, when it is a call on a file and nothing of the ask says which: not its question, and no line of its
    /// details (`file_unsaid`). A window shows it as the dim line under the question; it is for the eyes only and is no part of what a
    /// remembered permission is decided by (`govern::category` reads the details).
    pub path: Option<String>,
}

/// The kinds of call that are on one file: what a person reads, writes, deletes or moves.
fn is_on_a_file(kind: &str) -> bool {
    matches!(kind, "read" | "edit" | "delete" | "move")
}

/// The file of a call on a file that its ask does not name (b628). An agent that words a call as a phrase (`Read File`, `Delete File`) puts
/// the file in the places of the call only, and a card that said `Read File?` over nothing gave a person no way to tell a source file from a key.
/// None where the title already says the file, or a line of the details is the file (a change is shown as a diff under its file).
fn file_unsaid(kind: &str, title: &str, details: &[Detail], file: Option<String>) -> Option<String> {
    let file = file.filter(|_| is_on_a_file(kind))?;
    if says_file(title, &file) || details.iter().any(|detail| matches!(detail, Detail::File(_))) {
        return None;
    }
    Some(cut(&file, MOST_LINE))
}

/// Whether a title has the file as one of its words: the whole path or its name, as `Read src/main.rs` and `Edit `main.rs`:10-20` have it. A
/// quote or a bracket round the word, a mark that ends a sentence after it and the lines that follow it are not part of it. A name of one letter
/// is not found in the letters of `Read File`: it is a word or it is not there.
fn says_file(title: &str, file: &str) -> bool {
    let name = file.rsplit('/').find(|part| !part.is_empty()).unwrap_or(file);
    title.split_whitespace().any(|word| {
        let word = word.trim_start_matches(['`', '\'', '"', '(']).trim_end_matches(['`', '\'', '"', ')', ',', '?', '.']);
        let word = word.split(':').next().unwrap_or(word);
        word == file || word == name || word.strip_suffix(name).is_some_and(|front| front.ends_with('/'))
    })
}

impl Ask {
    /// What a `session/request_permission` asks. The call it is about may
    /// not have been told of yet, or told of in part: what it says is added
    /// to what is known.
    pub fn of(params: &Value, transcript: &mut Transcript) -> (Ask, Vec<Draw>) {
        let call = params.get("toolCall").cloned().unwrap_or(Value::Null);
        let draws = if text(&call, "toolCallId").is_some() {
            transcript.tool_call(&call)
        } else {
            Vec::new()
        };
        let known = text(&call, "toolCallId").and_then(|id| transcript.tools.get_mut(id));
        let (title, kind, details, pictures, path) = match known {
            Some(tool) => {
                let mut details = Vec::new();
                // A command of several lines is told line by line, so that a window can show the first few and keep the rest to open.
                if tool.kind == "execute"
                    && let Some(command) = tool.input.as_ref().and_then(command_of)
                {
                    let lines: Vec<&str> = command.lines().take(MOST_COMMAND_LINES).collect();
                    if lines.is_empty() {
                        details.push(Detail::Output("$ ".to_string()));
                    }
                    for (at, line) in lines.into_iter().enumerate() {
                        details.push(Detail::Output(if at == 0 { format!("$ {}", cut(line, MOST_LINE)) } else { cut(line, MOST_LINE) }));
                    }
                }
                let (more, pictures) = ask_details_of(&tool.content);
                details.extend(more);
                let path = file_unsaid(&tool.kind, &tool.title, &details, tool.named_file());
                (tool.title.clone(), tool.kind.clone(), cap(details), pictures, path)
            }
            None => ("a tool call".to_string(), "other".to_string(), Vec::new(), Vec::new(), None),
        };
        let offers = params
            .get("options")
            .and_then(Value::as_array)
            .map(|options| {
                options
                    .iter()
                    .filter_map(|option| {
                        Some(Offer {
                            id: text(option, "optionId")?.to_string(),
                            name: text(option, "name").unwrap_or("?").to_string(),
                            way: match text(option, "kind") {
                                Some("allow_once") => Way::AllowOnce,
                                Some("allow_always") => Way::AllowAlways,
                                Some("reject_once") => Way::RejectOnce,
                                Some("reject_always") => Way::RejectAlways,
                                _ => Way::Other,
                            },
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let call = text(&call, "toolCallId").unwrap_or_default().to_string();
        (Ask { call, title, kind, details, offers, pictures, path }, draws)
    }

    /// The answer that allows just this.
    fn allowing(&self) -> Option<usize> {
        [Way::AllowOnce, Way::AllowAlways]
            .iter()
            .find_map(|way| self.offers.iter().position(|offer| offer.way == *way))
    }

    /// The answer that refuses just this.
    pub(super) fn rejecting(&self) -> Option<usize> {
        [Way::RejectOnce, Way::RejectAlways]
            .iter()
            .find_map(|way| self.offers.iter().position(|offer| offer.way == *way))
    }
}

impl Approve {
    /// Which answer to give without asking, if one is.
    pub(super) fn allows(self, ask: &Ask) -> Option<usize> {
        match self {
            Approve::Ask => None,
            Approve::All => ask.allowing(),
            Approve::Read if matches!(ask.kind.as_str(), "read" | "search" | "think" | "fetch") => {
                ask.allowing()
            }
            Approve::Read => None,
        }
    }
}

pub(super) fn selected(ask: &Ask, at: usize) -> Value {
    json!({"outcome": {"outcome": "selected", "optionId": ask.offers[at].id}})
}

pub(super) fn cancelled() -> Value {
    json!({"outcome": {"outcome": "cancelled"}})
}
