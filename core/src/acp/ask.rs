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

/// How many lines of a command that asks to be run are told to a window; `cap` keeps the first few and the last few of them, and the lines past
/// these are counted as left out (`Detail::Left`), so that a command of a hundred lines never reads as one of forty.
const MOST_COMMAND_LINES: usize = 40;

/// How many characters of a plan are told to a window: some 150 lines of a plan that is written for a person to read, more than a card is
/// opened to, and in the worst case of four bytes to a character still a good way under the `osc::REPORT_LIMIT` that a window takes an event
/// of (it drops a longer one and the agent would wait for an answer to a card that never came). A plan that is longer is cut at the end of a
/// line and the cut is said (`plan_of`).
const MOST_PLAN_CHARS: usize = 12_000;

/// The plan that a call of the kind `switch_mode` brings, as the agent wrote it (Markdown, every blank line and indent kept): what the
/// agent asks to be allowed to leave planning with. The one place that every agent's plan is read, so that a window sets it one way: Claude
/// Code gives it as the text of the call and as its `rawInput.plan`, Codex only as `rawInput.plan` (and says the same words as a message just
/// before). The agent's own `plan` is the one that is read first, the text of the call when there is none. None for a call that is of
/// another kind, or has no words in either place; the ordinary `details` of the ask (which drop the blank lines) stay as they were.
pub(super) fn plan_of(tool: &Tool) -> Option<String> {
    if tool.kind != "switch_mode" {
        return None;
    }
    let own = tool.input.as_ref().and_then(|input| text(input, "plan")).map(str::to_string);
    let plan = own.filter(|plan| !plan.trim().is_empty()).or_else(|| {
        let told: Vec<String> = tool
            .content
            .iter()
            .filter(|entry| text(entry, "type") == Some("content"))
            .map(|entry| block_text(entry.get("content")))
            .filter(|block| !block.trim().is_empty())
            .collect();
        (!told.is_empty()).then(|| told.join("\n\n"))
    })?;
    Some(cut_plan(plan.trim_end(), MOST_PLAN_CHARS))
}

/// The plan of a call that asks to leave planning and carries none but names the file that holds it in its title (`VendorAcpQuirks::plan_file_of_approval`; SEEN on Gemini CLI, whose `exit_plan_mode` asks
/// after a `write_file` of the plan): the words that this session's own last write to that file left, as the transcript holds the call that wrote them and never from the disk, cut as every plan is, and
/// the call's title with no path in it. None for an agent whose card asks no such thing, a title that names no file, and a file that no call of the session wrote or wrote with no words (the card is then
/// the ask it was).
fn plan_in_written_file(transcript: &Transcript, title: &str) -> Option<(String, String)> {
    let (path, title) = transcript.quirks?.plan_file_of_approval(title)?;
    let words = transcript.last_written_to(&path)?;
    (!words.trim().is_empty()).then(|| (cut_plan(words.trim_end(), MOST_PLAN_CHARS), title))
}

/// A plan of at most `most` characters as it is, and a longer one cut at the end of the last whole line that fits with the cut said (a plan with one
/// line that is longer than all of it is cut inside it, at a whole grapheme). The one cut of every plan that is told to a window: the card's (`plan_of`)
/// and the document that an agent sends (`transcript::plan_document`, b747).
pub(super) fn cut_plan(plan: &str, most: usize) -> String {
    if plan.chars().count() <= most {
        return plan.to_string();
    }
    let head = crate::graphemes::head(plan, most);
    let head = head.rsplit_once('\n').map_or(head, |(lines, _)| lines);
    let left = plan.lines().count().saturating_sub(head.lines().count());
    match left {
        0 => format!("{}\u{2026}", head.trim_end()),
        _ => format!("{}\n\n\u{2026} {left} more {}", head.trim_end(), if left == 1 { "line" } else { "lines" }),
    }
}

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
    /// The plan that the call asks to leave planning with, whole and as written (`plan_of`): what a window sets as the Thread sets an
    /// answer. `details` still hold its lines, as they are printed.
    pub plan: Option<String>,
}

/// The kinds of call that are on one file: what a person reads, writes, deletes or moves.
fn is_on_a_file(kind: &str) -> bool {
    matches!(kind, "read" | "edit" | "delete" | "move")
}

/// The file of a call on a file that its ask does not name (b628). An agent that words a call as a phrase (`Read File`, `Delete File`) puts
/// the file in the places of the call only, and a card that said `Read File?` over nothing gave a person no way to tell a source file from a key.
/// None where the title already says the file, or a line of the details is the file (a change is shown as a diff under its file). A path that is longer than a line has its middle taken out and not its end:
/// what a person allows the call on is the file at the end of the path, and the card (`chat_ui::ask_card::path_note`) keeps it the same way.
fn file_unsaid(kind: &str, title: &str, details: &[Detail], file: Option<String>) -> Option<String> {
    let file = file.filter(|_| is_on_a_file(kind))?;
    if says_file(title, &file) || details.iter().any(|detail| matches!(detail, Detail::File(_))) {
        return None;
    }
    Some(crate::graphemes::middle(file.trim_end(), MOST_LINE))
}

/// The lines of `more` that are not a line of the command that was told already (`told`): the content of a call that says the command again (Devin) loses those, and the words that the agent adds
/// to it stay. The lines of the command are read once, into a set, and each line of `more` once against it: a command of thousands of lines costs thousands of looks, where a line of `more` that
/// was compared with every line of the command cost thousands of times thousands, on the thread that tells the question.
fn left_unsaid(more: Vec<Detail>, told: &[String]) -> Vec<Detail> {
    let said: std::collections::HashSet<&str> = told
        .iter()
        .map(|line| {
            looked_at();
            line.trim()
        })
        .collect();
    more.into_iter()
        .filter(|detail| match detail {
            Detail::Output(line) => {
                looked_at();
                !said.contains(line.trim())
            }
            _ => true,
        })
        .collect()
}

#[cfg(any(test, test_support))]
std::thread_local! {
    /// How many lines `left_unsaid` has looked at on this thread: a test counts the steps that a long command takes by it, and never the time.
    pub(super) static LOOKED_AT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn looked_at() {
    #[cfg(any(test, test_support))]
    LOOKED_AT.with(|looks| looks.set(looks.get() + 1));
}

/// Whether a title has the file as one of its words: the whole path or its name, as `Read src/main.rs` and `Edit `main.rs`:10-20` have it. A
/// quote or a bracket round the word, a mark that ends a sentence after it and the lines that follow it are not part of it. A name of one letter
/// is not found in the letters of `Read File`: it is a word or it is not there.
fn says_file(title: &str, file: &str) -> bool {
    let name = file.rsplit(crate::os_paths::separators()).find(|part| !part.is_empty()).unwrap_or(file);
    title.split_whitespace().any(|word| {
        let word = word.trim_start_matches(['`', '\'', '"', '(']).trim_end_matches(['`', '\'', '"', ')', ',', '?', '.']);
        let word = word.split(':').next().unwrap_or(word);
        word == file || word == name || word.strip_suffix(name).is_some_and(|front| front.ends_with(crate::os_paths::separators()))
    })
}

impl Ask {
    /// What a `session/request_permission` asks. The call it is about may
    /// not have been told of yet, or told of in part: what it says is added
    /// to what is known.
    pub fn of(params: &Value, transcript: &mut Transcript) -> (Ask, Vec<Draw>) {
        // The call is read where it stands: a copy of it would copy every place and every word of its input again.
        let null = Value::Null;
        let call = params.get("toolCall").unwrap_or(&null);
        // What the call had said in words before the request: the words that the request adds to a call that had begun are the reason for the question, and no print of the call.
        let before = text(call, "toolCallId").and_then(|id| transcript.content_said(id));
        let draws = if text(call, "toolCallId").is_some() {
            transcript.tool_call(call)
        } else {
            Vec::new()
        };
        if let (Some(id), Some(before)) = (text(call, "toolCallId"), before) {
            transcript.set_aside_asked_words(id, before);
        }
        if let Some(id) = text(call, "toolCallId") {
            transcript.keep_asked_change(id);
        }
        // The call that the question is about is the one at work under its id (`Transcript::live_id`).
        let live = text(call, "toolCallId").map(|id| transcript.live_id(id));
        let known = live.as_deref().and_then(|id| transcript.tools.get_mut(id));
        let (title, kind, details, pictures, path, plan) = match known {
            Some(tool) => {
                let mut details = Vec::new();
                // The lines of the command, to tell none of them twice (what the card of the call says of it may be the command again).
                let mut told: Vec<String> = Vec::new();
                // A command of several lines is told line by line, so that a window can show the first few and keep the rest to open.
                if tool.kind == "execute"
                    && let Some(command) = tool.input.as_ref().and_then(command_of)
                {
                    told = command.lines().map(|line| cut(line, MOST_LINE)).collect();
                    let mut all = command.lines();
                    let lines: Vec<&str> = all.by_ref().take(MOST_COMMAND_LINES).collect();
                    let beyond = all.count();
                    if lines.is_empty() {
                        details.push(Detail::Output("$ ".to_string()));
                    }
                    for (at, line) in lines.into_iter().enumerate() {
                        details.push(Detail::Output(if at == 0 { format!("$ {}", cut(line, MOST_LINE)) } else { cut(line, MOST_LINE) }));
                    }
                    // A person who allows a command allows every line of it: the lines that are not told are said, as `cap` says what it leaves out.
                    if beyond > 0 {
                        details.push(Detail::Left(beyond));
                    }
                }
                let (more, pictures) = ask_details_of(&tool.content);
                // Devin gives its command twice: in the input, and as the preview of a shell command in the content of the call (SEEN on 3000.14, `cognition.ai/preview_is_shell_command`). The block
                // under the question has a command once, so a line of the content that is a line of the command is left out; the words that the agent adds to it stay.
                details.extend(left_unsaid(more, &told));
                let path = file_unsaid(&tool.kind, &tool.title, &details, tool.named_file());
                (tool.title.clone(), tool.kind.clone(), cap(details), pictures, path, plan_of(tool))
            }
            None => ("a tool call".to_string(), "other".to_string(), Vec::new(), Vec::new(), None, None),
        };
        // A call that carries no plan but names the file that holds it in its title is the approval of what the session wrote to that file, and its title says no path.
        let (title, plan) = match plan {
            None => plan_in_written_file(transcript, &title).map_or((title, None), |(plan, clean)| (clean, Some(plan))),
            Some(plan) => (title, Some(plan)),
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
        let call = live.unwrap_or_default();
        (Ask { call, title, kind, details, offers, pictures, path, plan }, draws)
    }

    /// The answer that allows just this.
    pub(super) fn allowing(&self) -> Option<usize> {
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
