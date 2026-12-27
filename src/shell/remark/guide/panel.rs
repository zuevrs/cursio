//! Draw into the existing click-through share panel. The probes identify
//! passive children only. The strip alone owns input and approval.
use super::{Guide, Rect};
use crate::design::{Form, Shaped as _};
use crate::probe::named;
use crate::theme::Theme;
use gpui_kit::{Div, ParentElement, SharedString, Styled, div, px};

fn at(rect: Rect) -> Div {
    div().absolute().left(px(rect.x as f32)).top(px(rect.y as f32)).w(px(rect.w as f32)).h(px(rect.h as f32))
}

pub(crate) fn draw(mut root: Div, theme: Theme, step: Guide, label: &str) -> Div {
    let ring = step.ring;
    root = root.child(named(
        at(ring).border_2().border_color(theme.waiting).shaped(Form::Chip),
        || "screen-mark-ring".to_string(),
    ));
    if let Some(card) = step.card {
        let label = super::hint(crate::graphemes::head_bytes(label, 512));
        let hint = if label.is_empty() { tr!("Look here").to_string() } else { tr_f!("Find {label}", label = label) };
        let tip = at(card)
            .flex().items_center().p(px(8.0)).overflow_hidden()
            .shaped(Form::Control).bg(theme.card).border_1().border_color(crate::design::edge_on(&theme, theme.card))
            .child(named(
                div().min_w_0().text_size(px(13.0)).text_color(theme.text).truncate().child(SharedString::from(hint)),
                || "screen-guide-hint".to_string(),
            ));
        root = root.child(named(tip, || "screen-mark-card".to_string()));
    }
    root
}
