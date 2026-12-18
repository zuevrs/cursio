//! The drawing of the overflow of a card (`rail::details`): what the button at the end of the head opens. Under the head there is no row, no foot and no button for any of it; open, it lists
//! what can be done with the card (to open its pane, to mark what it did as seen, to stop it, and what is done to its place on the rail), each as a row of the one anatomy of a row of the
//! card with its key as a cap at the end, and under them a quiet line for each of the model, the cost and what the turn did.

use super::*;
use crate::rail::details::{ACT, Act, Detail, GAP, LINE};

/// The key that opens and shuts the overflow of the card, as the tip of its button says it.
pub(super) const KEY: &str = "D";

/// The key that shows the pane, as a cap says it: the one that sends is the field's, and this is what `Enter` does while nothing is written.
const ENTER: &str = "\u{23ce}";

/// How wide the name of a line is, in points: the room for the longest of them in the words of any language the window speaks, so that the lines of one card begin their
/// words at one place.
const LABEL_WIDTH: f32 = 68.0;

/// Opens or shuts the overflow of the card of `key`. The card is taller or shorter by it: the shell puts the windows in order again, as it does for a pin.
pub(super) fn toggle(pill: &Entity<RailState>, key: &Key, cx: &mut App) {
    rail::toggle_details(key);
    pill.update(cx, |_, cx| {
        cx.emit(RailEvent::Step(0));
        cx.notify();
    });
}

/// A row of acts: its picture, its words and, at its end, what it has to say (a cap for its key, or the state it is in). It is `ACT` high, and the whole row is the press; the wash
/// of the window's hover is all that changes under the pointer, and the ink of its words and picture steps from the quiet to `lit` (`danger` for what does harm), so nothing moves.
fn row(id: &'static str, picture: gpui_kit::Svg, words: &'static str, lit: Hsla, tail: Option<AnyElement>, theme: Theme) -> Stateful<gpui_kit::Div> {
    let group = SharedString::from(format!("{id}-pointed"));
    div()
        .id(id)
        .group(group.clone())
        .w_full()
        .h(px(ACT as f32))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(design::SM))
        .px(px(design::SM))
        .shaped(Form::Control)
        .cursor_pointer()
        .lit_shaped(&theme, Lit::Row)
        .tab_stop(false)
        .text_size(px(agent_row::END_SIZE))
        .text_color(theme.text_dim)
        .group_hover(group.clone(), move |style| style.text_color(lit))
        .child(picture.group_hover(group, move |style| style.text_color(lit)))
        .child(div().flex_1().min_w_0().truncate().child(words))
        .children(tail)
}

impl CardView {
    /// What an open overflow says: a row for each act (`rail::details::acts_of`) and, under them, the lines of the details, which are never empty for a card with something to tell.
    /// `enter_opens` is whether `Enter` shows the pane now (nothing is written in the field), which is what the cap of the first row says.
    pub(super) fn more(&self, card: &Card, rows: &[(Detail, String)], enter_opens: bool, theme: Theme, cx: &mut Context<Self>) -> gpui_kit::Div {
        let agent = &card.agent;
        let key = agent.key.clone();
        let pill = self.state.clone();
        let caps = keycaps::caps_of(card);
        let ground = design::fill(&theme, Tone::Floating);
        let (ink, lit) = (theme.text_dim, theme.text);
        let cap = |key: &str, name: &'static str| -> AnyElement { crate::probe::named(keycaps::cap(key, ground, &theme), move || name.into()).into_any_element() };

        let acts = rail::details::acts_of(agent).into_iter().map(|act| match act {
            // What a press on the head does as well: it hands the draft over and shows the pane.
            Act::Open => {
                let words = if agent.how.is_some() { tr!("Open Thread") } else { tr!("Open") };
                let tail = enter_opens.then(|| cap(ENTER, "rail-open-key"));
                let agent = agent.clone();
                crate::probe::named(
                    row("rail-card-open-row", agent_row::open_mark(ink), words, lit, tail, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_thread(&agent, cx))),
                    || "rail-card-open-row".into(),
                )
            }
            Act::Seen => {
                let tail = caps.seen.map(|key| cap(key, "rail-seen-key"));
                let key = key.clone();
                let pill = pill.clone();
                crate::probe::named(
                    row("rail-seen", check_mark(ink), tr!("Seen"), lit, tail, theme)
                        .on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Clear(key.clone()), cx)),
                    || "rail-seen".into(),
                )
            }
            // Stop is quiet like the others and takes the red only under the pointer: the one press of the card that is destructive.
            Act::Stop => {
                let key = key.clone();
                let pill = pill.clone();
                crate::probe::named(
                    row("rail-stop", crate::controls::stop_mark(ink), tr!("Stop"), theme.danger, None, theme)
                        .on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Interrupt(key.clone()), cx)),
                    || "rail-stop".into(),
                )
            }
            Act::Pin => {
                let pinned = agent.is_pinned();
                let key = key.clone();
                let pill = pill.clone();
                crate::probe::named(
                    row("rail-card-pin", glyph(assets::PIN, crate::controls::ICON, if pinned { lit } else { ink }), if pinned { tr!("Unpin") } else { tr!("Pin") }, lit, None, theme)
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            pill.update(cx, |state, cx| {
                                state.toggle_pin(&key);
                                cx.emit(RailEvent::Step(0));
                                cx.notify();
                            });
                            cx.notify();
                        })),
                    || "rail-card-pin".into(),
                )
            }
            Act::Mute => {
                let muted = agent.is_muted();
                let key = key.clone();
                let pill = pill.clone();
                crate::probe::named(
                    row("rail-card-mute", glyph(if muted { assets::BELL_OFF } else { BELL }, crate::controls::ICON, ink), if muted { tr!("Unmute") } else { tr!("Mute") }, lit, None, theme)
                        .tooltip(widgets::tip(if muted { tr!("Unmute") } else { tr!("Mute") }, Some(tr!("It does not pull the rail open")), None, theme))
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            pill.update(cx, |state, cx| {
                                state.toggle_mute(&key);
                                cx.emit(RailEvent::Step(0));
                                cx.notify();
                            });
                            cx.notify();
                        })),
                    || "rail-card-mute".into(),
                )
            }
            // How the whole rail is ordered, in a word that is the toggle: `Priority` puts what needs the user first, `Order` keeps the order of the panes.
            Act::Order => {
                let mode = rail::sort_mode();
                let pill = pill.clone();
                let state = div().flex_none().text_size(px(agent_row::PLACE_SIZE)).text_color(theme.text_faint).child(mode.word()).into_any_element();
                crate::probe::named(
                    row("rail-sort-mode", glyph(assets::LIST_ORDERED, crate::controls::ICON, ink), tr!("Order of the rail"), lit, Some(state), theme)
                        .tooltip(widgets::tip(tr!("Order of the rail"), Some(mode.about()), None, theme))
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            pill.update(cx, |state, cx| {
                                state.toggle_sort();
                                cx.emit(RailEvent::Step(0));
                                cx.notify();
                            });
                            cx.notify();
                        })),
                    || "rail-sort-mode".into(),
                )
            }
            Act::Away => {
                let pill = pill.clone();
                crate::probe::named(
                    row("rail-dismiss", glyph(assets::MINUS, crate::controls::ICON, ink), tr!("Put rail away"), lit, None, theme)
                        .tooltip(widgets::tip(tr!("Put rail away"), Some(tr!("Stays away until more agents need you")), None, theme))
                        .on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Dismiss, cx)),
                    || "rail-dismiss".into(),
                )
            }
        });

        let lines = rows.iter().map(|(detail, words)| {
            let name = detail.name();
            crate::probe::named(
                div()
                    .w_full()
                    .h(px(LINE as f32))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(design::SM))
                    .px(px(design::SM))
                    .text_size(px(agent_row::PLACE_SIZE))
                    .line_height(px(LINE as f32))
                    .child(div().w(px(LABEL_WIDTH)).flex_none().truncate().text_color(theme.text_faint).child(detail.label()))
                    .child(crate::probe::named(
                        div().flex_1().min_w_0().truncate().text_color(theme.text_dim).child(SharedString::from(words.clone())),
                        move || format!("rail-card-detail-{name}-words"),
                    )),
                move || format!("rail-card-detail-{name}"),
            )
        });
        crate::probe::named(
            div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .child(crate::probe::named(div().w_full().flex_none().flex().flex_col().children(acts), || "rail-card-acts".into()))
                .when(!rows.is_empty(), |this| this.child(div().w_full().h(px(GAP as f32)).flex_none()).children(lines)),
            || "rail-card-details-list".into(),
        )
    }
}
