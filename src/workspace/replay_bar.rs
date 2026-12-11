//! The bar under an agent's Terminal pane that goes back through what its screen was (`Command::ToggleReplayBar`; what it reads is the tape that the session server keeps of the pane,
//! `pane_tape.rs`), and what the window does with the answers of the server: a track along the last hour with a tick wherever the program began to print again, a handle to pull, how far
//! back it stands, and `Live`, which comes back to now. While the pane stands back, the screen of that time is drawn over the pane's own (`replay_ui.rs`), a hair of veil lies on it, the
//! head of the pane says so, and what is typed is not sent. What is asked of the server, and when, is `replay.rs`; this is where the window hears it.

use super::*;
use crate::design::{self, Tone};
use crate::replay::{Past, Replay, Told};
use gpui_kit::{App, Bounds, DragMoveEvent, Pixels, Point, Render, canvas, relative};
use std::time::Instant;
use crate::design::{Form, Shaped};

/// What is carried while the pointer is pulled along the track of a bar: the pane it belongs to, so that the bars of other panes do not answer the moves.
#[derive(Clone, Copy)]
struct Scrubbing(PaneId);

/// What follows the pointer while the track is pulled: nothing, the pane is what is watched.
struct Nothing;

impl Render for Nothing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl Workspace {
    /// The Terminal pane that has the keyboard: the one a bar is opened for.
    fn replay_pane(&self) -> Option<PaneId> {
        let id = self.tabs.get(self.active)?.focused;
        self.panes.get(&id).filter(|pane| !pane.shows_chat()).map(|_| id)
    }

    /// Whether the bar of the pane in front is open.
    pub(super) fn replay_is_open(&self, cx: &App) -> bool {
        self.replay_pane().and_then(|id| self.panes.get(&id)).is_some_and(|pane| pane.view.read(cx).replay.is_some())
    }

    /// Whether the palette has a row for the bar: it is open (and the row closes it), or the pane in front is a Terminal and the server reads the question.
    pub(super) fn replay_is_listed(&self, cx: &App) -> bool {
        self.replay_is_open(cx) || (self.replay_pane().is_some() && self.session.serves(crate::wire::READS_TAPE_AT))
    }

    /// Opens the bar under the pane in front, standing at Now, or closes it.
    pub(super) fn toggle_replay(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.replay_pane() else { return };
        if self.replay_is_open(cx) {
            self.close_replay(id, cx);
            return;
        }
        if !self.session.serves(crate::wire::READS_TAPE_AT) {
            self.say(id, tr!("This session server keeps no tape to go back through").to_string(), false, cx);
            return;
        }
        let mut replay = Replay::new(id);
        let ask = replay.ask_reach(Instant::now());
        self.panes[&id].view.update(cx, |view, cx| {
            view.replay = Some(replay);
            cx.notify();
        });
        if let Some(request) = ask {
            self.session.request(&request);
        }
        cx.notify();
    }

    /// Takes the bar away, and the pane is at Now.
    pub(super) fn close_replay(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get(&id) else { return };
        pane.terminal.update(cx, |terminal, _| terminal.set_replaying(false));
        pane.view.update(cx, |view, cx| {
            view.replay = None;
            cx.notify();
        });
        probe::forget_exact(&format!("pane-replay-{id}"));
        probe::forget_exact(&format!("pane-replay-track-{id}"));
        probe::forget_exact(&format!("pane-replay-live-{id}"));
        probe::forget_exact(&format!("pane-replay-handle-{id}"));
        cx.notify();
    }

    /// The pane is at Now again: its own screen shows, and what is typed goes to the program.
    pub(super) fn replay_now(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get(&id) else { return };
        pane.view.update(cx, |view, cx| {
            if let Some(replay) = view.replay.as_mut() {
                replay.go_now();
            }
            cx.notify();
        });
        pane.terminal.update(cx, |terminal, _| terminal.set_replaying(false));
        probe::forget_exact(&format!("pane-replay-handle-{id}"));
        cx.notify();
    }

    /// The server answered a question of the bar of pane `id` (`News::Tape`): the bar says what it heard, and asks what the pointer moved on to while the question was out.
    pub(super) fn replay_told(&mut self, id: PaneId, told: Told, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get(&id) else { return };
        let (view, terminal) = (pane.view.clone(), pane.terminal.clone());
        let palette = self.theme.term;
        let now = Instant::now();
        let (ask, back) = view.update(cx, |view, cx| {
            let Some(replay) = view.replay.as_mut() else { return (None, false) };
            let ask = replay.told(told, &palette, now);
            cx.notify();
            (ask, replay.back())
        });
        terminal.update(cx, |terminal, _| terminal.set_replaying(back));
        if let Some(request) = ask {
            self.session.request(&request);
        }
        cx.notify();
    }

    /// The pointer is at `position` over the track of pane `id`, pressed there or pulled along it.
    pub(super) fn replay_scrub(&mut self, id: PaneId, position: Point<Pixels>, pressed: bool, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get(&id) else { return };
        let (view, terminal) = (pane.view.clone(), pane.terminal.clone());
        let now = Instant::now();
        let (ask, back) = view.update(cx, |view, cx| {
            let Some(replay) = view.replay.as_mut() else { return (None, false) };
            let Some((left, length)) = replay.track.get().filter(|(_, length)| *length > 0.0) else { return (None, replay.back()) };
            if pressed {
                replay.refresh_reach();
            }
            let ask = replay.drag_to((f32::from(position.x) - left) / length, now);
            cx.notify();
            (ask, replay.back())
        });
        terminal.update(cx, |terminal, _| terminal.set_replaying(back));
        if let Some(request) = ask {
            self.session.request(&request);
        }
        cx.notify();
    }

    /// What the quiet line of the head of pane `id` says while the pane stands back.
    pub(super) fn replay_words(&self, id: PaneId, cx: &App) -> Option<String> {
        self.panes.get(&id)?.view.read(cx).replay.as_ref()?.head_words()
    }

    /// Whether the pane stands back from live: its bar is open and the handle is away from Now. The live screen below is then laid out and answers to keys but is not drawn.
    pub(super) fn replay_stands_back(&self, id: PaneId, cx: &App) -> bool {
        self.panes.get(&id).is_some_and(|pane| pane.view.read(cx).replay.as_ref().is_some_and(|replay| replay.back()))
    }

    /// What lies over the screen of a pane that stands back: the picture of that time (or the word that nothing was kept for it) and a hair of veil, so that it is never taken for live.
    pub(super) fn replay_layer(&self, id: PaneId, cx: &App) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let Some(pane) = self.panes.get(&id) else { return Vec::new() };
        let Some(replay) = pane.view.read(cx).replay.as_ref().filter(|replay| replay.back()) else { return Vec::new() };
        // The veil covers the room round the screen as well (`pane_body` gives the screen's view the room as padding), so that no edge of another grey is left where the screen stops.
        let (side, foot) = (self.config.terminal.room_x(), self.config.terminal.room_y());
        let whole = move || div().absolute().top_0().left(px(-side)).right(px(-side)).bottom(px(-foot));
        let mut layer = Vec::new();
        match replay.past() {
            Some(Past::Picture(screen, _)) => layer.push(
                div().absolute().top_0().left_0().size_full().occlude().child(crate::replay_ui::picture(pane.view.clone(), screen.clone())).into_any_element(),
            ),
            Some(Past::Nothing) => layer.push(
                whole()
                    .occlude()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.0))
                    .text_color(theme.text_dim)
                    .child(tr!("Nothing was kept for that time"))
                    .into_any_element(),
            ),
            None => {}
        }
        layer.push(whole().bg(theme.card.opacity(0.14)).into_any_element());
        layer
    }

    /// The bar under the pane: the button that puts it away, the track with its handle, how far back, and `Live`.
    pub(super) fn replay_bar(&self, id: PaneId, rect: Rect, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let (back, handle, ticks, label, track, no_tape) = {
            let replay = self.panes.get(&id)?.view.read(cx).replay.as_ref()?;
            (replay.back(), replay.handle(), replay.ticks().to_vec(), replay.label(), replay.track.clone(), replay.has_no_tape() == Some(true))
        };
        let narrow = rect.w < 520.0;
        let well = design::fill(&theme, Tone::Sunken);
        let button = probe::named(
            controls::icon_button(("pane-replay", id), assets::HISTORY, theme).selected(back).tip(tr!("Hide replay bar"), None).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.close_replay(id, cx);
                },
            )),
            move || format!("pane-replay-{id}"),
        );
        let row = div().flex().items_center().gap(px(8.0)).child(button);
        let row = if no_tape {
            // Nothing is kept for this pane (it runs no agent, or the server keeps no tapes): the bar says so in the place of the track.
            row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(28.0))
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .shaped(Form::Control)
                    .bg(well)
                    .text_size(px(12.0))
                    .text_color(theme.text_dim)
                    .truncate()
                    .child(tr!("Nothing is kept for this pane: a tape is kept only while an agent runs in it")),
            )
        } else {
            let rail = div().absolute().left_0().right_0().top(px(-1.0)).h(px(2.0)).bg(theme.text_faint.opacity(0.30));
            // The marks hang from the top of a line with no height, which the well centres, so that the rail, the ticks and the handle are round the middle of the well.
            let mut line = div().relative().h(px(0.0)).child(rail);
            for at in ticks {
                line = line.child(div().absolute().left(relative(at)).top(px(-4.0)).w(px(1.0)).h(px(8.0)).bg(theme.text_faint.opacity(0.55)));
            }
            if back {
                // How much of the hour has been walked back over, and the handle.
                line = line.child(div().absolute().left(relative(handle)).right_0().top(px(-1.0)).h(px(2.0)).bg(theme.text_faint.opacity(0.18)));
                line = line.child(probe::named(
                    crate::widgets::dot(theme.text, 14.0).absolute().left(relative(handle)).ml(px(-7.0)).top(px(-7.0)),
                    move || format!("pane-replay-handle-{id}"),
                ));
            }
            // Where the line stands is what a press is measured against.
            let line = line.child(
                canvas(move |bounds, _, _| track.set(Some((f32::from(bounds.origin.x), f32::from(bounds.size.width)))), |_: Bounds<Pixels>, _, _, _| {})
                    .absolute()
                    .size_full(),
            );
            let track = probe::named(
                div()
                    .id(("pane-replay-track", id))
                    .flex_1()
                    .min_w_0()
                    .h(px(28.0))
                    .px(px(14.0))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .shaped(Form::Card)
                    .bg(well)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            // The pane the bar belongs to has the keyboard from the first press, so that Escape brings it back.
                            this.press_on_body(id, window, cx);
                            this.replay_scrub(id, event.position, true, cx);
                        }),
                    )
                    .on_drag(Scrubbing(id), |_, _, _, cx| cx.new(|_| Nothing))
                    // Every bar hears every move of a pull: the one that was pressed answers.
                    .on_drag_move::<Scrubbing>(cx.listener(move |this, event: &DragMoveEvent<Scrubbing>, _, cx| {
                        if event.drag(cx).0 == id {
                            this.replay_scrub(id, event.event.position, false, cx);
                        }
                    }))
                    .child(line),
                move || format!("pane-replay-track-{id}"),
            );
            let how_far = div()
                .flex_none()
                .min_w(px(if narrow { 40.0 } else { 44.0 }))
                .whitespace_nowrap()
                .text_size(px(12.0))
                .text_color(if back { theme.text } else { theme.text_faint })
                .child(SharedString::from(label));
            let primary = design::primary(&theme);
            let live = div()
                .id(("pane-replay-live", id))
                .flex_none()
                .h(px(24.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .text_size(px(12.0))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.replay_now(id, cx);
                }));
            let live = if back {
                // Away from live, the one thing to do here is to go back to it: the primary button, so that a pane that stands back is never taken for live.
                live.px(px(10.0))
                    .gap(px(5.0))
                    .shaped(Form::Chip)
                    .bg(primary.fill)
                    .map(|live| crate::controls::fade_fill(live, primary.hover))
                    .text_color(primary.ink)
                    .child(glyph(assets::PLAY, 12.0, primary.ink))
                    .child(tr!("Live"))
            } else {
                // The dot stands in the room that the play sign has when the pane is back, and the padding and the gap are the same, so the button is as wide in both and the track
                // keeps its length (and a handle its place under the pointer) when the pane goes back or comes to Now.
                live.px(px(10.0))
                    .gap(px(5.0))
                    .text_color(theme.text_dim)
                    .child(div().w(px(12.0)).flex().items_center().justify_center().child(crate::widgets::dot(theme.done, 6.0)))
                    .child(tr!("Live"))
            };
            row.child(track).child(how_far).child(probe::named(live, move || format!("pane-replay-live-{id}")))
        };
        Some(div().flex_none().w_full().px(px(12.0)).pb(px(10.0)).child(row).into_any_element())
    }
}
