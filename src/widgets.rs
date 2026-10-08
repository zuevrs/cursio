//! What the dialogs have in common, so that a button is the same thing
//! wherever it is, and a card the same card.

use crate::theme::Theme;
use crate::workspace::soft_shadow;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{Div, ElementId, FontWeight, InteractiveElement, ParentElement, Stateful, Styled, div, px};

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

/// A dot of a colour: how something stands.
pub fn dot(color: gpui_kit::Hsla, size: f32) -> Div {
    div().size(px(size)).flex_none().rounded_full().bg(color)
}
