//! What the tray draws of the parts of the context: the header with its links, the bar of coloured pieces, the legend, the note that says why there is no legend, and the foot.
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

/// A link of the tray: a word that is a button with nothing round it until it is pointed at, in the colour of the product's links. `ready` is whether a press is answered now, and `tip` the word
/// that a press says to the agent (none for a link that only tells what goes on), said when it is pointed at and can be pressed.
fn link(probe: &'static str, words: String, ready: bool, tip: &'static str, theme: Theme, press: impl Fn(&mut Window, &mut App) + 'static, doors: &Doors, close: bool) -> Div {
    let menu = doors.menu.clone();
    let button = widgets::button(probe, words, widgets::Kind::Quiet, theme)
        .disabled(!ready)
        .when(ready && !tip.is_empty(), |this| this.tooltip(tip))
        .h(px(24.0))
        .px(px(6.0))
        .text_size(px(13.0))
        .text_color(legible_on(crate::widgets::action_ink(theme), pane(theme), theme))
        .on_click(move |_, window, cx| {
            if close {
                menu.update(cx, |_, cx| cx.emit(DismissEvent)).ok();
            }
            press(window, cx);
        });
    named(div().flex_none().child(button), move || probe.to_string())
}

/// The header: what the tray is, the way to the report, and the minus that folds it (or the plus that brings it back).
pub(super) fn header(tray: &Tray, theme: Theme, ui: &TrayUi, doors: &Doors) -> Div {
    let title = named(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(tray.title.clone())), || "chat-usage-title".to_string());
    let view = doors.view.clone();
    let report = link("chat-usage-report", tr!("View report").to_string(), true, "", theme, move |window, cx| drop(view.update(cx, |this, cx| this.open_context_report(None, window, cx))), doors, true);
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
    div().w_full().flex().items_center().gap(px(6.0)).child(title).child(report).child(div().flex_1()).child(fold)
}

/// The line under the header: how full the window is at the left, and how many tokens of how many at the right.
pub(super) fn figures(tray: &Tray, theme: Theme) -> Option<Div> {
    if tray.full.is_none() && tray.count.is_none() {
        return None;
    }
    let side = |words: &Option<String>, probe: &'static str| {
        let text = div().font_features(digits()).text_size(px(13.0)).text_color(dim(theme)).child(SharedString::from(words.clone().unwrap_or_default()));
        named(text, move || probe.to_string())
    };
    Some(div().w_full().flex().items_center().justify_between().gap(px(12.0)).child(side(&tray.full, "chat-usage-full")).child(side(&tray.count, "chat-usage-count")))
}

/// What the foot says: what is left of the window, where the agent compacts by itself and how far that is, what the session cost and what the last turn did to the cache, at the left; at the
/// right the one action of the foot, which sums the context up.
pub(super) fn foot(tray: &Tray, compact: Compact, theme: Theme, doors: &Doors) -> Div {
    let row = |probe: &str| tray.rows.iter().find(|row| row.probe == probe);
    let mut left = div().flex_1().min_w_0().flex().flex_col().gap(px(2.0));
    if let Some(row) = row("chat-usage-left") {
        let said = div().font_features(digits()).text_size(px(13.0)).text_color(dim(theme)).child(SharedString::from(tr_f!("{count} left", count = row.value)));
        left = left.child(named(said, || "chat-usage-left".to_string()));
    }
    let point = row("chat-usage-compacts-at").and_then(|row| row.tokens);
    if let Some(at) = point {
        let words = match row("chat-usage-room").and_then(|row| row.tokens) {
            Some(room) => tr_f!("Auto-compact at {at} \u{b7} {room} to go", at = chat::compact(at), room = chat::compact(room)),
            None => tr_f!("Auto-compact at {at}", at = chat::compact(at)),
        };
        let said = div().font_features(digits()).text_size(px(11.5)).text_color(dim(theme)).child(SharedString::from(words));
        let mut said = named(said, || "chat-usage-compacts-at".to_string());
        if row("chat-usage-room").is_some() {
            said = named(said, || "chat-usage-room".to_string());
        }
        left = left.child(said);
    }
    if let Some(cost) = row("chat-usage-cost") {
        let said = div().font_features(digits()).text_size(px(11.5)).text_color(dim(theme)).child(SharedString::from(format!("{} {}", cost.name, cost.value)));
        left = left.child(named(said, || "chat-usage-cost".to_string()));
    }
    if let Some(cache) = &tray.cache {
        left = left.child(named(div().font_features(digits()).text_size(px(11.5)).text_color(dim(theme)).child(SharedString::from(cache.clone())), || "chat-usage-turn".to_string()));
    }
    let mut foot = div().w_full().flex().items_end().justify_between().gap(px(12.0)).child(left);
    match compact {
        Compact::No => {}
        Compact::Row { wait, word } => {
            let view = doors.view.clone();
            // The link says the name that the agent compacts by, and presses it: Hermes Agent has `/compress` and no `/compact`.
            let slash = if word == "compress" { "/compress" } else { "/compact" };
            let press = move |_: &mut Window, cx: &mut App| drop(view.update(cx, |this, cx| this.press_compact(word, cx)));
            foot = foot.child(link("chat-usage-compact", tr!("Compact context\u{2026}").to_string(), wait.is_none(), slash, theme, press, doors, true));
        }
        Compact::Busy => {
            foot = foot.child(link("chat-usage-compact", tr!("Compacting\u{2026}").to_string(), false, "", theme, |_, _| {}, doors, false));
        }
    }
    foot
}

/// The link that has the agent say what its context is made of, for the first time or once more: a press says `/context` to it as a person would type it (`ChatView::press_context_parts`), and the tray stays
/// open, so that the line says it is asking and what comes back is drawn where the link was.
fn ask_link(words: String, wait: Option<Blocker>, theme: Theme, doors: &Doors) -> Div {
    let view = doors.view.clone();
    link("chat-usage-parts", words, wait.is_none(), "/context", theme, move |_, cx| drop(view.update(cx, |this, cx| this.press_context_parts(cx))), doors, false)
}

/// What stands where the parts would: where a look can be asked for and has not been, the link that asks and nothing else (`Gap::is_only_a_link`); otherwise a line that says why there are none and, where a
/// look can be asked for, the link that asks. The line as a whole is `chat-usage-gap` for a script, and its words, where it has them, `chat-usage-gap-words`.
pub(super) fn gap_line(gap: Gap, door: Parts, theme: Theme, doors: &Doors) -> Div {
    let ask = match (gap.ask(), door) {
        (Some(ask), Parts::Row { wait }) => Some(ask_link(ask.to_string(), wait, theme, doors)),
        _ => None,
    };
    let line = div().w_full().flex().items_center().gap(px(8.0));
    let line = match ask {
        // The link's own padding is taken back, so that the word stands where the words of the lines above it begin.
        Some(ask) if gap.is_only_a_link() => line.child(ask.ml(px(-6.0))),
        ask => {
            let words = div().flex_1().min_w_0().text_size(px(12.5)).text_color(dim(theme)).child(SharedString::from(gap.words()));
            line.justify_between().child(named(words, || "chat-usage-gap-words".to_string())).children(ask)
        }
    };
    named(line, || "chat-usage-gap".to_string())
}

/// Where the figures of the parts are from, under the legend, with the link that asks again where a look can be asked for. While the question is out it says so and has no link; a question that
/// came to nothing says that, and the link is `Try again`: the parts above it are still the ones that were said.
pub(super) fn caption_line(caption: &str, door: Parts, look: Look, theme: Theme, doors: &Doors) -> Div {
    let (said, ask) = match look {
        Look::Idle => (caption.to_string(), Some(tr!("Update"))),
        Look::Asking => (Gap::Asking.words(), None),
        Look::Failed => (Gap::Failed.words(), Gap::Failed.ask()),
    };
    let words = div().flex_1().min_w_0().text_size(px(11.5)).text_color(dim(theme)).child(SharedString::from(said));
    let mut line = div().w_full().flex().items_center().justify_between().gap(px(8.0)).child(named(words, || "chat-usage-source".to_string()));
    if let (Parts::Row { wait }, Some(ask)) = (door, ask) {
        line = line.child(ask_link(ask.to_string(), wait, theme, doors));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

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
