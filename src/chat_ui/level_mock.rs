//! MOCK for the study `design7_thinking_slider`, NEVER MERGED: how a person sets how hard the agent thinks, drawn two ways beside
//! today's, in the running window. The environment variable `CURSIO_MOCK_LEVEL` picks the way: unset is today's menu (the baseline of
//! the pictures), `a` is a slider under the models in the model chip's menu, `b` takes the level out of the model chip and gives it a
//! chip of its own with a short menu. Both read the LIVE settings of the agent each frame, so what is drawn is what the engine
//! believes: a change is optimistic at once, and a level that the agent refuses snaps back with the agent's own words.

use super::*;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};

/// Which of the drawn ways is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// Today: a quiet label `Thinking` under the models and one row for each level.
    Today,
    /// A: a track with one stop for each level the agent offers, under the models.
    Slider,
    /// B: the level has its own chip beside the model's, which opens a short menu of the levels.
    Chip,
}

pub(super) fn way() -> Way {
    match std::env::var("CURSIO_MOCK_LEVEL").as_deref() {
        Ok("a") => Way::Slider,
        Ok("b") => Way::Chip,
        _ => Way::Today,
    }
}

/// The model control as the live settings of the agent say it NOW: the menu was made when it opened, and this is later.
fn live_control(view: &WeakEntity<ChatView>, cx: &App) -> Option<chat_options::ModelControl> {
    let chat = view.upgrade()?;
    let terminal = chat.read(cx).terminal.clone();
    let log = terminal.read(cx).chat()?;
    chat_options::footer(&log.who, &log.settings).model
}

/// What the agent said when it refused the level that was just asked for: the red note that the engine puts at the end of the Thread
/// (`changed`: `{id} did not change to {value}: {the agent's words}`), as the words after the colon with a capital.
fn refusal(view: &WeakEntity<ChatView>, cx: &App, id: &str) -> Option<String> {
    let chat = view.upgrade()?;
    let terminal = chat.read(cx).terminal.clone();
    let log = terminal.read(cx).chat()?;
    let Item::Note { text, bad: true } = log.items.last()? else { return None };
    let rest = text.strip_prefix(id)?.strip_prefix(" did not change to ")?;
    let said = rest.split_once(": ").map_or(rest, |(_, said)| said);
    let mut chars = said.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect())
}

/// B: the footer with the levels taken out of the model, which is what its chip and its menu are made of in this way.
pub(super) fn model_only(mut footer: chat_options::Footer) -> chat_options::Footer {
    if let Some(model) = footer.model.as_mut() {
        model.levels.clear();
        model.level = None;
        model.levels_note = None;
        model.levels_id = None;
    }
    footer
}

/// B: the menu of the level chip, and the list that the overflow shows for it: a quiet head, then a row for each level.
fn level_menu(control: &chat_options::ModelControl, live: LiveTheme, view: &WeakEntity<ChatView>) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let (control, view) = (Arc::new(control.clone()), view.clone());
    move |menu, _, _| {
        let id = control.levels_id.as_deref().unwrap_or("effort");
        let mut menu = menu.min_w(px(200.0)).max_w(px(OTHER_MENU_MAX)).item(quiet_label("Thinking", "chat-level-head".to_string(), live.clone()));
        for level in &control.levels {
            menu = menu.item(choice_item(&view, id, &level.value, &level.label, level.tip.as_deref(), level.current, false, live.clone()));
        }
        menu
    }
}

/// B: the chip of the level beside the model's: the brain and the agent's own word for the level, with a caret like every chip.
pub(super) fn chip_entry(
    chat: &ChatView,
    cx: &mut Context<ChatView>,
    at: usize,
    control: &chat_options::ModelControl,
    live: LiveTheme,
    view: &WeakEntity<ChatView>,
) -> slots::Entry {
    let theme = chat.theme;
    let word = control.levels.iter().find(|level| level.current).map_or_else(|| "Thinking".to_string(), |level| level.label.clone());
    let parts = vec![
        glyph(BRAIN, crate::controls::ICON_SMALL, theme.text_faint).into_any_element(),
        named(chip_words(word).text_color(theme.text), || "chat-level-name".to_string()).into_any_element(),
    ];
    let menu = level_menu(control, live.clone(), view);
    let listed = level_menu(control, live, view);
    let chip = chat.setting_chip(cx, at, "level", parts, theme.pill_hover.opacity(0.0), theme.pill_hover, menu);
    slots::Entry::new(slots::Slot::Level, named(chip, || "chat-level-picker".to_string()).into_any_element()).listed(listed)
}

/// A: the row of the model chip's menu that holds the slider. It cannot be chosen as a row (the slider is what is pressed in it).
pub(super) fn slider_item(view: &WeakEntity<ChatView>, control: &chat_options::ModelControl, live: LiveTheme) -> PopupMenuItem {
    let (view, stops) = (view.clone(), control.levels.len());
    let at = control.levels.iter().position(|level| level.current).unwrap_or(0);
    // The keyboard goes to the slider as the menu opens, except in a menu that has a field to search in: that has it.
    let grab = !control.searchable;
    PopupMenuItem::element(move |window, cx| {
        let (view, live) = (view.clone(), live.clone());
        let state = window.use_keyed_state("chat-level-slider-state", cx, move |window, cx| LevelSlider::new(view, live, stops, at, grab, window, cx));
        named(div().w_full().child(state), || "chat-level-slider".to_string())
    })
    .disabled(true)
}

/// A: the slider, a small view of its own so that it keeps the pointer and the keys it is given between frames.
pub(super) struct LevelSlider {
    view: WeakEntity<ChatView>,
    live: LiveTheme,
    slider: Entity<SliderState>,
    focus: FocusHandle,
    /// Whether a key has been pressed in it: the ring of the focus is drawn only then, as for every control of the window.
    keys: bool,
    _change: Subscription,
    _watch: Subscription,
}

impl LevelSlider {
    fn new(view: WeakEntity<ChatView>, live: LiveTheme, stops: usize, at: usize, grab: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let slider = cx.new(|_| SliderState::new().min(0.0).max(stops.saturating_sub(1).max(1) as f32).step(1.0).default_value(at as f32));
        let _change = cx.subscribe(&slider, |this, _, event: &SliderEvent, cx| {
            if let SliderEvent::Change(value) = event {
                this.choose(value.end().round() as usize, cx);
            }
        });
        let _watch = cx.observe(&slider, |_, _, cx| cx.notify());
        let focus = cx.focus_handle();
        if grab {
            let focus = focus.clone();
            window.defer(cx, move |window, cx| focus.focus(window, cx));
        }
        Self { view, live, slider, focus, keys: false, _change, _watch }
    }

    /// Asks the agent for the level at `index`, when it is not the one it has.
    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(control) = live_control(&self.view, cx) else { return };
        let Some(level) = control.levels.get(index) else { return };
        if level.current {
            return;
        }
        let (id, value) = (control.levels_id.clone().unwrap_or_default(), level.value.clone());
        self.view.update(cx, |chat, cx| chat.set(id, value, cx)).ok();
    }
}

/// The length of the track in a menu of its least width (the menu's 260 points less the body's padding and the room the knob needs):
/// the names are placed against it, so a wider menu only has more room than this says.
const TRACK: f32 = 200.0;
/// How far the focus ring stands outside the words: the block is padded by this much more and pulled out by the same, so that the ring
/// is clear of the first and the last name (they hang over the ends of the track) while the words stay where the rows' words are.
const RING: f32 = 4.0;
/// The width of the slider's block: the track, the padding on each side for the knob and the ring, and the one point of the ring's line.
/// It is fixed so that the stops stay under the hand while the level, and so the words of its note, change (a block as wide as its note
/// moved them by up to 18 points as a drag went on).
const BODY: f32 = TRACK + 2.0 * (S3 + RING) + 2.0;

/// Which names of the levels are drawn under the stops. The first stands with its left edge `S3` before the track, the last with its right
/// edge `S3` after it, the others are centred on their stop; a width is a guess of 6 points a letter at `META`. All are drawn when no two
/// touch (6 points of air); when two do, the lit one comes first and the first and the last are added if they clear what is there.
fn names_shown(labels: &[&str], lit: usize) -> Vec<bool> {
    let stops = labels.len();
    let spacing = TRACK / (stops.saturating_sub(1).max(1)) as f32;
    let rect = |ix: usize| {
        let width = labels[ix].chars().count() as f32 * 6.0;
        if ix == 0 {
            (-S3, -S3 + width)
        } else if ix == stops - 1 {
            (TRACK + S3 - width, TRACK + S3)
        } else {
            let at = ix as f32 * spacing;
            (at - width / 2.0, at + width / 2.0)
        }
    };
    let clear = |a: usize, b: usize| {
        let (a, b) = (rect(a), rect(b));
        a.1 + 6.0 <= b.0 || b.1 + 6.0 <= a.0
    };
    if (1..stops).all(|ix| clear(ix - 1, ix)) {
        return vec![true; stops];
    }
    let mut shown = vec![false; stops];
    shown[lit.min(stops - 1)] = true;
    for ix in [0, stops - 1] {
        if (0..stops).filter(|&other| shown[other]).all(|other| clear(ix, other)) {
            shown[ix] = true;
        }
    }
    shown
}

impl Render for LevelSlider {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.live.get();
        let Some(control) = live_control(&self.view, cx) else { return div().into_any_element() };
        let stops = control.levels.len();
        if stops < 2 {
            return div().into_any_element();
        }
        let at = control.levels.iter().position(|level| level.current).unwrap_or(0);
        // The knob is where the agent says the level is; while a hand holds it, it is where the hand has it.
        let held = cx.has_active_drag();
        let (shown, raw) = {
            let state = self.slider.read(cx);
            (state.value().end().round() as usize, state.percentage().end)
        };
        let last = (stops - 1) as f32;
        if !held && (shown != at || (raw - at as f32 / last).abs() > 0.001) {
            self.slider.update(cx, |state, cx| state.set_value(at as f32, window, cx));
        }
        let lit = if held { shown.min(stops - 1) } else { at };

        // Where the words of the rows above stand (the body is padded by S3 for the knob, which hangs over the ends of the track).
        let heading = named(div().ml(px(-S3)).text_size(px(META)).text_color(theme.text_faint).child("Thinking"), || "chat-level-title".to_string());

        // The track is the kit's slider, in the colours of the window; the stops are laid over it, and a box of 24 by 28 over each one is
        // what a script (or a finger) names.
        let mut stops_row = div().absolute().size_full();
        for (ix, level) in control.levels.iter().enumerate() {
            let f = ix as f32 / last;
            if ix != lit {
                let ink = if ix < lit { theme.on_pick.opacity(0.85) } else { theme.text_faint };
                // `Default`, `Provider default` and `Auto` are the agent's own choice, not a point on the scale: a ring, not a dot.
                let own = chat_options::is_usual(&level.label) || level.label.eq_ignore_ascii_case("auto");
                let dot = div().absolute().top(px(10.5)).left(relative(f)).ml(px(-3.5)).size(px(7.0)).rounded_full();
                stops_row = stops_row.child(if own { dot.border_1().border_color(ink) } else { dot.bg(ink) });
            }
            let slug = crate::probe::slug(&level.value, || "value".to_string());
            // The kit's track ends at its first and last stop, so a press on the very edge is outside it: the boxes that are named for a
            // script's tap (24 by 28, as a finger needs) are laid six points inside at the two ends, where the tap lands on the track.
            let inset = if ix == 0 { -6.0 } else if ix == stops - 1 { -18.0 } else { -12.0 };
            stops_row = stops_row.child(named(div().absolute().top_0().h_full().left(relative(f)).ml(px(inset)).w(px(24.0)), || format!("chat-level-stop-{slug}")));
        }
        let track = div()
            .relative()
            .w_full()
            .h(px(28.0))
            .flex()
            .items_center()
            .child(Slider::new(&self.slider).bg(theme.pick).text_color(theme.on_pick))
            .child(stops_row);

        // The names: all of them where they fit, and the lit one, with the first and the last where they clear it, where they do not
        // (`Provider default` over a track of four stops runs into the next name). The lit one is in full ink: it is what the chip will say.
        let mut names = div().relative().w_full().h(px(16.0));
        let labels: Vec<&str> = control.levels.iter().map(|level| level.label.as_str()).collect();
        let shown = names_shown(&labels, lit);
        for (ix, level) in control.levels.iter().enumerate() {
            if !shown[ix] {
                continue;
            }
            let ink = if ix == lit { theme.text } else { theme.text_faint };
            let word = div()
                .flex_none()
                .whitespace_nowrap()
                .text_size(px(META))
                .text_color(ink)
                .when(ix == lit, |this| this.font_weight(FontWeight::MEDIUM))
                .child(SharedString::from(level.label.clone()));
            names = names.child(if ix == 0 {
                div().absolute().top_0().left(px(-S3)).child(word)
            } else if ix == stops - 1 {
                div().absolute().top_0().right(px(-S3)).child(word)
            } else {
                div().absolute().top_0().left(relative(ix as f32 / last)).w(px(0.0)).flex().justify_center().child(word)
            });
        }

        let id = control.levels_id.clone().unwrap_or_default();
        // Two lines are kept for the note when the agent words its levels, so that the block is as tall on a level with a short note as on
        // one with a long one (a note of its own height moved the track under the hand).
        let room = if control.levels.iter().any(|level| level.tip.is_some()) { 2.0 * MENU_SMALL_LINE } else { 0.0 };
        let note = refusal(&self.view, cx, &id)
            .map(|said| (said, theme.danger))
            .or_else(|| control.levels[lit].tip.clone().map(|tip| (tip, theme.text_faint)))
            .map(|(words, ink)| {
                named(
                    div().w_full().min_h(px(room)).text_size(px(META)).line_height(px(MENU_SMALL_LINE)).text_color(ink).child(SharedString::from(words)),
                    || "chat-level-note".to_string(),
                )
            });

        let keys = cx.listener(|this, event: &KeyDownEvent, window, cx| {
            let Some(control) = live_control(&this.view, cx) else { return };
            let stops = control.levels.len();
            if stops < 2 {
                return;
            }
            let at = control.levels.iter().position(|level| level.current).unwrap_or(0);
            let to = match event.keystroke.key.as_str() {
                "left" => at.saturating_sub(1),
                "right" => (at + 1).min(stops - 1),
                "home" => 0,
                "end" => stops - 1,
                _ => return,
            };
            this.keys = true;
            this.slider.update(cx, |state, cx| state.set_value(to as f32, window, cx));
            this.choose(to, cx);
            cx.stop_propagation();
        });
        let ring = self.keys && self.focus.is_focused(window);
        div()
            .id("chat-level-slider-body")
            .track_focus(&self.focus)
            .on_key_down(keys)
            .role(gpui_kit::Role::Group)
            .aria_label(SharedString::from(format!("Thinking, {}", control.levels[lit].label)))
            .w(px(BODY))
            .mx(px(-RING))
            .px(px(S3 + RING))
            .py(px(S2))
            .flex()
            .flex_col()
            .gap(px(S1))
            .rounded(px(design::R_SMALL))
            .border_1()
            .border_color(if ring { theme.focus } else { theme.focus.opacity(0.0) })
            .child(heading)
            .child(track)
            .child(names)
            .children(note)
            .into_any_element()
    }
}
