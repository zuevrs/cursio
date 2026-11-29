//! What a Thread draws in a pane that has no room to work in (`narrow::Class::Tiny`, a pane under 200 points; `build160_thread_narrow_rest`, item 7, the
//! study `research34`'s Q3). The bar of the field is 160 points wide by itself (`slots`) and a pane keeps 26 round its Thread, so under 200 points the row,
//! the field and the rows of the list each cut what they say to the little room that is left and none of it can be read or pressed. The pane keeps its
//! head, and the Thread says so in the one place it has, with the one thing that mends it: `Zoom pane`, the command that gives the pane the whole tab.
//!
//! The Thread is not closed. Its list, its field and the draft in it are where they were and only not drawn (`ChatView::render` draws the card in their
//! place), and a pane that is widened to 200 points has them all again in the next frame: the canvas that tells the Thread how wide its pane is
//! (`rest::pane_mark`) is drawn with the card too, which is how the next frame knows that the pane has grown.

use super::*;
use crate::design::{Form, Shaped};

/// What the card says, and the label of its one button (the command's own name, as the palette and the pane's menu have it).
pub(super) const TITLE: &str = tr_const!("Needs more room");
pub(super) const ZOOM: &str = tr_const!("Zoom pane");

impl ChatView {
    /// What the Thread is in a pane of the `Tiny` class: the card, and the canvas that measures the pane (`rest::pane_mark`), which has to be drawn too, or the
    /// next frame would never know that the pane has grown.
    pub(super) fn give_up_view(&self, view: &WeakEntity<ChatView>, cx: &mut Context<Self>) -> Div {
        let marks = self.rest.marks.clone();
        named(div().size_full().min_h_0().relative().child(self.give_up_card(cx)).child(rest::pane_mark(&marks, view)), || "chat".to_string())
    }

    /// The card of a Thread that gave up for want of room, over the whole of the pane: the words in the middle of it, and under them the button where there is
    /// one. It is the colour of the pane's own ground, and no card shape of its own: the pane is the card.
    fn give_up_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let button = self.can_zoom(cx).then(|| zoom_button(theme, &view, cx));
        let words = div().text_size(px(ROW)).font_weight(FontWeight::MEDIUM).text_color(theme.text).text_center().child(tr!(TITLE));
        // The card is as wide as the pane is: the words wrap there and the button stands in the middle, so that nothing is ever wider than the pane (the
        // narrowest the layout makes is 140 points, 116 for the Thread in it).
        let card = named(div().w_full().flex().flex_col().items_center().gap(px(S2)).px(px(S2)).child(words).children(button), || "chat-give-up".to_string());
        div().absolute().inset_0().flex().items_center().justify_center().child(card).into_any_element()
    }
}

/// `Zoom pane`, as the Thread's other raised buttons are (`cards::retry_button`): a press asks the window for the zoom of this pane.
fn zoom_button(theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let view = view.clone();
    let look = ButtonCustomVariant::new(cx)
        .color(crate::design::fill(&theme, crate::design::Tone::Raised))
        .foreground(theme.text)
        .hover(theme.pill_hover)
        .active(crate::design::press(&theme));
    named(
        Button::new("chat-zoom-pane")
            .label(tr!(ZOOM))
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(PILL))
            .px(px(S3))
            .shaped(Form::Chip)
            .text_size(px(THREAD_META))
            .tab_stop(true)
            .key_context(crate::controls::stop_context("chat-zoom-pane"))
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |_, cx| cx.emit(ChatEvent::ZoomPane)).ok();
            }),
        || "chat-zoom-pane".to_string(),
    )
    .into_any_element()
}
