//! A Thread as one Markdown document: what a person pastes into a pull request, a note or a message to someone who was not there. What the person said and what the agent said stay
//! as they were written; what the agent did is a short list; what it thought, what a command printed and the lines of the window itself (the checkpoints, the footers of a turn that
//! went well) are left out. Plain Markdown, no HTML, so it reads the same where it is pasted. Nothing here touches a disk or a window.

use super::{How, Item, StepStatus, ToolState};

/// The most graphemes of a tool's title that the list keeps: a command can be a page long.
const MOST_TITLE: usize = 200;

/// One part of the document between two blank lines.
enum Block {
    /// A heading, a paragraph, a quote: the lines as they are.
    Text(String),
    /// The lines of one list, which have no blank line between them.
    List(Vec<String>),
}

/// Who the heading over the blocks that follow names.
#[derive(PartialEq)]
enum Voice {
    You,
    Agent,
    /// Another agent that sent a prompt (`control::tagged`), as the head over its row names it.
    Sender(String),
}

/// Whether there is anything to put in a document: the person has sent something, or the agent has said something in words. A Thread of its hello and its thoughts has none.
pub fn has_words(items: &[Item]) -> bool {
    items.iter().any(is_message)
}

/// The Thread as Markdown, under the name of the agent that it is with. Empty when the person and the agent have said nothing yet: there is no document of a Thread that is blank.
pub fn thread_markdown(who: &str, items: &[Item]) -> String {
    if !has_words(items) {
        return String::new();
    }
    document(who, "", items)
}

/// Whether the row is a message of the Thread: what the person sent, or what the agent said in words. Only a message can be an end of a range (`range_markdown`): the rows between
/// two messages are what they did and are told with them, and a row that is none of these is no place to begin or end an excerpt at.
pub fn is_message(item: &Item) -> bool {
    match item {
        Item::User { .. } => true,
        Item::Said(text) => !text.trim().is_empty(),
        _ => false,
    }
}

/// The rows from the message at `first` to the message at `last`, both of them in, as a document of their own: what `thread_markdown` would say of those rows alone, under a title that
/// says it is an excerpt, so that nothing before the first message and nothing after the last is in it. The two ends may be given in either order. Empty where an end is not a message of
/// `items` (a place that is gone, a row that is none), so that a range whose end moved away is never copied as another range. What it holds and what it leaves out is exactly what the
/// whole Thread's document does: the same function writes both, and it reads nothing but the rows it is given (the files of a message are named, never opened).
pub fn range_markdown(who: &str, items: &[Item], first: usize, last: usize) -> String {
    let (from, to) = (first.min(last), first.max(last));
    match (items.get(from), items.get(to)) {
        (Some(one), Some(other)) if is_message(one) && is_message(other) => document(who, " (excerpt)", &items[from..=to]),
        _ => String::new(),
    }
}

/// The document of these rows under the name of the agent, the title said with `ending` after it.
fn document(who: &str, ending: &str, items: &[Item]) -> String {
    let who = if who.trim().is_empty() { "The agent" } else { who.trim() };
    let mut blocks: Vec<Block> = Vec::new();
    let mut voice: Option<Voice> = None;
    let mut speak = |blocks: &mut Vec<Block>, now: Voice| {
        if voice.as_ref() != Some(&now) {
            let name = match &now {
                Voice::You => "You",
                Voice::Agent => who,
                Voice::Sender(name) => name.as_str(),
            };
            blocks.push(Block::Text(format!("## {name}")));
            voice = Some(now);
        }
    };
    for item in items {
        match item {
            Item::User { text, files, .. } => {
                // A prompt that another agent sent has its mark in front of its words: the document names the sender, as the head over the row does, and gives the words alone.
                let sender = crate::control::untagged(text);
                speak(&mut blocks, sender.as_ref().map_or(Voice::You, |sender| Voice::Sender(sender.called())));
                let words = sender.as_ref().map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words);
                if !words.trim().is_empty() {
                    blocks.push(Block::Text(closed(words.trim_end())));
                }
                if !files.is_empty() {
                    let names: Vec<String> = files.iter().map(|file| span(file)).collect();
                    blocks.push(Block::Text(format!("Attached: {}", names.join(", "))));
                }
            }
            Item::Said(text) => {
                if text.trim().is_empty() {
                    continue;
                }
                speak(&mut blocks, Voice::Agent);
                blocks.push(Block::Text(closed(text.trim_end())));
            }
            Item::Tool(tool) => {
                speak(&mut blocks, Voice::Agent);
                let ending = match tool.state {
                    ToolState::Done => "",
                    ToolState::Failed => " (failed)",
                    ToolState::Stopped => " (stopped)",
                    ToolState::Running => " (still running)",
                };
                let line = format!("- {}{ending}", span(&one_line(&tool.title)));
                match blocks.last_mut() {
                    Some(Block::List(lines)) => lines.push(line),
                    _ => blocks.push(Block::List(vec![line])),
                }
            }
            Item::Plan(steps) => {
                speak(&mut blocks, Voice::Agent);
                let lines = steps
                    .iter()
                    .map(|step| match step.status {
                        StepStatus::Done => format!("- [x] {}", one_line(&step.what)),
                        StepStatus::Doing => format!("- [ ] {} (in progress)", one_line(&step.what)),
                        StepStatus::Pending => format!("- [ ] {}", one_line(&step.what)),
                    })
                    .collect::<Vec<_>>();
                // A block of its own, so that the tools that follow it are a list of theirs and not more boxes of the plan's.
                if !lines.is_empty() {
                    blocks.push(Block::Text(lines.join("\n")));
                }
            }
            Item::Ask(ask) => {
                speak(&mut blocks, Voice::Agent);
                blocks.push(Block::Text(format!("> Asked: {}", one_line(&ask.title))));
            }
            // A turn that did not end well says how; one that did says nothing.
            Item::Footer { how: How::Failed | How::Stopped, words, .. } if !words.trim().is_empty() => {
                blocks.push(Block::Text(quoted(words)));
            }
            Item::Note { text, bad: true } if !text.trim().is_empty() => blocks.push(Block::Text(quoted(text))),
            Item::Report { name, said: words, .. } if !words.trim().is_empty() => {
                speak(&mut blocks, Voice::Agent);
                blocks.push(Block::Text(quoted(&format!("{}: {}", one_line(name), words.trim()))));
            }
            // The agent's own record of a failure is what a turn that failed says: a record that is an error, in its words.
            Item::Failure(failure) if failure.error && !failure.title.trim().is_empty() => blocks.push(Block::Text(quoted(failure.title.trim()))),
            Item::Thought(_) | Item::Footer { .. } | Item::Note { .. } | Item::Checkpoint { .. } | Item::Undone { .. } | Item::Report { .. } | Item::Failure(_) | Item::Git(_) | Item::Help(_) => {}
        }
    }
    let mut out = format!("# Thread with {who}{ending}\n");
    for block in &blocks {
        out.push('\n');
        match block {
            Block::Text(text) => out.push_str(text),
            Block::List(lines) => out.push_str(&lines.join("\n")),
        }
        out.push('\n');
    }
    out
}

/// A name or a command as a code span: the ticks round it are one more than the longest run of ticks inside it, so that nothing in it ends the span or begins another.
fn span(text: &str) -> String {
    let (mut longest, mut run) = (0usize, 0usize);
    for ch in text.chars() {
        run = if ch == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let ticks = "`".repeat(longest + 1);
    let pad = if text.starts_with('`') || text.ends_with('`') { " " } else { "" };
    format!("{ticks}{pad}{text}{pad}{ticks}")
}

/// A title as one line of at most `MOST_TITLE` graphemes: the line breaks of a command that spans lines are spaces, so that it is one item of the list.
fn one_line(text: &str) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::graphemes::head(&joined, MOST_TITLE).to_string()
}

/// Text under `> `, line by line, so that a quote with a blank line in it is still one quote.
fn quoted(text: &str) -> String {
    text.trim().lines().map(|line| if line.trim().is_empty() { ">".to_string() } else { format!("> {line}") }).collect::<Vec<_>>().join("\n")
}

/// The text with its code fences shut: a block that an answer cut short, or a quoted message that opens a fence and never ends it, would hold every heading under it
/// in the document that is pasted.
fn closed(text: &str) -> String {
    let mut open: Option<(char, usize)> = None;
    for line in text.lines() {
        // The rule of the window (`code_fence`): a line of backticks that has another backtick after them is a span of code that stands at the start of a line and opens nothing that is left to be
        // shut, and a line that has a tab or another blank than a space before its marks opens nothing either.
        match open {
            None => open = crate::code_fence::open(line).map(|fence| (fence.mark, fence.size)),
            Some((mark, size)) if crate::code_fence::closes(line, mark, size) => open = None,
            Some(_) => {}
        }
    }
    match open {
        Some((mark, width)) => format!("{text}\n{}", mark.to_string().repeat(width)),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod range_tests;
#[cfg(test)]
mod shapes_tests;
