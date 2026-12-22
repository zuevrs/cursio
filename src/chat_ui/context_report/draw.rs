//! The report laid out: the way back, the ring with its figures, the notes, the parts as sections that open, and the turns of this Thread.
//!
//! What is said is `model.rs`'s; here it is drawn. Only what is open is built (a part's lines, a turn's pieces), and the turns are drawn a dozen at a time, so a long Thread is a short sheet and
//! nothing is walked at the pointer's move: the model is made once for a frame and a move only changes which part is lit. The ring and the list light each other (`ChatView::report_point`), a part
//! is a stop of the Tab key (Enter and Space open it), and the ring is a stop too: the arrows step round it. Colours are the palette of the parts (`tray::palette`) and the theme's.

use super::donut::{self, Inks};
use super::model::{self, Banner, Part, Report, TurnLine, Turns};
use super::ContextReport;
use super::*;
use crate::chat_ui::calm::{RingTone, ring_tone};
use crate::chat_ui::cursor::tray::{Hue, Look, Parts, hues, ring_ink};
use crate::controls::key_stop;
use gpui_kit::component::Disableable as _;
use gpui_kit::{Hsla, Stateful, canvas, svg};

/// How wide the sheet is at most, how big the ring is and how thick, and the room of a row.
const PANEL: f32 = 760.0;
const DONUT: f32 = 176.0;
const THICK: f32 = 22.0;
const ROW: f32 = 36.0;
const SWATCH: f32 = 12.0;
/// How much of its hue a row that is not pointed at keeps while another is, and how much of its hue the one that is pointed at is washed with.
const WASH: f32 = 0.1;

/// Everything that one frame of the sheet is drawn from.
pub(super) struct Frame<'a> {
    pub said: &'a Report,
    pub turns: Option<&'a Turns>,
    pub who: &'a str,
    pub door: Parts,
    pub look: Look,
    pub point: Option<u64>,
    pub theme: Theme,
    pub state: &'a ContextReport,
    pub view: WeakEntity<ChatView>,
    pub cx: &'a App,
}

/// A click that opens a part or a turn that is shut, and shuts one that is open.
fn toggler(view: &WeakEntity<ChatView>, id: &str) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let (view, id) = (view.clone(), id.to_string());
    move |_, _, cx| {
        view.update(cx, |this, cx| this.report_toggle(id.clone(), cx)).ok();
    }
}

/// The pointer on a part or off it.
fn pointer(view: &WeakEntity<ChatView>, id: &str) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    let (view, id) = (view.clone(), id.to_string());
    move |hovered, _, cx| {
        view.update(cx, |this, cx| if *hovered { this.report_point(Some(id.clone()), cx) } else { this.report_leave(&id, cx) }).ok();
    }
}

fn glyph_of(path: &'static str, theme: Theme) -> impl IntoElement {
    svg().path(path).size(px(crate::controls::ICON_SMALL)).flex_none().text_color(theme.text_faint)
}

/// A quiet word that does something, in the colour of the product's links: the way that the tray's links are.
fn link(probe: &'static str, words: String, theme: Theme, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Div {
    let button = widgets::button(probe, words, widgets::Kind::Quiet, theme).h(px(26.0)).px(px(8.0)).text_size(px(13.0)).text_color(legible_on(crate::widgets::action_ink(theme), pane(theme), theme)).on_click(press);
    named(div().flex_none().child(button), move || probe.to_string())
}

/// A line of the figures: a swatch (or nothing), the name at the left, the value at the right.
fn fact(probe: &'static str, swatch: Option<Hsla>, name: String, value: String, theme: Theme) -> Div {
    let mark = div().flex_none().size(px(SWATCH)).rounded(px(3.0)).when_some(swatch, |this, ink| this.bg(ink)).when(swatch.is_none(), |this| this.opacity(0.0));
    let row = div()
        .w_full()
        .min_h(px(24.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(mark)
        .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).text_color(dim(theme)).child(SharedString::from(name)))
        .child(div().flex_none().font_features(crate::chat_ui::motion::tabular()).text_size(px(13.0)).text_color(theme.text).child(SharedString::from(value)));
    named(row, move || probe.to_string())
}

/// The hues of the parts, in their order.
fn colours_of(parts: &[Part], theme: &Theme) -> Vec<Hsla> {
    let ids: Vec<&str> = parts.iter().map(|part| part.id.as_str()).collect();
    hues(&ids).into_iter().map(|hue: Hue| hue.on(theme)).collect()
}

/// The sheet: the card that holds the header and the scrolling body.
pub(super) fn sheet(f: &Frame<'_>, window: &mut Window) -> AnyElement {
    let theme = f.theme;
    let state = f.state;
    let ids: Vec<String> = f.said.parts.iter().map(|part| part.id.clone()).collect();
    let colours = colours_of(&f.said.parts, &theme);
    // The part that is lit: the pointer's, else the keyboard's (the row of a part that has it, or the ring), else none.
    let donut_stop = state.stop("chat-report-donut", f.cx);
    let focused_part = f.said.parts.iter().find(|part| state.stop(&format!("chat-report-part-{}", part.id), f.cx).is_focused(window)).map(|part| part.id.clone());
    let lit = state.pointed.clone().or(focused_part).or_else(|| donut_stop.is_focused(window).then(|| ids.first().cloned()).flatten());

    let mut body: Vec<AnyElement> = Vec::new();
    // A ring is the parts that the agent named; where it named none the figures are a line and a bar, as the tray has them.
    body.push(if f.said.parts_known { summary(f, &colours, lit.as_deref(), &ids, &donut_stop) } else { totals_summary(f) }.into_any_element());
    for banner in &f.said.banners {
        body.push(banner_row(*banner, f).into_any_element());
    }
    if let Some(callout) = &f.said.callout {
        body.push(callout_row(callout, f).into_any_element());
    }
    if f.said.parts_known {
        body.push(toolbar(f, &ids).into_any_element());
    }
    // A part that was pressed in the tray is brought into view once, after the sheet has laid it out: the scroll holds the wish until the row exists.
    let reveal = state.reveal.borrow_mut().take();
    for (part, colour) in f.said.parts.iter().zip(&colours) {
        if reveal.as_deref() == Some(part.id.as_str()) {
            state.scroll.scroll_to_top_of_item(body.len());
        }
        body.push(part_rows(f, part, *colour, lit.as_deref()).into_any_element());
    }
    if f.said.parts_known {
        body.extend(room_rows(f));
        if !f.said.unnamed.is_empty() {
            body.push(unnamed_row(f).into_any_element());
        }
    }
    if let Some(turns) = f.turns.filter(|turns| turns.total > 0 || !turns.lines.is_empty()) {
        body.push(thread_section(f, turns).into_any_element());
    }
    body.push(div().w_full().pt(px(S2)).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(tr!("Previews show text that is already in this Thread. Nothing here is sent anywhere."))).into_any_element());

    let scroll = named(
        div().id("chat-report-body").flex_1().min_h_0().overflow_y_scroll().track_scroll(&state.scroll).px(px(S4)).pb(px(S4)).flex().flex_col().gap(px(S3)).children(body),
        || "chat-report-body".to_string(),
    );
    let view = f.view.clone();
    let card = div()
        .w_full()
        .max_w(px(PANEL))
        .h_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .elevated(&theme, design::SHEET)
        .p_0()
        .track_focus(&state.focus)
        .on_key_down({
            let view = view.clone();
            move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && view.update(cx, |this, cx| this.close_context_report(window, cx)).unwrap_or(false) {
                    cx.stop_propagation();
                }
            }
        })
        // A press inside the card is not a press on the scrim.
        .on_mouse_down(gpui_kit::MouseButton::Left, |_: &gpui_kit::MouseDownEvent, _, cx| cx.stop_propagation())
        .child(header(f))
        .child(scroll);
    crate::controls::arrive(card, "chat-report-arrive")
}

/// The header: the way back, what this is and where its figures are from, and the actions.
fn header(f: &Frame<'_>) -> Div {
    let theme = f.theme;
    let close_view = f.view.clone();
    let back = named(
        crate::controls::icon_button("chat-report-back", assets::ARROW_LEFT, theme).on(Tone::Floating).tip(tr!("Back to the Thread"), Some(tr!("Esc"))).on_click({
            let view = close_view.clone();
            move |_: &ClickEvent, window, cx| {
                view.update(cx, |this, cx| this.close_context_report(window, cx)).ok();
            }
        }),
        || "chat-report-back".to_string(),
    );
    let close = named(
        crate::controls::icon_button("chat-report-close", assets::CLOSE, theme).on(Tone::Floating).tip(tr!("Close"), Some(tr!("Esc"))).on_click({
            let view = close_view;
            move |_: &ClickEvent, window, cx| {
                view.update(cx, |this, cx| this.close_context_report(window, cx)).ok();
            }
        }),
        || "chat-report-close".to_string(),
    );
    // Where the figures are from, and when they were measured: a snapshot is not a reading of now, and the header says how old it is.
    let source = match model::moment_words(f.said.at, std::time::SystemTime::now()) {
        Some(moment) => format!("{} \u{b7} {}", f.said.caption, moment),
        None => f.said.caption.clone(),
    };
    let title = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(named(div().text_size(px(15.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(tr!("Context report"))), || "chat-report-title".to_string()))
        .child(named(div().truncate().text_size(px(12.0)).text_color(dim(theme)).child(SharedString::from(source)), || "chat-report-source".to_string()));
    let mut row = div().flex_none().w_full().flex().items_center().gap(px(S2)).px(px(S3)).pt(px(S3)).pb(px(S2)).child(back).child(title);
    // Refresh asks the agent again, as the tray's links do, and only where the agent can be asked and nothing stands in the way. A note that carries the same link (`Banner::asks`) is the one place to ask,
    // and a report of totals has its note: the button is for a report that has parts.
    if let (Parts::Row { wait }, true) = (f.door, f.said.refreshes()) {
        let asking = f.look == Look::Asking;
        let view = f.view.clone();
        let button = widgets::button("chat-report-refresh", if asking { tr!("Asking\u{2026}") } else { tr!("Refresh") }, widgets::Kind::Quiet, theme)
            .h(px(26.0))
            .px(px(8.0))
            .text_size(px(13.0))
            .text_color(legible_on(crate::widgets::action_ink(theme), pane(theme), theme))
            .disabled(asking || wait.is_some())
            .when(!asking && wait.is_none(), |this| this.tooltip("/context"))
            .on_click(move |_, _, cx| {
                view.update(cx, |this, cx| {
                    this.press_context_parts(cx);
                })
                .ok();
            });
        row = row.child(named(div().flex_none().child(button), || "chat-report-refresh".to_string()));
    }
    row.child(close)
}

/// What a report of totals says in its summary: the count against the window as the one line that the tray has over its bar, the share at its right, and that bar. There is no ring and no row of what is
/// free: a ring of one piece that is nearly all window would say what the line says, and a rest that is the window less the count is said by the bar. Where the agent compacts by itself the bar has the
/// hairline of the tray's and a row says where.
fn totals_summary(f: &Frame<'_>) -> Div {
    let theme = f.theme;
    let report = f.said;
    let shape = &report.shape;
    let tone = shape.percent().map_or(RingTone::Calm, ring_tone);
    let (used, full) = model::summary_words(report);
    let figures = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_baseline()
        .justify_between()
        .gap_x(px(S3))
        .child(named(
            div().font_features(crate::chat_ui::motion::tabular()).text_size(px(20.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(used)),
            || "chat-report-used".to_string(),
        ))
        .when_some(full, |this, full| {
            this.child(named(div().font_features(crate::chat_ui::motion::tabular()).text_size(px(13.0)).text_color(dim(theme)).child(SharedString::from(full)), || "chat-report-full".to_string()))
        });
    let mut block = div().w_full().flex().flex_col().gap(px(S2)).child(figures);
    if let Some(window) = shape.window {
        let share = |tokens: u64| (tokens as f64 / window as f64).clamp(0.0, 1.0) as f32;
        let tick = f.point.filter(|at| *at > 0 && *at < window).map(share);
        block = block.child(named(crate::chat_ui::cursor::tray::bar(share(shape.total), tick, ring_ink(tone, theme), theme), || "chat-report-bar".to_string()));
    }
    if let Some(at) = f.point {
        block = block.child(fact("chat-report-compacts-at", None, tr!("Auto-compacts at").to_string(), crate::chat::compact(at), theme));
    }
    block.child(named(div().pt(px(S1)).text_size(px(12.0)).text_color(dim(theme)).child(SharedString::from(report.scope.clone())), || "chat-report-scope".to_string()))
}

/// The ring and the figures beside it, for a report that has the parts that the agent named.
fn summary(f: &Frame<'_>, colours: &[Hsla], lit: Option<&str>, ids: &[String], stop: &gpui_kit::FocusHandle) -> Div {
    let theme = f.theme;
    let report = f.said;
    let shape = &report.shape;
    let (spans, rest) = donut::pieces_of(shape);
    let slices: Vec<(String, Hsla)> = report.parts.iter().zip(colours).map(|(part, colour)| (part.id.clone(), *colour)).collect();
    let inks = Inks { slices, free: theme.pill_hover, reserve: theme.text_faint.opacity(0.35), pointed: lit.map(str::to_string) };
    let bounds = f.state.donut.clone();
    let paint_spans = spans.clone();
    let chart = canvas(
        {
            let bounds = bounds.clone();
            move |at, _, _| bounds.set(at)
        },
        move |at, (), window, _| donut::paint(at, THICK, &paint_spans, rest, &inks, window),
    )
    .absolute()
    .size_full();
    // What stands in the hole of the ring: the part that is lit, with its count and share; else the whole.
    let middle = match lit.and_then(|id| report.parts.iter().find(|part| part.id == id)) {
        Some(part) => div()
            .flex()
            .flex_col()
            .items_center()
            .px(px(S3))
            .child(div().text_size(px(12.5)).text_color(dim(theme)).text_center().child(SharedString::from(part.name.clone())))
            .child(div().font_features(crate::chat_ui::motion::tabular()).text_size(px(18.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(part.value.clone())))
            .child(div().font_features(crate::chat_ui::motion::tabular()).text_size(px(12.0)).text_color(dim(theme)).child(SharedString::from(part.share.clone()))),
        None => {
            let big = if report.estimated { format!("~{}", crate::chat::compact(shape.total)) } else { crate::chat::compact(shape.total) };
            let hole = div().flex().flex_col().items_center().child(div().font_features(crate::chat_ui::motion::tabular()).text_size(px(20.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(big)));
            match shape.window {
                Some(window) => hole.child(div().text_size(px(12.0)).text_color(dim(theme)).child(SharedString::from(tr_f!("of {window}", window = crate::chat::compact(window))))),
                None => hole,
            }
        }
    };
    let (spans_for_move, view, cell) = (spans, f.view.clone(), bounds);
    let ids_for_keys: Vec<String> = ids.to_vec();
    let view_for_keys = f.view.clone();
    let ring = key_stop(
        div()
            .id("chat-report-donut")
            .relative()
            .flex_none()
            .size(px(DONUT))
            .child(chart)
            .child(div().absolute().top_0().left_0().size_full().flex().items_center().justify_center().child(middle))
            .on_mouse_move({
                let view = view.clone();
                move |event: &gpui_kit::MouseMoveEvent, _, cx| {
                    let b = cell.get();
                    let centre = (f32::from(b.origin.x) + f32::from(b.size.width) / 2.0, f32::from(b.origin.y) + f32::from(b.size.height) / 2.0);
                    let outer = f32::from(b.size.width).min(f32::from(b.size.height)) / 2.0;
                    let at = (f32::from(event.position.x), f32::from(event.position.y));
                    let part = donut::part_at(at, centre, outer - THICK, outer, &spans_for_move);
                    view.update(cx, |this, cx| this.report_point(part, cx)).ok();
                }
            })
            .on_hover({
                let view = view.clone();
                move |hovered: &bool, _, cx| {
                    if !*hovered {
                        view.update(cx, |this, cx| this.report_point(None, cx)).ok();
                    }
                }
            })
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                let step: isize = match event.keystroke.key.as_str() {
                    "right" | "down" => 1,
                    "left" | "up" => -1,
                    _ => return,
                };
                view_for_keys.update(cx, |this, cx| this.report_step(&ids_for_keys, step, cx)).ok();
                cx.stop_propagation();
            })
            .on_click({
                let view = f.view.clone();
                let lit = lit.map(str::to_string);
                move |_: &ClickEvent, _, cx| {
                    if let Some(id) = lit.clone() {
                        view.update(cx, |this, cx| this.report_open_part(id, cx)).ok();
                    }
                }
            }),
        stop,
        "chat-report-donut",
        &theme,
    );
    let ring = named(ring, || "chat-report-donut".to_string());

    let (used, full) = model::summary_words(report);
    let mut facts = div().flex_1().min_w_0().flex().flex_col().gap(px(S1)).child(named(
        div().font_features(crate::chat_ui::motion::tabular()).text_size(px(20.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(used)),
        || "chat-report-used".to_string(),
    ));
    if let Some(full) = full {
        facts = facts.child(named(div().text_size(px(13.0)).text_color(dim(theme)).child(SharedString::from(full)), || "chat-report-full".to_string()));
    }
    facts = facts.child(div().h(px(S2)));
    if let Some(free) = report.free_words() {
        facts = facts.child(fact("chat-report-free", Some(theme.pill_hover), tr!("Free space").to_string(), free, theme));
    }
    if let Some(buffer) = shape.buffer {
        facts = facts.child(fact("chat-report-reserve", Some(theme.text_faint.opacity(0.35)), tr!("Kept for compacting").to_string(), crate::chat::compact(buffer), theme));
    }
    if let Some(at) = f.point {
        facts = facts.child(fact("chat-report-compacts-at", None, tr!("Auto-compacts at").to_string(), crate::chat::compact(at), theme));
    }
    facts = facts.child(named(div().pt(px(S1)).text_size(px(12.0)).text_color(dim(theme)).child(SharedString::from(report.scope.clone())), || "chat-report-scope".to_string()));
    div().w_full().flex().flex_wrap().items_center().gap(px(S5)).child(ring).child(facts)
}

/// A note that says why something is missing or not to be trusted as it stands.
fn banner_row(banner: Banner, f: &Frame<'_>) -> Div {
    let theme = f.theme;
    let ink = if banner.warns() { legible_on(theme.warn, pane(theme), theme) } else { dim(theme) };
    let ground = if banner.warns() { theme.warn.opacity(0.1) } else { theme.pill_hover };
    let row = div().w_full().flex().items_start().gap(px(S2)).px(px(S3)).py(px(S2)).rounded(px(8.0)).bg(ground).text_size(px(12.5)).text_color(ink).child(div().flex_1().min_w_0().child(SharedString::from(banner.words(f.who))));
    let name = match banner {
        Banner::Totals => "totals",
        Banner::NotAsked => "not-asked",
        Banner::Older => "older",
        Banner::Asking => "asking",
        Banner::Failed => "failed",
        Banner::Conflict => "conflict",
        Banner::Partial => "partial",
        Banner::Over => "over",
        Banner::NoWindow => "no-window",
    };
    let mut row = row;
    // The notes that can be answered by asking again carry the link that asks, where the agent can be asked.
    if let (true, Parts::Row { wait }) = (banner.asks(), f.door) {
        let view = f.view.clone();
        let words = match banner {
            Banner::NotAsked => tr!("Get breakdown"),
            Banner::Older => tr!("Update"),
            _ => tr!("Try again"),
        };
        let ask = widgets::button("chat-report-ask", words, widgets::Kind::Quiet, theme)
            .h(px(24.0))
            .px(px(8.0))
            .text_size(px(12.5))
            .text_color(legible_on(crate::widgets::action_ink(theme), pane(theme), theme))
            .disabled(wait.is_some())
            .when(wait.is_none(), |this| this.tooltip("/context"))
            .on_click(move |_, _, cx| {
                view.update(cx, |this, cx| {
                    this.press_context_parts(cx);
                })
                .ok();
            });
        row = row.child(named(div().flex_none().child(ask), || "chat-report-ask".to_string()));
    }
    named(row, move || format!("chat-report-banner-{name}"))
}

/// The line that points at the largest part once the window is nearly full.
fn callout_row(callout: &model::Callout, f: &Frame<'_>) -> Div {
    let theme = f.theme;
    let view = f.view.clone();
    let id = callout.id.clone();
    let words = tr_f!("{part} is the largest part of the context: {tokens} ({share} of the window).", part = callout.name, tokens = callout.value, share = callout.share);
    let row = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S2))
        .rounded(px(8.0))
        .bg(theme.pill_hover)
        .text_size(px(13.0))
        .text_color(theme.text)
        .child(div().flex_1().min_w_0().child(SharedString::from(words)))
        .child(link("chat-report-callout-show", tr!("Show").to_string(), theme, move |_, _, cx| {
            view.update(cx, |this, cx| this.report_open_part(id.clone(), cx)).ok();
        }));
    named(row, || "chat-report-callout".to_string())
}

/// The line over the parts: what they are, and the one button that opens them all or shuts them.
fn toolbar(f: &Frame<'_>, ids: &[String]) -> Div {
    let theme = f.theme;
    let all_open = !ids.is_empty() && ids.iter().all(|id| f.state.open.contains(id));
    let view = f.view.clone();
    let wanted = ids.to_vec();
    let toggle = link("chat-report-toggle-all", if all_open { tr!("Collapse all") } else { tr!("Expand all") }.to_string(), theme, move |_, _, cx| {
        view.update(cx, |this, cx| this.report_set_all(wanted.clone(), !all_open, cx)).ok();
    });
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(tr!("What the context is made of"))))
        .child(toggle)
}

/// A part as a section: the row that opens it, and what it holds while it is open.
fn part_rows(f: &Frame<'_>, part: &Part, colour: Hsla, lit: Option<&str>) -> Div {
    let theme = f.theme;
    let open = f.state.open.contains(&part.id);
    let (is_lit, quiet) = (lit == Some(part.id.as_str()), lit.is_some_and(|id| id != part.id));
    let name = format!("chat-report-part-{}", part.id);
    let handle = f.state.stop(&name, f.cx);
    let swatch = div().flex_none().size(px(SWATCH)).rounded(px(3.0)).bg(if quiet { colour.opacity(donut::FADED) } else { colour });
    let head: Stateful<Div> = div()
        .id(SharedString::from(name.clone()))
        .w_full()
        .h(px(ROW))
        .px(px(S2))
        .flex()
        .items_center()
        .gap(px(S2))
        .shaped(Form::Chip)
        .cursor_pointer()
        .when(is_lit, |this| this.bg(colour.opacity(WASH)))
        .child(glyph_of(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, theme))
        .child(swatch)
        .child(div().flex_1().min_w_0().truncate().text_size(px(13.5)).text_color(theme.text).child(SharedString::from(part.name.clone())))
        .child(div().flex_none().font_features(crate::chat_ui::motion::tabular()).text_size(px(13.0)).text_color(theme.text).child(SharedString::from(part.value.clone())))
        .child(div().flex_none().w(px(56.0)).font_features(crate::chat_ui::motion::tabular()).text_size(px(12.5)).text_color(dim(theme)).text_right().child(SharedString::from(part.share.clone())))
        .on_hover(pointer(&f.view, &part.id))
        .on_click(toggler(&f.view, &part.id));
    let head = named(key_stop(head, &handle, name.clone(), &theme), move || name);
    let mut section = div().w_full().flex().flex_col().child(head);
    if open {
        let mut inside = div().w_full().flex().flex_col().gap(px(S1)).pl(px(S5 + S2)).pr(px(S2)).pb(px(S2)).child(div().text_size(px(12.5)).text_color(dim(theme)).child(SharedString::from(part.explain.clone())));
        inside = inside.child(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(part.counted.clone())));
        for line in &part.lines {
            inside = inside.child(line_row(line, theme));
        }
        if part.hidden > 0 {
            inside = inside.child(div().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(tr_n!(part.hidden, "{n} more listed by the agent, not shown here", "{n} more listed by the agent, not shown here"))));
        }
        if part.id == crate::chat::parts::Known::CONVERSATION {
            if let Some(turns) = f.turns {
                inside = inside.child(turns_block(f, turns, false));
            }
        }
        let id = part.id.clone();
        section = section.child(named(inside, move || format!("chat-report-part-{id}-body")));
    }
    section
}

/// One thing that a part lists: its name, where it is from, and its count.
fn line_row(line: &model::Line, theme: Theme) -> Div {
    let mut name = div().flex_1().min_w_0().flex().items_baseline().gap(px(S2)).child(div().flex_none().max_w_full().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(line.name.clone())));
    if let Some(detail) = &line.detail {
        name = name.child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(detail.clone())));
    }
    div().w_full().flex().items_baseline().gap(px(S2)).child(name).when_some(line.value.clone(), |this, value| {
        this.child(div().flex_none().font_features(crate::chat_ui::motion::tabular()).text_size(px(12.5)).text_color(dim(theme)).child(SharedString::from(value)))
    })
}

/// What is left of the window after the parts, as lines of the list: the free room and the reserve that the agent keeps.
fn room_rows(f: &Frame<'_>) -> Vec<AnyElement> {
    let theme = f.theme;
    let shape = &f.said.shape;
    let mut rows = Vec::new();
    if let Some(free) = f.said.free_words() {
        rows.push(fact("chat-report-room-free", Some(theme.pill_hover), tr!("Free space").to_string(), free, theme).px(px(S2)).into_any_element());
    }
    if let Some(buffer) = shape.buffer {
        rows.push(fact("chat-report-room-reserve", Some(theme.text_faint.opacity(0.35)), tr!("Kept for compacting").to_string(), crate::chat::compact(buffer), theme).px(px(S2)).into_any_element());
    }
    rows
}

/// The parts that the agent named and gave no count: not counted, which is not none.
fn unnamed_row(f: &Frame<'_>) -> Div {
    let theme = f.theme;
    let names: Vec<String> = f.said.unnamed.iter().map(|id| crate::chat_ui::cursor::tray::words_of(id, id)).collect();
    named(
        div().w_full().px(px(S2)).text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(tr_f!("Named by the agent and not counted: {names}", names = names.join(", ")))),
        || "chat-report-unnamed".to_string(),
    )
}

/// What this Thread's own messages weigh by Cursio's estimate, as a section of its own: for an agent that says only totals it is all there is to open, and for one that lists the parts the same turns
/// are inside its conversation (`turns_block`).
fn thread_section(f: &Frame<'_>, turns: &Turns) -> Div {
    // The turns are inside the conversation of an agent that says what the context is made of: this section is for the one that does not.
    if f.said.parts_known {
        return div();
    }
    let theme = f.theme;
    let open = f.state.open.contains(model::THREAD);
    let name = "chat-report-part-thread".to_string();
    let handle = f.state.stop(&name, f.cx);
    let head: Stateful<Div> = div()
        .id(SharedString::from(name.clone()))
        .w_full()
        .h(px(ROW))
        .px(px(S2))
        .flex()
        .items_center()
        .gap(px(S2))
        .shaped(Form::Chip)
        .cursor_pointer()
        .child(glyph_of(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, theme))
        .child(div().flex_1().min_w_0().truncate().text_size(px(13.5)).text_color(theme.text).child(SharedString::from(tr!("This Thread's messages, as shown here"))))
        .child(div().flex_none().font_features(crate::chat_ui::motion::tabular()).text_size(px(13.0)).text_color(dim(theme)).child(SharedString::from(format!("~{}", crate::chat::compact(turns.total)))))
        .on_click(toggler(&f.view, model::THREAD));
    let head = named(key_stop(head, &handle, name.clone(), &theme), move || name);
    let mut section = div().w_full().flex().flex_col().child(head);
    if open {
        section = section.child(div().w_full().pl(px(S5 + S2)).pr(px(S2)).pb(px(S2)).child(turns_block(f, turns, true)));
    }
    section
}

/// The turns of the Thread, the latest first, a dozen at a time: what each weighs by the estimate, and when it is open what it held and a short look at each.
fn turns_block(f: &Frame<'_>, turns: &Turns, standalone: bool) -> Div {
    let theme = f.theme;
    let mut block = div().w_full().flex().flex_col().gap(px(S1)).pt(px(S1));
    let note = if standalone { tr!("Estimated by Cursio from the messages this Thread shows; it is not the agent's count.") } else { tr!("Estimated by Cursio from the messages this Thread shows; the agent's own count is above.") };
    block = block.child(named(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(note)), || "chat-report-turns-note".to_string()));
    if let Some(words) = model::estimate_words(turns) {
        block = block.child(div().text_size(px(12.5)).text_color(dim(theme)).child(SharedString::from(words)));
    }
    let shown = f.state.turns_shown;
    for line in turns.lines.iter().take(shown) {
        block = block.child(turn_row(f, line));
    }
    let more = turns.lines.len().saturating_sub(shown);
    if more > 0 {
        let view = f.view.clone();
        block = block.child(link("chat-report-more-turns", tr_n!(more.min(model::MORE_TURNS), "Show {n} more turn", "Show {n} more turns"), theme, move |_, _, cx| {
            view.update(cx, |this, cx| this.report_more_turns(cx)).ok();
        }));
    }
    if let Some(value) = &turns.earlier_value {
        block = block.child(div().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(tr_n!(turns.earlier, "{n} turn earlier, about {tokens} tokens", "{n} turns earlier, about {tokens} tokens", tokens = value))));
    }
    named(block, || "chat-report-turns".to_string())
}

/// A turn: its number, what the person asked, and what it weighs; open, what it held.
fn turn_row(f: &Frame<'_>, line: &TurnLine) -> Div {
    let theme = f.theme;
    let id = format!("turn-{}", line.n);
    let open = f.state.open.contains(&id);
    let name = format!("chat-report-turn-{}", line.n);
    let handle = f.state.stop(&name, f.cx);
    let heading = line.heading.clone().unwrap_or_default();
    let head: Stateful<Div> = div()
        .id(SharedString::from(name.clone()))
        .w_full()
        .h(px(30.0))
        .px(px(S2))
        .flex()
        .items_center()
        .gap(px(S2))
        .shaped(Form::Chip)
        .cursor_pointer()
        .child(glyph_of(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, theme))
        .child(div().flex_none().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(tr_f!("Turn {n}", n = line.n))))
        .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(dim(theme)).child(SharedString::from(heading)))
        .child(div().flex_none().font_features(crate::chat_ui::motion::tabular()).text_size(px(12.5)).text_color(dim(theme)).child(SharedString::from(format!("~{}", line.value))))
        .on_click(toggler(&f.view, &id));
    let head = named(key_stop(head, &handle, name.clone(), &theme), move || name);
    let mut row = div().w_full().flex().flex_col().child(head);
    if open {
        let mut inside = div().w_full().flex().flex_col().gap(px(2.0)).pl(px(S5)).pr(px(S2)).pb(px(S1));
        for piece in &line.pieces {
            inside = inside.child(
                div()
                    .w_full()
                    .flex()
                    .items_baseline()
                    .gap(px(S2))
                    .child(div().flex_none().w(px(64.0)).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(piece.who.clone())))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text).child(SharedString::from(piece.text.clone())))
                    .child(div().flex_none().font_features(crate::chat_ui::motion::tabular()).text_size(px(12.0)).text_color(dim(theme)).child(SharedString::from(format!("~{}", piece.value)))),
            );
        }
        if line.files > 0 {
            inside = inside.child(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(tr_n!(line.files, "{n} file attached; its size is not counted", "{n} files attached; their size is not counted"))));
        }
        row = row.child(inside);
    }
    row
}
