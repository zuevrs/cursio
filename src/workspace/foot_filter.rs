//! The foot of the list as a filter (`b3342`, rebuilt after Rex Beta's foot: his A1085e of 2026-11-24, the filter had frames that Rex's has not).
//!
//! The foot is one row of the list's own ground. At its left stands the funnel of the activity view, a plain button like every other of the foot: no frame at rest and a fill when it is
//! pointed at, with the number of what waits after it where the bar has no Board button. That is ALL that is drawn at rest, as Rex draws its filter: the funnel alone. The field with the word
//! `Filter` in it is not there until it is wanted: a press on the empty part of the foot opens it, and it stays while it has the keyboard or has words in it. Then a capsule with the
//! fill and the edge of a field (the pocket of every field, and no other frame) takes all the room that the buttons at the right leave, over `EXPAND` (300 ms), with the field in it and, while it
//! is open, a cross that takes the words back (or puts the field away where there are none); it is gone again, funnel alone, when the keyboard is gone and the words are. The new-tab buttons
//! stand at the right as they did, except in a list so narrow that the field would be left no room for the words that are typed in it (`WORDS_ROOM`): there they step aside while the field is
//! open, so that what is typed is seen. What is typed in the field is what narrows the list (`foot_narrow.rs`).

use super::sidebar::{FOOT_SIDE, FUNNEL_COUNT_GAP, FUNNEL_COUNT_ROOM};
use super::*;
use crate::design::{self, Surface as _};
use std::time::{Duration, Instant};
use crate::design::{Form, Shaped};

/// How high the capsule is while it is open.
pub(super) const PILL: f32 = 30.0;
/// How far the cross is from the capsule's end.
const END: f32 = 4.0;
/// How long the capsule takes to open and to be gone again.
pub(super) const EXPAND: Duration = design::motion::SLOWER;
/// What the open field needs before it says the word `Filter` in it: the word whole and a little air. A field with less says nothing, because a letter of the word cut off at the end of the
/// field is worse than no word (his A1085e: «F»).
const WORD_ROOM: f32 = 36.0;

/// How wide the open field is where the foot is `column` points wide and the buttons at its right take `buttons` (their widths and the gaps between them; 0 for none), with the number of
/// what waits by the funnel when `board_count`: the row less its two margins, the buttons and the gap before them, the funnel (and the number), the gap after it and the end of the capsule.
/// The foot writes it when it is drawn and the next frame says the word, or not, from it (`word_fits`).
pub(super) fn field_room(column: f32, buttons: f32, board_count: bool) -> f32 {
    let least = controls::CONTROL + if board_count { FUNNEL_COUNT_ROOM } else { 0.0 };
    let before_buttons = if buttons > 0.0 { design::rhythm::BETWEEN_BUTTONS } else { 0.0 };
    column - 2.0 * FOOT_SIDE - buttons - before_buttons - least - FUNNEL_COUNT_GAP - END
}

/// Whether a field that has `room` points says the word `Filter` in it: only where the word stands whole.
pub(super) fn word_fits(room: f32) -> bool {
    room >= WORD_ROOM
}

/// What the open field needs, as `field_room` counts it, for the words typed in it and the cross at its end: eight letters of the field's own size and the cross with its air. A list that
/// leaves the field less has the buttons at its right step aside while the field is open (`takes_the_row`), so that what is typed is seen and not cut to its first letter.
pub(super) const WORDS_ROOM: f32 = 72.0;

/// Whether the open field has the whole row of the foot: `wanted` (the keyboard is in it, words are in it, or the capsule is on its way in or out) in a list so narrow that the buttons at the
/// right would leave it under `WORDS_ROOM` (`room` is what `field_room` says with them). Decided from the room WITH the buttons, so that the buttons do not come back by being gone.
pub(super) fn takes_the_row(wanted: bool, room: f32) -> bool {
    wanted && room < WORDS_ROOM
}

/// How open the capsule is, from rest (0: the funnel alone) to all the room of the foot (1), and when it began to go where it is going.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Pill {
    from: f32,
    to: f32,
    since: Option<Instant>,
}

impl Pill {
    /// How far from rest the capsule is at `now`: on its way to where it is going, quick at first and settling, as what opens and shuts does.
    pub(super) fn share(&self, now: Instant) -> f32 {
        let Some(since) = self.since else {
            return self.to;
        };
        let done = (now.saturating_duration_since(since).as_secs_f32() / EXPAND.as_secs_f32()).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * widgets::settle(done)
    }

    /// Where the capsule is going: open while the field has the keyboard or words, the funnel alone otherwise. A capsule that is turned round on its way goes back from where it is.
    pub(super) fn aim(&mut self, open: bool, now: Instant) {
        let to = if open { 1.0 } else { 0.0 };
        if self.to == to {
            return;
        }
        self.from = self.share(now);
        self.to = to;
        self.since = Some(now);
    }

    /// The capsule is where it is going at once: where motion is not wanted.
    pub(super) fn jump(&mut self, open: bool) {
        *self = Pill { from: 0.0, to: if open { 1.0 } else { 0.0 }, since: None };
    }

    /// Whether the capsule is on its way, so that a frame is asked for.
    pub(super) fn wants_frame(&self, now: Instant) -> bool {
        self.since.is_some_and(|since| now.saturating_duration_since(since) < EXPAND)
    }
}

impl Workspace {
    /// What is typed in the filter of the foot, with the blanks at its ends taken off.
    pub(super) fn foot_text(&self, cx: &gpui_kit::App) -> String {
        self.sidebar.foot.as_ref().map(|field| field.read(cx).text().trim().to_string()).unwrap_or_default()
    }

    /// The place the words are typed in, made the first time the list is drawn, and where the capsule is going: called with every frame.
    pub(in crate::workspace) fn foot_tend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.vertical() {
            return;
        }
        if self.sidebar.foot.is_none() {
            let theme = self.theme;
            // The word is put in when the foot has told how much room the field has (below): a field that has none for it says nothing, never a cut letter.
            let field = cx.new(|cx| Field::new("", theme, 12.5, window, cx));
            cx.subscribe_in(&field, window, |_, _, _: &FieldEvent, _, cx| cx.notify()).detach();
            // The past rows under the filter have their ends and their pages as the arrow down has them: the keyboard goes into the rows (`Field::list_keys`).
            let this = cx.weak_entity();
            field.update(cx, |field, _| field.list_keys(move |key, window, cx| this.update(cx, |this, cx| this.rows_key_from_filter(key, window, cx)).unwrap_or(false)));
            self.sidebar.foot = Some(field);
        }
        let word = word_fits(self.sidebar.foot_room.get());
        if word != self.sidebar.foot_word {
            if let Some(field) = self.sidebar.foot.clone() {
                field.update(cx, |field, cx| field.set_placeholder(if word { tr!("Filter").into() } else { SharedString::default() }, window, cx));
            }
            self.sidebar.foot_word = word;
        }
        let open = self.sidebar.foot.as_ref().is_some_and(|field| {
            let field = field.read(cx);
            field.focus.is_focused(window) || !field.text().is_empty()
        });
        if widgets::moves() {
            let now = widgets::now();
            self.sidebar.foot_pill.aim(open, now);
            // A capsule that is on its way asks for the frame after this one.
            if self.sidebar.foot_pill.wants_frame(now) {
                window.request_animation_frame();
            }
        } else {
            self.sidebar.foot_pill.jump(open);
        }
    }

    /// The keyboard goes to the filter.
    pub(super) fn foot_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.sidebar.foot.clone() {
            let focus = field.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// Whether the keyboard is in the filter of the foot: the filter is the list's own (it narrows the tabs and the past rows), so F6 goes on from it as it goes on from a tab
    /// (`focus_areas::area_with_keyboard`).
    pub(super) fn foot_has_keys(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.sidebar.foot.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window))
    }

    /// Whether this window has a filter at the foot of its tab list to put the keyboard in: the tabs are in the list, and the list is neither put away nor hiding (`tabs_hide`). The palette's
    /// `Focus filter` is offered where this is so.
    pub(super) fn filter_is_here(&self) -> bool {
        self.vertical() && !self.sidebar.away && !self.tabs_hide_on()
    }

    /// `Focus filter` of the palette (his b4163): the keyboard goes to the filter of the foot, which opens as it opens for a press on the foot, with the next frame (`foot_tend`).
    pub(super) fn focus_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.filter_is_here() {
            self.foot_focus(window, cx);
        }
    }

    /// Whether the filter is wanted now, for `takes_the_row`: the keyboard is in it, words are in it, or its capsule is on its way in or out.
    pub(super) fn foot_wanted(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.sidebar.foot_pill.share(widgets::now()) > 0.0 || self.foot_has_keys(window, cx) || !self.foot_text(cx).is_empty()
    }

    /// What was typed is taken back and the keyboard is the pane's again.
    pub(super) fn foot_clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.sidebar.foot.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// The filter of the foot, at the left of its row: the capsule with `funnel` at its left end and the number of what waits after it, and after the capsule the empty part of the row, which
    /// is where a press opens the field (Rex's filter opens from the room beside its funnel, and nothing there is drawn). At rest the capsule is as wide as the funnel and the number and
    /// draws nothing of its own; while the field has the keyboard or words it grows by the share of its way (`Pill::share`) of the room that the foot's own flex has to give it, takes the fill and
    /// the edge of a field over that way, and shows the field and, while words are typed, the cross. In a narrow list it gives way to the buttons at the right down to what the funnel and the number
    /// need (so that the foot is what it always was where the list is narrow).
    pub(super) fn foot_pill(&self, funnel: impl IntoElement, count: Option<impl IntoElement>, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let field = self.sidebar.foot.clone();
        let focused = field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window));
        let typed = !self.foot_text(cx).is_empty();
        let share = self.sidebar.foot_pill.share(widgets::now());
        // The field is drawn while it is wanted and while the capsule is on its way in or out; at rest there is nothing of it, not even a letter.
        let drawn = focused || typed || share > 0.0;
        let least = controls::CONTROL + if count.is_some() { FUNNEL_COUNT_ROOM } else { 0.0 };
        let words = field.filter(|_| drawn).map(|field| {
            probe::named(
                div()
                    .id("side-filter-field")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            this.foot_focus(window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                        "escape" => {
                            cx.stop_propagation();
                            this.foot_clear(window, cx);
                        }
                        "enter" => {
                            cx.stop_propagation();
                            this.focus_current(window, cx);
                        }
                        // Down goes on into the past rows that the words let through (`enter_session_rows`); with none the key is the field's.
                        "down" if this.enter_session_rows(window, cx) => cx.stop_propagation(),
                        _ => {}
                    }))
                    .child(field),
                || "side-filter-field".to_string(),
            )
        });
        // The cross is how the field is put away: it stands while words are typed (it takes them back) and while the field is open and empty (it shuts it), as the way out that a person is shown.
        let clear = (typed || focused).then(|| {
            probe::named(
                controls::small_button("side-filter-clear", assets::CLOSE, theme).tip(tr!("Clear the filter"), None).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.foot_clear(window, cx);
                })),
                || "side-filter-clear".to_string(),
            )
        });
        // `reversed` (`list_buttons`): the row of the foot is turned round, and so is the capsule, the funnel last and the clear mark first.
        let reversed = self.config.list_buttons.is_reversed();
        // What the capsule is filled with and edged with while it is open: the pocket of every field (the form fill and the form border, the lit one while the keyboard is in it), laid under what is in it
        // and let in over the way, so that a capsule at rest has no frame and no fill.
        let frame = div().absolute().top_0().left_0().right_0().bottom_0().shaped(Form::Control).pocket(&theme, focused).opacity(share.clamp(0.0, 1.0));
        let mut capsule = div()
            .id("side-filter")
            .relative()
            .flex()
            .items_center()
            .when(reversed, |this| this.flex_row_reverse())
            .h(px(PILL))
            // The room that the capsule keeps at its far end is turned round with the row, so that the funnel stands flush at its own end where the list is turned round, as it does where it is not.
            // At rest there is none: the funnel is the whole of it, and its fill when it is pointed at is not cut.
            .when(drawn && reversed, |this| this.pl(px(END)))
            .when(drawn && !reversed, |this| this.pr(px(END)))
            .gap(px(FUNNEL_COUNT_GAP))
            .w(px(least))
            .min_w(px(least))
            .overflow_hidden()
            .when(drawn, |this| this.child(frame))
            .child(funnel)
            .children(count)
            .children(words)
            .children(clear);
        capsule.style().flex_grow = Some(share);
        // The rest of the row is the other share of the room: nothing is drawn in it, and a press in it is the press that opens the field.
        let mut room = div()
            .id("side-filter-open")
            .h(px(PILL))
            .w(px(0.0))
            .min_w_0()
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.foot_focus(window, cx);
                    cx.stop_propagation();
                }),
            );
        room.style().flex_grow = Some(1.0 - share.clamp(0.0, 1.0));
        div()
            .flex_1()
            .min_w(px(least))
            .h(px(PILL))
            .flex()
            .items_center()
            .when(reversed, |this| this.flex_row_reverse())
            .child(probe::named(capsule, || "side-filter".to_string()))
            .child(probe::named(room, || "side-filter-open".to_string()))
            .into_any_element()
    }
}
