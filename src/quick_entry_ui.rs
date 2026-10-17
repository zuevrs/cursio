//! The quick-entry bar: one field over every window, a chip that says who the words go to, and Return. It is a panel that takes the
//! keyboard and nothing else (`shell/quick.rs` opens it that way), so the app the user was in stays in front.
//!
//! The view decides nothing that a test could say alone (`quick_entry`: the target, the list, what a key does, what a send comes to) and
//! sends nothing: it tells the shell what was asked as a `QuickEvent`, and the shell answers with a note when something could not be sent.

use crate::design::{self, Surface as _, Tone};
use crate::probe;
use crate::quick_entry::{self, Act, Agent, Groups, Mods, Target};
use crate::rail::{self, Key, Look};
use crate::scale::px;
use crate::theme::{Theme, mix};
use crate::widgets::{self, Face};
use crate::workspace::glyph;
use crate::{assets, mark};
use gpui_kit::component::input::{Enter, Escape, InputEvent, Textarea, TextareaState};
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Render, StatefulInteractiveElement, Styled, Subscription, Window, div,
};

/// What the person asked of the bar.
#[derive(Clone, Debug, PartialEq)]
pub enum QuickEvent {
    /// Return, or the round button: the words, who they are for, and whether Cursio is to come forward on that agent (Command and Return).
    Send { target: Target, text: String, bring: bool },
    /// A digit, or a numbered button of the amber line: this choice of what the waiting agent asks.
    Choose { target: Target, option: usize },
    /// The bar goes away (Escape, a click outside, the keyboard going elsewhere); the words in it are kept as the draft.
    Close { text: String },
}

impl EventEmitter<QuickEvent> for QuickEntryView {}

/// How wide the card is inside, what its corners are, and the sizes of what is in it.
const RADIUS: f32 = 16.0;
const SIDE: f32 = 14.0;
const TEXT: f32 = 15.0;
const SEND: f32 = 28.0;

pub struct QuickEntryView {
    theme: Theme,
    field: Entity<TextareaState>,
    /// Who can be sent to, as the shell last said; `faces` are the same agents as the rail has them, for their tiles.
    agents: Vec<Agent>,
    faces: Vec<rail::Agent>,
    recent: Vec<Key>,
    project: Option<String>,
    /// The target that was picked in the list; none while the person has not picked, and then the default is used.
    picked: Option<Target>,
    /// The list under the card, and the row of it that is lit.
    list: Option<usize>,
    /// One line the shell said when it could not send.
    note: Option<String>,
    placeholder: String,
    /// The panel has had the keyboard at least once: only then does losing it close the bar.
    seen_active: bool,
    scripted: bool,
    _subscriptions: Vec<Subscription>,
}

impl Focusable for QuickEntryView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl QuickEntryView {
    pub fn new(theme: Theme, scripted: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, quick_entry::MOST_LINES).submit_on_enter(true));
        let placeholder = Target::NewChat { project: None }.placeholder();
        field.update(cx, |field, cx| field.set_placeholder(placeholder.clone(), window, cx));
        let subscriptions = vec![
            // A change of what is written changes the round button and how tall the field is.
            cx.subscribe_in(&field, window, |this, _, _: &InputEvent, _, cx| {
                this.note = None;
                cx.notify();
            }),
            // The keyboard going elsewhere (another app, a click on another window) puts the bar away. A scripted window has no
            // keyboard to lose, and one that never had it (the system had not given it yet) is not one that lost it.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.seen_active = true;
                } else if this.seen_active && !this.scripted {
                    let text = this.text(cx);
                    cx.emit(QuickEvent::Close { text });
                }
            }),
        ];
        // The keyboard is the field's once the window has been made: the panel is key, and nothing has yet been given focus in it.
        cx.defer_in(window, |this, window, cx| {
            let focus = this.field.focus_handle(cx);
            window.focus(&focus, cx);
        });
        QuickEntryView {
            theme,
            field,
            agents: Vec::new(),
            faces: Vec::new(),
            recent: Vec::new(),
            project: None,
            picked: None,
            list: None,
            note: None,
            placeholder,
            seen_active: false,
            scripted,
            _subscriptions: subscriptions,
        }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            cx.notify();
        }
    }

    /// Who can be sent to now. The target the person picked stays while its agent is there; the default follows what waits.
    pub fn set_agents(
        &mut self,
        agents: Vec<Agent>,
        faces: Vec<rail::Agent>,
        recent: Vec<Key>,
        project: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.agents = agents;
        self.faces = faces;
        self.recent = recent;
        self.project = project;
        self.sync_placeholder(window, cx);
        cx.notify();
    }

    /// The words that were kept from the last time, put in the field.
    pub fn preset(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_value(text, window, cx));
    }

    /// Types, as the input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.insert(text.to_string(), window, cx));
    }

    /// What the shell says when it could not send: one line, and the words stay.
    pub fn say(&mut self, note: String, cx: &mut Context<Self>) {
        self.note = Some(note);
        cx.notify();
    }

    pub fn text(&self, cx: &App) -> String {
        self.field.read(cx).value().to_string()
    }

    fn is_empty(&self, cx: &App) -> bool {
        self.text(cx).trim().is_empty()
    }

    /// Who the words go to now: what was picked, while it is still there, else the default.
    pub fn target(&self) -> Target {
        if let Some(picked) = &self.picked {
            match picked.pane() {
                None => {
                    // A chat or a task is always there; the project it names is the one that is in front now.
                    return match picked {
                        Target::NewChat { .. } => Target::NewChat { project: self.project.clone() },
                        other => other.clone(),
                    };
                }
                Some(pane) => {
                    if let Some(agent) = self.agents.iter().find(|agent| &agent.pane == pane) {
                        return Target::of(agent);
                    }
                }
            }
        }
        quick_entry::default_target(&self.agents, &self.recent, self.project.as_deref())
    }

    fn groups(&self) -> Groups {
        quick_entry::groups(&self.agents, &self.recent, self.project.as_deref())
    }

    /// For a script: what the bar shows, a line each.
    pub fn report(&self, cx: &App) -> String {
        let target = self.target();
        let mut out = format!("target: {}\n", target.label());
        if let Some(place) = target.place() {
            out.push_str(&format!("place: {place}\n"));
        }
        match &target {
            Target::Waiting { ask, choices, words, .. } => {
                out.push_str(&format!("waiting: {ask}\n"));
                for (n, choice) in choices.iter().enumerate() {
                    out.push_str(&format!("choice {}: {choice}\n", n + 1));
                }
                out.push_str(&format!("words: {}\n", if *words { "answer" } else { "refused" }));
            }
            _ => out.push_str("waiting: no\n"),
        }
        let text = self.text(cx);
        out.push_str(&format!("placeholder: {}\n", self.placeholder));
        out.push_str(&format!("text: {}\n", text.replace('\n', "\\n")));
        out.push_str(&format!("lines: {}\n", text.split('\n').count().clamp(1, quick_entry::MOST_LINES)));
        match self.list {
            Some(lit) => out.push_str(&format!("list: open, lit {lit}\n")),
            None => out.push_str("list: shut\n"),
        }
        for (ix, row) in self.groups().rows().iter().enumerate() {
            out.push_str(&format!("row {ix}: {}\n", row.label()));
        }
        out.push_str(&format!("note: {}\n", self.note.as_deref().unwrap_or("none")));
        out
    }

    fn sync_placeholder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.target().placeholder();
        if wanted != self.placeholder {
            self.placeholder = wanted.clone();
            self.field.update(cx, |field, cx| field.set_placeholder(wanted, window, cx));
        }
    }

    fn pick(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        self.picked = Some(target);
        self.list = None;
        self.note = None;
        self.sync_placeholder(window, cx);
        let focus = self.field.focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    fn open_list(&mut self, cx: &mut Context<Self>) {
        let rows = self.groups().rows();
        let current = self.target();
        let lit = rows.iter().position(|row| *row == current).unwrap_or(0);
        self.list = Some(lit);
        cx.notify();
    }

    fn toggle_list(&mut self, cx: &mut Context<Self>) {
        if self.list.is_some() {
            self.list = None;
            cx.notify();
        } else {
            self.open_list(cx);
        }
    }

    fn send(&mut self, bring: bool, cx: &mut Context<Self>) {
        let (target, text) = (self.target(), self.text(cx));
        cx.emit(QuickEvent::Send { target, text, bring });
    }

    fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            Act::Send { bring } => self.send(bring, cx),
            Act::OpenList => self.open_list(cx),
            Act::CloseList => {
                self.list = None;
                cx.notify();
            }
            Act::Move(by) => {
                let count = self.groups().rows().len() as i32;
                if let Some(lit) = self.list.filter(|_| count > 0) {
                    self.list = Some((lit as i32 + by).clamp(0, count - 1) as usize);
                    cx.notify();
                }
            }
            Act::PickRow => {
                let rows = self.groups().rows();
                if let Some(row) = self.list.and_then(|lit| rows.get(lit)).cloned() {
                    self.pick(row, window, cx);
                }
            }
            Act::Choose(option) => {
                let target = self.target();
                cx.emit(QuickEvent::Choose { target, option });
            }
            Act::Close => {
                let text = self.text(cx);
                cx.emit(QuickEvent::Close { text });
            }
            Act::Newline | Act::Pass => {}
        }
    }

    /// A key, as `quick_entry::key` has it. Whether the bar took it: what it takes is not also done by the field.
    fn press(&mut self, key: &str, mods: Mods, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let act = quick_entry::key(key, mods, self.is_empty(cx), self.list.is_some(), &self.target());
        if matches!(act, Act::Pass | Act::Newline) {
            return false;
        }
        cx.stop_propagation();
        self.act(act, window, cx);
        true
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let held = &event.keystroke.modifiers;
        let mods = Mods { cmd: held.platform, shift: held.shift, alt: held.alt, ctrl: held.control };
        self.press(&event.keystroke.key, mods, window, cx);
    }

    // ---- drawing --------------------------------------------------------------------------------------------------------

    /// The tile of what a row is for: an agent's own, or a quiet one with a picture for what starts something new.
    fn tile(&self, target: &Target, size: f32) -> AnyElement {
        let theme = self.theme;
        let agent = target.pane().and_then(|pane| self.faces.iter().find(|face| &face.key == pane));
        match (agent, target) {
            (Some(agent), _) => {
                let face = match (agent.mark.glyph_path(), agent.logo()) {
                    (Some(path), _) => Face::Glyph(path),
                    (None, Some(path)) => Face::Logo(path),
                    (None, None) => Face::Initials(agent.monogram()),
                };
                mark::tile_with(size, agent.tint(), face, None, theme, || div().into_any_element()).into_any_element()
            }
            (None, Target::NewTask) => quiet_tile(assets::SQUARE_PEN, size, theme),
            (None, _) => quiet_tile(assets::CHAT, size, theme),
        }
    }

    fn state_words(&self, target: &Target) -> Option<String> {
        let agent = self.agents.iter().find(|agent| Some(&agent.pane) == target.pane())?;
        Some(match agent.look {
            Look::Waiting => format!("Waiting {}", rail::brief(agent.secs)),
            Look::Working => "Working".to_string(),
            Look::Done => "Done".to_string(),
            Look::Error => "Failed".to_string(),
            Look::Idle => "Idle".to_string(),
        })
    }

    /// The one amber line of a target that waits: what it asks, and its choices as small numbered buttons.
    fn asking(&self, target: &Target, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Target::Waiting { name, ask, choices, .. } = target else {
            return None;
        };
        let theme = self.theme;
        let strip = mix(theme.overlay, theme.waiting, 0.14);
        let buttons = choices.iter().take(9).enumerate().map(|(ix, choice)| {
            let n = ix + 1;
            let (rest, lit) = (mix(strip, theme.waiting, 0.16), mix(strip, theme.waiting, 0.30));
            let button = div()
                .id(("quick-entry-choice", n))
                .flex_none()
                .h(px(22.0))
                .px(px(8.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .rounded(px(design::R_SMALL))
                .bg(rest)
                .hover(move |style| style.bg(lit))
                .cursor_pointer()
                .text_size(px(12.0))
                .text_color(theme.text)
                .child(div().text_color(theme.text_dim).child(n.to_string()))
                .child(choice.clone())
                .on_click(cx.listener(move |this, _, _, cx| {
                    let target = this.target();
                    cx.emit(QuickEvent::Choose { target, option: ix });
                }));
            probe::named(button, || format!("quick-entry-choice-{n}"))
        });
        Some(
            div()
                .w_full()
                .px(px(SIDE))
                .py(px(8.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .bg(strip)
                .child(widgets::dot(theme.waiting, 8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.0))
                        .text_color(theme.warn)
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("{name} asks: {ask}"))),
                )
                .children(buttons)
                .into_any_element(),
        )
    }

    fn chip(&self, target: &Target, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let chip = div()
            .id("quick-entry-target")
            .flex_none()
            .h(px(28.0))
            .pl(px(4.0))
            .pr(px(8.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .rounded(px(design::R_CONTROL))
            .hover_tone(&theme, Tone::Floating)
            .pressed_tone(&theme, Tone::Floating)
            .when(self.list.is_some(), |this| this.selected_tone(&theme, Tone::Floating))
            .cursor_pointer()
            .child(self.tile(target, 20.0))
            .child(div().text_size(px(13.0)).text_color(theme.text).font_weight(FontWeight::MEDIUM).child(target.label()))
            .when_some(target.place().map(str::to_string), |this, place| {
                this.child(div().text_size(px(12.0)).text_color(theme.text_dim).child(place))
            })
            .child(glyph(assets::CHEVRON_DOWN, 12.0, theme.text_dim))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_list(cx)));
        probe::named(chip, || "quick-entry-target".to_string()).into_any_element()
    }

    fn send_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let fills = design::primary(&theme);
        let lit = !self.is_empty(cx);
        let rest = if lit { fills.fill } else { mix(theme.chip, theme.text, 0.07) };
        let ink = if lit { fills.ink } else { theme.text_dim };
        let button = div()
            .id("quick-entry-send")
            .flex_none()
            .size(px(SEND))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(rest)
            .when(lit, |this| this.cursor_pointer().hover(move |style| style.bg(fills.hover)))
            .child(glyph(assets::SEND, 14.0, ink))
            .on_click(cx.listener(|this, _, _, cx| this.send(false, cx)));
        probe::named(button, || "quick-entry-send".to_string()).into_any_element()
    }

    fn list_view(&self, target: &Target, lit: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let groups = self.groups();
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut at = 0usize;
        for (heading, group) in [("Waiting for you", &groups.waiting), ("Running or idle", &groups.running), ("Start new", &groups.fresh)] {
            if group.is_empty() {
                continue;
            }
            rows.push(
                div()
                    .px(px(SIDE + 8.0))
                    .pt(px(8.0))
                    .pb(px(4.0))
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .font_weight(FontWeight::MEDIUM)
                    .child(heading)
                    .into_any_element(),
            );
            for row in group {
                let ix = at;
                at += 1;
                let current = row == target;
                let mut line = div()
                    .id(("quick-entry-row", ix))
                    .mx(px(6.0))
                    .h(px(36.0))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .rounded(px(design::R_CONTROL))
                    .cursor_pointer()
                    .when(ix == lit, |this| this.selected_tone(&theme, Tone::Floating))
                    .when(ix != lit, |this| this.hover_tone(&theme, Tone::Floating))
                    .child(self.tile(row, 24.0))
                    .child(div().flex_none().text_size(px(14.0)).text_color(theme.text).child(row.label()));
                if let Some(place) = row.place() {
                    line = line.child(div().flex_none().text_size(px(12.0)).text_color(theme.text_dim).child(place.to_string()));
                }
                let aside = match row {
                    Target::Waiting { ask, .. } => Some(ask.clone()),
                    other => self.state_words(other),
                };
                line = line.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_right()
                        .text_size(px(12.0))
                        .text_color(if row.waits() { theme.warn } else { theme.text_dim })
                        .child(aside.unwrap_or_default()),
                );
                if current {
                    line = line.child(glyph(assets::CHECK, 14.0, theme.text_dim));
                }
                let pick = row.clone();
                let line = line.on_click(cx.listener(move |this, _, window, cx| this.pick(pick.clone(), window, cx)));
                rows.push(probe::named(line, || format!("quick-entry-target-{ix}")).into_any_element());
            }
        }
        let list = div()
            .id("quick-entry-list")
            .w_full()
            .max_h(px(quick_entry::LIST_MOST as f32))
            .overflow_y_scroll()
            .pb(px(6.0))
            .rounded(px(RADIUS))
            .bg(design::fill(&theme, Tone::Floating))
            .shadow(cast(&theme))
            .children(rows);
        probe::named(list, || "quick-entry-list".to_string()).into_any_element()
    }
}

/// A tile with a picture on the quiet colour, for what is not an agent.
fn quiet_tile(path: &'static str, size: f32, theme: Theme) -> AnyElement {
    div()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(if size <= 24.0 { design::R_SMALL } else { design::R_CONTROL }))
        .bg(widgets::quiet_tile(theme))
        .child(glyph(path, size * 0.58, theme.text_dim))
        .into_any_element()
}

/// What the card and the list cast: the soft shadow of what floats, kept inside the window's margin.
fn cast(theme: &Theme) -> Vec<gpui_kit::BoxShadow> {
    let dark = theme.appearance == crate::theme::Appearance::Dark;
    let (near, far) = if dark { (0.34, 0.30) } else { (0.08, 0.16) };
    [(1.0, 2.0, near), (4.0, 12.0, far)]
        .into_iter()
        .map(|(down, blur, alpha)| gpui_kit::BoxShadow {
            color: gpui_kit::hsla(0.0, 0.0, 0.0, alpha),
            offset: gpui_kit::point(px(0.0), px(down)),
            blur_radius: px(blur),
            spread_radius: px(0.0),
            inset: false,
        })
        .collect()
}

impl Render for QuickEntryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let target = self.target();
        // What is written decides how tall the field is: one line to five, as the text has lines.
        let lines = self.text(cx).split('\n').count().clamp(1, quick_entry::MOST_LINES);
        let hint = match (&self.note, &target) {
            (Some(note), _) => div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.warn).child(note.clone()),
            (None, _) => div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .child("Return send, \u{2318}Return send and open"),
        };
        let field = probe::named(
            div()
                .w_full()
                .px(px(SIDE))
                .min_h(px(quick_entry::field_height(lines) as f32))
                .child(
                    Textarea::new(&self.field)
                        .appearance(false)
                        .bordered(false)
                        .xsmall()
                        .text_size(px(TEXT))
                        .line_height(px(quick_entry::LINE as f32)),
                ),
            || "quick-entry-field".to_string(),
        );
        let card = div()
            .w_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(RADIUS))
            .bg(design::fill(&theme, Tone::Floating))
            .shadow(cast(&theme))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(self.asking(&target, cx))
            .child(
                div()
                    .w_full()
                    .pt(px(12.0))
                    .pb(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(field)
                    .child(
                        div()
                            .w_full()
                            .px(px(8.0))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(self.chip(&target, cx))
                            .child(hint)
                            .child(self.send_button(cx)),
                    ),
            );
        let card = probe::named(card, || "quick-entry-card".to_string());
        let column = div()
            .absolute()
            .left(px(quick_entry::MARGIN as f32))
            .top(px(quick_entry::MARGIN as f32))
            .w(px(quick_entry::WIDTH as f32))
            .flex()
            .flex_col()
            .gap(px(quick_entry::GAP as f32))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                let text = this.text(cx);
                cx.emit(QuickEvent::Close { text });
            }))
            .child(card)
            .when_some(self.list, |this, lit| this.child(self.list_view(&target, lit, cx)));
        div()
            .size_full()
            .relative()
            // Return and Escape are actions of the field, and actions are dispatched before the listeners of keys: they are asked
            // before the field is, or it would take them for a new line or for nothing. The arrows and Tab are not the field's
            // (`app::field_keys` takes them from it), and the window root's Tab is taken away in this context (`app::bind_keys`).
            .key_context("QuickEntry")
            .capture_action(cx.listener(|this, action: &Enter, window, cx| {
                let mods = Mods { cmd: action.secondary, shift: action.shift, ..Mods::default() };
                this.press("enter", mods, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                this.press("escape", Mods::default(), window, cx);
            }))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.on_key(event, window, cx)))
            .child(column)
    }
}
