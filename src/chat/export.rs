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
    items.iter().any(|item| match item {
        Item::User { .. } => true,
        Item::Said(text) => !text.trim().is_empty(),
        _ => false,
    })
}

/// The Thread as Markdown, under the name of the agent that it is with. Empty when the person and the agent have said nothing yet: there is no document of a Thread that is blank.
pub fn thread_markdown(who: &str, items: &[Item]) -> String {
    if !has_words(items) {
        return String::new();
    }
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
                let words = sender.as_ref().map_or(text.as_str(), |sender| sender.words);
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
    let mut out = format!("# Thread with {who}\n");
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
        let trimmed = line.trim_start();
        let Some(mark) = trimmed.chars().next().filter(|ch| matches!(ch, '`' | '~')) else { continue };
        let width = trimmed.chars().take_while(|ch| *ch == mark).count();
        if width < 3 {
            continue;
        }
        match open {
            // A line of backticks that has another backtick after them is a span of code that stands at the start of a line, and opens nothing that is left to be shut.
            None if mark == '`' && trimmed[width..].contains('`') => {}
            None => open = Some((mark, width)),
            Some((open_mark, open_width)) if open_mark == mark && width >= open_width && trimmed[width..].trim().is_empty() => open = None,
            Some(_) => {}
        }
    }
    match open {
        Some((mark, width)) => format!("{text}\n{}", mark.to_string().repeat(width)),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod shapes_tests;
