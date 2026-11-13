//! The card that a press on the Usage foot opens (`usage_foot`): everything that the foot knows, in sections, one under the other. The limits
//! come first and alone (`Plan limits`: for each agent its 5 hours and its week, each a scale, a percent and when it resets), then `Used`
//! (a switch of 7 days and 30 days, what was used today and in all the days, what it would cost if paid per use, the days as a chart, the
//! models and the folders). Nothing is told that the foot's data did not hold: it is the old block's facts, in a place of their own.
//!
//! WHERE IT STANDS is the window's own placement and not a number that was measured: the card is `deferred(anchored())` with its bottom left
//! corner on the top edge of the foot, so it follows the foot to wherever the panel is (its width, the form of the vertical tabs, the scale
//! of the interface) in the frame that the foot moves in, and a window too small for it keeps it inside (`snap_to_window_with_margin`).
//! It is never taller than the room above the foot (the foot writes down where its top is, as it is painted), and when its sections are
//! more than that it scrolls with a thumb: it never covers the foot, so a press on the foot is a press on the foot.
//!
//! A SCRIM of the size of the window lies under it and takes the pointer: a press anywhere else puts the card away (and does nothing else:
//! it is the press that the card was waiting for), which is also what a press on the edge of the panel does, so the card never follows a drag
//! of the edge. Esc puts it away, and so does the keyboard going elsewhere (the palette opens); Tab does not take the keyboard elsewhere (the
//! scrim's key context has it unbound), and a press beside the card leaves the keyboard in the pane (the scrim says `prevent_default`).

use super::usage_foot::{self, Facts, agent_mark};
use super::usage_words::{self as words, Told};
use super::*;
use crate::controls::{card_kit, limits_card};
// The anatomy of a card (its numbers, its frame, its two sizes of words). `card` is already a module of `workspace`, the two panels.
use crate::design::card as anatomy;
use gpui_kit::{Anchor, anchored, deferred};

/// How wide the card is, at most; a window narrower than this and its margins has a narrower card.
pub(super) const CARD_W: f32 = 320.0;
/// How far the card keeps from the edge of the window, and how far its bottom edge is over the foot's top edge.
pub(super) const EDGE: f32 = 8.0;
pub(super) const GAP: f32 = 2.0;
/// The card is no shorter than this even where the room over the foot is (it scrolls past that).
const LEAST_H: f32 = 120.0;
/// A row of a list of the card: the least that the pointer finds (`controls::HIT`).
const ROW: f32 = controls::HIT;
/// How tall the chart of the days is, without the letters of a week under it.
const CHART_H: f32 = 66.0;
/// The columns of a row of the models, as wide as `1.2M` and `$1,284` are in the type of the rows: the numbers stand one over the other.
const MODEL_TOKENS: f32 = 38.0;
const MODEL_COST: f32 = 46.0;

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

/// The card itself: the frame of a card that floats (`design::card::frame`: its corner, its tone and what the tone casts, and the one ring
/// that is its edge), which also clips what scrolls inside it. No border and no shadow is said beside it (`look_rules` keeps them out).
pub(super) fn card_frame(theme: &Theme) -> gpui_kit::Div {
    anatomy::frame(theme, Tone::Floating).overflow_hidden()
}

/// The card over the foot, with what takes the pointer and the keyboard under it. It is a child of the foot's block, and so of the
/// panel the foot is in: the window draws what is deferred after the rest, over all of it.
pub(super) fn layer(ws: &Workspace, facts: &Facts, window: &Window, cx: &mut Context<Workspace>) -> gpui_kit::AnyElement {
    let theme = ws.theme;
    let usage = &ws.files.card.usage;
    let Some(focus) = usage.focus.clone() else {
        return div().into_any_element();
    };
    let view = crate::scale::viewport(window);
    let (wide, tall) = (f32::from(view.width), f32::from(view.height));
    let width = CARD_W.min(wide - 2.0 * EDGE).max(160.0);
    // No taller than what is over the foot; before the foot has said where it is (its first frame), half the window.
    let room = usage.top.get().map_or(tall * 0.5, crate::scale::design) - GAP - EDGE;
    let sections = sections(ws, facts, cx);
    let area = div()
        .id("card-usage-body")
        .w_full()
        .max_h(px(room.max(LEAST_H)))
        .overflow_y_scroll()
        .track_scroll(&usage.scroll)
        .flex()
        .flex_col()
        // The padding of a card. The first caption is a line of 26 and its words are 16 tall, so a gap over it puts the words one padding
        // and a little from the top, where the last row of 24 and its 14 of words put them from the bottom.
        .p(px(anatomy::PAD))
        .pt(px(anatomy::GAP))
        .children(sections);
    let (away_left, away_right, escape) = (cx.entity(), cx.entity(), cx.entity());
    let real = window.viewport_size();
    let scrim = deferred(
        anchored().position(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0))).child(
            div()
                .id("card-usage-scrim")
                // Tab and Shift-Tab are unbound in this context (`app::bind_keys`): nothing in the card is a stop, and the window root would take
                // the keyboard out of the card with them, to the stops behind the scrim, and the card goes when the keyboard does.
                .key_context("UsageCard")
                .w(real.width)
                .h(real.height)
                .occlude()
                .track_focus(&focus)
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        escape.update(cx, |this, cx| this.usage_close(true, window, cx));
                    }
                })
                // A press beside the card puts it away and gives the keyboard back to the pane. The scrim tracks a focus handle, and GPUI gives
                // the focus to such an element after the element's own listeners have run (for either button): without `prevent_default` the
                // keyboard that `usage_close` has put back in the pane would go into the handle of the card that is gone, and no shortcut
                // would work until the next click on a pane.
                .on_mouse_down(gpui_kit::MouseButton::Left, move |_, window, cx| {
                    window.prevent_default();
                    away_left.update(cx, |this, cx| this.usage_close(true, window, cx))
                })
                .on_mouse_down(gpui_kit::MouseButton::Right, move |_, window, cx| {
                    window.prevent_default();
                    away_right.update(cx, |this, cx| this.usage_close(true, window, cx))
                }),
        ),
    )
    .with_priority(2);
    let card = deferred(
        anchored().anchor(Anchor::BottomLeft).snap_to_window_with_margin(px(EDGE)).child(controls::mount(
            probe::named(
                card_frame(&theme)
                    .w(px(width))
                    // A press on the card is the card's: the scrim under it must not hear it and put the card away.
                    .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(gpui_kit::MouseButton::Right, |_, _, cx| cx.stop_propagation())
                    .child(widgets::scrolling(area, &usage.scroll).flex_none()),
                || "card-usage-card".to_string(),
            ),
            "usage-card",
        )),
    )
    .with_priority(2);
    // A point on the top edge of the foot, a little over it: what is anchored takes it for its corner.
    div().absolute().left_0().top(px(-GAP)).w(gpui_kit::px(0.0)).h(gpui_kit::px(0.0)).child(scrim).child(card).into_any_element()
}

/// What the card says, from the top: the limits, then what was used.
fn sections(ws: &Workspace, facts: &Facts, cx: &mut Context<Workspace>) -> Vec<gpui_kit::AnyElement> {
    let theme = ws.theme;
    let place = ws.machine.as_deref();
    // A group of `Plan limits` that was pressed is the whole card: the plan of that one agent, as the Thread's chip shows it, with a way back.
    if let Some(name) = ws.files.card.usage.detail
        && let Some(told) = facts.told.iter().find(|told| told.name == name)
    {
        return vec![detail(ws, told, cx)];
    }
    let mut sections: Vec<gpui_kit::AnyElement> = Vec::new();
    if !facts.told.is_empty() {
        sections.push(caption("Plan limits", None, theme).into_any_element());
        sections.extend(facts.told.iter().enumerate().map(|(ix, told)| limits_group(ix, told, cx, theme)));
        let faster = facts.told.iter().any(|told| [&told.said.five, &told.said.week, &told.said.month].into_iter().flatten().any(|part| part.pace == limits::Pace::Over));
        if faster {
            sections.push(
                div()
                    .flex_none()
                    .w_full()
                    .h(px(20.0))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child(div().flex_none().size(px(5.0)).rounded_full().bg(theme.warn))
                    .child("Used up faster than the time passes")
                    .into_any_element(),
            );
        }
    }
    if let Some(spend) = facts.spend {
        sections.extend(used_sections(ws, spend, place, cx));
    } else if let Some(why) = facts.trouble {
        sections.push(note("card-usage-trouble", why.to_string(), theme));
    }
    // The limits of this computer's agents are the only limits there are to read: a computer that is not this one says so.
    if place.is_some() {
        sections.push(note("card-usage-note", words::limits_here_only().to_string(), theme));
    }
    sections
}

/// What was used: the switch of the days, the figures, the money, the chart, the models and the folders.
fn used_sections(ws: &Workspace, spend: &sessions::Spend, place: Option<&str>, cx: &mut Context<Workspace>) -> Vec<gpui_kit::AnyElement> {
    let theme = ws.theme;
    let usage = &ws.files.card.usage;
    let month = ws.files.card.usage_month;
    let said = |kinds: &sessions::Kinds| ws.spent_said(kinds);
    let rows = model_rows_for_spend(spend);
    let mut out: Vec<gpui_kit::AnyElement> = vec![caption("Used", Some(period(month, cx, theme)), theme).into_any_element()];
    out.push(
        div()
            .flex_none()
            .w_full()
            .flex()
            .gap(px(28.0))
            .child(figure("card-usage-today", "Today".to_string(), sessions::tokens_said(spend.today().total()), words::tokens_tip(place), theme))
            .child(figure("card-usage-total", words::last_days(spend.days.len()), said(&spend.all()), words::tokens_tip(place), theme))
            .into_any_element(),
    );
    if let Some((worth, tip)) = words::cost_per_use(spend, &rows, sessions::wall_now()) {
        out.push(cost_row(worth, tip, theme));
    }
    out.push(div().flex_none().w_full().h(px(6.0)).into_any_element());
    out.push(chart(spend, &said, CHART_H, theme));
    if !rows.is_empty() {
        out.push(caption("Models", None, theme).into_any_element());
        let total: u64 = rows.iter().map(|row| row.tokens).sum();
        let shown = if usage.models_all { rows.len() } else { MODELS_SHOWN.min(rows.len()) };
        out.extend(rows.iter().take(shown).enumerate().map(|(ix, row)| {
            let cost = Some(row.cents.map(pricing::cost_said).unwrap_or_default());
            line(format!("card-usage-model-{ix}"), row.name.clone(), Some((row.name.clone(), row.said_of())), row.tokens as f32 / total.max(1) as f32, row.tokens, cost, theme)
        }));
        if rows.len() > MODELS_SHOWN {
            out.push(more_row("card-usage-models-more", usage.models_all, rows.len() - MODELS_SHOWN, |ws| &mut ws.files.card.usage.models_all, cx, theme));
        }
    }
    if !spend.projects.is_empty() {
        out.push(caption("Folders", None, theme).into_any_element());
        let total: u64 = spend.projects.iter().map(|(_, kinds)| kinds.total()).sum();
        let shown = if usage.folders_all { spend.projects.len() } else { MODELS_SHOWN.min(spend.projects.len()) };
        out.extend(spend.projects.iter().take(shown).enumerate().map(|(ix, (root, kinds))| {
            line(format!("card-usage-folder-{ix}"), projects::name_of(root), None, kinds.total() as f32 / total.max(1) as f32, kinds.total(), None, theme)
        }));
        if spend.projects.len() > MODELS_SHOWN {
            out.push(more_row("card-usage-folders-more", usage.folders_all, spend.projects.len() - MODELS_SHOWN, |ws| &mut ws.files.card.usage.folders_all, cx, theme));
        }
    }
    out
}

/// The words of a section's name: the card's second size, medium, in the dim ink (`design::card::sub`). They are read, and are no longer
/// the faintest ink at the smallest size; the weight is what sets a name apart from the rows under it.
pub(super) fn caption_words(theme: &Theme, word: &'static str) -> gpui_kit::Div {
    anatomy::sub(theme.text_dim).font_weight(gpui_kit::FontWeight::MEDIUM).child(word)
}

/// The name of a section, and at its right what is `aside` (the switch of the days is 24 points tall, and the heading that holds it is as
/// tall as it needs). The line is taller than its words, which is why the card's padding is less over the first one.
fn caption(word: &'static str, aside: Option<gpui_kit::AnyElement>, theme: Theme) -> gpui_kit::Div {
    let key = probe::slug(word, || "section".to_string());
    let words = {
        let key = key.clone();
        probe::named(caption_words(&theme, word), move || format!("card-usage-caption-{key}-words"))
    };
    probe::named(
        div().flex_none().w_full().h(px(if aside.is_some() { 32.0 } else { 26.0 })).flex().items_center().justify_between().child(words).children(aside),
        move || format!("card-usage-caption-{key}"),
    )
}

/// A sentence in the faintest ink that is not a heading: why something is not told, or what is told only of another computer.
fn note(name: &'static str, text: String, theme: Theme) -> gpui_kit::AnyElement {
    probe::named(
        div().flex_none().w_full().py(px(design::XS)).text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(text)),
        move || name.to_string(),
    )
    .into_any_element()
}

/// The two choices of the days: the one that is chosen is raised in its track. Pressing the other saves the choice (`usage_month` is kept
/// in the layout) and the card is told of the new days at once.
fn period(month: bool, cx: &mut Context<Workspace>, theme: Theme) -> gpui_kit::AnyElement {
    let choice = |name: &'static str, label: &'static str, active: bool, to_month: bool| {
        probe::named(
            controls::segment(name, label, active, theme)
                .px(px(design::SM))
                .text_size(px(11.5))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if this.files.card.usage_month != to_month {
                        this.files.card.usage_month = to_month;
                        this.touch(cx);
                        cx.notify();
                    }
                })),
            move || name.to_string(),
        )
    };
    controls::segmented(theme)
        .child(choice("card-usage-7d", "7 days", !month, false))
        .child(choice("card-usage-30d", "30 days", month, true))
        .into_any_element()
}

/// One number with its word over it, big enough to read at a glance. `tip` says what it counts.
fn figure(id: &'static str, word: String, number: String, tip: (String, String), theme: Theme) -> gpui_kit::AnyElement {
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
fn cost_row(said: String, tip: String, theme: Theme) -> gpui_kit::AnyElement {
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
            .tooltip(widgets::tip_with(words::PAID_PER_USE_TITLE.to_string(), tip, theme))
            .child(SharedString::from(said)),
        || "card-usage-cost".to_string(),
    )
    .into_any_element()
}

/// The limits of one agent: its mark and name (and how old what it told is, when it is old), and for each window a thin scale, what is used,
/// and when it resets (`resets in 1h 12m`, `resets Thu 09:00`). A dot after the percent is the pace mark: used up faster than time passes.
/// A press on the group opens the plan of that agent alone (`detail`).
fn limits_group(ix: usize, told: &Told, cx: &mut Context<Workspace>, theme: Theme) -> gpui_kit::AnyElement {
    let name = told.name;
    let agent = probe::slug(told.name, || "agent".to_string());
    let window = |which: words::Window| {
        which.of(&told.said).map(|part| {
            let agent = agent.clone();
            probe::named(
                div()
                    .flex_none()
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(11.5))
                    .child(div().flex_none().w(px(46.0)).text_color(theme.text_faint).child(which.label()))
                    .child(usage_foot::scale(part.fill, part.percent, 5.0, Tone::Floating, theme).flex_1().min_w_0())
                    .child(div().flex_none().w(px(32.0)).flex().justify_end().text_color(usage_foot::tint(part.percent, &theme)).child(SharedString::from(format!("{}%", part.percent))))
                    .child(div().flex_none().w(px(8.0)).children((part.pace == limits::Pace::Over).then(|| div().size(px(5.0)).rounded_full().bg(theme.warn))))
                    .child(div().flex_none().w(px(98.0)).whitespace_nowrap().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(words::resets(which, part)))),
                move || format!("card-limits-{agent}-{}", which.key()),
            )
        })
    };
    let head = div()
        .flex_none()
        .w_full()
        .h(px(26.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(agent_mark(told.name, 16.0, theme))
        .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text).child(told.name))
        .children(told.said.old.clone().map(|old| div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(old))))
        // The small sign that says the group opens: it is a door to the plan of the agent.
        .child(crate::workspace::glyph(assets::CHEVRON_RIGHT, controls::ICON_SMALL, theme.text_faint));
    // The fill of the pointer goes a little past the words, into the card's padding, so that the words stay where they were.
    let group = div()
        .id(("card-limits", ix))
        .flex_none()
        .w_full()
        .flex()
        .flex_col()
        .mx(px(-design::XS))
        .px(px(design::XS))
        .rounded(px(design::R_SMALL))
        .cursor_pointer()
        .hover(move |style| style.bg(controls::hover_fill(&theme)))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            let usage = &mut this.files.card.usage;
            usage.detail = Some(name);
            usage.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)));
            cx.notify();
        }))
        .child(head)
        .children(window(words::Window::Five))
        .children(window(words::Window::Week))
        .children(window(words::Window::Month));
    probe::named(group, move || format!("card-limits-{agent}")).into_any_element()
}

/// The plan of one agent alone, as the card of `controls::limits_card` draws it (the Thread's chip opens the same card): its mark, its name and how long ago it told, a block
/// for each window with its bar, and at the head's right end the sign that goes back to the sections. Nothing is asked of the agent to draw it: the numbers are the ones the
/// card already holds, and the age is the one the files they were read from have.
fn detail(ws: &Workspace, told: &Told, cx: &mut Context<Workspace>) -> gpui_kit::AnyElement {
    let theme = ws.theme;
    let seen = limits::shown().of(told.name).map_or(0, |limits| limits.seen_at);
    let back = probe::named(
        controls::icon_button("card-limits-back", assets::ARROW_LEFT, theme).on(Tone::Floating).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            let usage = &mut this.files.card.usage;
            usage.detail = None;
            usage.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)));
            cx.notify();
        })),
        || "card-limits-back".to_string(),
    );
    // What the agent told is read again at each frame, as the Thread's card reads it, so that the numbers that Codex says when it is asked again are here as they come.
    let said = limits::said_for(told.name).unwrap_or_else(|| told.said.clone());
    let ask = limits::can_ask(told.name).then(limits::ask_state);
    let mut tail: Vec<gpui_kit::AnyElement> = ask.iter().map(|ask| limits_card::sign("card-limits-detail", told.name, *ask == limits::Ask::Asking, Tone::Floating, theme)).collect();
    tail.push(back.into_any_element());
    let facts = limits_card::Facts { name: told.name, said: &said, updated: limits_card::updated_words(seen, limits::now()), ask };
    probe::named(
        limits_card::body(facts, agent_mark(told.name, card_kit::TILE, theme).into_any_element(), tail, "card-limits-detail", Tone::Floating, &theme),
        || "card-limits-detail".to_string(),
    )
    .into_any_element()
}

/// The chart of the days, oldest first: thin columns that stand on a line, with the tallest day's size at the top of a scale at the left.
/// Today is in the ink of text and the other days one step fainter (`day_ink`); no accent. A week has the letter of its day under each
/// column; a month is the columns alone. Pointing at a column says its day and what it used.
fn chart(spend: &sessions::Spend, spent_said: &dyn Fn(&sessions::Kinds) -> String, height: f32, theme: Theme) -> gpui_kit::AnyElement {
    const LETTERS: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];
    let on = Tone::Floating;
    let most = spend.days.iter().map(sessions::Kinds::total).max().unwrap_or(0);
    let lettered = spend.days.len() <= 7;
    let plot = height - if lettered { 13.0 } else { 0.0 };
    let columns = spend.days.iter().enumerate().rev().map(|(ago, kinds)| {
        let total = kinds.total();
        let when = match ago {
            0 => "Today".to_string(),
            1 => "Yesterday".to_string(),
            n => crate::elapsed::ago(n as u64 * 86_400),
        };
        let said = if total == 0 { "nothing".to_string() } else { spent_said(kinds) };
        let tall = if total == 0 { 1.0 } else { (total as f32 / most.max(1) as f32 * (plot - 2.0)).max(2.0) };
        let bar = div().h(px(tall)).w_full().max_w(px(if lettered { 14.0 } else { 5.0 })).bg(day_ink(ago, total == 0, on, &theme));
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
            div().flex_1().flex().justify_center().pt(px(2.0)).text_size(px(9.5)).text_color(theme.text_faint).child(LETTERS[spend.weekday(ago)])
        }))
    });
    // The scale: the tallest day, at the top, over a faint line across; the floor is the line the columns stand on.
    let gutter = div().flex_none().w(px(30.0)).h(px(plot)).text_size(px(9.5)).line_height(px(10.0)).text_color(theme.text_faint).child(SharedString::from(sessions::tokens_said(most)));
    let plot_area = div()
        .flex_1()
        .min_w_0()
        .relative()
        .child(div().absolute().top_0().left_0().right_0().h(px(1.0)).bg(design::line(&theme, on)))
        .child(div().h(px(plot)).w_full().flex().items_end().gap(px(if lettered { 4.0 } else { 2.0 })).children(columns))
        .child(div().w_full().h(px(1.0)).bg(design::line(&theme, on)))
        .children(letters);
    probe::named(div().flex_none().w_full().flex().gap(px(4.0)).child(gutter).child(plot_area), || "card-usage-chart".to_string()).into_any_element()
}

/// A row of a list of models or folders: its name, a thin share of the whole, what it used and, for a model that has a price, what that
/// comes to. The columns are right-aligned so that the numbers stand one over the other.
fn line(id: String, name: String, tip: Option<(String, String)>, share: f32, tokens: u64, cost: Option<String>, theme: Theme) -> gpui_kit::AnyElement {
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
        .child(usage_foot::scale(share, 0, 3.0, Tone::Floating, theme).w(px(36.0)).flex_none())
        .child(cell("tokens", MODEL_TOKENS, sessions::tokens_said(tokens)))
        .children(cost.map(|cost| cell("cost", MODEL_COST, cost)));
    let row = match tip {
        Some((title, hint)) => row.tooltip(widgets::tip_with(title, hint, theme)).into_any_element(),
        None => row.into_any_element(),
    };
    probe::named(div().flex_none().w_full().child(row), move || id.clone()).into_any_element()
}

/// The words `and N more`, which open a list to every row and `Show fewer` shuts it again. `flag` is the list's own state in `Usage`.
fn more_row(
    name: &'static str,
    all: bool,
    more: usize,
    flag: fn(&mut Workspace) -> &mut bool,
    cx: &mut Context<Workspace>,
    theme: Theme,
) -> gpui_kit::AnyElement {
    let word = if all { "Show fewer".to_string() } else { format!("and {more} more") };
    probe::named(
        div()
            .id(name)
            .flex_none()
            .w_full()
            .h(px(ROW))
            .flex()
            .items_center()
            .rounded(px(design::R_SMALL))
            .cursor_pointer()
            .text_size(px(11.5))
            .text_color(theme.text_faint)
            .hover_tone(&theme, Tone::Floating)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let on = flag(this);
                *on = !*on;
                cx.notify();
            }))
            .child(SharedString::from(word)),
        move || name.to_string(),
    )
    .into_any_element()
}
