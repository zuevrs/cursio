//! The open part of a card that asks: the command or the file in a well of its own, the offers of the ask as buttons, and how much room
//! all of it takes. A card whose agent offers nothing to press (it only says that it waits) has no such part and keeps its `Open`.

use super::says::Asked;
use super::*;

/// The lines of a command that an open card that asks shows, one line high each, and the room round them in their well.
const ASK_LINE: f32 = 18.0;
const ASK_LINES: usize = 3;
const ASK_PAD: f32 = 6.0;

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
    button_w_of(label.chars().count().min(OPTION_MOST))
}

/// About how wide a button is that says `letters` letters (the row of the List cuts the words to the room it has: `list::offer_letters`).
pub(super) fn button_w_of(letters: usize) -> f32 {
    letters as f32 * 7.0 + 28.0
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
    for (at, choice) in asked.options.iter().enumerate() {
        let wide = button_w(&choice.label);
        match rows.last_mut() {
            Some(row) if used + design::SM + wide <= inner_w => {
                row.push(at);
                used += design::SM + wide;
            }
            _ => {
                rows.push(vec![at]);
                used = wide;
            }
        }
    }
    rows
}

/// How much room a card needs under its foot when it is open, for what it has to say: a card that asks with offers has the well of the
/// command and the rows of buttons that stand in place of the card's own two; any other has the steps, what a finished agent concluded
/// (`outcome`: whether it says it) and, when `buttons`, the card's own buttons.
pub(super) fn open_room(steps: usize, outcome: bool, asked: Option<&Asked>, buttons: bool, inner_w: f32) -> f32 {
    match asked.filter(|asked| asked.decides()) {
        Some(asked) => {
            let rows = ask_layout(asked, inner_w).len() as f32;
            let well = if asked.body.is_empty() { 0.0 } else { design::SM + ask_well_h(asked) };
            grown_room(steps, false) + well + design::MD + rows * BUTTONS_H + (rows - 1.0).max(0.0) * design::SM
        }
        None => grown_room(steps, buttons) + if outcome { design::SM + OUTCOME_H } else { 0.0 },
    }
}

impl Workspace {
    /// What a card that asks puts to the person in its open part: the command or the question in a well of its own, then the offers of the
    /// ask as buttons, in the agent's order, the first that lets it do the thing filled. A Thread's offers are pressed in the Thread and a
    /// Terminal agent's are read off its screen (`board_choose` says what each press does).
    pub(super) fn ask_block(&self, ix: usize, pane: Option<PaneId>, asked: &Asked, inner_w: f32, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let well = (!asked.body.is_empty()).then(|| {
            div()
                .flex_none()
                .mt(px(design::SM))
                .px(px(design::SM))
                .py(px(ASK_PAD))
                .rounded(px(design::R_SMALL))
                .tone(&theme, Tone::Sunken)
                .flex()
                .flex_col()
                .children(asked.body.iter().take(ASK_LINES).map(|line| {
                    div()
                        .h(px(ASK_LINE))
                        .flex_none()
                        .truncate()
                        .font_family(mono.clone())
                        .text_size(px(12.0))
                        .text_color(theme.text)
                        .child(SharedString::from(line.clone()))
                }))
        });
        let mut buttons: Vec<Option<gpui_kit::AnyElement>> = self.ask_buttons(ix, pane, asked, inner_w, OPTION_MOST, cx).into_iter().map(Some).collect();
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
    /// `inner_w` wide and says at most `letters` letters of its offer (a card says `OPTION_MOST`; a row of the List says what its room allows).
    /// The card and the row of the List both build their buttons here, so that a press is the same press in either.
    pub(super) fn ask_buttons(&self, ix: usize, pane: Option<PaneId>, asked: &Asked, inner_w: f32, letters: usize, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let primary = asked.options.iter().position(|choice| choice.risk != crate::waiting::Risk::Deny);
        asked
            .options
            .iter()
            .enumerate()
            .map(|(at, choice)| {
                let kind = if Some(at) == primary { widgets::Kind::Primary } else { widgets::Kind::Secondary };
                let pressed = Pressed { option: at, risk: choice.risk, label: choice.label.clone(), thread: asked.thread };
                let label = SharedString::from(widgets::tip_words(&choice.label, letters));
                let button = widgets::button(("board-choose", ix * 16 + at.min(15)), label, kind, theme).max_w(px(inner_w)).on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.board_choose(ix, pane, &pressed, window, cx);
                    },
                ));
                probe::named(button, move || format!("board-choose-{ix}-{at}")).into_any_element()
            })
            .collect()
    }
}
