//! What a conversation shows while it goes back to a session of an earlier time, and when it cannot.
//!
//! An agent that is asked for an old session takes a moment (the program that held it may be on its way out), may fail, and may
//! take it without telling what was said in it. None of those is an empty conversation, and an empty one says nothing of why: this
//! draws each as what it is, in the place of the greeting, with the way out where there is one. What a state is, is decided by
//! `state_of`, from what the program told (`chat::ChatLog`); `States` is the view that draws it over the list of messages.
//!
//! A conversation that is new and empty is the one place where this takes the greeting over: it says what the conversation has (the
//! agent, the branch, what Cursio's tools give it) and offers four things to begin with, each one click from being said.

use crate::chat::{ChatLog, Input, Item};
use crate::config::ChatTools;
use crate::design::{self, Surface as _, Tone};
use crate::probe::{forget_named, named};
use crate::sessions::{self, Product};
use crate::terminal::Terminal;
use crate::theme::Theme;
use crate::widgets;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Div, Entity, EventEmitter, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div,
};

// The scale that chat_ui sets the conversation on, so that these stand in its rhythm.
const S1: f32 = 4.0;
const S2: f32 = 8.0;
const S3: f32 = 12.0;
const S4: f32 = 16.0;
const S5: f32 = 24.0;
const META: f32 = 12.0;
const ROW: f32 = 13.0;
const PROSE: f32 = 14.0;
/// How many lines of what the program printed the fold of a failure holds.
const MOST_DETAILS: usize = 8;
/// How long a line of it is, in characters.
const DETAIL_LINE: usize = 200;
/// The words a window is told while a session is waited for, by which they are known.
const WAITING: &str = "waiting for the program";

/// What the conversation is in, as far as going back to a session goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Nothing to say: the conversation as it is, or the greeting of a new one.
    Plain,
    /// The agent is being asked for the session; what it waits for, when it says (the program that has it open).
    Loading { waiting: Option<String> },
    /// The agent could not go back to it: what went wrong, in words, and what the program printed besides.
    Failed { words: String, details: Vec<String> },
    /// The agent went back to it and does not show what was said in it. `only_resumed`: it can only go on from a session, never
    /// tell what was said (it takes `session/resume` and not `session/load`).
    Silent { only_resumed: bool },
    /// A conversation that was to go back to a session and began a new one, because the id of the old one was not known: nothing
    /// is covered, and one quiet line says why it is empty.
    Anew,
}

/// Whether anything of the conversation itself is there: a note is not.
fn said_nothing(log: &ChatLog) -> bool {
    log.items.iter().all(|item| matches!(item, Item::Note { .. }))
}

/// What the conversation is in. `content` is whether the session is known to have something in it, where that could be found out
/// (its file, on this computer): without it, an agent that told nothing of a session may have had nothing to tell. `anew` is
/// whether the pane was switched to a conversation that begins anew, for want of a session to go back to.
pub fn state_of(log: &ChatLog, content: Option<bool>, anew: bool) -> State {
    // Asked for a session, and not up yet: the first thing the program says carries the session that was asked for, and a new
    // session is not known until the agent has begun it.
    if !log.ready && log.session.is_some() && !log.login {
        if log.over {
            let (words, details) = failure_of(log);
            return State::Failed { words, details };
        }
        let waiting = log.items.iter().rev().find_map(|item| match item {
            Item::Note { text, bad: false } if text.contains(WAITING) => Some(text.clone()),
            _ => None,
        });
        return State::Loading { waiting };
    }
    if let Some((loaded, told)) = log.resumed
        && log.ready
        && !log.over
        && said_nothing(log)
    {
        // An agent that only goes on from a session shows nothing of it, whatever it had; one that loads it and tells nothing is
        // taken at its word where the session had nothing in it.
        if !loaded || (told == 0 && content == Some(true)) {
            return State::Silent { only_resumed: !loaded };
        }
    }
    if anew && log.ready && !log.over && log.items.is_empty() {
        return State::Anew;
    }
    State::Plain
}

/// What went wrong, in words, and the lines the program printed with it: the last failure that was told, and the quiet note that
/// follows it (the program tells both, one after the other, when it could not come up).
fn failure_of(log: &ChatLog) -> (String, Vec<String>) {
    let Some(at) = log.items.iter().rposition(|item| matches!(item, Item::Note { bad: true, .. })) else {
        return ("it stopped before it was up".to_string(), Vec::new());
    };
    let words = match &log.items[at] {
        Item::Note { text, .. } => failure_words(text, log.session.as_deref()),
        _ => String::new(),
    };
    let details = match log.items.get(at + 1) {
        Some(Item::Note { text, bad: false }) => text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .take(MOST_DETAILS)
            .map(|line| line.chars().take(DETAIL_LINE).collect())
            .collect(),
        _ => Vec::new(),
    };
    (words, details)
}

/// What a failure says, as a person reads it: without the program's own prefix, and without the id of the session, which what
/// is drawn is about already. `Internal error (the reason)` is the name of a code and then the reason: the reason is what is said.
pub fn failure_words(raw: &str, session: Option<&str>) -> String {
    let text = raw.trim();
    let text = text.strip_prefix("no session: ").unwrap_or(text);
    let text = text.strip_prefix("Internal error (").and_then(|rest| rest.strip_suffix(')')).unwrap_or(text);
    let mut text = text.trim().to_string();
    if let Some(id) = session.filter(|id| !id.is_empty()) {
        for tail in [format!(": {id}"), format!(" ({id})"), format!(" {id}")] {
            if let Some(shorter) = text.strip_suffix(&tail) {
                text = shorter.trim_end().to_string();
            }
        }
    }
    text
}

/// The words of the card of a failure.
pub fn failure_line(words: &str) -> String {
    format!("It could not go back to this session: {words}")
}

/// The words that say the agent shows nothing of the session, which it remembers.
pub fn silent_line(who: &str) -> String {
    let who = if who.is_empty() { "The agent" } else { who };
    format!("{who} does not show the earlier messages, but it remembers them")
}

/// The one quiet line of a conversation that began anew, for want of the id of the session it came from.
pub fn anew_line(who: &str) -> String {
    let who = if who.is_empty() { "The agent" } else { who };
    format!("{who} began a new conversation: the earlier one was not known by its id.")
}

/// How many conversation items have arrived so far during a session replay, and the total expected when known.
pub fn loading_counts(log: &ChatLog) -> (usize, Option<u64>) {
    let loaded = log.items.iter().filter(|item| !matches!(item, Item::Note { .. })).count();
    (loaded, log.loading_total)
}

/// The words shown on the loading screen while a session is being replayed.
pub fn loading_words(waiting: Option<&str>, loaded: usize, total: Option<u64>) -> String {
    match waiting {
        Some(waiting) if !waiting.trim().is_empty() => format!("Taking a little while... ({})", capitalised(waiting.trim())),
        _ if loaded > 0 => match total.filter(|&total| total >= loaded as u64) {
            Some(total) => format!("Loading {} of {}", crate::chat::grouped(loaded as u64), crate::chat::grouped(total)),
            None => format!("Loading {}", crate::chat::grouped(loaded as u64)),
        },
        _ => "Loading chat".to_string(),
    }
}

/// What a state is, in a line, for a test to read.
pub fn describe(state: &State, who: &str) -> String {
    match state {
        State::Plain => "plain".to_string(),
        State::Loading { waiting: Some(waiting) } => format!("loading: {waiting}"),
        State::Loading { waiting: None } => "loading".to_string(),
        State::Failed { words, details } => format!("failed: {} [{} lines]", failure_line(words), details.len()),
        State::Silent { .. } => format!("silent: {}", silent_line(who)),
        State::Anew => format!("new: {}", anew_line(who)),
    }
}

// ---- the empty conversation: what it has, and what to begin with ------------------------------------------------------

/// One thing to begin with, offered as a chip. `name` is how a script knows the chip (`chat-state-starter-NAME`), `label` what it
/// says, `prompt` what the agent is told when it is clicked: one line, as a person would type it. `browser` is whether it asks the
/// agent to use Cursio's browser, which a chat has only where its tools are on and are not for looking alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Starter {
    pub name: &'static str,
    pub label: &'static str,
    pub prompt: &'static str,
    pub browser: bool,
}

/// What a new conversation offers to begin with, in the order of the chips.
pub const STARTERS: [Starter; 4] = [
    Starter {
        name: "explain",
        label: "Explain this project",
        prompt: "Explain this project: what it is for, how the code is laid out, and how to build, run and test it.",
        browser: false,
    },
    Starter {
        name: "review",
        label: "Review uncommitted changes",
        prompt: "Review my uncommitted changes (git status and git diff): point out bugs, risks and anything that could be simpler.",
        browser: false,
    },
    Starter {
        name: "tests",
        label: "Fix failing tests",
        prompt: "Run the tests, find the ones that fail, work out why, and fix them.",
        browser: false,
    },
    Starter {
        name: "browser",
        label: "Open localhost in Browser",
        prompt: "Open localhost in Cursio's browser (start the dev server first if nothing is running there) and tell me what you see.",
        browser: true,
    },
];

impl Starter {
    /// What the agent is told when the chip is clicked.
    pub fn said(&self) -> Input {
        Input::Say { text: self.prompt.to_string(), files: Vec::new() }
    }

    /// Whether a chat whose tools are at `level` can do what the chip asks: the browser is there at the level of the panes and
    /// above, not for looking alone, and not at all where the tools are off.
    pub fn possible(&self, level: ChatTools) -> bool {
        !self.browser || matches!(level, ChatTools::Panes | ChatTools::All)
    }
}

/// One thing the conversation has, said in a word or two on a small label. `on` is whether it is there: what is not is quieter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pill {
    /// How a script knows it (`chat-state-pill-NAME`).
    pub name: &'static str,
    pub text: String,
    pub on: bool,
}

/// How long a branch is said, in characters, before it is cut.
const MOST_BRANCH: usize = 28;

/// A value that is cut where it is long, with an ellipsis.
fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(most.saturating_sub(1)).collect();
    cut.push('\u{2026}');
    cut
}

/// The pills of an empty conversation: the agent (and its model, once it says which), the branch of the folder it works in, and what
/// Cursio's tools give it. The words are plain: a picture that stands for a branch is a glyph that a font may not have.
pub fn pills(who: &str, model: Option<&str>, branch: Option<&str>, tools: ChatTools) -> Vec<Pill> {
    let who = if who.is_empty() { "The agent" } else { who };
    let mut pills = vec![Pill {
        name: "agent",
        text: match model.filter(|model| !model.is_empty()) {
            Some(model) => format!("{who} \u{b7} {model}"),
            None => who.to_string(),
        },
        on: true,
    }];
    if let Some(branch) = branch.filter(|branch| !branch.is_empty()) {
        pills.push(Pill { name: "branch", text: format!("Branch {}", cut(branch, MOST_BRANCH)), on: true });
    }
    let (mcp, browser) = match tools {
        ChatTools::None => ("MCP: off", "Browser: off"),
        ChatTools::Read => ("MCP: read only", "Browser: read only"),
        ChatTools::Panes => ("MCP: panes", "Browser: on"),
        ChatTools::All => ("MCP: all", "Browser: on"),
    };
    let on = tools != ChatTools::None;
    pills.push(Pill { name: "mcp", text: mcp.to_string(), on });
    pills.push(Pill { name: "browser", text: browser.to_string(), on });
    pills
}

/// The model the agent says it is using, when it says.
fn model_of(log: &ChatLog) -> Option<&str> {
    log.settings.iter().find(|setting| setting.category == "model").map(|setting| setting.current_name()).filter(|name| !name.is_empty())
}

/// Whether the room above the field has nothing in it yet and nothing else is told of it: the conversation is up, and nothing was
/// said in it. That is what `chat_ui` greets, and what `States` offers a start from in its place.
pub fn is_fresh(log: &ChatLog, state: &State) -> bool {
    matches!(state, State::Plain | State::Anew) && log.ready && !log.over && log.items.is_empty()
}

/// What is said under the chips when a starter could not be sent, for the two reasons that the field (`chat_ui`) gives too. The
/// conversation gets no note for it: a note would end the empty room, and the chips with it.
const NOT_SENT_RECONNECTING: &str = "Not sent: reconnecting. Try again when it is back.";
const NOT_SENT_SIGNING_IN: &str = "Not sent: the agent is signing in.";
/// What is said to a person who clicked a starter that needs Cursio's browser, in a chat that does not have it.
const BROWSER_OFF: &str = "The agent needs Cursio's tools to use the browser: turn them on in Settings, under Tools.";

/// What the colours of the conversation are, which `chat_ui` decides: the quiet words and the red of a failure.
#[derive(Clone, Copy)]
pub struct Look {
    pub theme: Theme,
    pub dim: gpui_kit::Hsla,
    pub red: gpui_kit::Hsla,
}

/// What the person chose in a state that has a way out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The same session, in the agent's own screen.
    Terminal,
    /// A conversation that is new, in the place of this one.
    NewChat,
}

impl EventEmitter<Way> for States {}

/// The view over the list of messages that draws a state, when there is one.
pub struct States {
    terminal: Entity<Terminal>,
    look: Look,
    mono: SharedString,
    /// Whether the agent is on this computer, where the files of its sessions are.
    local: bool,
    /// Whether the session has something in it, as its file says (once it was looked at), and whether it is being looked at.
    content: Option<bool>,
    looking: bool,
    /// Whether what the program printed is open under the failure.
    open: bool,
    /// What Cursio's tools give the agent of this chat: the level the config said when the chat began (what a chat that runs keeps).
    tools: ChatTools,
    /// The folder the branch was read for, and the branch (none for a folder that is no repository): read once while the room is empty.
    around: Option<(String, Option<String>)>,
    /// Whether a starter was sent: a second click before the program has answered it would say it twice.
    sent: bool,
    /// What is said under the chips: why a starter was not sent, or why it cannot be.
    trouble: Option<&'static str>,
    _subscriptions: Vec<Subscription>,
}

/// The room of a wait, in the middle of whatever it is laid over: the tile of the agent, and under it a turning spinner and what is
/// being waited for. The conversation draws it while a session is asked for (`States::loading`); the window draws it as the card of a
/// pane that is switched between its two forms (`workspace/switch_cover.rs`), so that one calm card follows the other. `name` and
/// `spin` are how a script and the spinner's own motion know this one.
pub(crate) fn waiting_room(tile: Div, words: SharedString, look: Look, name: &'static str, spin: &'static str) -> Div {
    let Look { theme, dim, .. } = look;
    named(
        States::centred().child(tile).child(
            div()
                .flex()
                .items_center()
                .gap(px(S2))
                .text_size(px(PROSE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(widgets::spinner(12.0, dim, spin))
                .child(words),
        ),
        move || name.to_string(),
    )
}

impl States {
    pub fn new(terminal: Entity<Terminal>, look: Look, mono: SharedString, local: bool, cx: &mut Context<Self>) -> States {
        let subscriptions = vec![cx.observe(&terminal, |this, _, cx| {
            this.find_out(cx);
            this.look_around(cx);
            if !this.fresh(cx) {
                (this.sent, this.trouble) = (false, None);
            }
            cx.notify();
        })];
        let tools = crate::app::reloaded_config().chat_tools;
        let mut states = States {
            terminal,
            look,
            mono,
            local,
            content: None,
            looking: false,
            open: false,
            tools,
            around: None,
            sent: false,
            trouble: None,
            _subscriptions: subscriptions,
        };
        states.find_out(cx);
        states.look_around(cx);
        states
    }

    /// The level of the tools, which the tests fix: the config is the one of the person who runs them.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn set_tools(&mut self, tools: ChatTools) {
        self.tools = tools;
    }

    pub fn set_look(&mut self, look: Look, cx: &mut Context<Self>) {
        self.look = look;
        cx.notify();
    }

    fn state(&self, cx: &App) -> State {
        let terminal = self.terminal.read(cx);
        terminal.chat().map_or(State::Plain, |log| state_of(log, self.content, terminal.began_anew()))
    }

    /// Whether something is drawn here that is in the place of the greeting: a state, or the empty room that offers a start.
    pub fn covers(&self, cx: &App) -> bool {
        !matches!(self.state(cx), State::Plain | State::Anew) || self.fresh(cx)
    }

    /// Whether the conversation is empty and nothing else is told of it (see `is_fresh`): the room that is drawn here then.
    fn fresh(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| is_fresh(log, &self.state(cx)))
    }

    /// Whether what is drawn here is all that is shown, the list of messages not being: while the session is asked for (what the
    /// agent tells of it as it goes is not shown before it is all there), and when it could not be had.
    pub fn hides_the_list(&self, cx: &App) -> bool {
        matches!(self.state(cx), State::Loading { .. } | State::Failed { .. })
    }

    /// The state, in a line, for a test to read.
    pub fn line(&self, cx: &App) -> String {
        let state = self.state(cx);
        let (who, loaded, total) = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| {
                let (loaded, total) = loading_counts(log);
                (log.who.clone(), loaded, total)
            })
            .unwrap_or_default();
        if let State::Loading { waiting: None } = &state
            && loaded > 0
        {
            return format!("loading: {}", loading_words(None, loaded, total));
        }
        describe(&state, &who)
    }

    /// A session that was loaded and told nothing is looked for among the files of the agent, once: if it had something in it, the
    /// agent leaves out what it knows, which is said; if it had nothing, there was nothing to tell.
    fn find_out(&mut self, cx: &mut Context<Self>) {
        if self.looking || self.content.is_some() || !self.local {
            return;
        }
        let terminal = self.terminal.read(cx);
        let (Some(log), Some(cwd)) = (terminal.chat(), terminal.cwd.clone()) else {
            return;
        };
        let (Some(product), Some(id)) = (Product::named(&log.who), log.session.clone()) else {
            return;
        };
        if !(log.ready && log.resumed == Some((true, 0)) && said_nothing(log)) {
            return;
        }
        let who = log.who.clone();
        self.looking = true;
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { sessions::has_content_here(product, &who, &cwd, &id) }).await;
            let _ = this.update(cx, |this, cx| {
                this.looking = false;
                this.content = Some(found);
                cx.notify();
            });
        })
        .detach();
    }

    /// The branch of the folder the agent works in, read once while the conversation is empty (it is said only there): the files of
    /// the repository, and no program.
    fn look_around(&mut self, cx: &mut Context<Self>) {
        if !self.local {
            return;
        }
        let Some(log) = self.terminal.read(cx).chat() else { return };
        if !(log.ready && !log.over && log.items.is_empty()) || self.around.as_ref().is_some_and(|(cwd, _)| *cwd == log.cwd) {
            return;
        }
        let cwd = log.cwd.clone();
        let branch = (!cwd.is_empty()).then(|| crate::handoff::branch_of(std::path::Path::new(&cwd))).flatten();
        self.around = Some((cwd, branch));
    }

    /// The pills of the conversation now.
    fn pills_now(&self, cx: &App) -> Vec<Pill> {
        let Some(log) = self.terminal.read(cx).chat() else { return Vec::new() };
        pills(&log.who, model_of(log), self.around.as_ref().and_then(|(_, branch)| branch.as_deref()), self.tools)
    }

    /// A chip was clicked: what it stands for is said to the agent, as if it had been typed and sent. Where it cannot be sent, or the
    /// chat does not have what it asks for, nothing is said to the agent, and the words under the chips say why.
    fn begin_with(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(starter) = STARTERS.get(ix) else { return };
        if self.sent {
            return;
        }
        self.trouble = None;
        if !starter.possible(self.tools) {
            self.trouble = Some(BROWSER_OFF);
        } else {
            let terminal = self.terminal.read(cx);
            if terminal.send_chat(&starter.said()) {
                self.sent = true;
            } else {
                self.trouble = Some(if terminal.signing_in() { NOT_SENT_SIGNING_IN } else { NOT_SENT_RECONNECTING });
            }
        }
        cx.notify();
    }

    fn centred() -> Div {
        div().absolute().inset_0().flex().flex_col().items_center().justify_center().gap(px(S2)).px(px(S5))
    }

    fn disc(who: &str, size: f32, theme: Theme) -> Div {
        let face = match crate::mark::auto_logo(who) {
            Some(logo) => widgets::Face::Logo(logo),
            None => widgets::Face::Initials(crate::rail::monogram(who)),
        };
        widgets::disc(size, crate::mark::auto_rgb(who), face, None, theme)
    }

    /// A button with its name for the scripts, which says what the person chose.
    fn button(&self, name: &'static str, label: &'static str, way: Way, cx: &mut Context<Self>) -> AnyElement {
        let Look { theme, .. } = self.look;
        let me = cx.entity().downgrade();
        let look = ButtonCustomVariant::new(cx)
            .color(design::fill(&theme, Tone::Raised))
            .foreground(theme.text)
            .hover(design::hover(&theme, Tone::Raised))
            .active(design::pressed(&theme, Tone::Raised));
        let button = Button::new(name)
            .label(label)
            .custom(look)
            .with_size(Size::Small)
            .h(px(28.0))
            .px(px(S3))
            .rounded(px(design::R_CONTROL))
            .text_size(px(ROW))
            .font_weight(FontWeight::MEDIUM)
            .tab_stop(false)
            .on_click(move |_: &ClickEvent, _, cx| {
                me.update(cx, |_, cx| cx.emit(way)).ok();
            });
        named(button, move || name.to_string()).into_any_element()
    }

    fn loading(&self, who: &str, _cwd: &str, waiting: Option<String>, loaded: usize, total: Option<u64>) -> AnyElement {
        let line = loading_words(waiting.as_deref(), loaded, total);
        waiting_room(Self::disc(who, 32.0, self.look.theme), line.into(), self.look, "chat-state-loading", "chat-state-spin").into_any_element()
    }

    fn failed(&self, who: &str, words: &str, details: &[String], cx: &mut Context<Self>) -> AnyElement {
        let Look { theme, dim, red, .. } = self.look;
        let (clamped_err, _) = clamp_error_lines(clean_error_words(words));
        let toggle = named(
            div()
                .id("chat-state-fold")
                .flex()
                .items_center()
                .gap(px(S1))
                .cursor_pointer()
                .text_size(px(META))
                .text_color(dim)
                .child(SharedString::from(if self.open { "\u{25be} Details" } else { "\u{25b8} Details" }))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.open = !this.open;
                    cx.notify();
                })),
            || "chat-state-details".to_string(),
        );
        let lines = (self.open && !details.is_empty()).then(|| {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .p(px(S2))
                .rounded(px(design::R_SMALL))
                .tone(&theme, Tone::Sunken)
                .font_family(self.mono.clone())
                .text_size(px(META - 0.5))
                .text_color(dim)
                .children(details.iter().map(|line| div().w_full().truncate().child(SharedString::from(line.clone()))))
        });
        let card = div()
            .w_full()
            .max_w(px(460.0))
            .flex()
            .flex_col()
            .gap(px(S2))
            .p(px(S4))
            .rounded(px(design::R_PANEL))
            .tone(&theme, Tone::Raised)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .child(Self::disc(who, 20.0, theme))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(px(PROSE))
                            .text_color(theme.text)
                            .child("Couldn't load this conversation."),
                    ),
            )
            .child(div().text_size(px(META)).text_color(red).child(SharedString::from(clamped_err)))
            .when(!details.is_empty(), |card| card.child(toggle).children(lines))
            .child({
                let can_resume_in_terminal = Product::named(who).is_some();
                let action = if can_resume_in_terminal {
                    self.button("chat-state-terminal", "Open in terminal", Way::Terminal, cx)
                } else {
                    self.button("chat-state-new", "Start a new chat", Way::NewChat, cx)
                };
                div().pt(px(S1)).flex().items_center().child(action)
            });
        named(Self::centred().child(named(card, || "chat-state-card".to_string())), || "chat-state-failed".to_string()).into_any_element()
    }

    /// The line under an empty conversation that is new for want of the old one's id: at the foot of the room above the field, where
    /// the eye goes when it looks for what it came back to.
    fn anew(&self, who: &str) -> AnyElement {
        named(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(S4))
                .px(px(S5))
                .flex()
                .justify_center()
                .text_center()
                .text_size(px(META))
                .text_color(self.look.dim)
                .child(SharedString::from(anew_line(who))),
            || "chat-state-anew".to_string(),
        )
        .into_any_element()
    }

    fn silent(&self, who: &str, _cwd: &str, cx: &mut Context<Self>) -> AnyElement {
        let Look { theme, dim, .. } = self.look;
        named(
            Self::centred()
                .child(Self::disc(who, 32.0, theme))
                .child(
                    div()
                        .max_w(px(420.0))
                        .text_center()
                        .text_size(px(PROSE))
                        .text_color(dim)
                        .child("Previous messages aren't shown here. Send a message to continue."),
                )
                .child(div().mt(px(S1)).child(self.button("chat-state-terminal", "Open in terminal", Way::Terminal, cx))),
            || "chat-state-silent".to_string(),
        )
        .into_any_element()
    }

    /// A pill: what the conversation has, in a word or two. It is not clicked.
    fn pill(&self, pill: &Pill) -> AnyElement {
        let Look { theme, dim, .. } = self.look;
        let name = pill.name;
        named(
            div()
                .flex_none()
                .h(px(22.0))
                .px(px(S2))
                .flex()
                .items_center()
                .rounded(px(design::R_SMALL))
                .tone(&theme, Tone::Raised)
                .text_size(px(META))
                .text_color(if pill.on { theme.text } else { dim })
                .child(SharedString::from(pill.text.clone())),
            move || format!("chat-state-pill-{name}"),
        )
        .into_any_element()
    }

    /// A chip that says one of the starters when it is clicked. One that the chat cannot do is quieter, and says why when it is clicked.
    fn starter(&self, ix: usize, starter: &Starter, cx: &mut Context<Self>) -> AnyElement {
        let Look { theme, dim, .. } = self.look;
        let name = starter.name;
        let look = ButtonCustomVariant::new(cx)
            .color(design::fill(&theme, Tone::Raised))
            .foreground(if starter.possible(self.tools) { theme.text } else { dim })
            .hover(design::hover(&theme, Tone::Raised))
            .active(design::pressed(&theme, Tone::Raised));
        let chip = Button::new(("chat-state-starter", ix))
            .label(starter.label)
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(26.0))
            .px(px(S3))
            .rounded(px(design::R_CONTROL))
            .text_size(px(META))
            .tab_stop(false)
            .disabled(self.sent)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.begin_with(ix, cx)));
        named(chip, move || format!("chat-state-starter-{name}")).into_any_element()
    }

    /// The conversation before anything is said, in the place of the greeting that `chat_ui` draws when nothing covers the room: who
    /// it is with and where, what it has, what to begin with, and the same two lines about the field.
    fn room(&self, who: &str, cwd: &str, commands: bool, cx: &mut Context<Self>) -> AnyElement {
        let Look { theme, dim, red } = self.look;
        let name = if who.is_empty() { "The agent".to_string() } else { who.to_string() };
        let home = std::env::var_os("HOME").map(|home| home.to_string_lossy().into_owned()).filter(|home| !home.is_empty());
        let folder = match home {
            Some(home) if cwd == home => "~".to_string(),
            Some(home) if cwd.starts_with(&format!("{home}/")) => format!("~{}", &cwd[home.len()..]),
            #[cfg(feature = "offscreen")]
            Some(home) if cwd.starts_with(&format!("/private{home}/")) => format!("~{}", &cwd[("/private".len() + home.len())..]),
            _ => cwd.to_string(),
        };
        let reach = match (commands, self.local) {
            (true, true) => Some("/ for commands, @ for files"),
            (true, false) => Some("/ for commands"),
            (false, true) => Some("@ for files"),
            (false, false) => None,
        };
        let pills = self.pills_now(cx);
        let chips: Vec<AnyElement> = STARTERS.iter().enumerate().map(|(ix, starter)| self.starter(ix, starter, cx)).collect();
        named(
            Self::centred()
                .child(Self::disc(who, 36.0, theme))
                .child(div().text_size(px(16.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(name)))
                .when(!folder.is_empty(), |this| {
                    this.child(div().max_w_full().truncate().text_size(px(META)).text_color(dim).child(SharedString::from(folder)))
                })
                .child(
                    div()
                        .mt(px(S1))
                        .max_w(px(480.0))
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap(px(S1))
                        .children(pills.iter().map(|pill| self.pill(pill))),
                )
                .child(
                    div()
                        .mt(px(S3))
                        .max_w(px(520.0))
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap(px(S2))
                        .text_size(px(META))
                        .children(chips),
                )
                .children(self.trouble.map(|trouble| {
                    named(
                        div().max_w(px(420.0)).text_center().text_size(px(META)).text_color(red).child(trouble),
                        || "chat-state-trouble".to_string(),
                    )
                }))
                .child(
                    div()
                        .mt(px(S2))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(S1))
                        .text_size(px(META))
                        .text_color(dim)
                        .child("Or write below.")
                        .children(reach),
                ),
            || "chat-state-room".to_string(),
        )
        .into_any_element()
    }
}

/// A sentence that begins with a capital, for what the program said in the middle of its own words.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Which kind of rate or plan limit ended a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitKind {
    Rate,
    Plan,
}

impl LimitKind {
    pub fn label(self) -> &'static str {
        match self {
            LimitKind::Rate => "Rate limit reached",
            LimitKind::Plan => "Plan limit reached",
        }
    }
}

/// Category of a failed turn, inferred from the error text the agent gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCategory {
    ModelNotAvailable,
    RateLimit(LimitKind),
    Network,
    Unknown,
}

/// The single recovery action offered on a failed turn line (`turn_error_line`), plus optional `Copy Request ID` on network errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorAction {
    PickModel,
    SwitchAccount { profile: String },
    TryAgain { request_id: Option<String> },
}

/// Pure specification of `turn_error_line` for a failed turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnErrorSpec {
    pub category: ErrorCategory,
    pub reset_in: Option<String>,
    pub request_id: Option<String>,
    pub full: String,
    pub clamped: String,
    pub truncated: bool,
    pub action: Option<ErrorAction>,
}

const MAX_ERROR_LINE_CHARS: usize = 84;

/// Strips redundant leading prefixes (`"it failed:"`, `"Failed:"`) from raw footer words.
pub fn clean_error_words(raw: &str) -> &str {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix("it failed:")
        .or_else(|| trimmed.strip_prefix("It failed:"))
        .or_else(|| trimmed.strip_prefix("Failed:"))
        .or_else(|| trimmed.strip_prefix("failed:"))
        .map(str::trim)
        .unwrap_or(trimmed);
    if stripped.is_empty() { "Turn failed." } else { stripped }
}

/// Clamps error text to at most two lines (`MAX_ERROR_LINE_CHARS` per line), returning `(clamped, was_truncated)`.
pub fn clamp_error_lines(text: &str) -> (String, bool) {
    let raw_lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if raw_lines.is_empty() {
        return ("Turn failed.".to_string(), false);
    }
    if raw_lines.len() == 1 {
        let single = raw_lines[0];
        let max_two_lines = MAX_ERROR_LINE_CHARS * 2;
        if single.chars().count() <= max_two_lines {
            return (single.to_string(), false);
        }
        return (cut(single, max_two_lines), true);
    }
    let mut truncated = raw_lines.len() > 2;
    let mut out = Vec::with_capacity(2);
    for (idx, line) in raw_lines.iter().take(2).enumerate() {
        if line.chars().count() > MAX_ERROR_LINE_CHARS {
            truncated = true;
            out.push(cut(line, MAX_ERROR_LINE_CHARS));
        } else if idx == 1 && truncated {
            out.push(format!("{}\u{2026}", line.trim_end_matches('.')));
        } else {
            out.push((*line).to_string());
        }
    }
    (out.join("\n"), truncated)
}

/// Extracts a Request ID (such as `req_019abc...` or `request_id: ...`) from an error message when present.
pub fn extract_request_id(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for marker in ["\"request_id\"", "\"requestid\"", "request_id:", "request-id:", "request id:", "x-request-id:"] {
        if let Some(pos) = lower.find(marker) {
            let after = &text[pos + marker.len()..];
            let trimmed = after.trim_start_matches(|ch: char| ch.is_whitespace() || matches!(ch, ':' | '=' | '"' | '\''));
            let id: String = trimmed
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
                .collect();
            if id.len() >= 6 {
                return Some(id);
            }
        }
    }
    for token in text.split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | ';' | '(' | ')' | '[' | ']' | '{' | '}' | '"' | '\'')) {
        let tok = token.trim_matches(|ch: char| matches!(ch, '.' | ':'));
        if tok.starts_with("req_")
            && tok.len() >= 8
            && tok.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
        {
            return Some(tok.to_string());
        }
    }
    None
}

fn is_model_not_available(lower: &str) -> bool {
    if lower.contains("overloaded") {
        return false;
    }
    lower.contains("model_not_found")
        || (lower.contains("not_found_error") && lower.contains("model"))
        || lower.contains("model not available")
        || lower.contains("model is not available")
        || lower.contains("model unavailable")
        || lower.contains("model is unavailable")
        || lower.contains("unknown model")
        || lower.contains("unknown acp model")
        || lower.contains("invalid model")
        || lower.contains("unsupported model")
        || lower.contains("model is not supported")
        || (lower.contains("model")
            && (lower.contains("does not exist")
                || lower.contains("do not have access")
                || lower.contains("not available on your plan")))
}

fn limit_kind_of(lower: &str) -> LimitKind {
    if lower.contains("insufficient_quota")
        || lower.contains("insufficient quota")
        || lower.contains("exceeded your current quota")
        || lower.contains("usage_limit")
        || lower.contains("usage limit")
        || lower.contains("plan limit")
        || lower.contains("monthly limit")
        || lower.contains("spending limit")
        || lower.contains("weekly limit")
        || lower.contains("out of credits")
        || lower.contains("credit balance")
    {
        LimitKind::Plan
    } else {
        LimitKind::Rate
    }
}

fn is_network_error(lower: &str) -> bool {
    if lower.contains("connection reset")
        || lower.contains("econnreset")
        || lower.contains("etimedout")
        || lower.contains("econnrefused")
        || lower.contains("ehostunreach")
        || lower.contains("enetunreach")
        || lower.contains("broken pipe")
        || lower.contains("connection closed")
        || lower.contains("connection refused")
        || lower.contains("connection failed")
        || lower.contains("connection lost")
        || lower.contains("connection dropped")
        || lower.contains("socket hang up")
        || lower.contains("unexpected eof")
        || lower.contains("early eof")
        || lower.contains("network error")
        || lower.contains("fetch failed")
        || lower.contains("dns error")
        || lower.contains("tls handshake")
        || lower.contains("timed out")
        || lower.contains("overloaded")
        || lower.contains("service unavailable")
        || lower.contains("bad gateway")
        || lower.contains("gateway timeout")
        || lower.contains("internal server error")
        || lower.contains("upstream server error")
    {
        return true;
    }
    let has_5xx = lower
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .any(|w| matches!(w, "500" | "502" | "503" | "504" | "520" | "522" | "524" | "529"));
    has_5xx
        && (lower.contains("http")
            || lower.contains("status")
            || lower.contains("error")
            || lower.contains("gateway")
            || lower.contains("unavailable")
            || lower.contains("timeout")
            || lower.contains("server"))
}

fn format_reset_wait(secs: i64) -> String {
    let secs = secs.max(1);
    if secs >= 86_400 {
        let d = secs / 86_400;
        let h = (secs % 86_400) / 3600;
        if h > 0 { format!("{d}d {h}h") } else { format!("{d}d") }
    } else if secs >= 3600 {
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        if m > 0 { format!("{h}h {m}m") } else { format!("{h}h") }
    } else if secs >= 60 {
        format!("{}m", secs / 60)
    } else {
        format!("{secs}s")
    }
}

/// Classifies a failed turn's error message at `now` and builds its `TurnErrorSpec`.
pub fn classify_turn_error_at(raw_words: &str, next_profile: Option<&str>, now: i64) -> TurnErrorSpec {
    let cleaned = clean_error_words(raw_words);
    let lower = cleaned.to_ascii_lowercase();
    let request_id = extract_request_id(cleaned);
    let (category, reset_in) = if is_model_not_available(&lower) {
        (ErrorCategory::ModelNotAvailable, None)
    } else if crate::accounts::is_rate_limit_error(cleaned) {
        let kind = limit_kind_of(&lower);
        let reset = crate::accounts::parse_reset_at(cleaned, now)
            .filter(|&at| at > now)
            .map(|at| format_reset_wait(at - now));
        (ErrorCategory::RateLimit(kind), reset)
    } else if is_network_error(&lower) {
        (ErrorCategory::Network, None)
    } else {
        (ErrorCategory::Unknown, None)
    };

    let full = match category {
        ErrorCategory::RateLimit(kind) => {
            let head = match &reset_in {
                Some(wait) => format!("{} \u{b7} resets in {wait}", kind.label()),
                None => kind.label().to_string(),
            };
            if lower.starts_with(&kind.label().to_ascii_lowercase()) {
                cleaned.to_string()
            } else {
                format!("{head} \u{b7} {cleaned}")
            }
        }
        ErrorCategory::ModelNotAvailable | ErrorCategory::Network | ErrorCategory::Unknown => cleaned.to_string(),
    };

    let (clamped, truncated) = clamp_error_lines(&full);
    let action = match category {
        ErrorCategory::ModelNotAvailable => Some(ErrorAction::PickModel),
        ErrorCategory::RateLimit(_) => next_profile
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|profile| ErrorAction::SwitchAccount { profile: profile.to_string() }),
        ErrorCategory::Network => Some(ErrorAction::TryAgain { request_id: request_id.clone() }),
        ErrorCategory::Unknown => Some(ErrorAction::TryAgain { request_id: None }),
    };

    TurnErrorSpec {
        category,
        reset_in,
        request_id,
        full,
        clamped,
        truncated,
        action,
    }
}

/// Classifies a failed turn's error message using the current unix timestamp.
pub fn classify_turn_error(raw_words: &str, next_profile: Option<&str>) -> TurnErrorSpec {
    classify_turn_error_at(raw_words, next_profile, crate::limits::now())
}

/// Formats the single quiet line shown when a turn was stopped by the person (`How::Stopped`):
/// always `"Stopped"` (never silence, even when `words` is empty or `"cancelled"`), or
/// `"Stopped · <reason>"` when the agent gave a specific stop reason.
pub fn stopped_line_words(raw_words: &str) -> String {
    let trimmed = raw_words.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("cancelled") || trimmed.eq_ignore_ascii_case("stopped") {
        return "Stopped".to_string();
    }
    if let Some(rest) = trimmed.strip_prefix("stopped:").or_else(|| trimmed.strip_prefix("Stopped:")) {
        let rest = rest.trim();
        if !rest.is_empty() {
            return format!("Stopped \u{b7} {rest}");
        }
    }
    "Stopped".to_string()
}

impl Render for States {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The controls of a state that was left are not there any more.
        forget_named("chat-state-");
        let state = self.state(cx);
        let (who, cwd, commands, loaded, total) = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| {
                let (loaded, total) = loading_counts(log);
                (log.who.clone(), log.cwd.clone(), !log.commands.is_empty(), loaded, total)
            })
            .unwrap_or_default();
        let fresh = self.fresh(cx);
        match state {
            State::Plain if fresh => self.room(&who, &cwd, commands, cx),
            State::Plain => div().into_any_element(),
            // The line that says why it is empty goes under the room, where it stood under the greeting.
            State::Anew if fresh => div().absolute().inset_0().child(self.room(&who, &cwd, commands, cx)).child(self.anew(&who)).into_any_element(),
            State::Anew => self.anew(&who),
            State::Loading { waiting } => self.loading(&who, &cwd, waiting, loaded, total),
            State::Failed { words, details } => self.failed(&who, &words, &details, cx),
            State::Silent { .. } => self.silent(&who, &cwd, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Choose, Event, Setting};

    fn log(events: Vec<Event>) -> ChatLog {
        let mut log = ChatLog::default();
        for event in events {
            log.apply(event);
        }
        log
    }

    fn hello(ready: bool, session: Option<&str>) -> Event {
        Event::Hello { who: "Claude Code".into(), cwd: "~/work".into(), ready, session: session.map(str::to_string) }
    }

    fn note(text: &str, bad: bool) -> Event {
        Event::Note { text: text.into(), bad }
    }

    #[test]
    fn a_session_that_is_asked_for_and_not_yet_given_is_loading_and_not_an_empty_conversation() {
        let asked = log(vec![hello(false, Some("old-1"))]);
        assert_eq!(state_of(&asked, None, false), State::Loading { waiting: None });
        // A conversation that is new has no session before the agent begins it: that is starting, which the pill says.
        assert_eq!(state_of(&log(vec![hello(false, None)]), None, false), State::Plain);
        // What the program waits for is said in it.
        let held = log(vec![hello(false, Some("old-1")), note("waiting for the program that has this session open to let go of it (it can take a minute)\u{2026}", false)]);
        match state_of(&held, None, false) {
            State::Loading { waiting: Some(waiting) } => assert!(waiting.starts_with("waiting for the program"), "{waiting}"),
            other => panic!("{other:?}"),
        }
        // Another note is not what it waits for.
        assert_eq!(state_of(&log(vec![hello(false, Some("old-1")), note("starting claude\u{2026}", false)]), None, false), State::Loading { waiting: None });
        // The agent's own sign-in is at the screen of the pane, and that is what is shown.
        let signing = log(vec![hello(false, Some("old-1")), Event::Login { on: true }]);
        assert_eq!(state_of(&signing, None, false), State::Plain);
        // Up: it is the conversation.
        assert_eq!(state_of(&log(vec![hello(false, Some("old-1")), hello(true, Some("old-1"))]), None, false), State::Plain);
    }

    #[test]
    fn a_session_that_could_not_be_gone_back_to_is_a_failure_with_the_words_and_what_the_program_printed() {
        let failed = log(vec![
            hello(false, Some("01a121f8-aaaa")),
            note("no session: Internal error (ACP session load was cancelled: 01a121f8-aaaa)", true),
            note("first line\n  at one (a.js:1)\n\n  at two (b.js:2)", false),
            Event::Over,
        ]);
        assert_eq!(
            state_of(&failed, None, false),
            State::Failed {
                words: "ACP session load was cancelled".into(),
                details: vec!["first line".into(), "at one (a.js:1)".into(), "at two (b.js:2)".into()],
            }
        );
        assert_eq!(failure_line("ACP session load was cancelled"), "It could not go back to this session: ACP session load was cancelled");
        // Without the quiet note there are no details; without any note, a failure is still one.
        let bare = log(vec![hello(false, Some("old-1")), note("the agent ended (exit code 1)", true), Event::Over]);
        assert_eq!(state_of(&bare, None, false), State::Failed { words: "the agent ended (exit code 1)".into(), details: vec![] });
        let none = log(vec![hello(false, Some("old-1")), Event::Over]);
        assert!(matches!(state_of(&none, None, false), State::Failed { words, .. } if words == "it stopped before it was up"));
        // A conversation that was up and ended is not a failure to go back.
        let ended = log(vec![hello(true, Some("old-1")), note("the agent ended", true), Event::Over]);
        assert_eq!(state_of(&ended, None, false), State::Plain);
        // A new conversation that failed to start is not one that failed to go back.
        let new = log(vec![hello(false, None), note("no session: nope", true), Event::Over]);
        assert_eq!(state_of(&new, None, false), State::Plain);
        // Many lines are cut, and so are long ones.
        let lines = (0..30).map(|n| format!("line {n} {}", "x".repeat(400))).collect::<Vec<_>>().join("\n");
        let long = log(vec![hello(false, Some("old-1")), note("no session: x", true), note(&lines, false), Event::Over]);
        let State::Failed { details, .. } = state_of(&long, None, false) else { panic!("not a failure") };
        assert_eq!(details.len(), MOST_DETAILS);
        assert!(details.iter().all(|line| line.chars().count() == DETAIL_LINE), "{details:?}");
    }

    #[test]
    fn what_a_failure_says_is_the_reason_without_the_name_of_the_code_or_the_id_of_the_session() {
        let said = |raw: &str, session: Option<&str>| failure_words(raw, session);
        assert_eq!(said("no session: Internal error (ACP session load was cancelled: s-1)", Some("s-1")), "ACP session load was cancelled");
        assert_eq!(said("no session: Internal error (ACP session load was cancelled: s-1)", None), "ACP session load was cancelled: s-1");
        assert_eq!(said("no session: no such session", Some("s-1")), "no such session");
        assert_eq!(said("no session: Internal error", Some("s-1")), "Internal error");
        assert_eq!(said("no session: the session is in use (s-1)", Some("s-1")), "the session is in use");
        assert_eq!(
            said("the agent did not answer `initialize`; the first it printed was: EPERM: uv_cwd", Some("s-1")),
            "the agent did not answer `initialize`; the first it printed was: EPERM: uv_cwd"
        );
        assert_eq!(said("  ", Some("s-1")), "");
    }

    #[test]
    fn an_agent_that_shows_nothing_of_the_session_it_has_says_so_and_one_whose_session_had_nothing_does_not() {
        let resumed = |loaded: bool, told: u64| log(vec![hello(true, Some("old-1")), Event::Resumed { loaded, told }]);
        // It only goes on from a session: what was said is not shown, whatever there was.
        assert_eq!(state_of(&resumed(false, 0), None, false), State::Silent { only_resumed: true });
        assert_eq!(state_of(&resumed(false, 0), Some(false), false), State::Silent { only_resumed: true });
        // It loads, and tells nothing: that is said where the session is known to have had something in it.
        assert_eq!(state_of(&resumed(true, 0), Some(true), false), State::Silent { only_resumed: false });
        assert_eq!(state_of(&resumed(true, 0), Some(false), false), State::Plain, "a session with nothing in it is an empty conversation");
        assert_eq!(state_of(&resumed(true, 0), None, false), State::Plain, "not known yet");
        // It told something: it is the conversation.
        assert_eq!(state_of(&resumed(true, 3), Some(true), false), State::Plain);
        // Said something since: it is the conversation (and what a note says is not of it).
        let said_since = log(vec![hello(true, Some("old-1")), Event::Resumed { loaded: false, told: 0 }, Event::User { text: "go on".into(), queued: false, files: vec![] }]);
        assert_eq!(state_of(&said_since, None, false), State::Plain);
        let noted = log(vec![hello(true, Some("old-1")), Event::Resumed { loaded: false, told: 0 }, note("this agent has none of Cursio's tools", false)]);
        assert_eq!(state_of(&noted, None, false), State::Silent { only_resumed: true });
        // A new conversation has no `Resumed`.
        assert_eq!(state_of(&log(vec![hello(true, Some("new-1"))]), Some(true), false), State::Plain);
        assert_eq!(silent_line("Codex"), "Codex does not show the earlier messages, but it remembers them");
        assert_eq!(silent_line(""), "The agent does not show the earlier messages, but it remembers them");
    }

    #[test]
    fn a_conversation_that_began_anew_for_want_of_a_session_says_so_until_something_is_said_in_it() {
        let up = log(vec![hello(true, Some("new-1"))]);
        assert_eq!(state_of(&up, None, true), State::Anew);
        assert_eq!(state_of(&up, None, false), State::Plain);
        // Not up yet, ended, or said something in: there is nothing to explain.
        assert_eq!(state_of(&log(vec![hello(false, None)]), None, true), State::Plain);
        let said = log(vec![hello(true, Some("new-1")), Event::User { text: "hello".into(), queued: false, files: vec![] }]);
        assert_eq!(state_of(&said, None, true), State::Plain);
        let ended = log(vec![hello(true, Some("new-1")), Event::Over]);
        assert_eq!(state_of(&ended, None, true), State::Plain);
        assert_eq!(anew_line("Codex"), "Codex began a new conversation: the earlier one was not known by its id.");
        assert_eq!(describe(&State::Anew, ""), "new: The agent began a new conversation: the earlier one was not known by its id.");
    }

    #[test]
    fn a_new_conversation_offers_four_starters_each_a_line_that_the_program_takes_whole() {
        let labels: Vec<_> = STARTERS.iter().map(|starter| starter.label).collect();
        assert_eq!(labels, ["Explain this project", "Review uncommitted changes", "Fix failing tests", "Open localhost in Browser"]);
        // Each is known to a script by a name of its own.
        let mut names: Vec<_> = STARTERS.iter().map(|starter| starter.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), STARTERS.len());
        for starter in STARTERS {
            assert!(!starter.prompt.trim().is_empty() && !starter.prompt.contains('\n'), "{}: one line", starter.name);
            assert!(!crate::chat::too_long_to_say(&starter.said()), "{}: short enough", starter.name);
            // It is said as a message is: the text, and no files.
            assert_eq!(starter.said(), Input::Say { text: starter.prompt.to_string(), files: Vec::new() });
        }
    }

    #[test]
    fn the_browser_starter_needs_the_tools_on_and_not_for_looking_alone() {
        let can = |level| STARTERS.map(|starter| starter.possible(level));
        assert_eq!(can(ChatTools::None), [true, true, true, false]);
        assert_eq!(can(ChatTools::Read), [true, true, true, false]);
        assert_eq!(can(ChatTools::Panes), [true; 4]);
        assert_eq!(can(ChatTools::All), [true; 4]);
        assert_eq!(STARTERS.iter().filter(|starter| starter.browser).count(), 1);
    }

    #[test]
    fn the_pills_say_the_agent_with_its_model_the_branch_and_what_the_tools_give() {
        let words = |pills: Vec<Pill>| pills.into_iter().map(|pill| (pill.name, pill.text, pill.on)).collect::<Vec<_>>();
        let row = |name: &'static str, text: &str, on: bool| (name, text.to_string(), on);
        assert_eq!(
            words(pills("Claude Code", Some("Sonnet 5.5"), Some("main"), ChatTools::Panes)),
            [
                row("agent", "Claude Code \u{b7} Sonnet 5.5", true),
                row("branch", "Branch main", true),
                row("mcp", "MCP: panes", true),
                row("browser", "Browser: on", true),
            ]
        );
        // No model said and no repository: only what there is. Tools that are off are quiet, and say so.
        assert_eq!(
            words(pills("Codex", None, None, ChatTools::None)),
            [row("agent", "Codex", true), row("mcp", "MCP: off", false), row("browser", "Browser: off", false)]
        );
        assert_eq!(words(pills("", Some(""), Some(""), ChatTools::None))[0], row("agent", "The agent", true));
        // Looking alone and everything.
        let level = |level| pills("A", None, None, level).into_iter().skip(1).map(|pill| pill.text).collect::<Vec<_>>();
        assert_eq!(level(ChatTools::Read), ["MCP: read only", "Browser: read only"]);
        assert_eq!(level(ChatTools::All), ["MCP: all", "Browser: on"]);
        // The names are known to a script, and no two are the same.
        let all = pills("A", None, Some("b"), ChatTools::All);
        let mut names: Vec<_> = all.iter().map(|pill| pill.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all.len());
    }

    #[test]
    fn a_long_branch_is_cut_and_a_short_one_is_not() {
        assert_eq!(cut("main", MOST_BRANCH), "main");
        let long = "feature/".to_string() + &"x".repeat(60);
        let cut_short = cut(&long, MOST_BRANCH);
        assert_eq!(cut_short.chars().count(), MOST_BRANCH);
        assert!(cut_short.starts_with("feature/x") && cut_short.ends_with('\u{2026}'), "{cut_short}");
        let pill = pills("A", None, Some(&long), ChatTools::None).remove(1);
        assert_eq!(pill.text, format!("Branch {cut_short}"));
    }

    #[test]
    fn the_model_is_what_the_agent_says_it_uses() {
        let mut said = log(vec![hello(true, None)]);
        assert_eq!(model_of(&said), None);
        let mode = Setting { id: "mode".into(), name: "Mode".into(), category: "mode".into(), current: "ask".into(), choices: vec![] };
        let model = Setting {
            id: "model".into(),
            name: "Model".into(),
            category: "model".into(),
            current: "s".into(),
            choices: vec![Choose { value: "s".into(), name: "Sonnet 5.5".into(), note: String::new(), group: String::new() }],
        };
        said.apply(Event::Settings { items: vec![mode, model] });
        assert_eq!(model_of(&said), Some("Sonnet 5.5"));
    }

    #[test]
    fn the_room_is_fresh_when_the_conversation_is_up_and_nothing_was_said_and_no_state_covers_it() {
        let up = log(vec![hello(true, Some("new-1"))]);
        assert!(is_fresh(&up, &state_of(&up, None, false)));
        assert!(is_fresh(&up, &state_of(&up, None, true)), "a conversation that began anew is empty too");
        // Not up yet, ended, or something said in it (a note is something): it is no empty room, and `chat_ui` greets in none of these.
        let user = Event::User { text: "hi".into(), queued: false, files: vec![] };
        for events in [vec![hello(false, None)], vec![hello(true, None), Event::Over], vec![hello(true, None), note("starting", false)], vec![hello(true, None), user]] {
            let room = log(events);
            assert!(!is_fresh(&room, &state_of(&room, None, false)), "{:?}", room.items);
        }
        // What covers the room says what it is: a session that was gone back to and shows nothing is not a new conversation.
        let silent = log(vec![hello(true, Some("old-1")), Event::Resumed { loaded: false, told: 0 }]);
        assert!(!is_fresh(&silent, &state_of(&silent, None, false)));
        assert!(!is_fresh(&up, &State::Loading { waiting: None }));
        // The state of an empty conversation stays plain, so that what is told of a state in a line (`describe`) is as it was.
        assert_eq!(describe(&state_of(&up, None, false), "A"), "plain");
    }

    #[test]
    fn a_state_is_told_in_a_line() {
        assert_eq!(describe(&State::Plain, "A"), "plain");
        assert_eq!(describe(&State::Loading { waiting: None }, "A"), "loading");
        assert_eq!(describe(&State::Failed { words: "boom".into(), details: vec!["x".into()] }, "A"), "failed: It could not go back to this session: boom [1 lines]");
        assert_eq!(describe(&State::Silent { only_resumed: true }, "Codex"), "silent: Codex does not show the earlier messages, but it remembers them");
        assert_eq!(capitalised("waiting for it"), "Waiting for it");
        assert_eq!(capitalised(""), "");
    }

    #[test]
    fn turn_error_classification_table_covers_all_categories_and_actions() {
        let now = 1_700_000_000;

        // 1. Claude rate_limit_error & 5-hour limit (with and without another ready profile).
        let claude_rl = classify_turn_error_at(
            "it failed: rate_limit_error: 5-hour limit reached · resets in 2h",
            Some("work"),
            now,
        );
        assert_eq!(claude_rl.category, ErrorCategory::RateLimit(LimitKind::Rate));
        assert_eq!(claude_rl.reset_in.as_deref(), Some("2h"));
        assert!(claude_rl.clamped.starts_with("Rate limit reached \u{b7} resets in 2h \u{b7}"), "{}", claude_rl.clamped);
        assert_eq!(claude_rl.action, Some(ErrorAction::SwitchAccount { profile: "work".to_string() }));

        let claude_rl_solo = classify_turn_error_at("rate_limit_error: 5-hour limit reached", None, now);
        assert_eq!(claude_rl_solo.category, ErrorCategory::RateLimit(LimitKind::Rate));
        assert_eq!(claude_rl_solo.action, None, "no Switch account button when no other ready profile exists");

        // 2. Codex insufficient_quota (plan limit).
        let codex_quota = classify_turn_error_at(
            "it failed: You exceeded your current quota (insufficient_quota). Try again in 45m.",
            Some("backup"),
            now,
        );
        assert_eq!(codex_quota.category, ErrorCategory::RateLimit(LimitKind::Plan));
        assert_eq!(codex_quota.reset_in.as_deref(), Some("45m"));
        assert!(codex_quota.clamped.starts_with("Plan limit reached \u{b7} resets in 45m \u{b7}"), "{}", codex_quota.clamped);
        assert_eq!(codex_quota.action, Some(ErrorAction::SwitchAccount { profile: "backup".to_string() }));

        // 3. Cursor resource_exhausted.
        let cursor_rl = classify_turn_error_at("RESOURCE_EXHAUSTED: fast requests limit reached", None, now);
        assert_eq!(cursor_rl.category, ErrorCategory::RateLimit(LimitKind::Rate));
        assert!(cursor_rl.clamped.starts_with("Rate limit reached \u{b7}"), "{}", cursor_rl.clamped);
        assert_eq!(cursor_rl.action, None);

        // 4. Model-not-found shapes from Claude, Codex, and Cursor.
        for msg in [
            "it failed: not_found_error: model: claude-3-opus-20240229",
            "model_not_found: The model 'gpt-5-preview' does not exist or you do not have access to it",
            "Model not available: This model is not available on your plan",
        ] {
            let spec = classify_turn_error_at(msg, Some("work"), now);
            assert_eq!(spec.category, ErrorCategory::ModelNotAvailable, "for {msg}");
            assert_eq!(spec.action, Some(ErrorAction::PickModel), "for {msg}");
        }

        // 5. Connection reset (with and without Request ID).
        let net_with_req = classify_turn_error_at(
            "Connection reset by peer (ECONNRESET) [request_id: req_019abcxyz99]",
            None,
            now,
        );
        assert_eq!(net_with_req.category, ErrorCategory::Network);
        assert_eq!(
            net_with_req.action,
            Some(ErrorAction::TryAgain { request_id: Some("req_019abcxyz99".to_string()) })
        );

        let net_plain = classify_turn_error_at("read ECONNRESET: connection reset by peer", None, now);
        assert_eq!(net_plain.category, ErrorCategory::Network);
        assert_eq!(net_plain.action, Some(ErrorAction::TryAgain { request_id: None }));

        // 6. HTTP 5xx.
        let http_502 = classify_turn_error_at("HTTP 502 Bad Gateway: upstream server error", None, now);
        assert_eq!(http_502.category, ErrorCategory::Network);
        assert_eq!(http_502.action, Some(ErrorAction::TryAgain { request_id: None }));

        // 7. Empty string.
        let empty = classify_turn_error_at("", None, now);
        assert_eq!(empty.category, ErrorCategory::Unknown);
        assert_eq!(empty.clamped, "Turn failed.");
        assert!(!empty.truncated);
        assert_eq!(empty.action, Some(ErrorAction::TryAgain { request_id: None }));

        // 8. Very long string (clamped to two lines with `truncated == true`).
        let very_long = format!("Unexpected failure while serializing tool payload: {}", "alpha beta gamma delta ".repeat(15));
        let long_spec = classify_turn_error_at(&very_long, None, now);
        assert_eq!(long_spec.category, ErrorCategory::Unknown);
        assert!(long_spec.truncated, "expected long error to be clamped");
        assert!(long_spec.clamped.ends_with('\u{2026}'), "{}", long_spec.clamped);
        assert!(long_spec.clamped.lines().count() <= 2);
        assert_eq!(long_spec.action, Some(ErrorAction::TryAgain { request_id: None }));

        // 9. Stopped line words: always "Stopped" (never silence), or "Stopped · <reason>".
        assert_eq!(stopped_line_words(""), "Stopped");
        assert_eq!(stopped_line_words("cancelled"), "Stopped");
        assert_eq!(stopped_line_words("stopped"), "Stopped");
        assert_eq!(stopped_line_words("stopped: out of output tokens"), "Stopped \u{b7} out of output tokens");
    }

    #[test]
    fn loading_words_shows_grouped_progress_while_session_replay_arrives() {
        assert_eq!(loading_words(None, 0, None), "Loading chat");
        assert_eq!(loading_words(None, 0, Some(1_000)), "Loading chat");
        assert_eq!(loading_words(None, 240, None), "Loading 240");
        assert_eq!(loading_words(None, 240, Some(1_000)), "Loading 240 of 1,000");
        assert_eq!(loading_words(None, 1_250, Some(10_000)), "Loading 1,250 of 10,000");
        assert_eq!(loading_words(Some("waiting for the program"), 240, Some(1_000)), "Taking a little while... (Waiting for the program)");

        let mut replaying = log(vec![
            hello(false, Some("sess-1000")),
            Event::Loading { total: 1_000 },
            Event::User { text: "first".into(), queued: false, files: Vec::new() },
            Event::Said { text: "answer".into(), fresh: true },
        ]);
        assert_eq!(loading_counts(&replaying), (2, Some(1_000)));
        replaying.apply(hello(true, Some("sess-1000")));
        assert_eq!(loading_counts(&replaying), (2, None));
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
