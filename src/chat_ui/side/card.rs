//! The card of a side: its head with the close button, the rows of what was asked and answered, and a small field to ask in. It stands over the
//! right part of the pane (`layout`) and takes no room from the Thread under it, which keeps its rows, its field and its scroll. What is
//! asked here goes to the side's program and nowhere else, and what comes back is drawn here, so the Thread has neither the question nor the
//! answer. Closing the card ends the program's pane; the card is also gone with the Thread's own end or the pane's.

use super::*;
use crate::assets;
use crate::controls;
use crate::design::card as anatomy;
use crate::design::{R_CONTROL, R_SMALL, Tone};
use crate::scale;
use gpui_kit::{ClickEvent, EventEmitter, FocusHandle, KeyDownEvent, Task, canvas};
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How many lines the field grows to before it scrolls.
const FIELD_LINES: usize = 4;

/// What the head says under the name of the card, in the one place it is said.
pub(super) const USES: &str = "Uses this Thread's context. Nothing is added to it.";
/// What the card says to a question that begins with a slash: the side takes words, not the Thread's commands or the agent's.
pub(super) const NO_COMMANDS: &str = "Commands are not run on the side. Ask in words.";
/// What the card says while a question that was asked before the side was open waits for it (`SideCard::ask`, `send_held`).
pub(super) const WAITS: &str = "Your question goes as soon as the side is open.";

/// The card asks to be taken away: the person closed it, or the Thread it is beside ended.
pub(in crate::chat_ui) struct Closed;

pub(in crate::chat_ui) struct SideCard {
    theme: Theme,
    /// The program of the side and what it tells: held here, never in a tab.
    terminal: Entity<Terminal>,
    /// The view whose rows are drawn here (`body`): over the side's terminal and not drawn as a Thread.
    view: Entity<ChatView>,
    pub(super) field: Entity<TextareaState>,
    field_focus: FocusHandle,
    /// The stop of the Tab key that the close button is.
    close_focus: FocusHandle,
    pub(super) phase: Phase,
    /// The agent's name as the Thread says it: a failure is said with it (`words::said`).
    pub(super) who: String,
    /// The font of the program's own words, which are set under `Details` when a failure has them.
    mono: SharedString,
    /// Whether the agent's own words of a failure are shown under its sentence.
    details_open: bool,
    /// The session of the Thread that this side is a fork of, for an agent whose fork is a COPY of the session's file (omp, `acp::omp_copy`): the
    /// copy is no part of the person's work and is taken away when the side ends (`copies`). None for every other agent.
    copy_of: Option<String>,
    began: Instant,
    /// The questions of the side's agent that were answered with no, by their number.
    refused: HashSet<u64>,
    /// What the card says of what was typed, when it was not sent.
    said: Option<&'static str>,
    /// Whether Return was pressed on a question while the side was still opening: the field keeps it, and it goes by itself when the side is up
    /// (`send_held`). Cleared when it goes, when the side fails and when the card is gone.
    waiting: bool,
    /// The pane's size as the last frame measured it, shared with the Thread that holds the card.
    room: Rc<Cell<(f32, f32)>>,
    /// What the paint saw of the list's height, which the card's own height follows once there are rows (`fit`).
    fit: Rc<fit::Fit>,
    mark: Rc<dyn Fn()>,
    marked: bool,
    ended: bool,
    _listening: Vec<Subscription>,
    _wake: Task<()>,
}

impl EventEmitter<Closed> for SideCard {}

impl SideCard {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(made: Made, plan: &Plan, parent: Entity<Terminal>, theme: Theme, mono: SharedString, room: Rc<Cell<(f32, f32)>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Made { terminal, mark } = made;
        let view = cx.new(|cx| ChatView::new(terminal.clone(), theme, mono.clone(), true, window, cx));
        let field = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(1, FIELD_LINES).submit_on_enter(true).placeholder("Ask on the side"));
        let field_focus = gpui_kit::Focusable::focus_handle(&field, cx);
        let listening = vec![
            // What the side's program tells: the phase moves, a question of the agent's is answered with no, and the rows are drawn again. A
            // question that was asked while the side opened goes when it is up, which needs the window to empty the field.
            cx.observe_in(&terminal, window, |this, _, window, cx| {
                this.heard(cx);
                this.send_held(window, cx);
            }),
            // What is typed into the field: the line that says a question waits is there only while there is a question in the field.
            cx.observe(&field, |this, _, cx| {
                if this.waiting {
                    cx.notify();
                }
            }),
            // The Thread that the card is beside ends, or its pane goes to the agent's own screen: the side ends with it.
            cx.observe(&parent, |_, parent, cx| {
                let parent = parent.read(cx);
                if parent.chat().is_none() || parent.ended().is_some() {
                    cx.emit(Closed);
                }
            }),
            // Return asks; Shift and Return begin another line.
            cx.subscribe_in(&field, window, |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    this.ask(window, cx);
                }
            }),
        ];
        // However the card goes (closed, or let go of with its Thread), its pane does not stay on the server.
        cx.on_release(|this, cx| this.end_pane(cx)).detach();
        let wake = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STARTS_WITHIN).await;
            this.update(cx, |this, cx| this.heard(cx)).ok();
        });
        // The paint asks the card for one more frame when what it saw of the list moved: the card is told by what runs while the frame is made, so it
        // is asked after it.
        let fit = {
            let card = cx.entity().downgrade();
            fit::Fit::new(move |cx| {
                let card = card.clone();
                cx.defer(move |cx| {
                    card.update(cx, |_, cx| cx.notify()).ok();
                });
            })
        };
        SideCard {
            theme,
            terminal,
            view,
            field,
            field_focus,
            close_focus: cx.focus_handle(),
            phase: Phase::Starting,
            who: plan.who.clone(),
            mono,
            details_open: false,
            copy_of: (plan.card.id == crate::vendors::VendorId::Omp).then(|| plan.session.clone()),
            began: Instant::now(),
            refused: HashSet::new(),
            said: None,
            waiting: false,
            room,
            fit,
            mark,
            marked: false,
            ended: false,
            _listening: listening,
            _wake: wake,
        }
    }

    /// The Thread has other colours: this card and the view of its rows follow.
    pub(super) fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.view.update(cx, |view, cx| view.set_theme(theme, cx));
        cx.notify();
    }

    /// The keyboard goes to the field.
    pub(super) fn take_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.field_focus, cx);
    }

    /// Types into the field, when the keyboard is in it (a card that failed draws no field and has none). Whether the words were taken.
    pub(super) fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.field_focus.is_focused(window) {
            return false;
        }
        let text = text.to_string();
        self.field.update(cx, |field, cx| field.replace(text, window, cx));
        true
    }

    /// What the side's program told: the phase after it, and the answer no to each question of its agent, once.
    fn heard(&mut self, cx: &mut Context<Self>) {
        self.hear_after(self.began.elapsed(), cx);
    }

    /// `heard`, with how long the side has been opening said by the caller (a test says it; the card reads its clock).
    pub(super) fn hear_after(&mut self, waited: Duration, cx: &mut Context<Self>) {
        let seen = Seen::of(self.terminal.read(cx).chat(), waited);
        let refusing = self.terminal.read(cx).chat().and_then(refusal);
        if let Some(input) = refusing
            && let chat::Input::Answer { ask, .. } = input
            && self.refused.insert(ask)
        {
            self.view.update(cx, |view, cx| view.tell(&input, cx));
        }
        let before = self.phase.clone();
        self.phase = step(&before, &seen);
        if seen.heard && !self.marked {
            self.marked = true;
            (self.mark)();
        }
        // A side that has failed is not touched again: its pane goes, and the card says why.
        if matches!(self.phase, Phase::Failed(_)) && !matches!(before, Phase::Failed(_)) {
            // What was asked while it opened is not sent to a side that failed, and the text stays in the field.
            self.waiting = false;
            self.end_pane(cx);
        }
        cx.notify();
    }

    /// Return in the field: the question goes to the side's agent, and the field is empty again. A line that begins with a slash is no question, in
    /// whatever phase the side is in. Before the side is up the question is not sent and not lost: it stays in the field, the card says that it
    /// goes as soon as the side is open, and `send_held` sends it then, once (a second Return while it waits does not queue another). A side that
    /// failed is asked nothing.
    pub(super) fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        if text.starts_with('/') {
            self.said = Some(NO_COMMANDS);
            cx.notify();
            return;
        }
        match self.phase {
            Phase::Failed(_) => return,
            Phase::Starting => {
                self.said = None;
                self.waiting = true;
                cx.notify();
                return;
            }
            Phase::Ready | Phase::Asking => {}
        }
        self.waiting = false;
        self.said = None;
        let sent = self.view.update(cx, |view, cx| view.tell(&chat::Input::Say { text, files: Vec::new() }, cx));
        if sent {
            self.field.update(cx, |field, cx| field.set_value("", window, cx));
            self.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        }
        cx.notify();
    }

    /// The question that was asked while the side opened goes now that the side is up. What is in the field is what goes: a field that was emptied
    /// meanwhile has nothing to send, and a text that was changed is the one that is seen. Once: the hold is over whether or not it was sent.
    fn send_held(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.waiting || !self.phase.takes_questions() {
            return;
        }
        self.waiting = false;
        self.ask(window, cx);
    }

    /// The card asks the Thread to take it away.
    fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(Closed);
    }

    /// The side's pane is closed on the server, once.
    fn end_pane(&mut self, cx: &mut App) {
        if !self.ended {
            self.ended = true;
            // The session that the side ran in is the one its program told (`Hello`): for omp that is the copy that was made for it.
            let copy = self.copy_of.take().zip(self.terminal.read(cx).chat().and_then(|log| log.session.clone()));
            self.terminal.read(cx).close();
            if let Some((parent, copy)) = copy {
                copies::leave_none(parent, copy);
            }
        }
    }

    /// The Thread takes the card away: the pane goes now, without waiting for the card to be let go of.
    pub(super) fn end(&mut self, cx: &mut Context<Self>) {
        self.end_pane(cx);
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let plain = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt && !keys.modifiers.shift;
        match keys.key.as_str() {
            // Escape ends the side. It never goes on to the Thread under, where it would stop the agent that works there.
            "escape" if plain => {
                self.close(cx);
                cx.stop_propagation();
            }
            // Tab walks the two stops of the card, the field and the close button, and never leaves it (`app.rs` leaves Tab to this context).
            "tab" if !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt => {
                if self.close_focus.is_focused(window) {
                    window.focus(&self.field_focus, cx);
                } else {
                    window.focus(&self.close_focus, cx);
                }
                cx.stop_propagation();
            }
            "enter" | "space" if plain && self.close_focus.is_focused(window) => {
                self.close(cx);
                cx.stop_propagation();
            }
            // Control and C stop the side's answer, as they stop the Thread's, and are not the Thread's.
            "c" if keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt => {
                self.view.update(cx, |view, cx| view.stop(cx));
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl Render for SideCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        // A side that failed has no field any more, and a keyboard left on a field that is not drawn reaches nothing of the card (Escape would go
        // to the Thread under it): it goes to the close button, only if it was in the card's field.
        if matches!(self.phase, Phase::Failed(_)) && self.field_focus.is_focused(window) {
            let stop = self.close_focus.clone();
            window.defer(cx, move |window, cx| window.focus(&stop, cx));
        }
        // A side that failed before it was asked anything says why in its own line: the note that its program left is the same words, and is no
        // row of a card that has nothing to show (it would be said twice, in a card as tall as one with an answer).
        let failed = matches!(self.phase, Phase::Failed(_));
        let has_rows = self.terminal.read(cx).chat().is_some_and(|log| {
            log.items.iter().any(|item| !failed || matches!(item, crate::chat::Item::User { .. }))
        });
        let place = layout::place(self.room.get(), has_rows);
        // With rows the card is as tall as they are, and no taller than the room that `place` has for it; before there are rows it is as tall as its head
        // and its field (a card) or the half of the pane (a sheet), as it was.
        let count = self.view.read(cx).list.read(cx).item_count();
        self.fit.render(count);
        let place = if has_rows { self.fit.place(place) } else { place };
        let measure = {
            let room = self.room.clone();
            let card = cx.entity().downgrade();
            canvas(
                move |bounds, _, cx| {
                    let now = (scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
                    let was = room.get();
                    room.set(now);
                    // The size is not what the frame was made with: one more frame, made with it (a card and a sheet differ by the width).
                    if (was.0 - now.0).abs() > 0.5 || (was.1 - now.1).abs() > 0.5 {
                        let card = card.clone();
                        cx.defer(move |cx| {
                            card.update(cx, |_, cx| cx.notify()).ok();
                        });
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };

        let close = div()
            .id("chat-side-close-stop")
            .track_focus(&self.close_focus)
            .flex_none()
            .child(named(
                controls::icon_button("chat-side-close", assets::CLOSE, theme)
                    .on(Tone::Floating)
                    .tip("Close", Some("Esc"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close(cx))),
                || "chat-side-close".to_string(),
            ));
        let uses = named(anatomy::sub(theme.text_dim).child(USES), || "chat-side-uses".to_string());
        let title = named(anatomy::head(&theme, "Ask on the side", [uses]), || "chat-side-title".to_string());
        let header = div()
            .flex_none()
            .flex()
            .items_start()
            .gap(px(anatomy::GAP))
            .px(px(anatomy::PAD))
            .pt(px(anatomy::PAD))
            .pb(px(anatomy::GAP))
            .child(div().flex_1().min_w_0().child(title))
            .child(close);

        let definite = !matches!(place, layout::Place::Card { height: None, .. });
        let rows = has_rows.then(|| {
            let list = self.view.update(cx, |view, cx| view.side_list(&self.fit, window, cx));
            named(div().w_full().flex_1().min_h_0().relative().child(list).child(self.fit.viewport()), || "chat-side-answer".to_string())
        });
        let padded = |words: &'static str, ink, name: &'static str| {
            named(anatomy::sub(ink).flex_none().px(px(anatomy::PAD)).pb(px(anatomy::GAP)).child(words), move || name.to_string())
        };
        let state = match &self.phase {
            Phase::Starting => Some(padded("Opening the side\u{2026}", theme.text_dim, "chat-side-starting")),
            Phase::Failed(why) => {
                // One plain sentence for a failure that is known, and the agent's own words one press away (`words`); any other is said as it was.
                let said = words::said(&self.who, why);
                let sentence = named(
                    anatomy::sub(theme.danger).flex_none().px(px(anatomy::PAD)).pb(px(anatomy::GAP)).child(said.line),
                    || "chat-side-failed".to_string(),
                );
                let fold = (!said.details.is_empty()).then(|| {
                    let open = self.details_open;
                    let toggle = named(
                        div()
                            .id("chat-side-fold")
                            .flex()
                            .items_center()
                            .gap(px(S1))
                            .cursor_pointer()
                            .text_size(px(THREAD_META))
                            .text_color(theme.text_dim)
                            .child(SharedString::from(format!("{} {}", if open { "\u{25be}" } else { "\u{25b8}" }, chat_states::words::DETAILS)))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.details_open = !this.details_open;
                                cx.notify();
                            })),
                        || "chat-side-details".to_string(),
                    );
                    // The agent's words, selectable: what a person copies to look the failure up or to send it on.
                    let shown = open.then(|| {
                        named(
                            div()
                                .w_full()
                                .p(px(S2))
                                .rounded(px(R_SMALL))
                                .tone(&theme, Tone::Sunken)
                                .child(controls::said_words(&said.details, self.mono.clone(), THREAD_META - 1.0, 16.0, theme.text_dim)),
                            || "chat-side-detail-lines".to_string(),
                        )
                    });
                    div().flex_none().flex().flex_col().gap(px(S1)).px(px(anatomy::PAD)).pb(px(anatomy::GAP)).child(toggle).children(shown)
                });
                Some(div().flex_none().flex().flex_col().child(sentence).children(fold))
            }
            _ => None,
        };
        // A question that waits for the side says so, for as long as there is a question in the field; otherwise it is what was said of a line that
        // was not sent.
        let holding = self.waiting && matches!(self.phase, Phase::Starting) && !self.field.read(cx).value().trim().is_empty();
        let note = if holding { Some(WAITS) } else { self.said }.map(|words| padded(words, theme.text_dim, "chat-side-note"));
        let field = (!matches!(self.phase, Phase::Failed(_))).then(|| {
            named(
                div().flex_none().px(px(anatomy::PAD)).pb(px(anatomy::PAD)).child(
                    div().w_full().min_w_0().rounded(px(R_CONTROL)).bg(theme.chip).px(px(S2)).py(px(S1)).child(
                        Textarea::new(&self.field).xsmall().appearance(false).bordered(false).text_size(px(THREAD_ROW)).line_height(px(rich::TOOL_LINE)),
                    ),
                ),
                || "chat-side-field".to_string(),
            )
        });

        let frame = anatomy::frame(&theme, Tone::Floating).occlude().overflow_hidden().absolute();
        let frame = match place {
            layout::Place::Card { width, height } => {
                let frame = frame.top(px(layout::MARGIN)).right(px(layout::MARGIN)).w(px(width));
                match height {
                    Some(height) => frame.h(px(height)),
                    None => frame,
                }
            }
            layout::Place::Sheet { height } => frame.left(px(layout::MARGIN)).right(px(layout::MARGIN)).bottom(px(layout::MARGIN)).h(px(height)),
        };
        let sheet = matches!(place, layout::Place::Sheet { .. });
        // With a height of its own and nothing to list, what is under the head still goes to the foot of the card: the field is at the bottom.
        let spacer = (definite && !has_rows).then(|| div().flex_1().into_any_element());
        let frame = named(frame.child(header).children(rows).children(spacer).children(state).children(note).children(field), || "chat-side-card".to_string());
        // The root takes no mouse of its own: what is not the card is the Thread's, and goes on being touched.
        let root = named(
            div()
                .id("chat-side")
                .key_context("SideCard")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .on_key_down(cx.listener(Self::key_down))
                .child(measure)
                .child(frame),
            move || if sheet { "chat-side-sheet".to_string() } else { "chat-side".to_string() },
        );
        // It comes up from a little below, as the other cards docked over the field do (`design::motion::TRAY_IN`); the root fills the pane, so the root is what is lowered.
        crate::chat_ui::motion::tray_in(crate::chat_ui::motion::tray_moves(), root, "chat-side-in", |root, below| root.top(px(below)))
    }
}
