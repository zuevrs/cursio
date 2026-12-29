//! What a card says beyond its sentence: what its agent asks (the command or the file, and the offers), what its turn counted, what it is
//! titled, and what a finished agent said last. All of it is made from what the window already knows of the tab (the queue of asks, the
//! agent's tally, its last reply), never from a number that the code cannot produce: a card with nothing known of a thing says nothing of it.
//! The Board draws it; `Face` holds it.

use super::*;
use crate::activity::Tally;
use crate::chat::{Detail, Item};

/// What a card that asks puts to the person, in the words of the ask itself (the queue's: `Workspace::waiting_items_of`, the same that
/// the rail and the notifications are made from).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Asked {
    /// The lines under the question: the command, the file and its changed lines.
    pub(super) body: Vec<String>,
    /// The offers, in the agent's order, each with how much it costs to say yes.
    pub(super) options: Vec<crate::waiting::Choice>,
    /// A Thread (its own buttons can be pressed from here: `ChatView::answer_from_board`) and not a Terminal, whose dialog is on its screen.
    pub(super) thread: bool,
    /// The Thread's number for the ask that the card was drawn for: a press is given only to that very ask (`ChatView::answer_from_board`), never to the one that came after it.
    pub(super) number: Option<u64>,
}

impl Asked {
    /// The ask has offers that a card can draw as buttons: a card whose agent only says that it waits has none and keeps its `Open`.
    pub(super) fn decides(&self) -> bool {
        !self.options.is_empty()
    }
}

/// What a card counts of its own agent's turn (`activity::Tally`, told by its hooks or read from its Thread): what it did and what it
/// changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Counts {
    /// Calls of tools of every kind: what the agent did.
    pub(super) steps: u32,
    /// Lines added and taken away by the edits whose size was told, and in how many files.
    pub(super) added: u32,
    pub(super) removed: u32,
    pub(super) files: u32,
}

impl Counts {
    /// What a tally counts; none for an agent that has done nothing that is counted (a shell, or an agent whose hooks tell no steps).
    pub(super) fn of(tally: &Tally) -> Option<Counts> {
        let steps = tally.read + tally.searched + tally.fetched + tally.ran + tally.edited + tally.agents + tally.other;
        (steps > 0).then_some(Counts { steps, added: tally.added, removed: tally.removed, files: tally.files })
    }

    /// `+41 -6`, when the sizes of edits were told; from a thousand the numbers have their thousands told apart (`+12,345 -1,007`, b205).
    pub(super) fn lines(self) -> Option<String> {
        (self.added + self.removed > 0).then(|| format!("+{} -{}", crate::diff::thousands(self.added as usize), crate::diff::thousands(self.removed as usize)))
    }
}

/// `1 file`, `2 files`: the form follows the count, which is given as it is shown (thousands told apart, or `5,000+` where the count was cut).
fn files_words(count: usize, shown: String) -> String {
    tr_n!(count, "{count} file", "{count} files", count = shown)
}

/// What a card counts, at the right of its foot: the lines its agent changed when its edits told their size (the card's own, and not the
/// folder's: every card of one folder says the same of that), else how many steps it took; where the agent told nothing of the kind and the
/// tab is to be looked over, what the folder has to look over, as the card always said it.
pub(super) fn card_counts(counts: Option<Counts>, column: Column, delta: Delta) -> Option<String> {
    if let Some(counts) = counts {
        if let Some(lines) = counts.lines() {
            return Some(if counts.files > 1 { format!("{lines} \u{b7} {}", files_words(counts.files as usize, crate::diff::thousands(counts.files as usize))) } else { lines });
        }
        return Some(tr_n!(counts.steps, "{n} step", "{n} steps"));
    }
    match (column, delta) {
        (Column::ReviewReady, Delta::Lines(lines)) => Some(format!("+{} -{}", crate::diff::thousands(lines.added), crate::diff::thousands(lines.removed))),
        (Column::ReviewReady, Delta::Files(files)) => Some(files_words(files, crate::diff::thousands(files))),
        (Column::ReviewReady, Delta::FilesCut(files)) => Some(files_words(files, crate::diff::at_least(files, true))),
        _ => None,
    }
}

/// The lines of an ask that its card shows in a well of their own: the command as the Thread's own card prints it (`$ cargo test`), the
/// file of an edit, and its changed lines. What a tool printed and where it stopped are not what is asked, and are left out.
pub(super) fn ask_words(details: &[Detail]) -> Vec<String> {
    details
        .iter()
        .filter_map(|detail| match detail {
            Detail::Output(line) | Detail::File(line) => Some(line.clone()),
            Detail::Added(line) => Some(format!("+ {line}")),
            Detail::Removed(line) => Some(format!("- {line}")),
            _ => None,
        })
        .collect()
}

/// What a Thread was asked last, on one line: the last thing that a person said to it. A prompt that another agent sent has its mark in front of its words (`control::tagged`), which the row of the
/// Thread leaves off and which is no part of what it asked, so the title leaves it off too.
pub(super) fn asked_last(items: &[Item]) -> Option<String> {
    items.iter().rev().find_map(|item| match item {
        Item::User { text, .. } if !text.trim().is_empty() => Some(widgets::tip_words(crate::control::untagged(text).map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words), 80)),
        _ => None,
    })
}

/// What a card is titled. What its agent was asked says what the agent is for, and a lone agent in a tab is otherwise called by its
/// program (`claude`), which says nothing: so a tab that nobody named is titled by what its agent was asked (a Terminal agent's task
/// from its `prompt_submit` hook, a Thread's last message), and falls back to the tab's name as the strip says it (`strip`) when the hook
/// told nothing. A tab that a person named (a rename, a Task's name) keeps that name, as the strip does: the person's word is not
/// replaced by the agent's.
pub(super) fn card_title_words(named: bool, asked: Option<&str>, strip: String) -> String {
    match asked.map(str::trim).filter(|asked| !asked.is_empty()) {
        Some(asked) if !named => widgets::tip_words(asked, 80),
        _ => strip,
    }
}

impl Workspace {
    /// What the pane's agent asks, as the queue has it: a Thread's ask with its offers and the lines of what it is about, or a Terminal agent's
    /// words with the dialog that is on its screen read as a list of offers (`menu::find`, which the rail's card reads too). None when
    /// nothing in the queue asks of that pane.
    pub(super) fn card_ask_of(&self, pane: PaneId, agents: &[rail::Agent], cx: &gpui_kit::App) -> Option<Asked> {
        use crate::waiting::Source;
        let agent = self.card_agent(pane, agents)?;
        let item = self.waiting_items_of(agent, cx).into_iter().next()?;
        let thread = item.source == Source::Acp;
        let number = match item.route {
            crate::waiting::Route::Acp { ask, .. } if thread => Some(ask),
            _ => None,
        };
        // The offers of a set of questions are those of its first, and a press cannot answer the set: the card does not draw them as buttons that look like the answer and only open
        // the Thread, and keeps its `Open`, as for an ask that offers nothing.
        let set = thread && self.question_set_of(pane, cx).is_some();
        let mut options = if set { Vec::new() } else { item.options.clone() };
        if options.is_empty()
            && !set
            && let Some(menu) = self.pane_screen_marked(pane, cx).as_deref().and_then(crate::menu::find)
        {
            options = crate::waiting::choices(&menu.options);
        }
        let mut body = item.body;
        if thread {
            // What a Thread's permission is about is in the details of the ask (the command, the file of an edit and its changed lines),
            // not in the words of its title: the lines the Thread's own card shows in its code block.
            let details = self
                .panes
                .get(&pane)
                .and_then(|pane| pane.terminal.read(cx).chat())
                .and_then(|chat| chat.asked())
                .map(|ask| ask_words(&ask.details))
                .unwrap_or_default();
            if !details.is_empty() {
                body = details;
            }
        }
        Some(Asked { body, options, thread, number })
    }

    /// What the Thread of a pane was asked last, on one line, for a card to be titled by (`card_title_words`).
    pub(super) fn thread_task(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        asked_last(&terminal.chat()?.items)
    }

    /// What the card of the tab at `ix` is titled, for the pane that the card tells of: what the agent in it was asked (a Thread: what it
    /// was asked last; a Terminal agent: its task, as its hook told it), else what the tab strip calls the tab (`strip`).
    pub(super) fn card_title_of(&self, ix: usize, pane: PaneId, agent: Option<&rail::Agent>, strip: String, cx: &gpui_kit::App) -> String {
        let named = tabs::non_empty(self.tabs[ix].name.as_deref()).is_some();
        let asked = if self.pane_chats(pane) {
            self.thread_task(pane, cx)
        } else {
            agent.and_then(|agent| tabs::non_empty(agent.task.as_deref())).map(str::to_string)
        };
        card_title_words(named, asked.as_deref(), strip)
    }

    /// What the card of the tab at `ix` is titled as the Board draws it, whose pane is the one that `stand` says (the pane that names the
    /// tab where no pane asks, failed or works, `card_pane`): `card_title_of` for that pane.
    /// The cards and `describe` both say it through this, so that a script reads the title that is drawn.
    pub(in crate::workspace::overview) fn card_title_for(&self, ix: usize, stand: &Stand, agents: &[rail::Agent], strip: String, cx: &gpui_kit::App) -> String {
        let pane = self.card_pane(ix, stand);
        self.card_title_of(ix, pane, self.card_agent(pane, agents), strip, cx)
    }
}
