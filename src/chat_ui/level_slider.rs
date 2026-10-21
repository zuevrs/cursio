//! How much the model thinks, as a slider that the menu of the model's chip holds under the models (design7: the owner chose A). It reads
//! the LIVE settings of the agent each frame, so what is drawn is what the engine believes: a change is optimistic at once, and a level
//! that the agent refuses snaps back with the agent's own words under the track.

use super::*;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};

// ---- which form the levels take ----

/// The most stops a track has: with more levels than this the stops would be closer than a finger is wide, and the rows of today say
/// them better.
pub(super) const MOST_STOPS: usize = 6;

/// How the levels that an agent offers are drawn in the menu of the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    /// A track with one stop for each level, the lit one named: three to six levels that go from less to more.
    Slider,
    /// One row with a switch, in the place of a track of two stops: the agent has two levels and one of them is off (Cursor's On and
    /// Off, omp's Off and Auto on a model that does not reason). `on` and `off` are the places of the two among the levels.
    Switch { on: usize, off: usize },
    /// The rows of before, a label and a row for each level: what has no order a track could show, or has more levels than it can hold.
    Rows,
}

/// What a level is called with the agent's letters and spaces taken out: `Extra High`, `extra-high` and `xhigh` are compared in words.
fn letters(text: &str) -> String {
    text.chars().filter(|ch| ch.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// How far up the scale a level is, from what the agents call theirs, or none where the words say no place on it (the agent's own
/// default, a name that nobody has used). A rank is only compared with the ranks of the same list: nothing is said of what the words mean
/// to the model, only that `low` comes before `high`.
fn rank_of(level: &chat_options::LevelRow) -> Option<u8> {
    [&level.value, &level.label].into_iter().find_map(|word| match letters(word).as_str() {
        "off" | "none" | "no" | "false" | "disabled" => Some(0),
        "minimal" | "min" | "minimum" | "lowest" => Some(1),
        "low" => Some(2),
        "medium" | "med" | "mid" | "moderate" => Some(3),
        "high" => Some(4),
        "xhigh" | "extrahigh" | "veryhigh" => Some(5),
        "max" | "maximum" | "highest" => Some(6),
        _ => None,
    })
}

/// Whether a level is the agent's own choice and not a point of the scale: `Default`, `Provider default` and `Auto`. It is a ring on the
/// track and not a dot, and it has no rank.
fn is_own_choice(level: &chat_options::LevelRow) -> bool {
    chat_options::is_usual(&level.label) || level.label.eq_ignore_ascii_case("auto")
}

/// Whether the levels go from less to more in the order that the agent lists them: every one that is not its own choice has a rank, and
/// the ranks rise. At least two have one, or there is no scale to put a track along.
fn in_order(levels: &[chat_options::LevelRow]) -> bool {
    let (mut before, mut ranked) = (None, 0);
    for level in levels.iter().filter(|level| !is_own_choice(level)) {
        let Some(rank) = rank_of(level) else { return false };
        if before.is_some_and(|before| rank <= before) {
            return false;
        }
        (before, ranked) = (Some(rank), ranked + 1);
    }
    ranked >= 2
}

/// Which form the levels of this model control take. Only what is in the agent's own list is drawn: a level is never made up, renamed or
/// put in another order.
pub(super) fn form_of(control: &chat_options::ModelControl) -> Form {
    let levels = &control.levels;
    // A list with no level lit has no place to put the knob.
    if control.levels_id.is_none() || !levels.iter().any(|level| level.current) {
        return Form::Rows;
    }
    match levels.len() {
        2 => {
            let off = |level: &chat_options::LevelRow| rank_of(level) == Some(0);
            match (off(&levels[0]), off(&levels[1])) {
                (true, false) => Form::Switch { on: 1, off: 0 },
                (false, true) => Form::Switch { on: 0, off: 1 },
                _ => Form::Rows,
            }
        }
        3..=MOST_STOPS if in_order(levels) => Form::Slider,
        _ => Form::Rows,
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

/// The row of the model chip's menu for a model with two levels, one of them off: `Thinking` and a switch, as every option that is a plain
/// on and off has in its menu (`cards::switch_item`: a press on the row sends the other level and shuts the menu). It is named
/// `chat-setting-{id}-switch`, as those are.
pub(super) fn switch_item(view: &WeakEntity<ChatView>, control: &chat_options::ModelControl, live: LiveTheme) -> PopupMenuItem {
    // `plan` gives this line only for a control that is a switch, and reads the same control.
    let Form::Switch { on, off } = form_of(control) else { return PopupMenuItem::separator() };
    let (on, off) = (&control.levels[on], &control.levels[off]);
    let option = chat_options::OtherControl {
        id: control.levels_id.clone().unwrap_or_default(),
        name: "Thinking".to_string(),
        kind: chat_options::OtherKind::Switch { on: on.current, on_value: on.value.clone(), off_value: off.value.clone() },
        note: None,
        rows: Vec::new(),
        chip: None,
        marked: false,
    };
    let next = if on.current { &off.value } else { &on.value };
    cards::switch_item(view, &option, on.current, next, live)
}

/// The row of the model chip's menu that holds the slider. It cannot be chosen as a row (the slider is what is pressed in it).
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

/// The slider, a small view of its own so that it keeps the pointer and the keys it is given between frames.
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
        let heading = named(div().ml(px(-S3)).text_size(px(META)).text_color(theme.text_faint).child("Thinking"), || "chat-model-thinking".to_string());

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_options::fixtures;

    fn level(value: &str, label: &str, current: bool) -> chat_options::LevelRow {
        chat_options::LevelRow { value: value.into(), label: label.into(), tip: None, current }
    }

    /// The model control of a stand-in agent's settings, as the menu reads it.
    fn control(who: &str, said: &serde_json::Value) -> chat_options::ModelControl {
        chat_options::footer(who, &fixtures::learned(said)).model.expect("the agent has a model control")
    }

    /// A control of this id with these levels and the first one lit.
    fn with_levels(words: &[(&str, &str)]) -> chat_options::ModelControl {
        let mut control = control("Claude", &fixtures::claude_code());
        control.levels = words.iter().enumerate().map(|(at, (value, label))| level(value, label, at == 0)).collect();
        control
    }

    #[test]
    fn the_real_level_sets_of_the_agents_take_the_form_that_their_order_gives() {
        // The ring (`Default`, `Provider default`, `Auto`) is a stop of the agent's own choosing; what has an order along the way is a track.
        assert_eq!(form_of(&control("Claude", &fixtures::claude_code())), Form::Slider, "Claude: Default, Low, Medium, High, Max");
        assert_eq!(form_of(&control("Codex", &fixtures::codex())), Form::Slider, "Codex: Low, Medium, High, Extra High");
        assert_eq!(form_of(&control("Cursor", &fixtures::cursor_select())), Form::Slider, "Cursor with a select: Low, Medium, High");
        assert_eq!(form_of(&control("OpenCode", &fixtures::opencode())), Form::Slider, "OpenCode: Default, High, Max");
        assert_eq!(form_of(&control("pi", &fixtures::pi())), Form::Slider, "pi: Off to Xhigh, six stops");
        assert_eq!(form_of(&control("omp", &fixtures::omp_reasoning())), Form::Slider, "omp on a model that reasons: Off, Auto, Minimal to High");
        assert_eq!(form_of(&control("dsh", &fixtures::dsh())), Form::Slider, "a Provider default and Low, Medium, High");
        // Two levels with an Off in them are a switch, and which of the two is the on is said by their places.
        assert_eq!(form_of(&control("Cursor", &fixtures::cursor_boolean())), Form::Switch { on: 0, off: 1 }, "Cursor's On and Off");
        assert_eq!(form_of(&control("omp", &fixtures::omp_non_reasoning())), Form::Switch { on: 1, off: 0 }, "omp's Off and Auto on a model that does not reason");
    }

    #[test]
    fn what_a_track_cannot_say_is_the_rows_of_before() {
        let one_more = |mut control: chat_options::ModelControl, at: usize, value: &str| {
            control.levels.insert(at, level(value, value, false));
            control
        };
        // Seven levels are more than a finger is wide apart on a menu: the rows say them.
        let seven = with_levels(&[("off", "Off"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("max", "Max")]);
        assert_eq!(seven.levels.len(), 7);
        assert_eq!(form_of(&seven), Form::Rows, "seven levels");
        assert_eq!(form_of(&with_levels(&[("off", "Off"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh")])), Form::Slider, "six are the most");
        // A name that is on no scale, a level out of its place and two of the same height have no track to stand along.
        assert_eq!(form_of(&one_more(control("Claude", &fixtures::claude_code()), 2, "turbo")), Form::Rows, "a word that is on no scale");
        assert_eq!(form_of(&with_levels(&[("high", "High"), ("low", "Low"), ("medium", "Medium")])), Form::Rows, "high before low");
        assert_eq!(form_of(&with_levels(&[("low", "Low"), ("low2", "low"), ("high", "High")])), Form::Rows, "two lows");
        assert_eq!(form_of(&with_levels(&[("slow", "Slow"), ("fast", "Fast"), ("faster", "Faster")])), Form::Rows, "words of no order");
        // One level with a rank and a ring is no scale either.
        assert_eq!(form_of(&with_levels(&[("default", "Default"), ("auto", "Auto"), ("high", "High")])), Form::Rows, "a ring, a ring and one rank");
        // Two levels are a switch only where one of them is Off; Low and High are two rows, each a choice.
        assert_eq!(form_of(&with_levels(&[("low", "Low"), ("high", "High")])), Form::Rows, "two levels that are not on and off");
        assert_eq!(form_of(&with_levels(&[("off", "Off"), ("none", "None")])), Form::Rows, "two offs");
        // No level lit, no knob to put anywhere; no id, nothing to send.
        let mut unlit = control("Claude", &fixtures::claude_code());
        unlit.levels.iter_mut().for_each(|level| level.current = false);
        assert_eq!(form_of(&unlit), Form::Rows, "no level in use");
        let mut nameless = control("Claude", &fixtures::claude_code());
        nameless.levels_id = None;
        assert_eq!(form_of(&nameless), Form::Rows, "no id to send the choice under");
    }

    #[test]
    fn the_agents_own_names_for_a_height_are_one_scale() {
        let rank = |value: &str, label: &str| rank_of(&level(value, label, false));
        assert_eq!(rank("xhigh", "Extra High"), Some(5), "Codex's name and its value are one height");
        assert_eq!(rank("", "Extra-High"), rank("", "extra high"), "spaces, dashes and capitals do not make a level");
        assert_eq!(rank("false", "Off"), Some(0));
        assert_eq!(rank("max", "Max"), Some(6));
        assert_eq!(rank("", "Provider default"), None, "an agent's own choice has no height");
        assert!(is_own_choice(&level("", "Provider default", false)) && is_own_choice(&level("default", "Default", false)) && is_own_choice(&level("auto", "Auto", false)));
        assert!(!is_own_choice(&level("off", "Off", false)) && !is_own_choice(&level("high", "High", false)));
    }
}
