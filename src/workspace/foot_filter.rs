//! The foot of the list as a filter pill (`b3342`).
//!
//! The foot is one row of the list's own ground. At its left stands a pill `PILL` (30) high: the funnel of the activity view at its left end (where it always stood, so that nothing of
//! the foot's budget moves), the number of what waits where the bar has no Board button, a field with the word `Filter` in it, and, while words are typed, a cross that takes them back.
//! At rest the pill is short; while the field has the keyboard or has words in it the pill takes all the room that the buttons at the right leave, over `EXPAND` (300 ms), and it is short
//! again when the keyboard is gone and the words are. The new-tab buttons stand at the right as they did. What is typed in the field is what narrows the list (`foot_narrow.rs`).

use super::sidebar::{FUNNEL_COUNT_GAP, FUNNEL_COUNT_ROOM};
use super::*;
use crate::design;
use std::time::{Duration, Instant};

/// How high the pill is.
pub(super) const PILL: f32 = 30.0;
/// How wide the field is while the pill is at rest: room for the word `Filter`.
const FIELD_REST: f32 = 56.0;
/// How far the cross is from the pill's end.
const END: f32 = 4.0;
/// How long the pill takes to widen and to be short again.
pub(super) const EXPAND: Duration = design::motion::SLOWER;

/// How wide the pill is, from rest (0) to all the room of the foot (1), and when it began to go where it is going.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Pill {
    from: f32,
    to: f32,
    since: Option<Instant>,
}

impl Pill {
    /// How far from rest the pill is at `now`: on its way to where it is going, quick at first and settling, as what opens and shuts does.
    pub(super) fn share(&self, now: Instant) -> f32 {
        let Some(since) = self.since else {
            return self.to;
        };
        let done = (now.saturating_duration_since(since).as_secs_f32() / EXPAND.as_secs_f32()).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * widgets::settle(done)
    }

    /// Where the pill is going: wide while the field has the keyboard or words, short otherwise. A pill that is turned round on its way goes back from where it is.
    pub(super) fn aim(&mut self, open: bool, now: Instant) {
        let to = if open { 1.0 } else { 0.0 };
        if self.to == to {
            return;
        }
        self.from = self.share(now);
        self.to = to;
        self.since = Some(now);
    }

    /// The pill is where it is going at once: where motion is not wanted.
    pub(super) fn jump(&mut self, open: bool) {
        *self = Pill { from: 0.0, to: if open { 1.0 } else { 0.0 }, since: None };
    }

    /// Whether the pill is on its way, so that a frame is asked for.
    pub(super) fn wants_frame(&self, now: Instant) -> bool {
        self.since.is_some_and(|since| now.saturating_duration_since(since) < EXPAND)
    }
}

impl Workspace {
    /// What is typed in the filter of the foot, with the blanks at its ends taken off.
    pub(super) fn foot_text(&self, cx: &gpui_kit::App) -> String {
        self.sidebar.foot.as_ref().map(|field| field.read(cx).text().trim().to_string()).unwrap_or_default()
    }

    /// The place the words are typed in, made the first time the list is drawn, and where the pill is going: called with every frame.
    pub(in crate::workspace) fn foot_tend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.vertical() {
            return;
        }
        if self.sidebar.foot.is_none() {
            let theme = self.theme;
            let field = cx.new(|cx| Field::new(tr!("Filter"), theme, 12.5, window, cx));
            cx.subscribe_in(&field, window, |_, _, _: &FieldEvent, _, cx| cx.notify()).detach();
            self.sidebar.foot = Some(field);
        }
        let open = self.sidebar.foot.as_ref().is_some_and(|field| {
            let field = field.read(cx);
            field.focus.is_focused(window) || !field.text().is_empty()
        });
        if widgets::moves() {
            let now = widgets::now();
            self.sidebar.foot_pill.aim(open, now);
            // A pill that is on its way asks for the frame after this one.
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

    /// What was typed is taken back and the keyboard is the pane's again.
    pub(super) fn foot_clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.sidebar.foot.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// The pill that stands at the left of the foot: `funnel` at its left end, the number of what waits after it, the field, and the cross while words are typed. It is short at rest and
    /// takes the room that the buttons at the right leave while it has the keyboard or words: a box that grows by the share of its way (`Pill::share`) of the room that the foot's own flex
    /// has to give it, and that gives way to the buttons at the right in a narrow list down to what the funnel and the number need (so that the foot is what it always was where the list is narrow).
    pub(super) fn foot_pill(&self, funnel: impl IntoElement, count: Option<impl IntoElement>, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let field = self.sidebar.foot.clone();
        let focused = field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window));
        let typed = !self.foot_text(cx).is_empty();
        let share = self.sidebar.foot_pill.share(widgets::now());
        let least = controls::CONTROL + if count.is_some() { FUNNEL_COUNT_ROOM } else { 0.0 };
        let words = field.map(|field| {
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
                        _ => {}
                    }))
                    .child(field),
                || "side-filter-field".to_string(),
            )
        });
        let clear = typed.then(|| {
            probe::named(
                controls::small_button("side-filter-clear", assets::CLOSE, theme).tip(tr!("Clear the filter"), None).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.foot_clear(window, cx);
                })),
                || "side-filter-clear".to_string(),
            )
        });
        // `reversed` (`list_buttons`): the row of the foot is turned round, and so is the pill, the funnel last and the clear mark first.
        let reversed = self.config.list_buttons.is_reversed();
        let mut pill = controls::field_well(&theme, if focused { controls::FieldState::Focused } else { controls::FieldState::Rest })
            .id("side-filter")
            .when(reversed, |this| this.flex_row_reverse())
            .h(px(PILL))
            // The room that the pill keeps at its far end is turned round with the row, so that the funnel stands flush at its own end where the list is turned round, as it does where it is not.
            .when(reversed, |this| this.pl(px(END)).pr_0())
            .when(!reversed, |this| this.pl_0().pr(px(END)))
            .gap(px(FUNNEL_COUNT_GAP))
            .w(px(least + FIELD_REST))
            .min_w(px(least))
            .overflow_hidden()
            .child(funnel)
            .children(count)
            .children(words)
            .children(clear);
        pill.style().flex_grow = Some(share);
        probe::named(pill, || "side-filter".to_string()).into_any_element()
    }
}
