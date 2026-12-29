//! What a screen reader says of the Thread (VoiceOver on the Mac, Narrator on Windows): the list is a log, each row is a thing with a name, and the line that says the
//! agent is at work is a status.
//!
//! GPUI builds the accessibility tree out of the elements that have an id and a role. The words of a message are drawn as runs of styled text, which have neither, so a row
//! that is not named here is a silent group to the reader: it hears that something stands there and nothing of what it says. The name of a row is made from the item that
//! the row is drawn from, in the window's own words (`voice_of`), and only while a reader is reading (`reading`): it takes a pass over the words of every row in sight, at
//! every frame, and nobody else sees it.
//!
//! The line of the work is a status that the reader announces when its NAME changes, so the name is the same for as long as the state is: no second of the clock is in it,
//! and the steps of the agent (a file read, a command run) are in its description, which is read where the reader is and is never announced. A reader that said each step
//! would say it every second or two for the length of the turn.

use super::code_blocks::SharedBlock;
use super::live_line::{LiveLine, stopping_words};
use super::*;
use crate::chat::GitRow;
use gpui_kit::Role;
#[cfg(test)]
use std::cell::Cell;

/// The most letters that the name of a row that is no message says: a command line or a question may be a page long, and a reader that says all of it says nothing else.
const MOST_NAME: usize = 400;

#[cfg(test)]
thread_local! {
    static HEARD: Cell<bool> = const { Cell::new(false) };
}

/// A reader is heard in the windows of this thread until the guard is dropped: the test platform has none, and what is made for a reader is made only for one.
#[cfg(test)]
pub(crate) fn hear() -> Heard {
    Heard(HEARD.replace(true))
}

#[cfg(test)]
pub(crate) struct Heard(bool);

#[cfg(test)]
impl Drop for Heard {
    fn drop(&mut self) {
        HEARD.set(self.0);
    }
}

/// Whether a screen reader is reading this window. GPUI builds the tree of what a reader reads only while one is asking for it, and a name costs a pass over the words of the row.
pub(crate) fn reading(window: &Window) -> bool {
    window.is_a11y_active() || heard()
}

#[cfg(test)]
fn heard() -> bool {
    HEARD.get()
}

#[cfg(not(test))]
fn heard() -> bool {
    false
}

/// What a row is to a reader: the kind of thing it is, and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Voice {
    pub(super) role: Role,
    pub(super) name: String,
}

impl Voice {
    /// None for a row that says nothing: a node with no words is a stop that tells a reader nothing.
    fn new(role: Role, name: String) -> Option<Voice> {
        let name = name.trim().to_string();
        (!name.is_empty()).then_some(Voice { role, name })
    }
}

/// What the row of `item` is to a reader, or none where the row says nothing aloud: a message that waits for its turn (it is the line over the field, not a row), the end of a turn that
/// went well (what it draws is the answer's own buttons), a turn that changed no files and a line of checks that the setting hides. `who` is the name of the agent that said the
/// answer (`ChatLog::author_of`), and empty where it is not known.
pub(super) fn voice_of(item: &Item, who: &str) -> Option<Voice> {
    match item {
        Item::User { queued: true, .. } => None,
        Item::User { text, files, .. } => Voice::new(Role::Article, you_said(text, files)),
        Item::Said(text) => Voice::new(Role::Article, agent_said(who, &read_aloud(text))),
        Item::Thought(text) => {
            let name = match super::turn::thought_title(text) {
                Some(title) => tr_f!("Thought: {title}", title = title),
                None => tr!("Thought").to_string(),
            };
            Voice::new(Role::Group, cut(name))
        }
        Item::Tool(tool) => Voice::new(Role::Group, call_words(tool)),
        Item::Plan(steps) => Voice::new(Role::Group, plan_words(steps)),
        Item::Ask(ask) => Voice::new(Role::Group, ask_words(ask)),
        Item::Footer { how, words, secs } => match how {
            How::Fine => None,
            How::Stopped => Voice::new(Role::Group, cut(chat_states::stopped_line_words_after(words, *secs))),
            How::Failed => Voice::new(Role::Group, cut(tr_f!("Failed: {words}", words = squeeze(words)))),
        },
        Item::Note { text, bad } => {
            // The part of the line of a call's end that says where its words begin is no words (`call_note::shown`).
            let words = squeeze(crate::chat::call_note::shown(text));
            // The mark that says something went wrong is no name of its own: a note of no words says nothing.
            if words.is_empty() {
                return None;
            }
            Voice::new(Role::Note, cut(if *bad { tr_f!("Problem: {words}", words = words) } else { words }))
        }
        Item::Report { name, state, said, .. } => Voice::new(Role::Group, cut(crate::manager::wake_note(name, *state, Some(said.as_str())).map(|words| squeeze(&words)).unwrap_or_default())),
        Item::Failure(failure) => {
            let title = squeeze(&failure.title);
            // `An error:` and not `Error:`, which the vocabulary lint takes for an error that opens with its code.
            Voice::new(Role::Note, cut(if failure.error { tr_f!("An error: {title}", title = title) } else { tr_f!("A warning: {title}", title = title) }))
        }
        Item::Checkpoint { files, .. } => Voice::new(Role::Group, crate::chat_checkpoint::row_words(*files)),
        Item::Undone { words, .. } => Voice::new(Role::Group, cut(squeeze(words))),
        Item::Git(row) => Voice::new(Role::Group, cut(git_words(row))),
        Item::Help(card) => {
            let names: Vec<&str> = card.window.iter().chain(&card.agent).map(|row| row.name.as_str()).collect();
            Voice::new(Role::Group, cut(tr_f!("Commands: {names}", names = names.join(", "))))
        }
    }
}

/// The words as one line: the runs of white space, the breaks of the lines among them, are single blanks.
fn squeeze(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A name that is no message, cut at `MOST_NAME` letters with an ellipsis where it was cut.
fn cut(name: String) -> String {
    let head = crate::graphemes::head(&name, MOST_NAME);
    if head.len() == name.len() { name } else { format!("{}\u{2026}", head.trim_end()) }
}

/// What the person said, and the files that went along with it. A prompt that another agent sent has its mark in front of its words (`control::tagged`), which the row leaves off, so it is not read out.
fn you_said(text: &str, files: &[String]) -> String {
    let words = squeeze(crate::control::untagged(text).map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words));
    let said = if words.is_empty() { tr!("Your message").to_string() } else { tr_f!("You: {words}", words = words) };
    if files.is_empty() {
        return said;
    }
    let names: Vec<&str> = files.iter().map(|file| Path::new(file).file_name().and_then(|name| name.to_str()).unwrap_or(file)).collect();
    pauses([said, tr_f!("Attached: {files}", files = names.join(", "))])
}

/// What the agent said, after its name; none where it said nothing a reader can say.
fn agent_said(who: &str, words: &str) -> String {
    if words.is_empty() {
        return String::new();
    }
    let who = if who.trim().is_empty() { tr!("Agent") } else { who.trim() };
    format!("{who}: {words}")
}

/// What the row of a call says: the verb and what it was done to, as its row says them, and how it came out where it did not come out well (the row marks that in its own way,
/// and nothing of that is a word).
fn call_words(tool: &Tool) -> String {
    let (verb, object) = chat_tools::words(tool, tool.state);
    let words = squeeze(&format!("{verb} {object}"));
    // A call that says nothing has no ending to add to. The ending is added after the cut, so that a long command that failed still says it did.
    if words.is_empty() {
        return words;
    }
    let words = cut(words);
    match tool.state {
        ToolState::Failed => tr_f!("{words}, failed", words = words),
        // A command that was stopped has the word in its own verb (`Stopped cargo test`): it is not said twice.
        ToolState::Stopped if verb == tr!("Stopped") => words,
        ToolState::Stopped => tr_f!("{words}, stopped", words = words),
        ToolState::Running | ToolState::Done => words,
    }
}

/// How far the plan has come, and each step with where it stands.
fn plan_words(steps: &[Step]) -> String {
    if steps.is_empty() {
        return String::new();
    }
    let done = steps.iter().filter(|step| step.status == StepStatus::Done).count();
    let head = tr_f!("Plan: {done} of {of} done", done = done, of = steps.len());
    let listed = steps.iter().map(|step| {
        let what = squeeze(&step.what);
        match step.status {
            StepStatus::Done => tr_f!("{what}, done", what = what),
            StepStatus::Doing => tr_f!("{what}, in progress", what = what),
            StepStatus::Pending => tr_f!("{what}, to do", what = what),
        }
    });
    cut(pauses(std::iter::once(head).chain(listed)))
}

/// What the agent asks, and what it offers to be answered with, or the answer that it was given.
fn ask_words(ask: &Ask) -> String {
    let title = squeeze(&ask.title);
    let head = match ask.what {
        AskKind::Permission => tr_f!("Permission: {title}", title = title),
        AskKind::Question => tr_f!("Question: {title}", title = title),
        AskKind::Plan => tr_f!("Plan to approve: {title}", title = title),
    };
    let tail = match &ask.answer {
        Some(answer) => match answer.label.as_deref().map(squeeze).filter(|label| !label.is_empty()) {
            // The label of a secret says that it was answered and never what the answer was (`chat::KEPT_PRIVATE`).
            Some(label) if label == crate::chat::KEPT_PRIVATE => label,
            Some(label) => tr_f!("Answered: {answer}", answer = label),
            None => tr!("Answered").to_string(),
        },
        None if ask.offers.is_empty() => String::new(),
        None => tr_f!("Choices: {choices}", choices = ask.offers.iter().map(|offer| squeeze(offer)).collect::<Vec<_>>().join(", ")),
    };
    cut(pauses([head, tail]))
}

/// What a line of git says: the commits that a turn made and the files they changed, with the pull request of the branch; or how the checks of a pull request ended.
fn git_words(row: &GitRow) -> String {
    match row {
        GitRow::Turn(card) => {
            let total = card.turn.commits.len() + card.turn.more;
            let made = match (total, card.newest()) {
                (1, Some(made)) => tr_f!("Committed {short}: {subject}", short = made.short, subject = squeeze(&made.subject)),
                _ => tr_n!(total, "Made {n} commit", "Made {n} commits"),
            };
            let files = tr_n!(card.turn.files, "Changed {n} file", "Changed {n} files");
            let pull = card.pull.as_ref().map(|pull| tr_f!("Pull request {number}: {title}", number = pull.number, title = squeeze(&pull.title))).unwrap_or_default();
            pauses([made, files, pull])
        }
        GitRow::Ci(line) if line.hidden => String::new(),
        GitRow::Ci(line) if line.passed() => tr_f!("Checks passed on pull request {number}", number = line.number),
        GitRow::Ci(line) => tr_n!(
            line.total,
            "{failed} of {n} check failed on pull request {number}",
            "{failed} of {n} checks failed on pull request {number}",
            failed = line.failed,
            number = line.number
        ),
        GitRow::Company(_) => crate::chat_checkpoint::company_line_words().to_string(),
    }
}

/// The pieces of a name one after the other, with a full stop after each that has no mark of its own to end on, so that a reader pauses between them where the words have no mark
/// to pause at (a heading, an item of a list, a line of code).
fn pauses<I: IntoIterator<Item = String>>(pieces: I) -> String {
    pieces
        .into_iter()
        .map(|piece| piece.trim().to_string())
        .filter(|piece| !piece.is_empty())
        .map(|piece| if piece.ends_with(['.', '!', '?', ':', ';', ',']) { piece } else { piece + "." })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What the Markdown of a message says, to be read: the words as a person reads them (`facts::plain_lines`: no mark of a heading, a list or an emphasis, a link as its text), the
/// lines of code as they were written and the cells of the rows of a table one after the other, all in the order they stand. A fence that is not closed is code to its end, as the
/// window draws it. `plain_lines` drops a fence and a table, which a person who reads with a reader needs as much as the words.
pub(super) fn read_aloud(markdown: &str) -> String {
    fn flush(prose: &mut String, pieces: &mut Vec<String>) {
        pieces.extend(crate::facts::plain_lines(prose));
        prose.clear();
    }
    let mut pieces: Vec<String> = Vec::new();
    // The prose since the last fence or row of a table.
    let mut prose = String::new();
    let mut fence: Option<(char, usize)> = None;
    for line in markdown.lines() {
        let line = line.trim();
        if let Some((mark, count)) = fence {
            if !line.is_empty() && line.chars().all(|ch| ch == mark) && line.chars().count() >= count {
                fence = None;
            } else if !line.is_empty() {
                pieces.push(line.to_string());
            }
            continue;
        }
        if let Some(opened) = fence_opened(line) {
            flush(&mut prose, &mut pieces);
            fence = Some(opened);
        } else if line.starts_with('|') {
            flush(&mut prose, &mut pieces);
            pieces.extend(table_row(line));
        } else {
            prose.push_str(line);
            prose.push('\n');
        }
    }
    flush(&mut prose, &mut pieces);
    pauses(pieces)
}

/// The mark and how many of it a line opens a fence with: three or more backticks or tildes, and for backticks none in what follows them (`facts` reads a fence the same way).
fn fence_opened(line: &str) -> Option<(char, usize)> {
    let mark = line.chars().next().filter(|mark| matches!(mark, '`' | '~'))?;
    let count = line.chars().take_while(|ch| *ch == mark).count();
    (count >= 3 && (mark == '~' || !line[count..].contains('`'))).then_some((mark, count))
}

/// The cells of a row of a table, one after the other; none for the row of dashes under its header.
fn table_row(line: &str) -> Option<String> {
    if line.contains('-') && line.chars().all(|ch| matches!(ch, '-' | ':' | '|' | ' ')) {
        return None;
    }
    let cells: Vec<String> = line.trim_matches('|').split('|').filter_map(|cell| crate::facts::plain_lines(cell).next()).collect();
    (!cells.is_empty()).then(|| cells.join(", "))
}

/// What one block of a long answer says (`said_part_row` draws such an answer a block to a row): the words of a paragraph, a heading or a quotation as `read_aloud` has them,
/// the items of a list, the lines of code and of a printed call as they were written, and a fold by its summary and what is inside it.
pub(super) fn block_words(block: &SharedBlock) -> String {
    match block {
        SharedBlock::Prose(words) | SharedBlock::Quote(words) | SharedBlock::Heading(_, words) => read_aloud(words),
        SharedBlock::Code { code, .. } => pauses(code.lines().map(str::to_string)),
        SharedBlock::Call(lines) => pauses(lines.lines().map(str::to_string)),
        SharedBlock::List(bullets) => pauses(bullets.iter().map(|bullet| read_aloud(&bullet.text))),
        SharedBlock::Rule => String::new(),
        SharedBlock::Fold { summary, body, .. } => pauses(std::iter::once(read_aloud(summary)).chain(body.iter().map(block_words))),
    }
}

/// A row, given its place among what a reader reads: one node, as wide as the row, whose name is what the row says. Where nobody reads, or the item says nothing, it is the row
/// itself and nothing was made.
pub(super) fn voiced(element: AnyElement, item: &Item, ix: usize, view: &WeakEntity<ChatView>, window: &Window, cx: &App) -> AnyElement {
    if !reading(window) {
        return element;
    }
    let who = if matches!(item, Item::Said(_)) { author_of(view, ix, cx) } else { String::new() };
    match voice_of(item, &who) {
        Some(voice) => node(element, ("thread-row", ix), voice),
        None => element,
    }
}

/// A block of a long answer, given its place as `voiced` gives a row: the first block is said by the agent, the others go on with what it says.
#[allow(clippy::too_many_arguments)]
pub(super) fn voiced_part(element: AnyElement, ix: usize, part: usize, id: usize, block: &SharedBlock, view: &WeakEntity<ChatView>, window: &Window, cx: &App) -> AnyElement {
    if !reading(window) {
        return element;
    }
    let words = block_words(block);
    let name = if part == 0 { agent_said(&author_of(view, ix, cx), &words) } else { words };
    match Voice::new(Role::Article, name) {
        Some(voice) => node(element, ("thread-part", id), voice),
        None => element,
    }
}

/// The name of the agent that said the item at `ix`, and empty where the Thread does not know.
fn author_of(view: &WeakEntity<ChatView>, ix: usize, cx: &App) -> String {
    view.read_with(cx, |this, cx| this.terminal.read(cx).chat().map(|log| log.author_of(ix).to_string())).ok().flatten().unwrap_or_default()
}

/// `element` in a node of the voice's role and name. The node has no look: it is as wide as the column it stands in and as high as its row.
fn node(element: AnyElement, id: (&'static str, usize), voice: Voice) -> AnyElement {
    let node = div().id(id).w_full().role(voice.role).aria_label(SharedString::from(voice.name)).child(element);
    #[cfg(test)]
    let node = gpui_kit::TestSupportExt::test_support(node);
    node.into_any_element()
}

/// What a reader is told of the line that says the agent is at work, as the name that it announces when it changes and the description that it reads where it stands. The name is
/// `Agent is working` for as long as the agent works, and is changed only for what a person must hear when it begins: a Stop that was not heard, a wait for an answer, a silence, a
/// turn that is sent again and a Stop that is on its way. The seconds of the clock are in neither, and the verb and what it is done to (`Reading src/main.rs`) are the description.
pub(super) fn status_words(line: &LiveLine) -> (String, String) {
    let doing = squeeze(&format!("{} {}", line.verb, line.rest));
    let name = if let Some(not_stopped) = &line.not_stopped {
        squeeze(not_stopped)
    } else if let Some(waits) = &line.waits {
        squeeze(waits)
    } else if line.quiet.is_some() {
        tr!("No word from the agent").to_string()
    } else if let Some(tries) = &line.tries {
        squeeze(tries)
    } else if doing.starts_with(&stopping_words(0)) {
        doing.clone()
    } else {
        tr!("Agent is working").to_string()
    };
    // The line's own word for an agent that has said nothing of what it does (`Working`) describes nothing, and a name that the line said whole is not said twice.
    let doing = if doing == name || doing == tr!("Working") { String::new() } else { doing };
    // Why a stalled turn is not offered `Stop and send again` (`a tool is still running`) is told with what the status is about, where a reader looks for it, and is no new name: it is no news that must be heard.
    let doing = match line.why.as_deref().map(squeeze) {
        Some(why) if doing.is_empty() => why,
        Some(why) => format!("{doing}, {why}"),
        None => doing,
    };
    (name, doing)
}

/// The line that says the agent is at work, as the status of the Thread: a reader that is told of it announces its name when it comes and when it changes, and only then. The line
/// is as it was and carries the status itself, so a window that nobody reads pays for nothing but the words of one line.
pub(super) fn status(line: Div, words: &LiveLine) -> AnyElement {
    let (name, doing) = status_words(words);
    // A status is announced by the name that a Windows reader keeps and by the value that a Mac reader keeps; the name is both. `Live::Polite` is what makes either of them say it:
    // the role alone is only a place to go to.
    let node = line
        .id("chat-live-status")
        .role(Role::Status)
        .aria_label(SharedString::from(name.clone()))
        .aria_value(SharedString::from(name))
        .when(!doing.is_empty(), |this| this.aria_description(SharedString::from(doing)))
        .a11y_synthetic_children(|subtree| subtree.parent_node().set_live(gpui_kit::accesskit::Live::Polite));
    #[cfg(test)]
    let node = gpui_kit::TestSupportExt::test_support(node);
    node.into_any_element()
}
