//! The `Used` block of the Subscriptions page: what the agents used in the days that the switch is at, as the Usage card of the Sessions panel said it until `build280_subscriptions_place` (its
//! sections moved here whole, nothing of what the foot knew is lost): the switch of 7 and 30 days, what was used today and in all the days, what it would cost if paid per use, the days as a chart,
//! the models and the folders. It stands on the page's own card (`Tone::Card`), where the card of the foot stood on a floating one.

use super::models::{self as words, MODELS_SHOWN};
use super::{Spent, Subs};
use crate::design::{self, Lit, Surface as _, Tone};
use crate::scale::px;
use crate::theme::Theme;
use crate::{controls, pricing, probe, sessions, widgets};
use gpui_kit::{AnyElement, ClickEvent, Context, Div, Hsla, InteractiveElement as _, IntoElement, ParentElement, SharedString, StatefulInteractiveElement as _, Styled, div};
use crate::design::{Form, Shaped};

/// A row of a list of the card: the least that the pointer finds (`controls::HIT`).
const ROW: f32 = controls::HIT;
/// How tall the chart of the days is, without the letters of a week under it.
const CHART_H: f32 = 66.0;
/// The columns of a row of the models, as wide as `1.2M` and `$1,284` are in the type of the rows: the numbers stand one over the other.
const MODEL_TOKENS: f32 = 38.0;
const MODEL_COST: f32 = 46.0;
/// The tone the block stands on: the page's card.
const ON: Tone = Tone::Card;

/// The ink of a column of the chart, and so of its day: today is the ink of the text, the others one step fainter, and a day that used
/// nothing is a line. Open point (b) of the design: no accent in the days.
pub(super) fn day_ink(ago: usize, empty: bool, on: Tone, theme: &Theme) -> Hsla {
    if ago == 0 {
        theme.text
    } else if empty {
        design::line(theme, on)
    } else {
        theme.text_faint
    }
}

/// What it came to, in tokens and, with prices, in money: `182k`, `182k \u{b7} $1.20`.
pub(super) fn spent_said(config: &crate::config::Config, kinds: &sessions::Kinds) -> String {
    let tokens = crate::chat::compact(kinds.total());
    match kinds.cost(config.usage.prices()) {
        Some(cost) => format!("{tokens} \u{b7} {}", crate::figures::money_words(cost, Some(&config.usage.currency), "")),
        None => tokens,
    }
}

/// How old the figures of the block are, in the words of an age (`just now`, `5m ago`): they are counted from the files of the sessions, and a block that stays open does not count again by itself.
pub(super) fn read_words(secs: u64) -> String {
    tr_f!("Counted {when}", when = crate::elapsed::ago(secs))
}

/// What was used: the switch of the days, the figures, the money, the chart, the models and the folders. `place` is the computer they are of when it is not this one.
pub(super) fn sections(subs: &Subs, spent: &Spent, config: &crate::config::Config, cx: &mut Context<super::SettingsView>, theme: Theme) -> Vec<AnyElement> {
    let spend = spent.of(subs.month);
    let place = subs.source.place.as_deref();
    let said = |kinds: &sessions::Kinds| spent_said(config, kinds);
    let rows = super::models::model_rows_for_spend(spend);
    let mut out: Vec<AnyElement> = vec![caption(tr!("Used"), Some(period(subs.month, cx, theme)), theme).into_any_element()];
    // When the figures were read: a person who has the page open for long, or whose computer was not reached since, is told how old they are.
    if let Some(counted) = spent.counted {
        out.push(note("card-usage-read-at", read_words(counted.elapsed().as_secs()), theme));
    }
    out.push(
        div()
            .flex_none()
            .w_full()
            .flex()
            .gap(px(28.0))
            .child(figure("card-usage-today", tr!("Today").to_string(), crate::chat::compact(spend.today().total()), words::tokens_tip(place), theme))
            .child(figure("card-usage-total", words::last_days(spend.days.len()), said(&spend.all()), words::tokens_tip(place), theme))
            .into_any_element(),
    );
    if let Some((worth, tip)) = words::cost_per_use(spend, &rows, sessions::wall_now()) {
        out.push(cost_row(worth, tip, theme));
    }
    // A cap on what is kept left out the days before this one: the figures above are not whole before it, and the page says so.
    if let Some(day) = spend.from {
        out.push(note("card-usage-counted-from", words::counted_from(day), theme));
    }
    out.push(div().flex_none().w_full().h(px(6.0)).into_any_element());
    out.push(chart(spend, &said, CHART_H, theme));
    if !rows.is_empty() {
        out.push(caption(tr!("Models"), None, theme).into_any_element());
        let total: u64 = rows.iter().map(|row| row.tokens).sum();
        let shown = if subs.models_all { rows.len() } else { MODELS_SHOWN.min(rows.len()) };
        out.extend(rows.iter().take(shown).enumerate().map(|(ix, row)| {
            let cost = Some(row.cents.map(pricing::cost_said).unwrap_or_default());
            line(format!("card-usage-model-{ix}"), row.name.clone(), Some((row.name.clone(), row.said_of())), row.tokens as f32 / total.max(1) as f32, row.tokens, cost, theme)
        }));
        if rows.len() > MODELS_SHOWN {
            out.push(more_row("card-usage-models-more", subs.models_all, rows.len() - MODELS_SHOWN, |subs| &mut subs.models_all, cx, theme));
        }
    }
    if !spend.projects.is_empty() {
        out.push(caption(tr!("Folders"), None, theme).into_any_element());
        let total: u64 = spend.projects.iter().map(|(_, kinds)| kinds.total()).sum();
        let shown = if subs.folders_all { spend.projects.len() } else { MODELS_SHOWN.min(spend.projects.len()) };
        out.extend(spend.projects.iter().take(shown).enumerate().map(|(ix, (root, kinds))| {
            line(format!("card-usage-folder-{ix}"), config.project_label(root), None, kinds.total() as f32 / total.max(1) as f32, kinds.total(), None, theme)
        }));
        if spend.projects.len() > MODELS_SHOWN {
            out.push(more_row("card-usage-folders-more", subs.folders_all, spend.projects.len() - MODELS_SHOWN, |subs| &mut subs.folders_all, cx, theme));
        }
    }
    out
}

/// The words of a section's name: the card's second size, medium, in the dim ink (`design::card::sub`). They are read, and are no longer
/// the faintest ink at the smallest size; the weight is what sets a name apart from the rows under it.
fn caption_words(theme: &Theme, word: &'static str) -> Div {
    design::card::sub(theme.text_dim).font_weight(gpui_kit::FontWeight::MEDIUM).child(word)
}

/// The name of a section, and at its right what is `aside` (the switch of the days is 24 points tall, and the heading that holds it is as
/// tall as it needs).
pub(super) fn caption(word: &'static str, aside: Option<AnyElement>, theme: Theme) -> Div {
    // The names are made of the English of the word (`i18n::source`): in a Russian window the word is another.
    let key = probe::slug(crate::i18n::source(word), || "section".to_string());
    let words = {
        let key = key.clone();
        probe::named(caption_words(&theme, word), move || format!("card-usage-caption-{key}-words"))
    };
    probe::named(
        div().flex_none().w_full().h(px(if aside.is_some() { 32.0 } else { 26.0 })).flex().items_center().justify_between().child(words).children(aside),
        move || format!("card-usage-caption-{key}"),
    )
}

/// A sentence in the faintest ink that is not a heading: why something is not told.
pub(super) fn note(name: &'static str, text: String, theme: Theme) -> AnyElement {
    probe::named(
        div().flex_none().w_full().py(px(design::XS)).text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(text)),
        move || name.to_string(),
    )
    .into_any_element()
}

/// The two choices of the days: the one that is chosen is raised in its track. Pressing the other tells the window, which keeps the choice in the layout (`usage_month`).
fn period(month: bool, cx: &mut Context<super::SettingsView>, theme: Theme) -> AnyElement {
    let choice = |name: &'static str, label: &'static str, active: bool, to_month: bool| {
        probe::named(
            controls::segment(name, label, active, theme).px(px(design::SM)).text_size(px(11.5)).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.subs_period(to_month, cx))),
            move || name.to_string(),
        )
    };
    controls::segmented(theme).child(choice("card-usage-7d", tr!("7 days"), !month, false)).child(choice("card-usage-30d", tr!("30 days"), month, true)).into_any_element()
}

/// One number with its word over it, big enough to read at a glance. `tip` says what it counts.
fn figure(id: &'static str, word: String, number: String, tip: (String, String), theme: Theme) -> AnyElement {
    probe::named(
        div()
            .id(id)
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .tooltip(widgets::tip_with(tip.0, tip.1, theme))
            .child(div().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(word)))
            .child(div().text_size(px(18.0)).line_height(px(22.0)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(number))),
        move || id.to_string(),
    )
    .into_any_element()
}

/// The line that says what it would cost if paid per use; its tooltip says what that is and what it is not.
fn cost_row(said: String, tip: String, theme: Theme) -> AnyElement {
    probe::named(
        div()
            .id("card-usage-cost")
            .flex_none()
            .w_full()
            .h(px(ROW))
            .flex()
            .items_center()
            .truncate()
            .text_size(px(11.5))
            .text_color(theme.text_dim)
            .tooltip(widgets::tip_with(tr!(words::PAID_PER_USE_TITLE).to_string(), tip, theme))
            .child(SharedString::from(said)),
        || "card-usage-cost".to_string(),
    )
    .into_any_element()
}

/// The letter under a column of a week: the first letter of the short name of its day, from 0 for Sunday, in the language of the window (`Sun` gives `S`, and `Вс` gives `В`).
fn day_letter(weekday: usize) -> &'static str {
    let days = [tr!("Sun"), tr!("Mon"), tr!("Tue"), tr!("Wed"), tr!("Thu"), tr!("Fri"), tr!("Sat")];
    crate::graphemes::head(days[weekday % 7], 1)
}

/// The chart of the days, oldest first: thin columns that stand on a line, with the tallest day's size at the top of a scale at the left.
/// Today is in the ink of text and the other days one step fainter (`day_ink`); no accent. A week has the letter of its day under each
/// column; a month is the columns alone. Pointing at a column says its day and what it used.
fn chart(spend: &sessions::Spend, spent_said: &dyn Fn(&sessions::Kinds) -> String, height: f32, theme: Theme) -> AnyElement {
    let most = spend.days.iter().map(sessions::Kinds::total).max().unwrap_or(0);
    let lettered = spend.days.len() <= 7;
    let plot = height - if lettered { 13.0 } else { 0.0 };
    let columns = spend.days.iter().enumerate().rev().map(|(ago, kinds)| {
        let total = kinds.total();
        let when = match ago {
            0 => tr!("Today").to_string(),
            1 => tr!("Yesterday").to_string(),
            n => crate::elapsed::ago(n as u64 * 86_400),
        };
        let said = if total == 0 { tr!("nothing").to_string() } else { spent_said(kinds) };
        let tall = if total == 0 { 1.0 } else { (total as f32 / most.max(1) as f32 * (plot - 2.0)).max(2.0) };
        let bar = div().h(px(tall)).w_full().max_w(px(if lettered { 14.0 } else { 5.0 })).bg(day_ink(ago, total == 0, ON, &theme));
        probe::named(
            div()
                .id(("card-usage-day", ago))
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .tooltip(widgets::tip_with(when, said, theme))
                .child(bar),
            move || format!("card-usage-day-{ago}"),
        )
    });
    let letters = lettered.then(|| {
        div().flex_none().w_full().h(px(13.0)).flex().children(spend.days.iter().enumerate().rev().map(|(ago, _)| {
            div().flex_1().flex().justify_center().pt(px(2.0)).text_size(px(9.5)).text_color(theme.text_faint).child(day_letter(spend.weekday(ago)))
        }))
    });
    // The scale: the tallest day, at the top, over a faint line across; the floor is the line the columns stand on.
    let gutter = div().flex_none().w(px(30.0)).h(px(plot)).text_size(px(9.5)).line_height(px(10.0)).text_color(theme.text_faint).child(SharedString::from(crate::chat::compact(most)));
    let plot_area = div()
        .flex_1()
        .min_w_0()
        .relative()
        .child(div().absolute().top_0().left_0().right_0().h(px(1.0)).bg(design::line(&theme, ON)))
        .child(div().h(px(plot)).w_full().flex().items_end().gap(px(if lettered { 4.0 } else { 2.0 })).children(columns))
        .child(div().w_full().h(px(1.0)).bg(design::line(&theme, ON)))
        .children(letters);
    probe::named(div().flex_none().w_full().flex().gap(px(4.0)).child(gutter).child(plot_area), || "card-usage-chart".to_string()).into_any_element()
}

/// A thin share bar: `fill` (of 0 to 1) of the track, the track a shade off the card; the width is the caller's.
fn share_bar(fill: f32, height: f32, theme: Theme) -> Div {
    div().h(px(height)).shaped(Form::Round).bg(design::pressed(&theme, ON)).child(div().h_full().w(gpui_kit::relative(fill.clamp(0.02, 1.0))).shaped(Form::Round).bg(theme.text_dim))
}

/// A row of a list of models or folders: its name, a thin share of the whole, what it used and, for a model that has a price, what that
/// comes to. The columns are right-aligned so that the numbers stand one over the other.
fn line(id: String, name: String, tip: Option<(String, String)>, share: f32, tokens: u64, cost: Option<String>, theme: Theme) -> AnyElement {
    let cell = |part: &'static str, width: f32, said: String| {
        probe::named(div().flex_none().w(px(width)).flex().justify_end().text_color(theme.text_faint).child(SharedString::from(said)), {
            let id = id.clone();
            move || format!("{id}-{part}")
        })
    };
    let row = div()
        .id(SharedString::from(id.clone()))
        .flex_none()
        .w_full()
        .h(px(ROW))
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(11.5))
        .child(probe::named(div().flex_1().min_w_0().truncate().text_color(theme.text_dim).child(SharedString::from(name)), {
            let id = id.clone();
            move || format!("{id}-name")
        }))
        .child(share_bar(share, 3.0, theme).w(px(36.0)).flex_none())
        .child(cell("tokens", MODEL_TOKENS, crate::chat::compact(tokens)))
        .children(cost.map(|cost| cell("cost", MODEL_COST, cost)));
    let row = match tip {
        Some((title, hint)) => row.tooltip(widgets::tip_with(title, hint, theme)).into_any_element(),
        None => row.into_any_element(),
    };
    probe::named(div().flex_none().w_full().child(row), move || id.clone()).into_any_element()
}

/// The words `and N more`, which open a list to every row and `Show fewer` shuts it again. `flag` is the list's own state in `Subs`.
fn more_row(name: &'static str, all: bool, more: usize, flag: fn(&mut Subs) -> &mut bool, cx: &mut Context<super::SettingsView>, theme: Theme) -> AnyElement {
    let word = if all { tr!("Show fewer").to_string() } else { tr_f!("and {more} more", more = more) };
    probe::named(
        div()
            .id(name)
            .flex_none()
            .w_full()
            .h(px(ROW))
            .flex()
            .items_center()
            .cursor_pointer()
            .text_size(px(11.5))
            .text_color(theme.text_faint)
            .lit(&theme, Lit::Chip)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let on = flag(&mut this.subs);
                *on = !*on;
                cx.notify();
            }))
            .child(SharedString::from(word)),
        move || name.to_string(),
    )
    .into_any_element()
}

#[cfg(test)]
mod money_tests;

#[cfg(test)]
mod tests {
    use super::day_letter;

    #[test]
    fn the_letter_under_a_day_of_a_week_is_the_first_letter_of_its_short_name_in_the_language_of_the_window() {
        let english: Vec<&str> = (0..7).map(day_letter).collect();
        assert_eq!(english, ["S", "M", "T", "W", "T", "F", "S"], "from Sunday");
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        for weekday in 0..7 {
            let letter = day_letter(weekday);
            assert!(letter.chars().count() == 1 && !letter.is_ascii(), "day {weekday}: {letter:?} is a letter of the table, not of the program");
        }
    }
}
