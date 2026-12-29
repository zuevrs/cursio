//! What the tray draws of the parts of the context: the header and its percentage, the bar of coloured pieces, the legend, the note that says why there is no legend, and the foot.
//!
//! What is said is plain values (`Tray`, `Breakdown`), read in tests with no window; this is only their drawing. A piece of the bar and a row of the legend are one part seen twice: the pointer on
//! either (`TrayUi::point`), or the keyboard on a row, lights both and lets the rest fall back, as Cursor's tray does. A piece that is a speck is reached by its row, which is a stop of the Tab key and is
//! pressed by Enter and Space as by a click; a press on either opens the report at that part. Every colour is from the theme or from the palette of the parts (`palette`), and every word is the window's.

use super::breakdown::Leg;
use super::palette::{Hue, hues};
use super::*;
use crate::controls::key_stop;
use gpui_kit::Stateful;
use gpui_kit::base::actions::{Confirm, SelectDown, SelectUp};

/// How high a row of the legend is, and how big the swatch before its name.
const LEG_ROW: f32 = 24.0;
const SWATCH: f32 = 11.0;
/// How narrow a piece of the bar may be where its share is a speck: the row of the legend is the way to it.
const SPECK: f32 = 3.0;
/// How much of their hue the parts that are not pointed at keep while one is, and how much of its hue the row that is pointed at is washed with.
const FADED: f32 = 0.3;
const WASH: f32 = 0.1;

/// The hues of the legs, in their order, in the form that the theme wants.
pub(super) fn colours_of(legs: &[Leg], theme: &Theme) -> Vec<gpui_kit::Hsla> {
    let ids: Vec<&str> = legs.iter().map(|leg| leg.id.as_str()).collect();
    hues(&ids).into_iter().map(|hue: Hue| hue.on(theme)).collect()
}

/// The part that the pointer is on or the keyboard is on: the pointer's, else the row that has the keyboard.
pub(super) fn active_part(parts: &Breakdown, ui: &TrayUi, window: &Window) -> Option<String> {
    ui.pointed().or_else(|| {
        let names: Vec<String> = parts.legs.iter().map(|leg| stop_name(&leg.id)).collect();
        ui.focused(&names, window).and_then(|name| parts.legs.iter().find(|leg| stop_name(&leg.id) == name).map(|leg| leg.id.clone()))
    })
}

/// The name of the stop of the Tab key that a row of the legend is, which is the name a script finds the row by.
fn stop_name(id: &str) -> String {
    format!("chat-usage-part-{id}")
}

/// What a press or the pointer on a part does, as closures that the piece and the row both take: the pointer is told to the shared state and the tray is drawn again, and a press lets the tray go
/// and opens the report at the part.
fn pointer_of(id: &str, ui: &TrayUi, doors: &Doors) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    let (id, ui, menu) = (id.to_string(), ui.clone(), doors.menu.clone());
    move |hovered, _, cx| {
        ui.point(&id, *hovered);
        menu.update(cx, |_, cx| cx.notify()).ok();
    }
}

fn open_at(id: &str, doors: &Doors) -> impl Fn(&mut Window, &mut App) + 'static {
    let (id, view, menu) = (id.to_string(), doors.view.clone(), doors.menu.clone());
    move |window, cx| {
        menu.update(cx, |_, cx| cx.emit(DismissEvent)).ok();
        view.update(cx, |this, cx| this.open_context_report(Some(id.clone()), window, cx)).ok();
    }
}

fn press_of(id: &str, doors: &Doors) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let open = open_at(id, doors);
    move |_, window, cx| open(window, cx)
}

/// Where the arrows take the keyboard from the row `from`: one row along `order`, and nowhere past either end, so that the keyboard stays among the rows.
fn along(order: &[String], from: &str, step: isize) -> Option<usize> {
    let here = order.iter().position(|name| name == &stop_name(from))?;
    here.checked_add_signed(step).filter(|at| *at < order.len())
}

/// What a tip of a part says: its name over a line each of what the leg knows of it.
fn tip_of_leg(leg: &Leg, theme: Theme) -> impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView + 'static {
    widgets::tip_facts_of(leg.name.clone(), leg.facts.clone(), None, false, theme)
}

/// The bar of the parts: a piece for each, as wide as its tokens are of the window, and the room that is left as a neutral track. The pieces are `chat-usage-seg-ID`, and together they are
/// `chat-usage-used`, as the one fill of the bar was; the hairline where the agent compacts by itself stands over the bar as it did.
pub(super) fn parts_bar(parts: &Breakdown, colours: &[gpui_kit::Hsla], active: Option<&str>, tick: Option<f32>, theme: Theme, ui: &TrayUi, doors: &Doors) -> Div {
    let mut used = div().h_full().flex().gap(px(1.0)).flex_basis(px(0.0)).flex_grow(parts.used.max(1) as f32).flex_shrink(1.0);
    for (leg, colour) in parts.legs.iter().zip(colours) {
        let lit = active.is_none_or(|id| id == leg.id);
        let piece = div()
            .id(SharedString::from(format!("chat-usage-seg-{}", leg.id)))
            .h_full()
            .min_w(px(SPECK))
            .shaped(Form::Round)
            .bg(if lit { *colour } else { colour.opacity(FADED) })
            .flex_basis(px(0.0))
            .flex_grow(leg.tokens.max(1) as f32)
            .flex_shrink(1.0)
            .on_hover(pointer_of(&leg.id, ui, doors))
            .on_click(press_of(&leg.id, doors))
            .tooltip(tip_of_leg(leg, theme));
        let id = leg.id.clone();
        used = used.child(named(piece, move || format!("chat-usage-seg-{id}")));
    }
    let mut track = div().relative().w_full().h(px(BAR)).flex().gap(px(1.0)).child(named(used, || "chat-usage-used".to_string()));
    let room = parts.track.saturating_sub(parts.used);
    if room > 0 {
        track = track.child(div().h_full().flex_basis(px(0.0)).flex_grow(room as f32).flex_shrink(1.0).shaped(Form::Round).bg(theme.pill_hover));
    }
    if let Some(tick) = tick {
        let mark = div().absolute().top(px(-TICK_OVER)).left(relative(tick.clamp(0.0, 1.0))).w(px(TICK)).h(px(BAR + 2.0 * TICK_OVER)).bg(theme.text.opacity(0.55));
        track = track.child(named(mark, || "chat-usage-tick".to_string()));
    }
    named(track, || "chat-usage-bar".to_string())
}

/// A row of the legend: the swatch, the name and the count at the right. It is a stop of the Tab key (the arrows go from one row to the next), lit with its hue while it or its piece is pointed at,
/// and a press opens the report at its part.
fn leg_row(leg: &Leg, colour: gpui_kit::Hsla, active: Option<&str>, order: &[String], theme: Theme, ui: &TrayUi, doors: &Doors, cx: &App) -> Stateful<Div> {
    let name = stop_name(&leg.id);
    let handle = ui.stop(&name, cx);
    let (lit, quiet) = (active == Some(leg.id.as_str()), active.is_some_and(|id| id != leg.id));
    let swatch = div().flex_none().size(px(SWATCH)).rounded(px(3.0)).bg(if quiet { colour.opacity(FADED) } else { colour });
    let words = div().flex_1().min_w_0().truncate().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(leg.name.clone()));
    let value = div().flex_none().font_features(digits()).text_size(px(13.0)).text_color(if lit { theme.text } else { dim(theme) }).child(SharedString::from(leg.value.clone()));
    let (ui_keys, order) = (ui.clone(), order.to_vec());
    let (menu, probe) = (doors.menu.clone(), leg.id.clone());
    let row = div()
        .id(SharedString::from(name.clone()))
        .w_full()
        .h(px(LEG_ROW))
        .px(px(6.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .shaped(Form::Chip)
        .cursor_pointer()
        .when(lit, |this| this.bg(colour.opacity(WASH)))
        .child(swatch)
        .child(words)
        .child(value)
        .on_hover(pointer_of(&leg.id, ui, doors))
        .on_click(press_of(&leg.id, doors))
        // The keys of the menu that the tray is in (up, down and Enter) are actions that are dispatched before any listener of a key is asked, so a row that listens for the keys never hears them: it takes
        // the actions instead, and the menu does not get them.
        .on_action({
            let (order, probe, ui, menu) = (order.clone(), probe.clone(), ui_keys.clone(), menu.clone());
            move |_: &SelectDown, window, cx| {
                if let Some(next) = along(&order, &probe, 1).and_then(|at| order.get(at)) {
                    window.focus(&ui.stop(next, cx), cx);
                    menu.update(cx, |_, cx| cx.notify()).ok();
                }
                cx.stop_propagation();
            }
        })
        .on_action({
            let (order, probe, ui, menu) = (order.clone(), probe.clone(), ui_keys, menu);
            move |_: &SelectUp, window, cx| {
                if let Some(next) = along(&order, &probe, -1).and_then(|at| order.get(at)) {
                    window.focus(&ui.stop(next, cx), cx);
                    menu.update(cx, |_, cx| cx.notify()).ok();
                }
                cx.stop_propagation();
            }
        })
        .on_action({
            let open = open_at(&leg.id, doors);
            move |_: &Confirm, window, cx| {
                open(window, cx);
                cx.stop_propagation();
            }
        })
        .tooltip(tip_of_leg(leg, theme));
    key_stop(row, &handle, name, &theme)
}

/// The legend: a row for each part, in the order of the bar.
pub(super) fn legend(parts: &Breakdown, colours: &[gpui_kit::Hsla], active: Option<&str>, theme: Theme, ui: &TrayUi, doors: &Doors, cx: &App) -> Div {
    let order: Vec<String> = parts.legs.iter().map(|leg| stop_name(&leg.id)).collect();
    let rows = parts.legs.iter().zip(colours).map(|(leg, colour)| {
        let row = leg_row(leg, *colour, active, &order, theme, ui, doors, cx);
        let id = leg.id.clone();
        named(row, move || format!("chat-usage-part-{id}"))
    });
    div().w_full().flex().flex_col().children(rows)
}

/// Keep the library button's focus, disabled state and command tip. Its content has its own text size.
fn link(probe: &'static str, words: &'static str, ready: bool, tip: &'static str, theme: Theme, press: impl Fn(&mut Window, &mut App) + 'static, doors: &Doors, close: bool) -> Div {
    let menu = doors.menu.clone();
    let label = div().text_size(px(12.0)).whitespace_nowrap().child(words)
        .when(ready, |label| label.group_hover(probe, |style| style.text_color(theme.text)));
    let button = widgets::button(probe, "", widgets::Kind::Quiet, theme)
        .accessibility_label(words)
        .disabled(!ready)
        .when(ready && !tip.is_empty(), |this| this.tooltip(tip))
        .h(px(22.0))
        .px(px(4.0))
        .text_size(px(12.0))
        .text_color(dim(theme))
        .child(label)
        .on_click(move |_, window, cx| {
            if close {
                menu.update(cx, |_, cx| cx.emit(DismissEvent)).ok();
            }
            press(window, cx);
        });
    named(div().group(probe).flex_none().child(button), move || probe.to_string())
}

/// The tray shares localised sentences with the report. Remove only the frame around the value.
fn value_in<'a>(words: &'a str, pattern: &str, slot: &str) -> &'a str {
    let Some((before, after)) = pattern.split_once(slot) else { return words };
    words.strip_prefix(before).and_then(|value| value.strip_suffix(after)).unwrap_or(words)
}

pub(super) fn header(tray: &Tray, theme: Theme, ui: &TrayUi, doors: &Doors) -> Div {
    let title = named(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(tr!("Context")), || "chat-usage-title".to_string());
    let percent = tray.full.as_deref().map(|full| {
        let value = value_in(full, tr!("{percent} full"), "{percent}");
        let text = div().font_family(crate::os_fonts::default_mono()).font_features(digits()).text_size(px(12.0)).text_color(dim(theme))
            .child(SharedString::from(value.to_owned()));
        named(text, || "chat-usage-full".to_string())
    });
    let (folded, fold_ui, menu) = (ui.folded(), ui.clone(), doors.menu.clone());
    let fold = named(
        crate::controls::icon_button("chat-usage-fold", if folded { assets::PLUS } else { assets::MINUS }, theme)
            .on(Tone::Floating)
            .tip(if folded { tr!("Show details") } else { tr!("Hide details") }, None)
            .on_click(move |_: &ClickEvent, _, cx: &mut App| {
                fold_ui.fold(!fold_ui.folded());
                menu.update(cx, |_, cx| cx.notify()).ok();
            }),
        || "chat-usage-fold".to_string(),
    );
    let head = div().w_full().flex().items_center().gap(px(6.0)).child(title).child(div().flex_1()).children(percent).child(fold);
    // The parent omits the entire foot when there are no secondary figures or compact command.
    // Keep the count and report reachable even for an agent that supplied a single total.
    if !folded && tray.rows.is_empty() && tray.cache.is_none() && doors.buttons.get().compact == Compact::No {
        return div().w_full().flex().flex_col().gap(px(6.0)).child(head).child(foot(tray, Compact::No, theme, doors));
    }
    head
}

/// Counts without a bar stand on their own. Otherwise Used belongs with the figures below the bar.
pub(super) fn figures(tray: &Tray, theme: Theme) -> Option<Div> {
    if count_stands_alone(tray) { used_row(tray, theme) } else { None }
}

fn count_stands_alone(tray: &Tray) -> bool {
    tray.filled.is_none() && tray.parts.is_none() && (!tray.rows.is_empty() || tray.cache.is_some())
}

fn metric(key: &'static str, label: &'static str, value: String, theme: Theme) -> Div {
    let label = div().flex_none().text_color(theme.text_dim).child(label);
    let value = div().flex_1().min_w_0().text_right().font_features(digits()).text_color(theme.text).child(SharedString::from(value));
    let row = div().w_full().flex().items_start().gap(px(12.0)).text_size(px(12.0)).child(label).child(value);
    named(row, move || key.to_string())
}

fn used_row(tray: &Tray, theme: Theme) -> Option<Div> {
    let count = tray.count.as_deref()?;
    let value = value_in(count, tr!("{approx}{used} tokens"), "{approx}{used}");
    Some(metric("chat-usage-count", tr!("Used"), value.to_string(), theme))
}

fn last_turn(cache: &str) -> String {
    let values = value_in(cache, tr!("Last turn: {said}"), "{said}");
    values.split(", ").map(|part| {
        let tokens = value_in(part, tr!("{tokens} not cached"), "{tokens}");
        if tokens != part {
            tr_f!("{tokens} uncached", tokens = tokens)
        } else {
            part.to_string()
        }
    }).collect::<Vec<_>>().join(" · ")
}

pub(super) fn foot(tray: &Tray, compact: Compact, theme: Theme, doors: &Doors) -> Div {
    let row = |probe: &str| tray.rows.iter().find(|row| row.probe == probe);
    let mut grid = div().w_full().flex().flex_col().gap(px(4.0));
    if !count_stands_alone(tray) {
        grid = grid.children(used_row(tray, theme));
    }
    if let Some(left) = row("chat-usage-left") {
        // The shared Left key is a direction in Russian.
        let label = if crate::i18n::english() { tr!("Left") } else { tr!("Remaining") };
        grid = grid.child(metric(left.probe, label, left.value.clone(), theme));
    }
    if let Some(at) = row("chat-usage-compacts-at").and_then(|row| row.tokens) {
        let point = metric("chat-usage-compacts-at", tr!("Auto-compact"), tr_f!("at {at}", at = chat::compact(at)), theme);
        if let Some(room) = row("chat-usage-room") {
            let tip = format!("{} · {}", room.name, room.value);
            let detail = point.id(room.probe).tooltip(widgets::tip_of(tip, None, theme));
            grid = grid.child(named(detail, || "chat-usage-room".to_string()));
        } else {
            grid = grid.child(point);
        }
    }
    if let Some(cost) = row("chat-usage-cost") {
        grid = grid.child(metric(cost.probe, tr!("Cost"), cost.value.clone(), theme));
    }
    if let Some(cache) = &tray.cache {
        grid = grid.child(metric("chat-usage-turn", tr!("Last turn"), last_turn(cache), theme));
    }
    grid.child(actions(tray.gap, compact, theme, doors))
}

/// Asking for parts stays in the tray. Opening the report or sending the compact command leaves it.
fn actions(gap: Option<Gap>, compact: Compact, theme: Theme, doors: &Doors) -> Div {
    let Buttons { parts, look, .. } = doors.buttons.get();
    let mut line = div().w_full().flex().items_center().mt(px(4.0)).text_size(px(12.0)).text_color(theme.text_dim);
    if let Parts::Row { wait } = parts && look != Look::Asking {
        let view = doors.view.clone();
        let label = if look == Look::Failed { Gap::Failed.ask().unwrap_or(tr!("Breakdown")) } else { tr!("Breakdown") };
        let ask = link("chat-usage-parts", label, wait.is_none(), "/context", theme,
            move |_, cx| drop(view.update(cx, |this, cx| this.press_context_parts(cx))), doors, false);
        let ask = if gap.is_some_and(Gap::is_only_a_link) { named(ask, || "chat-usage-gap".to_string()) } else { ask };
        line = line.child(ask).child("·");
    }
    let view = doors.view.clone();
    let report = link("chat-usage-report", tr!("Report"), true, "", theme,
        move |window, cx| drop(view.update(cx, |this, cx| this.open_context_report(None, window, cx))), doors, true);
    line = line.child(report).child(div().flex_1());
    match compact {
        Compact::No => line,
        Compact::Row { wait, word } => {
            let view = doors.view.clone();
            let slash = if word == "compress" { "/compress" } else { "/compact" };
            let press = move |_: &mut Window, cx: &mut App| drop(view.update(cx, |this, cx| this.press_compact(word, cx)));
            line.child(link("chat-usage-compact", tr!("Compact…"), wait.is_none(), slash, theme, press, doors, true))
        }
        Compact::Busy => line.child(link("chat-usage-compact", tr!("Compacting…"), false, "", theme, |_, _| {}, doors, false)),
    }
}

/// A first request needs no explanation above the footer. Keep progress and errors visible.
pub(super) fn gap_line(gap: Gap, _: Parts, theme: Theme, _: &Doors) -> Div {
    if gap.is_only_a_link() {
        return div().hidden();
    }
    let words = div().text_size(px(12.0)).text_color(dim(theme)).child(SharedString::from(gap.words()));
    let line = div().w_full().child(named(words, || "chat-usage-gap-words".to_string()));
    named(line, || "chat-usage-gap".to_string())
}

pub(super) fn caption_line(caption: &str, _: Parts, look: Look, theme: Theme, _: &Doors) -> Div {
    let said = match look {
        Look::Idle => caption.to_string(),
        Look::Asking => Gap::Asking.words(),
        Look::Failed => Gap::Failed.words(),
    };
    let words = div().w_full().text_size(px(12.0)).text_color(dim(theme)).child(SharedString::from(said));
    named(words, || "chat-usage-source".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_keeps_estimates_and_unknowns_in_either_word_order() {
        for (frame, words) in [("{n} units", "~2 / — units"), ("units {n}", "units ~2 / —")] {
            assert_eq!(value_in(words, frame, "{n}"), "~2 / —");
        }
        assert_eq!(value_in("other", "units {n}", "{n}"), "other");
    }

    #[test]
    fn the_arrows_go_one_row_along_the_legend_and_stop_at_its_ends() {
        let order: Vec<String> = ["system_prompt", "tools", "rules"].iter().map(|id| stop_name(id)).collect();
        assert_eq!(along(&order, "system_prompt", 1), Some(1));
        assert_eq!(along(&order, "tools", 1), Some(2));
        assert_eq!(along(&order, "tools", -1), Some(0));
        assert_eq!(along(&order, "system_prompt", -1), None, "nothing is above the first row");
        assert_eq!(along(&order, "rules", 1), None, "nothing is under the last row");
        assert_eq!(along(&order, "no_such_part", 1), None, "a row that the legend does not have has no neighbour");
        assert_eq!(along(&[], "tools", 1), None);
    }
}
