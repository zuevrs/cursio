//! The decision part of a card that asks: the command or the file in a well of its own, the offers of the ask as buttons, and how much room
//! all of it takes. A card whose agent offers nothing to press (it only says that it waits) has no such part and keeps its `Open`.

use super::says::Asked;
use super::*;
use crate::design::{Form, Shaped};

/// The lines of a command that an open card that asks shows, one line high each, and the room round them in their well.
const ASK_LINE: f32 = 18.0;
const ASK_LINES: usize = 3;
const ASK_PAD: f32 = 6.0;

/// The id of the button for the offer `at` of the card at `ix`: the card in the high half and the offer in the low, so that every offer of every card has one of its own (it was `ix * 16 + at.min(15)`,
/// which gave every offer from the sixteenth on one id, and a button's press and hover are kept by its id).
fn choose_id(ix: usize, at: usize) -> (&'static str, u64) {
    ("board-choose", ((ix as u64) << 32) | at as u64)
}

/// The most letters an offer has on its button: a dialog's own offer can be a sentence (`Yes, and don't ask again for psql commands in ...`).
pub(super) const OPTION_MOST: usize = 26;

/// How high the well of an ask's lines is.
fn ask_well_h(asked: &Asked) -> f32 {
    if asked.body.is_empty() { 0.0 } else { 2.0 * ASK_PAD + ASK_LINE * asked.body.len().min(ASK_LINES) as f32 }
}

/// Offers with a long word go one under the other, each on a row of its own; short ones stand side by side and wrap.
pub(super) fn ask_in_column(asked: &Asked) -> bool {
    asked.options.iter().any(|choice| choice.label.chars().count() > 14) && asked.options.len() > 2
}

/// About how wide the button of an offer is: 7 points a letter and 28 for the room round the word.
fn button_w(label: &str) -> f32 {
    label.chars().count().min(OPTION_MOST) as f32 * 7.0 + 28.0
}

/// Which offers stand on which row of buttons in a card `inner_w` wide, in the agent's order: a row takes buttons while the next one
/// still fits, and the rows are laid out one by one (a row is a row of its own, not the wrapping of a line), so that the height that
/// the layout counts is the height that is drawn.
pub(super) fn ask_layout(asked: &Asked, inner_w: f32) -> Vec<Vec<usize>> {
    if ask_in_column(asked) {
        return (0..asked.options.len()).map(|at| vec![at]).collect();
    }
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = 0.0;
    let mut words = 0;
    for (at, choice) in asked.options.iter().enumerate() {
        let wide = button_w(&choice.label);
        let count = choice.label.split_whitespace().count().min(10);
        match rows.last_mut() {
            Some(row) if used + design::SM + wide <= inner_w && words + count <= 10 => {
                words += count;
                row.push(at);
                used += design::SM + wide;
            }
            _ => {
                rows.push(vec![at]);
                used = wide;
                words = count;
            }
        }
    }
    rows
}

/// How much room a card that asks with offers needs under its foot: the air before it, the well of the command and the rows of buttons that
/// are the offers. A card whose agent offers nothing to press has no such part.
pub(super) fn open_room(asked: &Asked, inner_w: f32) -> f32 {
    let rows = ask_layout(asked, inner_w).len() as f32;
    let well = if asked.body.is_empty() { 0.0 } else { design::SM + ask_well_h(asked) };
    ASK_TOP + well + design::MD + rows * BUTTONS_H + (rows - 1.0).max(0.0) * design::SM
}

impl Workspace {
    /// What a card that asks puts to the person in its open part: the command or the question in a well of its own, then the offers of the
    /// ask as buttons, in the agent's order, the first that lets it do the thing filled. A Thread's offers are pressed in the Thread and a
    /// Terminal agent's are read off its screen (`board_choose` says what each press does).
    pub(super) fn ask_block(&self, ix: usize, pane: Option<PaneId>, asked: &Asked, inner_w: f32, keyed: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let well = (!asked.body.is_empty()).then(|| {
            div()
                .flex_none()
                .mt(px(design::SM))
                .px(px(design::SM))
                .py(px(ASK_PAD))
                .shaped(Form::Chip)
                .tone(&theme, Tone::Sunken)
                .flex()
                .flex_col()
                .children(asked.body.iter().take(ASK_LINES).enumerate().map(|(index, line)| {
                    div().id(("board-command", (ix as u64) << 32 | index as u64))
                        .tooltip(widgets::tip_of(line.clone(), None, theme))
                        .h(px(ASK_LINE))
                        .flex_none()
                        .truncate()
                        .font_family(mono.clone())
                        .text_size(px(12.0))
                        .text_color(theme.text)
                        .child(short_row(line, 10))
                }))
        });
        let mut buttons: Vec<Option<gpui_kit::AnyElement>> = self.ask_buttons(ix, pane, asked, inner_w, keyed, cx).into_iter().map(Some).collect();
        let rows = ask_layout(asked, inner_w).into_iter().map(|row| {
            div()
                .h(px(BUTTONS_H))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(design::SM))
                .children(row.into_iter().filter_map(|at| buttons[at].take()))
        });
        div()
            .flex_none()
            .flex()
            .flex_col()
            .children(well)
            .child(div().mt(px(design::MD)).flex_none().flex().flex_col().gap(px(design::SM)).children(rows))
    }

    /// The offers of an ask as buttons, in the agent's order: the first that does not refuse is filled, a refusal never is. Each is at most
    /// `inner_w` wide and says at most `OPTION_MOST` letters of its offer.
    pub(super) fn ask_buttons(&self, ix: usize, pane: Option<PaneId>, asked: &Asked, inner_w: f32, keyed: bool, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let primary = asked.options.iter().position(|choice| choice.risk != crate::waiting::Risk::Deny);
        asked
            .options
            .iter()
            .enumerate()
            .map(|(at, choice)| {
                let kind = if Some(at) == primary { widgets::Kind::Primary } else { widgets::Kind::Secondary };
                let pressed = Pressed { option: at, risk: choice.risk, label: choice.label.clone(), thread: asked.thread, ask: asked.number };
                let label = SharedString::from(widgets::tip_words(&short_row(&choice.label, 10), OPTION_MOST));
                let button = widgets::button(choose_id(ix, at), label, kind, theme);
                // A card with the keys on it is lit as a picked thing is, which is the colour of a Secondary button: that one goes a step further.
                let button = if keyed && kind == widgets::Kind::Secondary { widgets::on_picked(button, theme, cx) } else { button };
                let button = button.max_w(px(inner_w)).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.board_choose(ix, pane, &pressed, window, cx);
                }));
                let button = probe::named(button, move || format!("board-choose-{ix}-{at}"));
                div().id(("board-choice-tip", choose_id(ix, at).1)).flex_none()
                    .tooltip(widgets::tip_of(choice.label.clone(), None, theme)).child(button).into_any_element()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_offer_of_every_card_has_an_id_of_its_own_however_many_offers_a_card_has() {
        let mut seen = HashSet::new();
        for ix in 0..40 {
            for at in 0..40 {
                assert!(seen.insert(choose_id(ix, at)), "card {ix}, offer {at}: its button has the id of another one");
            }
        }
        assert_ne!(choose_id(0, 15), choose_id(0, 16), "the sixteenth offer of a card is no longer the seventeenth's button");
    }
}
