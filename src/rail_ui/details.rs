//! The drawing of the details of a card (`rail::details`): one row that opens, with the key that opens it on its tip, and under it, once it is open, a line for each of
//! what they say. It was a row with the chevron of a row that opens and nothing that opened (`Block::Activity`); this one is a button, and the quiet lines of the model, the
//! cost and what the turn did are what it opens.

use super::*;
use crate::rail::details::{Detail, LINE};

/// The key that opens and shuts the details of the card, as the tip of its row says it.
pub(super) const KEY: &str = "D";

/// How wide the name of a line is, in points: the room for the longest of them in the words of any language the window speaks, so that the lines of one card begin their
/// words at one place.
const LABEL_WIDTH: f32 = 68.0;

/// Opens or shuts the details of the card of `key`. The card is taller or shorter by it: the shell puts the windows in order again, as it does for a pin.
pub(super) fn toggle(pill: &Entity<RailState>, key: &Key, cx: &mut App) {
    rail::toggle_details(key);
    pill.update(cx, |_, cx| {
        cx.emit(RailEvent::Step(0));
        cx.notify();
    });
}

/// The row of the details and, open, its lines. `rows` is what `rail::details::rows_of` says; it is never empty (a card with nothing to tell has no row).
pub(super) fn view(rows: &[(Detail, String)], open: bool, key: &Key, pill: &Entity<RailState>, theme: Theme) -> gpui_kit::Div {
    let toggle_row = {
        let (pill, key) = (pill.clone(), key.clone());
        crate::probe::named(
            opening_row(tr!("Details"), theme.text_dim, Some(theme.text), open, "rail-card-details", theme)
                .id("rail-card-details")
                .cursor_pointer()
                .tooltip(widgets::tip(tr!("Details"), Some(tr!("The model, what it cost, what the turn did")), Some(KEY.to_string()), theme))
                .on_click(move |_: &ClickEvent, _, cx| toggle(&pill, &key, cx)),
            || "rail-card-details".into(),
        )
    };
    let lines = rows.iter().map(|(detail, words)| {
        let name = detail.name();
        crate::probe::named(
            div()
                .w_full()
                .h(px(LINE as f32))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(design::SM))
                .text_size(px(agent_row::PLACE_SIZE))
                .line_height(px(LINE as f32))
                .child(div().w(px(LABEL_WIDTH)).flex_none().truncate().text_color(theme.text_faint).child(detail.label()))
                .child(crate::probe::named(
                    div().flex_1().min_w_0().truncate().text_color(theme.text_dim).child(SharedString::from(words.clone())),
                    move || format!("rail-card-detail-{name}-words"),
                )),
            move || format!("rail-card-detail-{name}"),
        )
    });
    div().w_full().flex_none().flex().flex_col().child(toggle_row).when(open, |this| this.children(lines))
}
