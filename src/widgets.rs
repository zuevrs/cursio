//! What the dialogs have in common, so that a button is the same thing
//! wherever it is, and a card the same card.

use crate::theme::Theme;
use crate::workspace::soft_shadow;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, AnyView, App, AppContext as _, Context, Div, ElementId, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, Stateful, Styled, Window, div, px,
};
use std::sync::OnceLock;
use std::time::Duration;

/// The corners of what is clicked or typed in.
pub const RADIUS: f32 = 8.0;
/// The corners of a card that floats above the window.
pub const CARD_RADIUS: f32 = 14.0;

/// How much a button matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The one thing to do here.
    Primary,
    /// Something else that can be done.
    Secondary,
    /// A word that is a button, with nothing round it until it is pointed at.
    Quiet,
}

/// A button with a word on it. What it does is for the caller to add.
pub fn button(id: impl Into<ElementId>, label: &'static str, kind: Kind, theme: Theme) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(28.0))
        .px(px(14.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS))
        .cursor_pointer()
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .map(|this| match kind {
            Kind::Primary => this.bg(theme.accent).text_color(theme.on_fill).hover(|style| style.opacity(0.88)),
            Kind::Secondary => this
                .bg(theme.chip)
                .text_color(theme.text)
                .hover(|style| style.bg(theme.pill_hover)),
            Kind::Quiet => this.text_color(theme.accent).hover(|style| style.bg(theme.pill_hover)),
        })
        .child(label)
}

/// Whether what comes up on the screen moves as it does. A scripted run takes
/// its pictures a moment after, and wants them of how things end up, so there
/// it does not, unless `CURSIO_MOTION` is set to see the motion itself.
pub fn moves() -> bool {
    static MOVES: OnceLock<bool> = OnceLock::new();
    *MOVES.get_or_init(|| {
        std::env::var_os("CURSIO_SCRIPT").is_none() || std::env::var_os("CURSIO_MOTION").is_some_and(|value| !value.is_empty())
    })
}

/// How far into its way something is, from how far into its time: quick at
/// first, and settling.
pub fn settle(time: f32) -> f32 {
    1.0 - (1.0 - time.clamp(0.0, 1.0)).powi(3)
}

/// How long what comes up takes to arrive.
pub const ARRIVAL: Duration = Duration::from_millis(150);

/// How far below its place it starts.
const RISE: f32 = 8.0;

/// Where something is, and how clear, when `done` of its arrival is done.
pub fn arriving(done: f32) -> (f32, f32) {
    let way = settle(done);
    (way, (1.0 - way) * RISE)
}

/// What comes up (a list, a dialog, a menu) arrives rather than appears: it
/// fades in and rises a few points, in a moment. `id` tells it from the other
/// things that arrive, and it starts again when it is brought up again.
pub fn arrive(card: Div, id: &'static str) -> AnyElement {
    if !moves() {
        return card.into_any_element();
    }
    card.with_animation(id, Animation::new(ARRIVAL), |card, done| {
        let (clear, below) = arriving(done);
        card.opacity(clear).mt(px(below))
    })
    .into_any_element()
}

/// A card that floats above the window: the settings, the welcome. It is
/// opaque, and the caller says how big it is.
pub fn card(theme: Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(CARD_RADIUS))
        .bg(theme.overlay)
        .border_1()
        .border_color(theme.overlay_border)
        .shadow(soft_shadow(gpui_kit::black().opacity(0.28), 48.0))
}

/// The pill that holds a row of choices (see `segment`).
pub fn segments() -> Div {
    div().flex_none().flex().items_center().gap(px(2.0)).p(px(2.0)).rounded(px(RADIUS))
}

/// One choice in the row: the one that is chosen is raised. Colours are the
/// theme's, and what a click does is for the caller to add.
pub fn segment(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool, theme: Theme) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(26.0))
        .px(px(12.0))
        .flex()
        .items_center()
        .rounded(px(RADIUS - 2.0))
        .cursor_pointer()
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .when(active, |segment| {
            segment
                .bg(theme.pill_active)
                .border_1()
                .border_color(theme.pill_active_border)
                .text_color(theme.text)
                .shadow(soft_shadow(theme.card_shadow, 4.0))
        })
        .when(!active, |segment| {
            segment
                .border_1()
                .border_color(gpui_kit::transparent_black())
                .text_color(theme.text_dim)
                .hover(|style| style.bg(theme.pill_hover))
        })
        .child(label.into())
}

/// What shows beside the pointer when it rests on a control: what the control
/// does, said in a few words, and the key that does the same, so that a
/// control that is a picture is not a riddle, and the key is learnt from it.
pub struct Tip {
    label: SharedString,
    hint: Option<SharedString>,
    key: Option<SharedString>,
    theme: Theme,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .max_w(px(300.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(RADIUS))
            .bg(theme.overlay)
            .border_1()
            .border_color(theme.overlay_border)
            .shadow(soft_shadow(gpui_kit::black().opacity(0.22), 18.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(self.label.clone())
                    .children(self.key.clone().map(|key| {
                        div().text_color(theme.text_faint).font_weight(FontWeight::NORMAL).child(key)
                    })),
            )
            .children(
                self.hint
                    .clone()
                    .map(|hint| div().text_size(px(11.0)).line_height(px(15.0)).text_color(theme.text_dim).child(hint)),
            )
    }
}

/// The same for a label that is not known beforehand: the words of a row that was cut short to fit.
pub fn tip_of(
    label: String,
    hint: Option<&'static str>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let label = SharedString::from(label);
    move |_, cx| {
        let label = label.clone();
        cx.new(|_| Tip { label, hint: hint.map(SharedString::from), key: None, theme }).into()
    }
}

/// The same, with a line more that is not known beforehand either.
pub fn tip_with(
    label: String,
    hint: String,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let (label, hint) = (SharedString::from(label), SharedString::from(hint));
    move |_, cx| {
        let (label, hint) = (label.clone(), hint.clone());
        cx.new(|_| Tip { label, hint: Some(hint), key: None, theme }).into()
    }
}

/// The tooltip of a control (`.tooltip(tip(..))`): what it is, a line more
/// about it when that helps, and its key when it has one.
pub fn tip(
    label: &'static str,
    hint: Option<&'static str>,
    key: Option<String>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |_, cx| {
        cx.new(|_| Tip {
            label: label.into(),
            hint: hint.map(SharedString::from),
            key: key.clone().map(SharedString::from),
            theme,
        })
        .into()
    }
}

/// A dot of a colour: how something stands.
pub fn dot(color: gpui_kit::Hsla, size: f32) -> Div {
    div().size(px(size)).flex_none().rounded_full().bg(color)
}

/// What is shown in a disc of an agent.
#[derive(Clone)]
pub enum Face {
    /// Its two letters.
    Initials(String),
    /// A picture the user chose.
    Glyph(&'static str),
    /// What the program is: its logo.
    Logo(&'static str),
}

/// The disc an agent is told by: its colour, with its letters or the picture
/// that was chosen for it. A ring in the colour of how it stands goes round it
/// when it is at work, wants something, or failed. It is not see-through, so
/// that discs can lie over one another.
pub fn disc(size: f32, tint: u32, face: Face, ring: Option<gpui_kit::Hsla>, theme: Theme) -> Div {
    use crate::theme::{Appearance, mix};
    let tint: gpui_kit::Hsla = gpui_kit::rgb(tint).into();
    let fill = mix(theme.overlay, tint, if theme.appearance == Appearance::Dark { 0.30 } else { 0.24 });
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(fill)
        .map(|disc| match ring {
            Some(ring) => disc.border_2().border_color(ring),
            None => disc.border_1().border_color(mix(theme.overlay, tint, 0.55)),
        })
        .child(match face {
            Face::Initials(letters) => div()
                .text_size(px(size * 0.44))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(SharedString::from(letters))
                .into_any_element(),
            Face::Glyph(path) => crate::workspace::glyph(path, size * 0.54, mix(theme.text, tint, 0.55)).into_any_element(),
            // A logo fills more of its square than a picture does, and is drawn lighter.
            Face::Logo(path) => crate::workspace::glyph(path, size * 0.6, mix(theme.text, tint, 0.3)).into_any_element(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_mixed_with_another_goes_from_the_one_to_the_other() {
        use crate::theme::mix;
        let (black, white) = (gpui_kit::black(), gpui_kit::white());
        assert_eq!(mix(black, white, 0.0).to_rgb().r, 0.0);
        assert!((mix(black, white, 1.0).to_rgb().r - 1.0).abs() < 1e-4);
        let half = mix(black, white, 0.5).to_rgb();
        assert!((half.r - 0.5).abs() < 1e-3 && (half.g - 0.5).abs() < 1e-3 && (half.b - 0.5).abs() < 1e-3);
        // More than all of it, or less than none, is all, or none.
        assert!((mix(black, white, 3.0).to_rgb().r - 1.0).abs() < 1e-4);
        assert_eq!(mix(black, white, -2.0).to_rgb().r, 0.0);
    }

    #[test]
    fn what_arrives_starts_clear_of_nothing_and_ends_in_its_place() {
        assert_eq!(arriving(0.0), (0.0, RISE));
        assert_eq!(arriving(1.0), (1.0, 0.0));
        // Past the end it stays where it ended, and before the start where it began.
        assert_eq!(arriving(2.0), (1.0, 0.0));
        assert_eq!(arriving(-1.0), (0.0, RISE));
        // It settles: more of the way is done in the first half than in the second.
        let (half, _) = arriving(0.5);
        assert!(half > 0.5 && half < 1.0);
        // And it never goes back; how clear it is and how far below are one way, seen twice.
        let mut last = 0.0;
        for step in 0..=20 {
            let (way, below) = arriving(step as f32 / 20.0);
            assert!(way >= last);
            assert!((way * RISE + below - RISE).abs() < 1e-4);
            last = way;
        }
    }
}
