//! The welcome: shown once, when Cursio is first opened, and again from the
//! palette. It says what Cursio does, sets up the agents that are on this Mac
//! with a click each (what is changed is said, and kept as it was), and says
//! which keys work from anywhere, and what dictation will ask for.
//!
//! Nothing is changed before a click: opening the welcome only looks.

use crate::assets;
use crate::config::Config;
use crate::probe::{self, named};
use crate::settings_ui::describe_key;
use crate::speech::{self, Access};
use crate::theme::Theme;
use crate::welcome::{self, Agent, Entry, Standing};
use crate::widgets::{self, Kind};
use crate::workspace::round_button;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    ClickEvent, Context, Div, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

/// What the welcome asks of the window.
pub enum WelcomeEvent {
    /// It was read: it is not to be shown again by itself.
    Done,
    /// It was read, and the settings are to be opened.
    Settings,
    /// macOS is to be asked now for the microphone and speech recognition.
    AllowVoice,
}

impl EventEmitter<WelcomeEvent> for WelcomeView {}

const WIDTH: f32 = 560.0;

pub struct WelcomeView {
    focus: FocusHandle,
    theme: Theme,
    config: Config,
    entries: Vec<Entry>,
    /// What was said of what a click did to an agent, and whether it went wrong.
    said: Vec<(Agent, Vec<String>, bool)>,
    /// Whether macOS lets Cursio listen.
    access: Access,
    scroll: ScrollHandle,
}

impl WelcomeView {
    pub fn new(config: &Config, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let view = WelcomeView {
            focus: cx.focus_handle(),
            theme,
            config: config.clone(),
            entries: welcome::look(),
            said: Vec::new(),
            access: speech::access(),
            scroll: ScrollHandle::new(),
        };
        window.focus(&view.focus, cx);
        view
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme.appearance != theme.appearance {
            self.theme = theme;
            cx.notify();
        }
    }

    /// The keys of the config now.
    pub fn show(&mut self, config: &Config, cx: &mut Context<Self>) {
        self.config = config.clone();
        cx.notify();
    }

    /// What macOS said about the microphone may have changed.
    pub fn refresh_access(&mut self, cx: &mut Context<Self>) {
        let access = speech::access();
        if access != self.access {
            self.access = access;
            cx.notify();
        }
    }

    pub fn take_keyboard(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        window.focus(&self.focus, cx);
    }

    /// What the welcome says, for tests.
    pub fn describe(&self) -> String {
        let mut out = String::from("welcome: open\n");
        for entry in &self.entries {
            let standing = match &entry.standing {
                Standing::Absent => "not on this Mac".to_string(),
                Standing::Open => "can be set up".to_string(),
                Standing::Some(have, all) => format!("partly set up ({have} of {all})"),
                Standing::Untrusted => "set up, not trusted yet".to_string(),
                Standing::Old => "an older extension".to_string(),
                Standing::Done => format!("set up in {}", entry.place),
                Standing::Itself => "needs nothing".to_string(),
                Standing::Trouble(problem) => format!("trouble: {problem}"),
            };
            out.push_str(&format!("  {}: {standing}\n", entry.agent.title()));
            if let Some((_, lines, bad)) = self.said.iter().find(|(agent, ..)| *agent == entry.agent) {
                for line in lines {
                    out.push_str(&format!("    {}: {line}\n", if *bad { "trouble" } else { "said" }));
                }
            }
        }
        let config = &self.config;
        if config.voice.enabled {
            out.push_str(&format!(
                "  dictation: {}\n",
                match &self.access {
                    Access::Ready => "allowed".to_string(),
                    Access::Undecided => "macOS has not been asked yet".to_string(),
                    Access::Refused(why) => format!("refused: {why}"),
                }
            ));
        }
        out.push_str(&format!(
            "  keys: window {}, agents {}, dictation {}, screen {}\n",
            describe_key(config.hotkey.enabled, &config.hotkey.key),
            describe_key(!config.rail.key.trim().is_empty(), &config.rail.key),
            describe_key(config.voice.enabled, &config.voice.key),
            describe_key(config.region.enabled, &config.region.key),
        ));
        out
    }

    /// A click on an agent's button: it is set up, or what was set up is taken
    /// out again.
    fn act(&mut self, agent: Agent, take_out: bool, cx: &mut Context<Self>) {
        self.change(agent, take_out);
        self.entries = welcome::look();
        cx.notify();
    }

    /// A click on the button for all: every agent that can be set up is.
    fn set_up_all(&mut self, cx: &mut Context<Self>) {
        let todo: Vec<Agent> =
            self.entries.iter().filter(|entry| entry.standing.can_set_up()).map(|entry| entry.agent).collect();
        for agent in todo {
            self.change(agent, false);
        }
        self.entries = welcome::look();
        cx.notify();
    }

    /// Sets an agent up, or takes it out, and keeps what was said of it.
    fn change(&mut self, agent: Agent, take_out: bool) {
        let (lines, problem) = if take_out { welcome::take_out(agent) } else { welcome::set_up(agent) };
        self.said.retain(|(said_of, ..)| *said_of != agent);
        match problem {
            Some(problem) => {
                let mut lines = lines;
                lines.push(problem);
                self.said.push((agent, lines, true));
            }
            None => self.said.push((agent, lines, false)),
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(event.keystroke.key.as_str(), "escape" | "enter") {
            cx.emit(WelcomeEvent::Done);
            cx.stop_propagation();
        }
    }

    // ---- the pieces ----------------------------------------------------------

    fn section(&self, title: &'static str) -> Div {
        div()
            .flex_none()
            .pt(px(14.0))
            .pb(px(2.0))
            .text_size(px(11.5))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(self.theme.text_dim)
            .child(title.to_uppercase())
    }

    fn note(&self, text: impl Into<SharedString>) -> Div {
        div().flex_none().py(px(4.0)).text_size(px(12.0)).text_color(self.theme.text_dim).child(text.into())
    }

    fn rule(&self) -> Div {
        div().flex_none().h(px(1.0)).bg(self.theme.card_border)
    }

    /// One agent: what it is, how it stands, and a button when there is
    /// something to be done.
    fn agent_row(&self, ix: usize, entry: &Entry, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let agent = entry.agent;
        let (detail, color) = match &entry.standing {
            Standing::Absent => ("Not found on this Mac".to_string(), theme.text_dim),
            Standing::Open | Standing::Itself => (agent.gives().to_string(), theme.text_dim),
            Standing::Some(have, all) => (format!("{have} of {all} hooks are in; Set up adds the rest"), theme.text_dim),
            Standing::Untrusted => (
                "The hooks are in, but Codex does not trust them yet; Set up tells it to".to_string(),
                theme.text_dim,
            ),
            Standing::Old => ("An older Cursio's extension is there; Set up replaces it".to_string(), theme.text_dim),
            Standing::Done => (format!("Set up in {}", entry.place), theme.accent),
            Standing::Trouble(problem) => (problem.clone(), theme.danger),
        };
        let said = self.said.iter().find(|(said_of, ..)| *said_of == agent);
        let button = if entry.standing.can_set_up() {
            Some(named(
                widgets::button(("set-up", ix), "Set up", Kind::Primary, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.act(agent, false, cx))),
                move || format!("set-up-{}", probe::slug(agent.title(), String::new)),
            ))
        } else if entry.standing == Standing::Done {
            Some(named(
                widgets::button(("take-out", ix), "Take out", Kind::Quiet, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.act(agent, true, cx))),
                move || format!("take-out-{}", probe::slug(agent.title(), String::new)),
            ))
        } else {
            None
        };
        let dim = matches!(entry.standing, Standing::Absent);
        // Which program it is, by its logo.
        let face = match crate::mark::auto_logo(agent.title()) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(crate::rail::monogram(agent.title())),
        };
        div()
            .flex_none()
            .min_h(px(46.0))
            .py(px(7.0))
            .flex()
            .items_start()
            .gap(px(12.0))
            .child(
                div()
                    .pt(px(1.0))
                    .when(dim, |this| this.opacity(0.5))
                    .child(widgets::disc(28.0, crate::mark::auto_rgb(agent.title()), face, None, theme)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(if dim { theme.text_faint } else { theme.text })
                            .child(agent.title()),
                    )
                    .child(div().text_size(px(12.0)).text_color(color).child(SharedString::from(detail)))
                    .when_some(said, |column, (_, lines, bad)| {
                        column.children(lines.iter().map(|line| {
                            div()
                                .pt(px(2.0))
                                .text_size(px(11.0))
                                .text_color(if *bad { theme.danger } else { theme.text_dim })
                                .child(SharedString::from(line.clone()))
                        }))
                    }),
            )
            .when_some(button, |row, button| row.child(div().pt(px(1.0)).child(button)))
    }

    /// A key that works from anywhere, and what it does; a button, if there is
    /// something to be done about it.
    fn key_row(
        &self,
        title: &'static str,
        detail: impl Into<SharedString>,
        detail_color: gpui_kit::Hsla,
        on: bool,
        spec: &str,
        button: Option<gpui_kit::AnyElement>,
    ) -> Div {
        let theme = self.theme;
        div()
            .flex_none()
            .min_h(px(38.0))
            .py(px(4.0))
            .flex()
            .items_center()
            .gap(px(14.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(title),
                    )
                    .child(div().text_size(px(12.0)).text_color(detail_color).child(detail.into())),
            )
            .when_some(button, |row, button| row.child(button))
            .child(
                div()
                    .flex_none()
                    .h(px(26.0))
                    .min_w(px(84.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(widgets::RADIUS))
                    .bg(theme.chip)
                    .text_size(px(13.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(if on { theme.text } else { theme.text_faint })
                    .child(SharedString::from(if on { describe_key(true, spec) } else { "Off".to_string() })),
            )
    }
}

impl Focusable for WelcomeView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for WelcomeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        probe::forget();
        let theme = self.theme;
        let viewport = window.viewport_size();
        let height = (f32::from(viewport.height) * 0.9).min(720.0);
        let config = self.config.clone();

        // The agents that are here are rows; the others are told in one line.
        let entries = self.entries.clone();
        let mut agent_rows = Vec::new();
        let mut missing = Vec::new();
        for (ix, entry) in entries.iter().enumerate() {
            if entry.standing == Standing::Absent {
                missing.push(entry.agent.title());
                continue;
            }
            if !agent_rows.is_empty() {
                agent_rows.push(self.rule());
            }
            agent_rows.push(self.agent_row(ix, entry, cx));
        }
        let none_here = agent_rows.is_empty();
        // One click for all, when there is more than one to be done.
        let to_do = entries.iter().filter(|entry| entry.standing.can_set_up()).count();
        let missing_line = match (none_here, missing.is_empty()) {
            (true, _) => Some(
                "No coding agent was found on this Mac. Once one is installed, open this again from the palette."
                    .to_string(),
            ),
            (false, false) => Some(format!("Not found on this Mac: {}", missing.join(", "))),
            (false, true) => None,
        };

        // Dictation says what macOS says of the microphone, and asks for it
        // when a click says so: nothing is asked before.
        let asking = config.voice.enabled && self.access == Access::Undecided;
        let (dictation_detail, dictation_color) = match (&self.access, config.voice.enabled) {
            (Access::Refused(why), true) => (why.clone(), theme.danger),
            _ => ("Hold it and say it: the words are typed where the cursor is".to_string(), theme.text_dim),
        };
        let dictation = self.key_row(
            "Dictation",
            dictation_detail,
            dictation_color,
            config.voice.enabled,
            &config.voice.key,
            asking.then(|| {
                named(
                    widgets::button("welcome-allow", "Allow\u{2026}", Kind::Primary, theme)
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WelcomeEvent::AllowVoice))),
                    || "welcome-allow".to_string(),
                )
                .into_any_element()
            }),
        );
        let voice_note =
            asking.then_some("Allow asks macOS for the microphone and speech recognition now.");

        let body = div()
            .id("welcome-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(28.0))
            .pb(px(12.0))
            .flex()
            .flex_col()
            .child(self.section("Your agents"))
            .child(self.note(
                "Each one is a click. What is added goes into the agent's own settings, the file as it was is \
                 kept beside it, and Take out puts things back.",
            ))
            .children(agent_rows)
            .when_some(missing_line, |body, line| body.child(self.note(line)))
            .child(self.section("From anywhere"))
            .child(self.key_row(
                "Show Cursio",
                "Brings the window up, and sends it away again",
                theme.text_dim,
                config.hotkey.enabled,
                &config.hotkey.key,
                None,
            ))
            .child(self.rule())
            .child(self.key_row(
                "Answer agents",
                "Opens the card of the agent that waits for you most",
                theme.text_dim,
                !config.rail.key.trim().is_empty(),
                &config.rail.key,
                None,
            ))
            .child(self.rule())
            .child(dictation)
            .when_some(voice_note, |body, note| body.child(self.note(note)))
            .child(self.rule())
            .child(self.key_row(
                "Point at the screen",
                "Draw a frame round something: its picture goes on the line, for the agent to see",
                theme.text_dim,
                config.region.enabled,
                &config.region.key,
                None,
            ));

        div()
            .id("welcome")
            .key_context("Welcome")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px((f32::from(viewport.height) * 0.05).max(24.0)))
            .bg(theme.scrim)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            // The click that is not on the card does nothing: the first thing
            // a person sees is not to be lost by a stray click.
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(
                widgets::card(theme)
                    .w(px(WIDTH))
                    .max_w(gpui_kit::relative(0.94))
                    .max_h(px(height))
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        cx.stop_propagation();
                    }))
                    .child(
                        div()
                            .flex_none()
                            .px(px(28.0))
                            .pt(px(22.0))
                            .pb(px(12.0))
                            .flex()
                            .items_start()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(21.0))
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child("Welcome to Cursio"),
                                    )
                                    .child(
                                        div().text_size(px(12.5)).text_color(theme.text_dim).child(
                                            "A terminal that stays at hand. It follows your coding agents, and tells \
                                             you when one is waiting for you.",
                                        ),
                                    ),
                            )
                            .child(named(
                                round_button("welcome-close", assets::CLOSE, theme, 28.0)
                                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WelcomeEvent::Done))),
                                || "welcome-close".to_string(),
                            )),
                    )
                    .child(div().h(px(1.0)).flex_none().bg(theme.overlay_border))
                    .child(widgets::scrolling(body, &self.scroll))
                    .child(div().h(px(1.0)).flex_none().bg(theme.overlay_border))
                    .child(
                        div()
                            .h(px(56.0))
                            .flex_none()
                            .px(px(28.0))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_dim)
                                    .child("Later: palette, Welcome and Setup"),
                            )
                            .child(named(
                                widgets::button("welcome-settings", "Settings", Kind::Quiet, theme)
                                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WelcomeEvent::Settings))),
                                || "welcome-settings".to_string(),
                            ))
                            .child(named(
                                widgets::button(
                                    "welcome-done",
                                    "Done",
                                    if to_do < 2 { Kind::Primary } else { Kind::Secondary },
                                    theme,
                                )
                                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WelcomeEvent::Done))),
                                || "welcome-done".to_string(),
                            ))
                            .when(to_do >= 2, |footer| {
                                footer.child(named(
                                    widgets::button("welcome-all", "Set up all", Kind::Primary, theme)
                                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.set_up_all(cx))),
                                    || "welcome-all".to_string(),
                                ))
                            }),
                    ),
            )
    }
}
