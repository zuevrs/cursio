//! Taking a turn back from the conversation: the quiet line under the end of a turn that was kept (what it changed, and the way to undo
//! it), the sheet over the conversation in which the person sees what that would do before it is done, and the line that says what was
//! done, with the way to take that back. What is read and asked of git is `chat_checkpoint`; the checkpoints are made by `cursio acp`
//! (`acp::engine::keep`) and arrive as `Item::Checkpoint`.

use super::*;
use crate::chat_checkpoint::{self as kept, Reading, Turn};
use crate::checkpoint::Report;
use crate::controls;
use gpui_kit::{MouseButton, MouseDownEvent};

/// How wide the sheet is.
const SHEET: f32 = 480.0;

/// The sheet over the conversation in which a turn is taken back.
pub(super) struct Sheet {
    /// Which sheet it is of those that were opened, for a reading or an undo that was asked for another to be let go of.
    id: u64,
    turn: Turn,
    stage: Stage,
    /// The choice for the files that were changed since the turn: put back as well, or kept as they are (the default).
    overwrite: bool,
    focus: FocusHandle,
}

enum Stage {
    /// What an undo would do is being read.
    Reading,
    Ready(Reading),
    /// The files are being put back.
    Working(Reading),
    Failed(String),
}

// ---- the rows ------------------------------------------------------------------------------------------------------------------

/// Whether the conversation is on this computer and at rest, with no undo already running.
fn idle_for_undo(local: bool, sheet_working: bool, turn_working: bool, asked: bool) -> bool {
    local && !sheet_working && !turn_working && !asked
}

/// One answer for the rows, the sheet and its buttons, so that an undo that a click began is refused again at the moment it would write.
fn may_undo(this: &ChatView, cx: &App) -> bool {
    let sheet_working = this.undo.as_ref().is_some_and(|sheet| matches!(sheet.stage, Stage::Working(_)));
    let Some(log) = this.terminal.read(cx).chat() else {
        return false;
    };
    idle_for_undo(this.local, sheet_working, log.working.is_some(), log.asked().is_some())
}

/// The line under the end of a turn that was kept: that its files were, how many the turn changed, and, at its right, the way to take
/// it back. The way shows on the last such line all the time, and on the others when the pointer is on the line (as the buttons at the
/// end of a turn do); where the agent is at work, or is on another computer (whose files are not here), it is not offered.
pub(super) fn checkpoint_row(ix: usize, turn: Turn, files: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (last, busy, local) = view
        .read_with(cx, |this, cx| {
            let log = this.terminal.read(cx).chat();
            let last = log.is_some_and(|log| log.items.iter().rposition(|item| matches!(item, Item::Checkpoint { .. })) == Some(ix));
            (last, !may_undo(this, cx), this.local)
        })
        .unwrap_or((false, true, false));
    let group: SharedString = format!("checkpoint-{ix}").into();
    let n = turn.n;
    let way = (files > 0 && local).then(|| {
        let open = view.clone();
        named(
            Button::new(("turn-undo", n as usize))
                .label("Undo")
                .outline()
                .compact()
                .with_size(Size::XSmall)
                .h(px(PILL - 2.0))
                .px(px(S3))
                .rounded(px(PILL / 2.0))
                .text_size(px(META))
                .text_color(theme.text)
                .tab_stop(false)
                .when(busy, |button| button.opacity(controls::DISABLED))
                .tooltip(if busy { "Wait for the turn to end" } else { "Put the files back as they were before this turn" })
                .when(!busy, |button| {
                    button.on_click(move |_: &ClickEvent, window, cx| {
                        let turn = turn.clone();
                        open.update(cx, |this, cx| this.open_undo(turn, window, cx)).ok();
                    })
                }),
            move || format!("turn-undo-{n}"),
        )
        .into_any_element()
    });
    div()
        .w_full()
        .min_h(px(PILL))
        .group(group.clone())
        .flex()
        .items_center()
        .gap(px(S2))
        .text_size(px(META))
        .text_color(dim(theme))
        .child(div().flex_1().min_w_0().child(SharedString::from(kept::row_words(files))))
        .children(way.map(|way| {
            if last { way } else { div().opacity(0.0).group_hover(group, |style| style.opacity(1.0)).child(way).into_any_element() }
        }))
        .into_any_element()
}

/// What an undo did, as a line of the conversation, with the way to take it back while there is one.
#[allow(clippy::too_many_arguments)]
pub(super) fn undone_row(ix: usize, turn: u32, again: bool, words: &str, can_go_back: bool, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (busy, local) = view.read_with(cx, |this, cx| (!may_undo(this, cx), this.local)).unwrap_or((true, false));
    let way = (can_go_back && local).then(|| {
        let back = view.clone();
        named(
            Button::new(("undo-again", ix))
                .label(if again { "Undo again" } else { "Undo the undo" })
                .outline()
                .compact()
                .with_size(Size::XSmall)
                .h(px(PILL - 2.0))
                .px(px(S3))
                .rounded(px(PILL / 2.0))
                .text_size(px(META))
                .text_color(theme.text)
                .tab_stop(false)
                .when(busy, |button| button.opacity(controls::DISABLED))
                .tooltip(if again { "Put the files back as they were before the turn once more" } else { "Bring the changes of the turn back, as the agent made them" })
                .when(!busy, |button| {
                    button.on_click(move |_: &ClickEvent, _, cx| {
                        back.update(cx, |this, cx| this.undo_again(ix, cx)).ok();
                    })
                }),
            move || format!("undo-the-undo-{turn}"),
        )
        .into_any_element()
    });
    div()
        .w_full()
        .min_h(px(PILL))
        .flex()
        .items_center()
        .gap(px(S2))
        .text_size(px(META))
        .text_color(dim(theme))
        .child(glyph(assets::UNDO, 12.0, dim(theme)))
        .child(div().flex_1().min_w_0().child(SharedString::from(words.to_string())))
        .children(way)
        .into_any_element()
}

// ---- what is done ----------------------------------------------------------------------------------------------------------------

impl ChatView {
    /// Opens the sheet in which `turn` is taken back, and reads what that would do.
    pub fn open_undo(&mut self, turn: Turn, window: &mut Window, cx: &mut Context<Self>) {
        if self.undo.as_ref().is_some_and(|sheet| matches!(sheet.stage, Stage::Working(_))) {
            return;
        }
        self.undid += 1;
        let id = self.undid;
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.undo = Some(Sheet { id, turn: turn.clone(), stage: Stage::Reading, overwrite: false, focus });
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
        kept::last_kept(&log.items).map(|(_, turn)| turn)
    }

    /// Whether the last turn can be taken back from here (see `last_turn_to_undo`): what the palette's command is shown for.
    pub fn can_undo_last_turn(&self, cx: &App) -> bool {
        self.last_turn_to_undo(cx).is_some()
    }

    /// Opens the sheet for the last turn of the conversation, when it can be taken back.
    pub fn undo_last_turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(turn) = self.last_turn_to_undo(cx) {
            self.open_undo(turn, window, cx);
        }
    }

    fn undo_read(&mut self, id: u64, read: Result<Reading, String>, cx: &mut Context<Self>) {
        let Some(sheet) = self.undo.as_mut().filter(|sheet| sheet.id == id) else { return };
        sheet.stage = match read {
            Ok(reading) => Stage::Ready(reading),
            Err(error) => Stage::Failed(error),
        };
        cx.notify();
    }

    /// Puts the sheet away, unless the files are being put back: that is done whatever the window does.
    fn close_undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.undo.as_ref().is_none_or(|sheet| matches!(sheet.stage, Stage::Working(_))) {
            return;
        }
        self.undo = None;
        forget_named("undo-");
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn undo_choose(&mut self, overwrite: bool, cx: &mut Context<Self>) {
        if let Some(sheet) = self.undo.as_mut().filter(|sheet| matches!(sheet.stage, Stage::Ready(_))) {
            sheet.overwrite = overwrite;
            cx.notify();
        }
    }

    /// Puts the files back, off the thread of the window.
    fn undo_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !may_undo(self, cx) {
            return;
        }
        let Some(sheet) = self.undo.as_mut() else { return };
        let Stage::Ready(reading) = &sheet.stage else { return };
        if reading.would_write(sheet.overwrite) == 0 {
            return;
        }
        let (id, turn, reading) = (sheet.id, sheet.turn.clone(), reading.clone());
        let force = if sheet.overwrite { reading.conflicts.clone() } else { Vec::new() };
        sheet.stage = Stage::Working(reading.clone());
        cx.spawn_in(window, async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { kept::undo(&turn.root, &reading.start, &reading.end, &force).map(|report| (turn, report)) })
                .await;
            this.update_in(cx, |this, window, cx| this.undo_done(id, done, window, cx)).ok();
        })
        .detach();
        cx.notify();
    }

    fn undo_done(&mut self, id: u64, done: Result<(Turn, Report), String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.undo.as_ref().is_none_or(|sheet| sheet.id != id) {
            return;
        }
        match done {
            Ok((turn, report)) => {
                self.undo = None;
                forget_named("undo-");
                window.focus(&self.focus, cx);
                let said = Item::Undone {
                    turn: turn.n,
                    again: false,
                    words: kept::done_words(&report, false),
                    root: turn.root.to_string_lossy().into_owned(),
                    around: kept::way_back(&report),
                };
                self.terminal.update(cx, |terminal, cx| terminal.chat_put(said, cx));
            }
            Err(error) => {
                if let Some(sheet) = self.undo.as_mut() {
                    sheet.stage = Stage::Failed(error);
                }
            }
        }
        cx.notify();
    }

    /// Takes back an undo, from the checkpoints that it made: what was changed since is not touched, and is said so.
    fn undo_again(&mut self, ix: usize, cx: &mut Context<Self>) {
        if !may_undo(self, cx) {
            return;
        }
        let found = self.terminal.read(cx).chat().and_then(|log| match log.items.get(ix) {
            Some(Item::Undone { turn, again, root, around: Some(way), .. }) => Some((*turn, *again, std::path::PathBuf::from(root), way.clone())),
            _ => None,
        });
        let Some((turn, again, root, way)) = found else { return };
        // The way back is used once: the button is gone before git is asked.
        self.terminal.update(cx, |terminal, cx| terminal.chat_spent(ix, cx));
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { kept::undo(&root, &way.0, &way.1, &[]).map(|report| (root, report)) }).await;
            this.update(cx, |this, cx| {
                let said = match done {
                    Ok((root, report)) => Item::Undone {
                        turn,
                        again: !again,
                        words: kept::done_words(&report, !again),
                        root: root.to_string_lossy().into_owned(),
                        around: kept::way_back(&report),
                    },
                    Err(error) => Item::Undone { turn, again: !again, words: format!("Could not take the undo back: {error}"), root: String::new(), around: None },
                };
                this.terminal.update(cx, |terminal, cx| terminal.chat_put(said, cx));
            })
            .ok();
        })
        .detach();
    }

    fn undo_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let plain = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt && !keys.modifiers.shift;
        match keys.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.close_undo(window, cx);
            }
            // Enter does what the default does, which keeps what the person changed: it never overwrites, whatever was chosen.
            "enter" if plain => {
                cx.stop_propagation();
                if self.undo.as_ref().is_some_and(|sheet| !sheet.overwrite) {
                    self.undo_go(window, cx);
                }
            }
            _ => {}
        }
    }

    // ---- what is drawn ---------------------------------------------------------------------------------------------------------

    /// The sheet over the conversation, when there is one.
    pub(super) fn undo_sheet(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sheet = self.undo.as_ref()?;
        let theme = self.theme;
        let working = matches!(sheet.stage, Stage::Working(_));
        let (title, said) = match &sheet.stage {
            Stage::Ready(reading) if reading.is_back() => ("This turn is back already", "The files are as they were before the turn began: there is nothing to put back."),
            Stage::Failed(_) => ("The turn cannot be taken back", ""),
            _ => ("Undo this turn?", "Puts the files of the project back as they were before the agent began it."),
        };
        let body = match &sheet.stage {
            Stage::Reading => vec![self.undo_status("Looking at the files\u{2026}")],
            Stage::Failed(error) => vec![div().text_size(px(ROW)).text_color(red(theme)).child(SharedString::from(error.clone())).into_any_element()],
            Stage::Ready(reading) | Stage::Working(reading) => self.undo_plan(reading, sheet.overwrite, !working, cx),
        };
        let status = working.then(|| self.undo_status("Putting the files back\u{2026}"));
        let (back, may) = match &sheet.stage {
            Stage::Ready(reading) => (reading.is_back(), reading.would_write(sheet.overwrite) > 0),
            _ => (false, false),
        };
        let failed = matches!(sheet.stage, Stage::Failed(_));
        let close_only = back || failed;
        let buttons = div()
            .flex_none()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(S2))
            .child(named(
                widgets::button("undo-sheet-cancel", if close_only { "Close" } else { "Cancel" }, widgets::Kind::Secondary, theme)
                    .when(working, |button| button.opacity(controls::DISABLED))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_undo(window, cx))),
                || "undo-sheet-cancel".to_string(),
            ))
            .when(!close_only, |row| {
                row.child(named(
                    widgets::button("undo-sheet-confirm", "Undo", widgets::Kind::Primary, theme)
                        .when(!may || working, |button| button.opacity(controls::DISABLED))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.undo_go(window, cx))),
                    || "undo-sheet-confirm".to_string(),
                ))
            });
        let card = widgets::card(theme)
            .w_full()
            .max_w(px(SHEET))
            .max_h_full()
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(S1))
                    .px(px(S5))
                    .pt(px(S5))
                    .pb(px(S3))
                    .child(named(
                        div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text).child(title),
                        move || if back { "undo-sheet-back" } else if failed { "undo-sheet-failed" } else { "undo-sheet-title" }.to_string(),
                    ))
                    .when(!said.is_empty(), |head| head.child(div().text_size(px(12.5)).text_color(dim(theme)).child(said))),
            )
            .child(
                div()
                    .id("undo-sheet-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(S3))
                    .px(px(S5))
                    .pb(px(S3))
                    .children(body)
                    .children(status),
            )
            .child(div().flex_none().px(px(S5)).pt(px(S2)).pb(px(S5)).child(buttons));
        Some(
            named(
                div()
                .id("undo-sheet")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .justify_center()
                .items_start()
                .p(px(S5))
                .bg(theme.scrim)
                .track_focus(&sheet.focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.undo_key(event, window, cx)))
                // A click beside the card puts it away.
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_undo(window, cx)))
                .child(widgets::arrive(card, "undo-card")),
                || "undo-sheet".to_string(),
            )
            .into_any_element(),
        )
    }

    /// What is being waited for: a spinner, and what it is for.
    fn undo_status(&self, words: &'static str) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(S2))
            .child(widgets::spinner(14.0, self.theme.accent, "undo-spinner"))
            .child(div().text_size(px(ROW)).text_color(self.theme.text).child(words))
            .into_any_element()
    }

    /// What an undo would do: the files that go back, the files that are taken away, and the files that were changed since (apart, with
    /// the choice of what is done about them).
    fn undo_plan(&self, reading: &Reading, overwrite: bool, may_choose: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let mut parts = Vec::new();
        if !reading.put_back.is_empty() {
            parts.push(self.undo_paths("Put back as they were", &reading.put_back, theme.text, "undo-put"));
        }
        if !reading.delete.is_empty() {
            parts.push(self.undo_paths("Taken away: the turn made them", &reading.delete, theme.text, "undo-delete"));
        }
        if !reading.conflicts.is_empty() {
            let choice = controls::segmented(theme)
                .child(named(
                    controls::segment("undo-sheet-keep", "Keep my changes", !overwrite, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.undo_choose(false, cx))),
                    || "undo-sheet-keep".to_string(),
                ))
                .child(named(
                    controls::segment("undo-sheet-overwrite", "Overwrite them", overwrite, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.undo_choose(true, cx))),
                    || "undo-sheet-overwrite".to_string(),
                ));
            let effect = if overwrite {
                "They go back as well, and what you changed in them goes. \u{201c}Undo the undo\u{201d} brings it back."
            } else {
                "They stay as they are now."
            };
            parts.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(S2))
                    .p(px(S3))
                    .rounded(px(CARD))
                    .bg(theme.warn.opacity(CARD_TINT))
                    .border_1()
                    .border_color(theme.warn.opacity(0.35))
                    .child(self.undo_paths(
                        "You changed these after the turn ended",
                        &reading.conflicts,
                        theme.text,
                        "undo-changed",
                    ))
                    .child(div().flex().items_center().when(!may_choose, |row| row.opacity(controls::DISABLED)).child(choice))
                    .child(div().text_size(px(META)).text_color(dim(theme)).child(effect))
                    .into_any_element(),
            );
        }
        if reading.left > 0 {
            parts.push(
                div()
                    .text_size(px(META))
                    .text_color(dim(theme))
                    .child(SharedString::from(format!(
                        "{} {} cannot be put back: too large to have been kept, or git moves them.",
                        reading.left,
                        kept::files(reading.left)
                    )))
                    .into_any_element(),
            );
        }
        parts
    }

    /// A list of paths under a small heading: at most eight, and how many more there are.
    fn undo_paths(&self, heading: &str, paths: &[String], ink: gpui_kit::Hsla, id: &'static str) -> AnyElement {
        let theme = self.theme;
        let (named_here, more) = kept::shown(paths);
        div()
            .id(id)
            .flex()
            .flex_col()
            .gap(px(S1))
            .child(
                div()
                    .text_size(px(META))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(dim(theme))
                    .child(SharedString::from(format!("{heading} \u{b7} {}", paths.len()))),
            )
            .children(named_here.iter().map(|path| {
                // Known by what list it is in and which file it is, so that a script can tell what the sheet says.
                let key = format!("{id}-{}", crate::probe::slug(path, || "path".to_string()));
                named(
                    div().min_w_0().truncate().font_family(self.mono.clone()).text_size(px(META)).text_color(ink).child(SharedString::from(path.clone())),
                    move || key,
                )
            }))
            .when(more > 0, |list| list.child(div().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(format!("and {more} more")))))
            .into_any_element()
    }
}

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
}
