//! Taking a turn back from the conversation: the quiet line under the end of a turn that was kept (how many files it changed, and the one
//! word that takes them back), what that line says while the files are read and put back, the question it asks when somebody changed
//! some of the files since, and the line that says what was done. There is no sheet and no second window: the line is all of it. What is
//! read and asked of git is `chat_checkpoint`; the checkpoints are made by `cursio acp` (`acp::engine::keep`) and arrive as
//! `Item::Checkpoint`.

use super::*;
use crate::chat_checkpoint::{self as kept, Reading, Turn};
use crate::checkpoint::Report;
use crate::design::{Form, Shaped};

/// An undo that was asked for and is not done: what the line under its turn says and holds.
pub(super) struct Undoing {
    /// Which undo it is of those that were asked for, for a reading or an undo that answers after another began.
    id: u64,
    turn: Turn,
    stage: Stage,
    /// Asked by `Undo all` on the card of the turn's changes: the card offers it while the agent works, as it always did, and where the checkpoints cannot be read the patches of the turn put
    /// the files back instead (`revert_by_patches`). The line's `Undo` and the palette's command are not by the card.
    by_card: bool,
}

enum Stage {
    /// What an undo would do is being read.
    Reading,
    /// Some of the files were changed since the turn ended: they stay as they are, and the rest can be put back.
    Asked(Box<Reading>),
    /// The files are being put back.
    Working,
    Failed(String),
}

/// What the card of a turn's changes stands at, by what was done with them: the ONE answer that its words (`Undone`, `Kept`, `Undoing…`), its two buttons and the presses of `Keep all` and
/// `Undo all` all go by (b4924). Each of them read the mark of the turn, the marks of its hunks, the row that says what an undo did and the undo that is under way, and each said what it
/// found: `Keep all` stood on a card where `Undone` stood and did nothing (b4840), and a second press of `Undo all` began the reading again while the first was at work (b4843).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Standing {
    /// Nothing was decided: the changes are offered to be put back or kept.
    Open,
    /// The files are being read or put back: a press of either does nothing until that is done.
    Putting,
    /// They were kept. They can still be put back.
    Kept,
    /// They were put back: there is nothing left to keep, and nothing to put back.
    PutBack,
}

impl Standing {
    /// What the marks say. A turn that was put back is that whatever else was marked; one whose files are being put back is that until they are.
    pub(super) fn of(marked: chat_tools::HunkState, put_back: bool, putting: bool) -> Standing {
        use chat_tools::HunkState::{Accepted, Rejected};
        if put_back || marked == Rejected {
            Standing::PutBack
        } else if putting {
            Standing::Putting
        } else if marked == Accepted {
            Standing::Kept
        } else {
            Standing::Open
        }
    }

    /// Whether the card offers its two ways, `Undo all` and `Keep all`, and they do something: not for what was put back, and not while its files are being put back.
    pub(super) fn offers_ways(self) -> bool {
        matches!(self, Standing::Open | Standing::Kept)
    }
}

/// What a word on the line does when it is clicked.
type Way = Box<dyn Fn(&mut ChatView, &mut Context<ChatView>)>;

/// What the line under a turn says while its undo is being done, and the ways on that it offers.
enum Line {
    Doing,
    /// The words of the question, and whether there is a rest to put back.
    Asked { words: String, rest: bool },
    Failed(String),
    /// Another agent worked in the folder during the turn, and the undo would put back files that this agent did not edit itself: the words that name them, and whether there are files that it did
    /// edit (the way to put back only those).
    Company { words: String, own: bool },
}

impl Undoing {
    fn line(&self) -> Line {
        match &self.stage {
            Stage::Reading | Stage::Working => Line::Doing,
            Stage::Asked(reading) if !reading.who.shared.is_empty() => Line::Company { words: kept::company_words(&reading.who.shared), own: !reading.who.own.is_empty() },
            Stage::Asked(reading) => Line::Asked { words: kept::changed_since_words(&reading.conflicts, reading.would_write(false)), rest: reading.would_write(false) > 0 },
            Stage::Failed(error) => Line::Failed(error.clone()),
        }
    }
}

// ---- the rows ------------------------------------------------------------------------------------------------------------------

/// Whether the conversation is on this computer and at rest, with no undo already running.
fn idle_for_undo(local: bool, working: bool, turn_working: bool, asked: bool) -> bool {
    local && !working && !turn_working && !asked
}

/// Whether the turn was put back already. It is put back once: its line says what was done, below it, and offers nothing more. A turn is its
/// number in its scope: a Thread that went on with another agent holds the turns of two sessions, and the first turn of the new one is not the
/// first turn of the old one, whose undo said so under its own scope.
fn put_back(items: &[Item], turn: u32, scope: &str) -> bool {
    items.iter().any(|item| matches!(item, Item::Undone { turn: n, scope: s, .. } if *n == turn && s == scope))
}

/// How many names of the files that an undo put back the agent is told: the engine says as many as it lists (`acp::engine::undone`), and the count of the others.
const TOLD_NAMES: usize = 3;

/// The longest name, in chars, that is sent to the agent for a file that an undo put back: the engine cuts what it says to a name again.
const TOLD_NAME: usize = 120;

/// The files that an undo put back, as the agent is told of them (`chat::Input::Undone`): what was written back and what the turn had made and was taken away, each once, in the order that the
/// report has them; the first `TOLD_NAMES` by name, and how many others there were. What was left as it was (it was changed since, it could not be put back) is no file that is back.
pub(super) fn files_put_back(report: &Report) -> (Vec<String>, usize) {
    let mut seen = std::collections::HashSet::new();
    let all: Vec<&String> = report.restored.iter().chain(report.deleted.iter()).filter(|file| seen.insert(file.as_str())).collect();
    let names = all.iter().take(TOLD_NAMES).map(|file| crate::graphemes::middle(file, TOLD_NAME)).collect();
    (names, all.len().saturating_sub(TOLD_NAMES))
}

/// One answer for the rows and their buttons, so that an undo that a click began is refused again at the moment it would write. The card's `Undo all` (`by_card`) is offered while the agent
/// works, as it always was: only the conversation being on another computer, or another undo being at its writing, refuses it.
fn may_undo(this: &ChatView, by_card: bool, cx: &App) -> bool {
    let working = this.undo.as_ref().is_some_and(|going| matches!(going.stage, Stage::Working));
    if by_card {
        return this.local && !working;
    }
    let Some(log) = this.terminal.read(cx).chat() else {
        return false;
    };
    idle_for_undo(this.local, working, log.working.is_some(), log.asked().is_some())
}

/// A word that does something, with no outline: a tone under it while the pointer is on it.
pub(super) fn quiet(id: (&'static str, usize), label: impl Into<SharedString>, ink: gpui_kit::Hsla) -> Button {
    quiet_base(id, ink).label(label)
}

/// `quiet` for a word that changes with what it is doing (`Copy plan` and then `Copied`): `words` are all the words it can have and `shown` the one it has now. The button is as wide as the widest
/// of them, so that what stands beside it does not slide when the word changes (`widgets::room_for_words`).
pub(super) fn quiet_of(id: (&'static str, usize), words: &[&str], shown: usize, ink: gpui_kit::Hsla) -> Button {
    let (now, stack) = crate::widgets::room_for_words(words, shown);
    quiet_base(id, ink).accessibility_label(now).child(stack)
}

/// What a quiet button is before it has its word.
fn quiet_base(id: (&'static str, usize), ink: gpui_kit::Hsla) -> Button {
    Button::new(id)
        .ghost()
        .compact()
        .with_size(Size::XSmall)
        .h(px(PILL))
        .px(px(S2))
        .shaped(Form::Chip)
        .text_size(px(THREAD_META))
        .text_color(ink)
        .tab_stop(true)
        .key_context(crate::controls::stop_context(format!("{}-{}", id.0, id.1)))
}

/// The one place that draws what an active undo says ("Undoing…", the conflict question and its buttons, or why it failed):
/// `checkpoint_row` uses it when the turn has no `edits_card`, and `footer_line` uses it inside `edits_card` when the checkpoint line yields.
fn line_row(n: usize, line: Line, theme: Theme, view: &WeakEntity<ChatView>) -> Div {
    let button = |name: &'static str, label: &'static str, ink: gpui_kit::Hsla, on: Way| {
        let view = view.clone();
        named(
            quiet((name, n), label, ink).on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| on(this, cx)).ok();
            }),
            move || format!("{name}-{n}"),
        )
        .into_any_element()
    };
    let (words, ways) = match line {
        Line::Doing => (tr!("Undoing\u{2026}").to_string(), Vec::new()),
        Line::Asked { words, rest } => {
            let go = rest.then(|| button("undo-rest", tr!("Undo the rest"), theme.text, Box::new(|this, cx| this.undo_go(cx))));
            (words, go.into_iter().chain([button("undo-cancel", tr!("Cancel"), dim(theme), Box::new(|this, cx| this.close_undo(cx)))]).collect())
        }
        Line::Failed(error) => (error, vec![button("undo-close", tr!("Close"), dim(theme), Box::new(|this, cx| this.close_undo(cx)))]),
        Line::Company { words, own } => {
            let own_way = own.then(|| button("undo-own", tr!("Undo its own files"), theme.text, Box::new(|this, cx| this.undo_go_with(true, cx))));
            let all = button("undo-all", tr!("Undo all"), theme.text, Box::new(|this, cx| this.undo_go_with(false, cx)));
            let cancel = button("undo-cancel", tr!("Cancel"), dim(theme), Box::new(|this, cx| this.close_undo(cx)));
            (words, own_way.into_iter().chain([all, cancel]).collect())
        }
    };
    named(
        div()
            .w_full()
            .min_h(px(PILL))
            .flex()
            .items_center()
            .gap(px(S2))
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .child(div().flex_1().min_w_0().child(SharedString::from(words)))
            .children((!ways.is_empty()).then(|| div().flex_none().flex().items_center().gap(px(S1)).children(ways))),
        move || format!("undo-line-{n}"),
    )
}

/// The active undo line for the turn that ends at `footer_ix`, when `checkpoint_row` yielded to `edits_card`.
fn footer_line_for(items: &[Item], footer_ix: usize, state: chat_tools::HunkState, undo: Option<&Undoing>) -> Option<(usize, Line)> {
    // A card that stands at `Undone` says it itself and has no line; a kept card still has `Undo all`, so what that asks and what failed in it show here.
    if state == chat_tools::HunkState::Rejected {
        return None;
    }
    let Some(Item::Checkpoint { turn, scope, root, .. }) = items.get(footer_ix + 1) else {
        return None;
    };
    if put_back(items, *turn, scope) {
        return None;
    }
    let going = undo.filter(|going| going.turn.n == *turn && going.turn.scope == *scope && going.turn.root == Path::new(root.as_str()))?;
    // While it reads or writes the card says `Undoing…` where `Undo all` was (`Standing::Putting`): the line under its head says it only for what it asks and what failed.
    match going.line() {
        Line::Doing => None,
        line => Some((*turn as usize, line)),
    }
}

pub(super) fn footer_line(footer_ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Option<Div> {
    let (n, line) = view
        .read_with(cx, |this, cx| {
            let log = this.terminal.read(cx).chat()?;
            footer_line_for(&log.items, footer_ix, this.turn_change_state(footer_ix), this.undo.as_ref())
        })
        .ok()
        .flatten()?;
    Some(line_row(n, line, theme, view))
}

/// The line under the end of a turn that was kept: how many files the turn changed and, at its right, the one way to take it back. The
/// way shows on the last such line all the time, and on the others when the pointer is on the line (as the buttons at the end of a turn
/// do); where the agent is at work, or is on another computer (whose files are not here), it is not offered. A click puts the files back
/// at once; when somebody changed some of them since, the line says so in words and asks whether to put back the rest. A turn that changed
/// no file has no line.
///
/// `beside` is how many of its files the card at the end of the turn does not list (`turn::checkpoint_beside`): the line then only says so, and has no way of its own (the
/// card's `Undo all` puts those files back with the others, and says what comes of it), and it is gone once they are put back.
pub(super) fn checkpoint_row(ix: usize, turn: Turn, files: usize, beside: Option<usize>, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    if files == 0 {
        return div().w_full().h(px(0.0)).into_any_element();
    }
    let (last, busy, local, line, undone) = view
        .read_with(cx, |this, cx| {
            let log = this.terminal.read(cx).chat();
            let last = log.is_some_and(|log| log.items.iter().rposition(|item| matches!(item, Item::Checkpoint { .. })) == Some(ix));
            let undone = log.is_some_and(|log| put_back(&log.items, turn.n, &turn.scope));
            (last, !may_undo(this, false, cx) || undone, this.local, this.undo.as_ref().filter(|going| going.turn == turn).map(Undoing::line), undone)
        })
        .unwrap_or((false, true, false, None, true));
    let n = turn.n as usize;
    if let Some(more) = beside {
        if undone {
            return div().w_full().h(px(0.0)).into_any_element();
        }
        return named(
            div()
                .w_full()
                .min_h(px(PILL))
                .flex()
                .items_center()
                .text_size(px(THREAD_META))
                .text_color(dim(theme))
                .child(div().flex_1().min_w_0().child(SharedString::from(kept::beside_words(more)))),
            move || format!("checkpoint-beside-{n}"),
        )
        .into_any_element();
    }
    if let Some(line) = line {
        return line_row(n, line, theme, view).into_any_element();
    }
    let group: SharedString = format!("checkpoint-{ix}").into();
    let again = turn.clone();
    let click_view = view.clone();
    let undo = named(
        quiet(("turn-undo", n), tr!("Undo"), dim(theme)).on_click(move |_: &ClickEvent, _, cx| {
            let again = again.clone();
            click_view.update(cx, |this, cx| this.begin_undo(again, cx)).ok();
        }),
        move || format!("turn-undo-{n}"),
    )
    .into_any_element();
    let ways: Vec<AnyElement> = (local && !busy).then_some(undo).into_iter().collect();
    div()
        .w_full()
        .min_h(px(PILL))
        .group(group.clone())
        .flex()
        .items_center()
        .gap(px(S2))
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .child(div().flex_1().min_w_0().child(SharedString::from(kept::row_words(files))))
        .children((!ways.is_empty()).then(|| {
            let ways = div().flex_none().flex().items_center().gap(px(S1)).children(ways);
            if last {
                ways.into_any_element()
            } else {
                // Shown where the pointer is on the line, and where the keyboard is among its words.
                let among = view.read_with(cx, |this, cx| this.group_handle(&format!("checkpoint-ways-{ix}"), cx)).unwrap_or_else(|_| cx.focus_handle());
                div().id(("checkpoint-ways", ix)).track_focus(&among).opacity(0.0).group_hover(group, |style| style.opacity(1.0)).in_focus(|style| style.opacity(1.0)).child(ways).into_any_element()
            }
        }))
        .into_any_element()
}

/// What an undo did, as a line of the conversation: "3 files restored". It is the end of it: an undo is not taken back.
pub(super) fn undone_row(words: &str, theme: Theme) -> AnyElement {
    div()
        .w_full()
        .min_h(px(PILL))
        .flex()
        .items_center()
        .gap(px(S2))
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .child(glyph(assets::UNDO, 12.0, dim(theme)))
        .child(div().flex_1().min_w_0().child(SharedString::from(words.to_string())))
        .into_any_element()
}

// ---- what is done ----------------------------------------------------------------------------------------------------------------

impl ChatView {
    /// Reads what taking `turn` back would do. Where nothing was changed since, the files go back at once; where something was, the line
    /// under the turn says so and asks.
    pub fn open_undo(&mut self, turn: Turn, _window: &mut Window, cx: &mut Context<Self>) {
        self.begin_undo(turn, cx);
    }

    fn remeasure_undo(&mut self, turn: &Turn, cx: &mut Context<Self>) {
        let Some(at) = self.terminal.read(cx).chat().and_then(|log| {
            log.items.iter().position(|item| {
                matches!(item, Item::Checkpoint { turn: n, scope, root, .. } if *n == turn.n && *scope == turn.scope && Path::new(root.as_str()) == turn.root)
            })
        }) else {
            return;
        };
        self.remeasure_message(at, cx);
        if at > 0 {
            self.remeasure_message(at - 1, cx);
        }
    }

    fn begin_undo(&mut self, turn: Turn, cx: &mut Context<Self>) {
        self.begin_undo_as(turn, false, cx);
    }

    /// `Undo all` on the card of the turn's changes, for a turn that has checkpoints (`by_card`: see `Undoing`).
    pub(super) fn begin_card_undo(&mut self, turn: Turn, cx: &mut Context<Self>) {
        self.begin_undo_as(turn, true, cx);
    }

    /// What the card of the turn that ends at `footer_ix` stands at (`Standing`).
    pub(super) fn turn_standing(&self, footer_ix: usize, cx: &App) -> Standing {
        let marked = self.turn_change_state(footer_ix);
        let Some(Item::Checkpoint { turn, scope, root, .. }) = self.terminal.read(cx).chat().and_then(|log| log.items.get(footer_ix + 1)) else {
            return Standing::of(marked, false, false);
        };
        let put = self.terminal.read(cx).chat().is_some_and(|log| put_back(&log.items, *turn, scope));
        let putting = self
            .undo
            .as_ref()
            .is_some_and(|going| matches!(going.stage, Stage::Reading | Stage::Working) && going.turn.n == *turn && going.turn.scope == *scope && going.turn.root == Path::new(root.as_str()));
        Standing::of(marked, put, putting)
    }

    /// Where the card of `turn` ends: the place of the footer that its checkpoint row follows.
    fn footer_of(&self, turn: &Turn, cx: &App) -> Option<usize> {
        self.terminal.read(cx).chat().and_then(|log| {
            log.items
                .iter()
                .position(|item| matches!(item, Item::Checkpoint { turn: n, scope, root, .. } if *n == turn.n && *scope == turn.scope && Path::new(root.as_str()) == turn.root))
                .and_then(|at| at.checked_sub(1))
                .filter(|ix| matches!(log.items.get(*ix), Some(Item::Footer { .. })))
        })
    }

    /// What a turn that is put back through its checkpoints leaves where they do not reach: a file outside the folder of the project is in none of them, and a window never writes there, so the card that comes to say `Undone` says,
    /// once for each such file, that it was left (`chat_tools::left_outside_words`), as the patches do where they are what puts the turn back.
    fn say_what_lies_outside(&mut self, turn: &Turn, cx: &mut Context<Self>) {
        let Some(footer_ix) = self.footer_of(turn, cx) else { return };
        let (cwd, hunks, ..) = self.turn_hunks_to_put_back(footer_ix, cx);
        for words in chat_tools::left_outside_words(&turn.root, &cwd, &hunks) {
            self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
        }
    }

    /// Begins the undo of `turn`: what it would do is read off the thread of the window (git is asked), and the line under the turn says what comes of it. A second press while the first is at
    /// its reading or its writing does nothing (b4843).
    fn begin_undo_as(&mut self, turn: Turn, by_card: bool, cx: &mut Context<Self>) {
        if !may_undo(self, by_card, cx) || self.terminal.read(cx).chat().is_some_and(|log| put_back(&log.items, turn.n, &turn.scope)) {
            return;
        }
        if self.undo.as_ref().is_some_and(|going| going.turn == turn && matches!(going.stage, Stage::Reading | Stage::Working)) {
            return;
        }
        let previous = self.undo.as_ref().map(|going| going.turn.clone());
        self.undid += 1;
        let id = self.undid;
        self.undo = Some(Undoing { id, turn: turn.clone(), stage: Stage::Reading, by_card });
        if let Some(previous) = previous.filter(|previous| *previous != turn) {
            self.remeasure_undo(&previous, cx);
        }
        self.remeasure_undo(&turn, cx);
        cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { kept::read(&turn) }).await;
            this.update(cx, |this, cx| this.undo_read(id, read, cx)).ok();
        })
        .detach();
        cx.notify();
    }

    /// The last turn of the conversation, when it can be taken back from here: it was kept and changed files, the files are on this
    /// computer, and the agent is at rest.
    fn last_turn_to_undo(&self, cx: &App) -> Option<Turn> {
        if !may_undo(self, false, cx) {
            return None;
        }
        let log = self.terminal.read(cx).chat()?;
        let (at, turn) = kept::last_kept(&log.items)?;
        if put_back(&log.items, turn.n, &turn.scope) {
            return None;
        }
        if at > 0
            && matches!(log.items.get(at - 1), Some(Item::Footer { .. }))
            && self.turn_change_state(at - 1) != chat_tools::HunkState::Pending
        {
            return None;
        }
        Some(turn)
    }

    /// Whether the last turn can be taken back from here (see `last_turn_to_undo`): what the palette's command is shown for.
    pub fn can_undo_last_turn(&self, cx: &App) -> bool {
        self.last_turn_to_undo(cx).is_some()
    }

    /// Takes the last turn of the conversation back, when it can be.
    pub fn undo_last_turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(turn) = self.last_turn_to_undo(cx) {
            self.open_undo(turn, window, cx);
        }
    }

    fn undo_read(&mut self, id: u64, read: Result<Reading, String>, cx: &mut Context<Self>) {
        let Some((turn, by_card)) = self.undo.as_ref().filter(|going| going.id == id).map(|going| (going.turn.clone(), going.by_card)) else {
            return;
        };
        // Where another agent worked in the folder, the files that this agent did not edit itself are told apart: they are asked about.
        let read = read.map(|reading| self.with_company(reading, &turn, cx));
        match read {
            // The card's own word is what says that the files are back already: it stands at `Undone`, and nothing is written or said.
            Ok(reading) if reading.is_back() && by_card => {
                self.undo = None;
                self.say_what_lies_outside(&turn, cx);
                if let Some(footer_ix) = self.footer_of(&turn, cx) {
                    self.kept_turns.insert(footer_ix, chat_tools::HunkState::Rejected);
                }
            }
            Ok(reading) if reading.is_back() => self.undo_failed(id, tr!("Already as before this turn").to_string()),
            // Nobody changed anything since, and no file is in doubt: there is nothing to ask.
            Ok(reading) if reading.conflicts.is_empty() && reading.who.shared.is_empty() => {
                if may_undo(self, by_card, cx) {
                    self.undo_run(id, reading, None, cx);
                } else {
                    self.undo = None;
                }
            }
            Ok(reading) => {
                if let Some(going) = self.undo.as_mut() {
                    going.stage = Stage::Asked(Box::new(reading));
                }
            }
            // The checkpoints of the turn cannot be read (they were cleared away, or git does not answer): nothing was written, and the card goes on by the turn's own patches, as it did.
            Err(_) if by_card => {
                self.undo = None;
                if let Some(footer_ix) = self.footer_of(&turn, cx) {
                    self.revert_by_patches(footer_ix, cx);
                }
            }
            Err(error) => self.undo_failed(id, error),
        }
        self.remeasure_undo(&turn, cx);
        cx.notify();
    }

    /// Where another agent worked in the folder during the turn (the line that the window put under its end says so), the files that an undo would write back are told apart: the ones that this agent
    /// edited itself, by what its edit calls told (the card of the turn lists them), and the others, which may be the work of that other agent and are asked about. A turn that nobody else worked in is as it was read.
    fn with_company(&self, mut reading: Reading, turn: &Turn, cx: &App) -> Reading {
        let Some(log) = self.terminal.read(cx).chat() else { return reading };
        let place = log.items.iter().position(|item| {
            matches!(item, Item::Checkpoint { turn: n, scope, root, .. } if *n == turn.n && *scope == turn.scope && Path::new(root.as_str()) == turn.root)
        });
        let Some(at) = place else { return reading };
        if log.company_of(at).is_none() {
            return reading;
        }
        let Some(footer) = at.checked_sub(1).filter(|footer| matches!(log.items.get(*footer), Some(Item::Footer { .. }))) else { return reading };
        let cwd = super::govern::folder_of(&log.cwd);
        let edited: Vec<String> = super::cards::turn_edits(&log.items, footer, &cwd).into_iter().map(|file| file.path).collect();
        let writing: Vec<String> = reading.put_back.iter().chain(&reading.delete).cloned().collect();
        let (own, shared) = kept::split_own(&writing, &edited, &turn.root, &cwd);
        reading.who.own = own;
        reading.who.shared = shared;
        reading
    }

    /// The agent of this Thread is told which files are back as they were before the turn, once, with its next message (`chat::Input::Undone`), so that the message does not build on edits that are
    /// gone. The line under the turn says it to the person already, so nothing is shown here, and nothing is said where the agent cannot be reached now (the link is mended, or a sign-in goes on): the
    /// agent that is there at the next message is told what it holds, and the files are what they are. Nothing is sent where nothing was put back.
    pub(super) fn tell_what_is_back(&mut self, report: &Report, cx: &mut Context<Self>) {
        let (files, more) = files_put_back(report);
        if files.is_empty() && more == 0 {
            return;
        }
        let input = chat::Input::Undone { files, more };
        if chat::too_long_to_say(&input) {
            return;
        }
        #[cfg(all(test, feature = "offscreen"))]
        {
            window_tests::told(&input);
            window_tests::told_by(self.terminal.read(cx).chat().and_then(|log| log.session.clone()), &input);
        }
        self.terminal.read(cx).send_chat(&input);
    }

    fn undo_failed(&mut self, id: u64, error: String) {
        if let Some(going) = self.undo.as_mut().filter(|going| going.id == id) {
            going.stage = Stage::Failed(error);
        }
    }

    /// Clears any active `self.undo` belonging to the turn that ends at `footer_ix` (unless it is already writing).
    pub(super) fn clear_undo_for_footer(&mut self, footer_ix: usize, cx: &mut Context<Self>) {
        if self.undo.as_ref().is_none_or(|going| matches!(going.stage, Stage::Working)) {
            return;
        }
        let matches = self.terminal.read(cx).chat().is_some_and(|log| {
            matches!(
                (log.items.get(footer_ix + 1), self.undo.as_ref()),
                (Some(Item::Checkpoint { turn, scope, root, .. }), Some(going))
                    if going.turn.n == *turn && going.turn.scope == *scope && going.turn.root == Path::new(root.as_str())
            )
        });
        if matches && let Some(going) = self.undo.take() {
            self.remeasure_undo(&going.turn, cx);
        }
    }

    /// What the line under the turn says now, for the tests of what an undo asks and of what it says when it fails.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn undo_said(&self) -> Option<String> {
        self.undo.as_ref().map(|going| match going.line() {
            Line::Doing => tr!("Undoing\u{2026}").to_string(),
            Line::Asked { words, .. } | Line::Company { words, .. } => words,
            Line::Failed(error) => error,
        })
    }

    /// Puts the line away, unless the files are being put back: that is done whatever the window does.
    fn close_undo(&mut self, cx: &mut Context<Self>) {
        if self.undo.as_ref().is_none_or(|going| matches!(going.stage, Stage::Working)) {
            return;
        }
        if let Some(going) = self.undo.take() {
            self.remeasure_undo(&going.turn, cx);
        }
        cx.notify();
    }

    /// "Undo the rest": the files that were not changed since go back, and the ones that were stay as they are.
    fn undo_go(&mut self, cx: &mut Context<Self>) {
        self.undo_go_with(false, cx);
    }

    /// The answer of an undo that asked: all the files that it holds go back (the ones that were changed since stay as they are), or, where another agent worked in the folder and `own_only` is said,
    /// only the files that this agent edited itself.
    fn undo_go_with(&mut self, own_only: bool, cx: &mut Context<Self>) {
        let Some(going) = self.undo.as_ref() else { return };
        if !may_undo(self, going.by_card, cx) {
            return;
        }
        if self.terminal.read(cx).chat().is_some_and(|log| {
            put_back(&log.items, going.turn.n, &going.turn.scope)
                || log
                    .items
                    .iter()
                    .position(|item| {
                        matches!(item, Item::Checkpoint { turn: n, scope, root, .. } if *n == going.turn.n && *scope == going.turn.scope && Path::new(root.as_str()) == going.turn.root)
                    })
                    .and_then(|at| at.checked_sub(1))
                    .is_some_and(|footer_ix| self.turn_change_state(footer_ix) == chat_tools::HunkState::Rejected)
        }) {
            return;
        }
        let Stage::Asked(reading) = &going.stage else { return };
        if reading.would_write(false) == 0 {
            return;
        }
        let only = own_only.then(|| reading.who.own.clone());
        if only.as_ref().is_some_and(Vec::is_empty) {
            return;
        }
        let (id, reading) = (going.id, (**reading).clone());
        self.undo_run(id, reading, only, cx);
    }

    /// Puts the files back, off the thread of the window: all of them, or the ones in `only`. What was changed since the turn is never overwritten.
    fn undo_run(&mut self, id: u64, reading: Reading, only: Option<Vec<String>>, cx: &mut Context<Self>) {
        let Some(going) = self.undo.as_mut().filter(|going| going.id == id) else { return };
        let turn = going.turn.clone();
        going.stage = Stage::Working;
        self.remeasure_undo(&turn, cx);
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    let said = match &only {
                        Some(only) => kept::undo_only(&turn.root, &reading.start, &reading.end, only),
                        None => kept::undo(&turn.root, &reading.start, &reading.end, &[]),
                    };
                    said.map(|report| (turn, report))
                })
                .await;
            this.update(cx, |this, cx| this.undo_done(id, done, cx)).ok();
        })
        .detach();
        cx.notify();
    }

    fn undo_done(&mut self, id: u64, done: Result<(Turn, Report), String>, cx: &mut Context<Self>) {
        let Some(turn) = self.undo.as_ref().filter(|going| going.id == id).map(|going| going.turn.clone()) else {
            return;
        };
        match done {
            Ok((turn, report)) => {
                self.undo = None;
                self.say_what_lies_outside(&turn, cx);
                if let Some(footer_ix) = self.footer_of(&turn, cx) {
                    self.kept_turns.insert(footer_ix, chat_tools::HunkState::Rejected);
                }
                let said = Item::Undone { turn: turn.n, scope: turn.scope.clone(), again: false, words: kept::restored_words(&report), root: turn.root.to_string_lossy().into_owned(), around: None };
                self.terminal.update(cx, |terminal, cx| terminal.chat_put(said, cx));
                self.tell_what_is_back(&report, cx);
            }
            // Why, and no more: files that may be half put back are not put back again by another way (b4842).
            Err(error) => self.undo_failed(id, tr_f!("The files were not restored: {why}", why = error)),
        }
        self.remeasure_undo(&turn, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod scope_tests;

#[cfg(test)]
mod told_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_waits_when_remote_or_when_a_turn_an_ask_or_another_undo_is_under_way() {
        assert!(idle_for_undo(true, false, false, false));
        assert!(!idle_for_undo(false, false, false, false), "remote conversations do not undo local files");
        assert!(!idle_for_undo(true, true, false, false), "another undo is already writing");
        assert!(!idle_for_undo(true, false, true, false), "the agent is mid-turn");
        assert!(!idle_for_undo(true, false, false, true), "the agent is waiting on an ask");
    }

    #[test]
    fn a_turn_that_was_put_back_is_not_offered_again_and_the_turns_around_it_are() {
        let kept = |turn: u32| Item::Checkpoint { turn, scope: "s".into(), root: "/r".into(), files: 3 };
        let undone = |turn: u32| Item::Undone { turn, scope: "s".into(), again: false, words: "3 files restored".into(), root: "/r".into(), around: None };
        let items = vec![kept(1), kept(2), undone(1)];
        assert!(put_back(&items, 1, "s"), "the turn that was undone");
        assert!(!put_back(&items, 2, "s"), "the one after it was not");
        assert!(!put_back(&[kept(1)], 1, "s"), "a kept turn that nobody undid");
        assert!(!put_back(&[], 1, "s"));
    }

    #[test]
    fn what_a_card_stands_at_is_one_answer_of_what_was_marked_what_was_put_back_and_what_is_under_way() {
        use chat_tools::HunkState::{Accepted, Pending, Rejected};
        for (marked, put_back, putting, want) in [
            (Pending, false, false, Standing::Open),
            (Pending, false, true, Standing::Putting),
            (Accepted, false, false, Standing::Kept),
            (Accepted, false, true, Standing::Putting),
            (Rejected, false, false, Standing::PutBack),
            (Pending, true, false, Standing::PutBack),
            (Accepted, true, false, Standing::PutBack),
            (Rejected, true, true, Standing::PutBack),
        ] {
            assert_eq!(Standing::of(marked, put_back, putting), want, "{marked:?}, put back {put_back}, putting {putting}");
        }
        assert!(Standing::Open.offers_ways() && Standing::Kept.offers_ways(), "a turn that is open or kept can be put back or kept");
        assert!(!Standing::Putting.offers_ways() && !Standing::PutBack.offers_ways(), "what is being put back, and what was, offers neither");
    }

    #[test]
    fn footer_line_shows_for_an_open_or_kept_card_and_is_absent_for_an_undone_one() {
        let kept_cp = Item::Checkpoint { turn: 1, scope: "chat-s".into(), root: "/r".into(), files: 2 };
        let footer = Item::Footer { how: chat::How::Fine, words: "done".into(), secs: 1 };
        let turn = Turn { root: PathBuf::from("/r"), scope: "chat-s".into(), n: 1 };
        let reading = Reading {
            start: crate::checkpoint::Checkpoint {
                scope: "chat-s".into(),
                n: 1,
                label: "1-start".into(),
                kind: crate::checkpoint::Kind::Start,
                turn: Some(1),
                commit: "c1".into(),
                tree: "t1".into(),
                at: 0,
                head: None,
                left_out: vec![],
                notes: vec![],
            },
            end: crate::checkpoint::Checkpoint {
                scope: "chat-s".into(),
                n: 2,
                label: "1-end".into(),
                kind: crate::checkpoint::Kind::End,
                turn: Some(1),
                commit: "c2".into(),
                tree: "t2".into(),
                at: 0,
                head: None,
                left_out: vec![],
                notes: vec![],
            },
            put_back: vec!["b.txt".into()],
            delete: vec![],
            conflicts: vec!["a.txt".into()],
            left: 0,
            who: kept::Authorship::default(),
        };
        let active = Some(Undoing { id: 1, turn, stage: Stage::Asked(Box::new(reading)), by_card: false });
        let items = vec![footer, kept_cp.clone()];

        assert!(
            footer_line_for(&items, 0, chat_tools::HunkState::Pending, active.as_ref()).is_some(),
            "while pending, the conflict line is shown"
        );
        // Mended to the new fact (b4842): the card's `Undo all` goes through this line now, and a kept card still has it, so a kept card shows the question and what failed.
        assert!(
            footer_line_for(&items, 0, chat_tools::HunkState::Accepted, active.as_ref()).is_some(),
            "a Kept card shows the conflict line of its `Undo all`"
        );
        let failed = Some(Undoing { id: 2, turn: Turn { root: PathBuf::from("/r"), scope: "chat-s".into(), n: 1 }, stage: Stage::Failed("why".into()), by_card: true });
        assert!(matches!(footer_line_for(&items, 0, chat_tools::HunkState::Accepted, failed.as_ref()), Some((1, Line::Failed(_)))), "what failed is said under the card");
        let reading_now = Some(Undoing { id: 3, turn: Turn { root: PathBuf::from("/r"), scope: "chat-s".into(), n: 1 }, stage: Stage::Reading, by_card: true });
        assert!(footer_line_for(&items, 0, chat_tools::HunkState::Pending, reading_now.as_ref()).is_none(), "while it reads, the card says `Undoing…` itself");
        assert!(
            footer_line_for(&items, 0, chat_tools::HunkState::Rejected, active.as_ref()).is_none(),
            "an Undone card shows no conflict line"
        );
        let undone_items = vec![
            Item::Footer { how: chat::How::Fine, words: "done".into(), secs: 1 },
            kept_cp,
            Item::Undone { turn: 1, scope: "chat-s".into(), again: false, words: "1 file restored".into(), root: "/r".into(), around: None },
        ];
        assert!(
            footer_line_for(&undone_items, 0, chat_tools::HunkState::Pending, active.as_ref()).is_none(),
            "a turn with an Undone item shows no conflict line"
        );
    }
}
