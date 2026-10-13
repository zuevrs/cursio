//! The card of the entry that stands for the runs of the schedules: a row for each run that is news, with "Open" and
//! "Mark read" on it, and "Mark all read" at the head. What the rows say is `runs_inbox`; this draws them.

use super::*;
use crate::probe::named;
use crate::runs_inbox::{MORE, MOST_ROWS, ROW, ROW_GAP, Row};

/// A small button for a row: the name it is known by to the scripts, what it shows, what it says.
fn small(id: (&'static str, usize), icon: &'static str, text: &'static str, theme: Theme) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .h(px(24.0))
        .px(px(10.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .rounded_full()
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
        .active(|style| style.bg(theme.pill_active))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.text_dim)
        .child(glyph(icon, crate::controls::ICON_SMALL, theme.text_dim))
        .child(text)
}

/// One run: its schedule and how it ended, the reason in a line, when, and what can be done with it.
fn run_row(ix: usize, row: &Row, key: &Key, pill: &Entity<RailState>, theme: Theme) -> gpui_kit::Stateful<gpui_kit::Div> {
    let n = ix + 1;
    let tone = tone(row.look(), &theme);
    let run = row.run;
    let open = named(small(("inbox-open", ix), assets::OPEN, "Open", theme), || format!("inbox-open-{n}")).on_click({
        let (pill, key) = (pill.clone(), key.clone());
        move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::OpenRun(key.clone(), run), cx)
    });
    let read = row.can_be_read().then(|| {
        named(small(("inbox-read", ix), assets::CHECK, "Mark read", theme), || format!("inbox-read-{n}")).on_click({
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
        div()
            .id(("inbox-run", ix))
            .h(px(ROW as f32))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(12.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(theme.card_border)
            .bg(theme.chip),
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
                    .child(
                        div()
                            .h(px(16.0))
                            .px(px(7.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .rounded_full()
                            .bg(tone.opacity(0.16))
                            .text_size(px(10.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tone)
                            .child(div().size(px(5.0)).rounded_full().bg(tone))
                            .child(row.chip()),
                    ),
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
        let tone = tone(agent.look, &theme);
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
            .child(badge(agent, tone, theme))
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
                            .child("Schedules"),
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
                    named(action("inbox-read-all", assets::CHECK, "Mark all read", theme), || "inbox-read-all".to_string()).on_click({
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
                        .child(SharedString::from(format!("and {hidden} more"))),
                )
            });

        let hint = match agent.look {
            Look::Done | Look::Error => "enter open the newest \u{b7} e mark all read \u{b7} esc",
            _ => "enter open the newest \u{b7} esc",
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
            .child(
                div()
                    .relative()
                    .size_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .gap(px(SECTION as f32))
                    .p(px(INSET as f32))
                    .rounded(px(RADIUS as f32))
                    .border_1()
                    .border_color(theme.card_border)
                    .bg(theme.card)
                    .text_color(theme.text)
                    .child(wash(tone, theme))
                    .child(header)
                    .child(body)
                    .child(footer),
            )
            .into_any_element()
    }
}
