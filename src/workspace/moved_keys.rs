//! The question about a default key that moved (`keymap::moved`, his b4153): at the first start of a version that moved one, ONE card for each command whose key moved and that the person has
//! not given a key of their own, in the place and the frame of the update card (`update_notice`): `{Command} now uses {new}. Keep {old} instead?`, with `Keep {old}` and `Use {new}`. The cards
//! come one at a time, and the next when this one is answered. A move is asked once: the file `moved_keys.json` is told when its card is first drawn, so a restart does not bring it back, and a
//! card that went away with no press is the `Use` that the version made. `Keep` writes the person's own keys for the command through `Pick::Keys`, as the Keyboard page writes them, with the key
//! taken from the command that has it now; `Use` writes nothing. The card waits, as the update card does, while a sheet of the shell is open, over the overview and while a pane asks the
//! person something, and it comes after the card that says Cursio was updated.

use super::update_notice;
use super::*;
use crate::design::{self, Tone, card as anatomy};
use crate::keymap::moved::{self, Asked, Keyboard, Moved};

/// What the window holds of the question: the moves that wait for the person, the first of them drawn, and what the file says was asked.
#[derive(Default)]
pub(super) struct State {
    pub(super) due: Vec<Moved>,
    asked: Asked,
}

impl Workspace {
    /// The window has read `update.json`: the moves to put to the person are made out (`moved::due`) from the version that ran last and the one that runs, the keys of the file and the answers that
    /// are kept. Each of them is written to the file as waiting for its card, so that a person who ends the window before the last card is drawn is asked it at the next start. It is called before
    /// `whats_new_learn`, which tells the file that this version runs. A window of another computer has none: the keys are this computer's.
    pub(super) fn moved_keys_learn(&mut self) {
        if self.machine.is_some() {
            return;
        }
        let path = Asked::beside(&self.update.path);
        let mut asked = Asked::load(&path);
        let due = moved::due(moved::MOVED_DEFAULTS, Keyboard::here(), &self.update.record.last_run_version, &self.update.installed, &self.config.keys, &asked);
        let queued: Vec<bool> = due.iter().map(|one| asked.queue(one)).collect();
        if queued.contains(&true) {
            asked.save(&path);
        }
        self.update.moved_keys = State { due, asked };
    }

    /// The move that the card is about, if it may be drawn now: not over the overview or a sheet of the shell, and not while a pane asks the person something (it waits, and is drawn when the
    /// question is answered).
    fn moved_keys_now(&self, cx: &gpui_kit::App) -> Option<Moved> {
        let first = self.update.moved_keys.due.first().copied()?;
        if self.machine.is_some() || self.overview.is_some() || self.update.covered {
            return None;
        }
        let agents = self.agents(cx);
        (!self.board_alerts(&agents, cx).urgent()).then_some(first)
    }

    /// The move is put to the person: the file says so, once, and keeps the answer that the version made until a press says another.
    fn moved_keys_asked(&mut self, one: Moved) {
        if self.update.moved_keys.asked.has(&one) {
            return;
        }
        self.update.moved_keys.asked.put(&one, false);
        self.update.moved_keys.asked.save(&Asked::beside(&self.update.path));
    }

    /// A press on one of the two buttons: `Keep` writes the keys (the window takes the file as it then is, as for any setting), both put the card away and tell the file the answer.
    fn moved_keys_answer(&mut self, one: Moved, kept: bool, cx: &mut Context<Self>) {
        if kept {
            let rows = moved::keep(&one, &self.config.keys);
            if !rows.is_empty() {
                cx.emit(WorkspaceEvent::Setting(Pick::Keys(rows)));
            }
        }
        self.update.moved_keys.asked.put(&one, kept);
        self.update.moved_keys.asked.save(&Asked::beside(&self.update.path));
        self.update.moved_keys.due.retain(|waiting| *waiting != one);
        cx.notify();
    }

    /// The card, in the place and the frame of the update card: under the bar at the right, one margin from the edge, the same width, with the same head and foot. The question is its head, a
    /// line under it for each command that gives the key up, and `Keep` and `Use` at its foot, the main one last. The first frame that draws it tells the file once.
    pub(super) fn render_moved_keys(&mut self, size: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let one = self.moved_keys_now(cx)?;
        let words = moved::words(&one, &self.config.keys)?;
        let theme = self.theme;
        let (width, _) = size;
        let wide = (width - 2.0 * INSET).max(0.0);
        let top = self.bar_height() + design::SM;
        if !self.update.moved_keys.asked.has(&one) {
            cx.defer_in(window, move |this, _, _| this.moved_keys_asked(one));
        }
        let keep = probe::named(
            widgets::button("moved-keys-keep", words.keep.clone(), widgets::Kind::Secondary, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.moved_keys_answer(one, true, cx);
            })),
            || "moved-keys-keep".to_string(),
        );
        let new = probe::named(
            widgets::button("moved-keys-use", words.use_new.clone(), widgets::Kind::Primary, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.moved_keys_answer(one, false, cx);
            })),
            || "moved-keys-use".to_string(),
        );
        let buttons: Vec<gpui_kit::AnyElement> = vec![keep.into_any_element(), new.into_any_element()];
        let gives_up: Vec<gpui_kit::Div> = words.gives_up.iter().map(|line| anatomy::sub(theme.text_dim).child(SharedString::from(line.clone()))).collect();
        Some(controls::mount(
            probe::named(
                anatomy::frame(&theme, Tone::Floating)
                    .absolute()
                    .top(px(top))
                    .right(px(INSET))
                    .w(px(wide.min(update_notice::CARD_WIDTH)))
                    .p(px(anatomy::PAD))
                    .gap(px(anatomy::GAP))
                    // A press on the card is not a press on the pane under it.
                    .occlude()
                    .child(anatomy::head(&theme, words.question.clone(), gives_up))
                    .child(anatomy::foot(buttons)),
                || "moved-keys-card".to_string(),
            ),
            "moved-keys-card",
        ))
    }
}
