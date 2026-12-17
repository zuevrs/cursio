//! The card of an entry that stands for a list: the runs of the schedules that are news, or the Threads that were missed while away (`while_away`). A row for each, with "Open"
//! and "Mark read" on it, and "Mark all read" at the head; the row of a Thread that asks has "Reply" in place of "Open". What the rows say is `runs_inbox`; this draws them.

use super::*;
use crate::probe::named;
use crate::runs_inbox::{MORE, MOST_ROWS, ROW, ROW_GAP, Row};
use crate::design::{Form, Lit, Shaped};

/// A small button for a row: the name it is known by to the scripts, what it shows, what it says.
fn small(id: (&'static str, usize), icon: &'static str, text: &'static str, theme: Theme) -> Stateful<gpui_kit::Div> {
    let quiet = design::quiet(&theme);
    div()
        .id(id)
        .h(px(24.0))
        .px(px(10.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .shaped(Form::Chip)
        .bg(quiet.fill)
        .cursor_pointer()
        .lit_shaped(&theme, Lit::Button)
        .text_size(px(11.0))
        .font_weight(crate::theme::medium())
        .text_color(quiet.ink)
        .child(glyph(icon, crate::controls::ICON_SMALL, quiet.ink))
        .child(text)
}

/// The ground of a run's row: a tray of the cards' anatomy, the sunken tone inside the card, with the corner of a row of a list
/// (`Form::Control`, not the card's own), so that the row is one step in from the card and not a second card.
pub(super) fn row_ground(theme: &Theme) -> gpui_kit::Div {
    div().shaped(Form::Control).tone(theme, Tone::Sunken)
}

/// The small dot of a chip: a MARK, in the colour of the state's dot (`tone`, which is made to be seen at 3 to 1).
fn state_dot(look: Look, theme: &Theme) -> gpui_kit::Div {
    div().size(px(5.0)).shaped(Form::Round).bg(tone(look, theme))
}

/// The chip that says how a run stands: a small dot and the word. The word is READ, at 4.5 to 1, and takes `word_tone` and not the dot's colour (`tone`):
/// `waiting` and `done` are made for a mark, and a word in them is hard to read. For a run that failed or that runs the two are the one colour.
fn state_chip(look: Look, said: &'static str, theme: &Theme) -> gpui_kit::Div {
    div()
        .h(px(16.0))
        .px(px(7.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.0))
        .shaped(Form::Press)
        .selected_tone(theme, Tone::Sunken)
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(word_tone(look, theme))
        .child(state_dot(look, theme))
        .child(said)
}

/// One run: its schedule and how it ended, the reason in a line, when, and what can be done with it.
fn run_row(ix: usize, row: &Row, key: &Key, pill: &Entity<RailState>, theme: Theme) -> gpui_kit::Stateful<gpui_kit::Div> {
    let n = ix + 1;
    let run = row.run;
    // A Thread that asks is answered on its own card, which the button brings: it says so.
    let word = if key.1 == crate::while_away::AWAY && !row.can_be_read() { tr!("Reply") } else { tr!("Open") };
    let open = named(small(("inbox-open", ix), assets::OPEN, word, theme), || format!("inbox-open-{n}")).on_click({
        let (pill, key) = (pill.clone(), key.clone());
        move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::OpenRun(key.clone(), run), cx)
    });
    let read = row.can_be_read().then(|| {
        named(small(("inbox-read", ix), assets::CHECK, tr!("Mark read"), theme), || format!("inbox-read-{n}")).on_click({
            let (pill, key) = (pill.clone(), key.clone());
            move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::ReadRun(key.clone(), run), cx)
        })
    });
    let line = |text: &str, size: f32, height: f32, color: Hsla| {
        div()
            .h(px(height))
            .flex_none()
            .truncate()
            .text_size(px(size))
            .line_height(px(height))
            .text_color(color)
            .child(SharedString::from(text.to_string()))
    };
    named(
        row_ground(&theme)
            .id(("inbox-run", ix))
            .h(px(ROW as f32))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(12.0)),
        || format!("inbox-run-{n}"),
    )
    .child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .child(
                div()
                    .h(px(18.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.0))
                            .line_height(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(SharedString::from(row.title.clone())),
                    )
                    .child(state_chip(row.look(), row.chip(), &theme)),
            )
            .child(line(&row.reason, 11.5, 16.0, theme.text_dim))
            .child(line(&row.when, 10.5, 14.0, theme.text_faint)),
    )
    .child(div().flex_none().flex().flex_col().items_end().gap(px(4.0)).child(open).children(read))
}

impl CardView {
    /// The card of the schedules' entry: the runs that are news, newest first.
    pub(super) fn runs_card(&self, card: &Card, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.state.read(cx).theme;
        let agent = &card.agent;
        let key = agent.key.clone();
        let pill = self.state.clone();
        // The rows are drawn again, and a row that is gone must not be found where it was.
        crate::probe::forget_named("inbox-");
        let readable = card.runs.iter().filter(|row| row.can_be_read()).count();
        let sub = [agent.machine().map(str::to_string), agent.message.clone()].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");

        let header = div()
            .h(px(HEADER as f32))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(badge(agent, theme))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(15.0))
                            .line_height(px(20.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(SharedString::from(agent.title().to_string())),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .line_height(px(16.0))
                            .text_color(theme.text_dim)
                            .child(SharedString::from(sub)),
                    ),
            )
            .when(readable > 0, |this| {
                this.child(
                    named(action("inbox-read-all", assets::CHECK, tr!("Mark all read"), theme), || "inbox-read-all".to_string()).on_click({
                        let (pill, key) = (pill.clone(), key.clone());
                        move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::ReadAllRuns(key.clone()), cx)
                    }),
                )
            })
            .child(round_button("rail-card-close", assets::CLOSE, theme, 24.0).on_click({
                let pill = pill.clone();
                move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Close, cx)
            }));

        let hidden = card.runs.len().saturating_sub(MOST_ROWS);
        let body = div()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(ROW_GAP as f32))
            .children(card.runs.iter().take(MOST_ROWS).enumerate().map(|(ix, row)| run_row(ix, row, &key, &pill, theme)))
            .when(hidden > 0, |this| {
                this.child(
                    div()
                        .h(px(MORE as f32))
                        .flex_none()
                        .text_size(px(11.0))
                        .line_height(px(MORE as f32))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(tr_f!("and {hidden} more", hidden = hidden))),
                )
            });

        let away = key.1 == crate::while_away::AWAY;
        let hint = match (away, super::card_can_clear(card)) {
            (false, true) => tr!("enter open the newest \u{b7} e mark all read \u{b7} esc"),
            (false, false) => tr!("enter open the newest \u{b7} esc"),
            (true, true) => tr!("enter open the first \u{b7} e mark all read \u{b7} esc"),
            (true, false) => tr!("enter open the first \u{b7} esc"),
        };
        let footer = div()
            .h(px(FOOTER as f32))
            .flex_none()
            .flex()
            .items_center()
            .child(div().flex_1())
            .child(div().text_size(px(10.5)).text_color(theme.text_faint).child(hint));

        div()
            .size_full()
            .p(px(PAD as f32))
            .key_context("RailCard")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::on_key))
            // The same frame as the card of an agent has (`frame`): its corner, its padding and gap, the soft shadow of its margin and the ring.
            .child(frame(&theme).child(header).child(body).child(footer))
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "run_chip_tests.rs"]
mod chip_tests;
