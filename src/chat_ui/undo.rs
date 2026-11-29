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

/// What a word on the line does when it is clicked.
type Way = Box<dyn Fn(&mut ChatView, &mut Context<ChatView>)>;

/// What the line under a turn says while its undo is being done, and the ways on that it offers.
enum Line {
    Doing,
    /// The words of the question, and whether there is a rest to put back.
    Asked { words: String, rest: bool },
    Failed(String),
}

impl Undoing {
    fn line(&self) -> Line {
        match &self.stage {
            Stage::Reading | Stage::Working => Line::Doing,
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

/// One answer for the rows and their buttons, so that an undo that a click began is refused again at the moment it would write.
fn may_undo(this: &ChatView, cx: &App) -> bool {
    let working = this.undo.as_ref().is_some_and(|going| matches!(going.stage, Stage::Working));
    let Some(log) = this.terminal.read(cx).chat() else {
        return false;
    };
    idle_for_undo(this.local, working, log.working.is_some(), log.asked().is_some())
}

/// A word that does something, with no outline: a tone under it while the pointer is on it.
pub(super) fn quiet(id: (&'static str, usize), label: impl Into<SharedString>, ink: gpui_kit::Hsla) -> Button {
    Button::new(id)
        .label(label)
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

/// Whether the turn that ends at `footer_ix` has already been undone (`kept_turns` has `Rejected` or its checkpoint turn is in `put_back`).
pub(super) fn footer_undone_in(this: &ChatView, footer_ix: usize, cx: &App) -> bool {
    if this.turn_change_state(footer_ix) == chat_tools::HunkState::Rejected {
        return true;
    }
    this.terminal.read(cx).chat().is_some_and(|log| {
        matches!(log.items.get(footer_ix + 1), Some(Item::Checkpoint { turn, scope, .. }) if put_back(&log.items, *turn, scope))
    })
}

pub(super) fn footer_undone(footer_ix: usize, view: &WeakEntity<ChatView>, cx: &App) -> bool {
    view.read_with(cx, |this, cx| footer_undone_in(this, footer_ix, cx)).unwrap_or(false)
}

/// The active undo line for the turn that ends at `footer_ix`, when `checkpoint_row` yielded to `edits_card`.
fn footer_line_for(items: &[Item], footer_ix: usize, state: chat_tools::HunkState, undo: Option<&Undoing>) -> Option<(usize, Line)> {
    if state != chat_tools::HunkState::Pending {
        return None;
    }
    let Some(Item::Checkpoint { turn, scope, root, .. }) = items.get(footer_ix + 1) else {
        return None;
    };
    if put_back(items, *turn, scope) {
        return None;
    }
    let going = undo.filter(|going| going.turn.n == *turn && going.turn.scope == *scope && going.turn.root == Path::new(root.as_str()))?;
    Some((*turn as usize, going.line()))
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
pub(super) fn checkpoint_row(ix: usize, turn: Turn, files: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    if files == 0 {
        return div().w_full().h(px(0.0)).into_any_element();
    }
    let (last, busy, local, line) = view
        .read_with(cx, |this, cx| {
            let log = this.terminal.read(cx).chat();
            let last = log.is_some_and(|log| log.items.iter().rposition(|item| matches!(item, Item::Checkpoint { .. })) == Some(ix));
            let undone = log.is_some_and(|log| put_back(&log.items, turn.n, &turn.scope));
            (last, !may_undo(this, cx) || undone, this.local, this.undo.as_ref().filter(|going| going.turn == turn).map(Undoing::line))
        })
        .unwrap_or((false, true, false, None));
    let n = turn.n as usize;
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
        if !may_undo(self, cx) || self.terminal.read(cx).chat().is_some_and(|log| put_back(&log.items, turn.n, &turn.scope)) {
            return;
        }
        let previous = self.undo.as_ref().map(|going| going.turn.clone());
        self.undid += 1;
        let id = self.undid;
        self.undo = Some(Undoing { id, turn: turn.clone(), stage: Stage::Reading });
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
        if !may_undo(self, cx) {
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
        let Some(turn) = self.undo.as_ref().filter(|going| going.id == id).map(|going| going.turn.clone()) else {
            return;
        };
        match read {
            Ok(reading) if reading.is_back() => self.undo_failed(id, tr!("The files are as they were before this turn already").to_string()),
            // Nobody changed anything since: there is nothing to ask.
            Ok(reading) if reading.conflicts.is_empty() => {
                if may_undo(self, cx) {
                    self.undo_run(id, reading, cx);
                } else {
                    self.undo = None;
                }
            }
            Ok(reading) => {
                if let Some(going) = self.undo.as_mut() {
                    going.stage = Stage::Asked(Box::new(reading));
                }
            }
            Err(error) => self.undo_failed(id, error),
        }
        self.remeasure_undo(&turn, cx);
        cx.notify();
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
        if !may_undo(self, cx) {
            return;
        }
        let Some(going) = self.undo.as_ref() else { return };
        if self.terminal.read(cx).chat().is_some_and(|log| {
            put_back(&log.items, going.turn.n, &going.turn.scope)
                || log
                    .items
                    .iter()
                    .position(|item| {
                        matches!(item, Item::Checkpoint { turn: n, scope, root, .. } if *n == going.turn.n && *scope == going.turn.scope && Path::new(root.as_str()) == going.turn.root)
                    })
                    .and_then(|at| at.checked_sub(1))
                    .is_some_and(|footer_ix| self.turn_change_state(footer_ix) != chat_tools::HunkState::Pending)
        }) {
            return;
        }
        let Stage::Asked(reading) = &going.stage else { return };
        if reading.would_write(false) == 0 {
            return;
        }
        let (id, reading) = (going.id, (**reading).clone());
        self.undo_run(id, reading, cx);
    }

    /// Puts the files back, off the thread of the window. What was changed since the turn is never overwritten.
    fn undo_run(&mut self, id: u64, reading: Reading, cx: &mut Context<Self>) {
        let Some(going) = self.undo.as_mut().filter(|going| going.id == id) else { return };
        let turn = going.turn.clone();
        going.stage = Stage::Working;
        self.remeasure_undo(&turn, cx);
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { kept::undo(&turn.root, &reading.start, &reading.end, &[]).map(|report| (turn, report)) }).await;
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
                if let Some(footer_ix) = self.terminal.read(cx).chat().and_then(|log| {
                    log.items
                        .iter()
                        .position(|item| matches!(item, Item::Checkpoint { turn: n, scope, root, .. } if *n == turn.n && *scope == turn.scope && Path::new(root.as_str()) == turn.root))
                        .and_then(|at| at.checked_sub(1))
                        .filter(|ix| matches!(log.items.get(*ix), Some(Item::Footer { .. })))
                }) {
                    self.kept_turns.insert(footer_ix, chat_tools::HunkState::Rejected);
                }
                let said = Item::Undone { turn: turn.n, scope: turn.scope.clone(), again: false, words: kept::restored_words(&report), root: turn.root.to_string_lossy().into_owned(), around: None };
                self.terminal.update(cx, |terminal, cx| terminal.chat_put(said, cx));
            }
            Err(error) => self.undo_failed(id, error),
        }
        self.remeasure_undo(&turn, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod scope_tests;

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
    fn footer_line_is_absent_when_the_edits_card_is_kept_or_undone() {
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
                left_out: vec![],
                notes: vec![],
            },
            put_back: vec!["b.txt".into()],
            delete: vec![],
            conflicts: vec!["a.txt".into()],
            left: 0,
        };
        let active = Some(Undoing { id: 1, turn, stage: Stage::Asked(Box::new(reading)) });
        let items = vec![footer, kept_cp.clone()];

        assert!(
            footer_line_for(&items, 0, chat_tools::HunkState::Pending, active.as_ref()).is_some(),
            "while pending, the conflict line is shown"
        );
        assert!(
            footer_line_for(&items, 0, chat_tools::HunkState::Accepted, active.as_ref()).is_none(),
            "a Kept card shows no conflict line"
        );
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
