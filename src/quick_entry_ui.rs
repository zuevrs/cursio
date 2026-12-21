//! The quick-entry bar: one field over every window, a chip that says who the words go to, and Return. It is a panel that takes the
//! keyboard and nothing else (`shell/quick.rs` opens it that way), so the app the user was in stays in front.
//!
//! The view decides nothing that a test could say alone (`quick_entry`: the target, the list, what a key does, what a send comes to) and
//! sends nothing: it tells the shell what was asked as a `QuickEvent`, and the shell answers with a note when something could not be sent.

use crate::whole_letters::WholeLetters as _;
use crate::chat_ui::BarPaste;
use crate::design::{self, Lit, Surface as _, Tone};
use crate::probe;
use crate::quick_entry::{self, Act, Added, Agent, Chip, Chips, Groups, Mods, Target};
use crate::rail::{self, Key, Look};
use crate::scale::px;
use crate::theme::{Theme, mix};
use crate::widgets::{self, Face};
use crate::workspace::glyph;
use crate::{assets, mark};
use gpui_kit::component::input::{Enter, Escape, InputEvent, Paste, Textarea, TextareaState};
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, PathPromptOptions, Render, StatefulInteractiveElement, Styled, Subscription,
    Window, div,
};
use std::path::PathBuf;
use crate::design::{Form, Shaped};

/// What the person asked of the bar.
#[derive(Clone, Debug, PartialEq)]
pub enum QuickEvent {
    /// Return, or the round button: the words, the files on the bar, who they are for, and whether Cursio is to come forward on that agent
    /// (Command and Return).
    Send { target: Target, text: String, chips: Chips, bring: bool },
    /// A digit, or a numbered button of the amber line: this choice of what the waiting agent asks.
    Choose { target: Target, option: usize },
    /// The bar goes away (Escape, a click outside, the keyboard going elsewhere); the words and the files in it are kept as the draft.
    Close { text: String, chips: Chips },
    /// The frame button: the bar goes away, with its draft, for a frame to be drawn over the screen, and comes back with the picture.
    Frame { text: String, chips: Chips },
    /// The microphone button: dictation is asked for (or ended, when it listens), and what is said is typed in the field.
    Dictate,
}

impl EventEmitter<QuickEvent> for QuickEntryView {}

/// How wide the card is inside, and the sizes of what is in it. Its frame is a card of step 2 (`design::CARD`: the corner of a panel, the ring and the TIGHT shadow: the window
/// leaves `quick_entry::MARGIN`, 24 points, round the card, and the shadow of a sheet is seen 33 to 45 points out, so it would be cut at the window's edge and show as a line).
const SIDE: f32 = 14.0;
const TEXT: f32 = 15.0;
const SEND: f32 = 28.0;
/// The least of the first line of the amber strip that the ask keeps, whatever the choices that follow it are: the rest of the line is theirs, and what does not fit in it wraps.
const ASK_LEAST: f32 = 120.0;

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
    /// How far the list is scrolled: it is a box no taller than `quick_entry::LIST_MOST`, and the row that is lit is kept in its sight (`keep_lit_in_sight`).
    list_scroll: gpui_kit::ScrollHandle,
    /// The row that the list was last scrolled to show, so that a list that the person scrolled by hand is let be until the light moves.
    list_followed: Option<usize>,
    /// Whether the frame before had the list in it: a box that is asked to scroll before it has been drawn once drops the ask.
    list_drawn: bool,
    /// One line the shell said when it could not send.
    note: Option<String>,
    placeholder: String,
    /// The files on the bar, which go with the words.
    chips: Chips,
    /// The system's file chooser is up: the keyboard going to it is not the bar being left.
    choosing: bool,
    /// Whether the microphone button is there (dictation is on in the settings), and whether the microphone is open.
    dictation: bool,
    listening: bool,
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
        let field = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(1, quick_entry::MOST_LINES).submit_on_enter(true));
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
                } else if this.seen_active && !this.scripted && !this.choosing {
                    let (text, chips) = this.draft(cx);
                    cx.emit(QuickEvent::Close { text, chips });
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
            list_scroll: gpui_kit::ScrollHandle::new(),
            list_followed: None,
            list_drawn: false,
            note: None,
            placeholder,
            chips: Chips::default(),
            choosing: false,
            dictation: false,
            listening: false,
            seen_active: false,
            scripted,
            _subscriptions: subscriptions,
        }
    }

    /// What the shell says of the microphone: whether the button is there, and whether it is open.
    pub fn set_dictation(&mut self, shown: bool, listening: bool, cx: &mut Context<Self>) {
        if (self.dictation, self.listening) != (shown, listening) {
            self.dictation = shown;
            self.listening = listening;
            cx.notify();
        }
    }

    /// The files that were kept from the last time, put on the bar.
    pub fn preset_chips(&mut self, chips: Chips, cx: &mut Context<Self>) {
        self.chips = chips;
        cx.notify();
    }

    /// What is written and what is on the bar: what is kept as the draft when the bar goes away.
    pub fn draft(&self, cx: &App) -> (String, Chips) {
        (self.text(cx), self.chips.clone())
    }

    /// Puts files on the bar, as the system's chooser, a paste, and a script do. A folder is not one: its path is written in the words, as a
    /// paste of one is; what cannot be a chip, or is too many, is said in one line.
    pub fn add_files(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let (folders, files): (Vec<PathBuf>, Vec<PathBuf>) = paths.iter().cloned().partition(|path| path.is_dir());
        if !folders.is_empty() {
            let words = crate::chat_ui::path_words(&folders);
            self.field.update(cx, |field, cx| field.insert(words, window, cx));
        }
        for path in files {
            match Chip::of(&path) {
                Ok(chip) => {
                    if self.chips.add(chip) == Added::Full {
                        self.note = Some(tr_n!(quick_entry::MOST_CHIPS, "{n} file is the most that goes with a message", "{n} files are the most that go with a message"));
                    }
                }
                Err(why) => self.note = Some(why),
            }
        }
        cx.notify();
    }

    /// A chip's cross.
    fn remove_chip(&mut self, at: usize, cx: &mut Context<Self>) {
        if self.chips.remove(at) {
            cx.notify();
        }
    }

    /// The `+` button: the system's chooser of files. It is a window of the system, which has the keyboard while it is up, so the bar does
    /// not take the keyboard going to it for its being left; it has the keyboard again when the chooser is done.
    fn pick_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.choosing = true;
        // The bar is a panel that does not make the app the front one; the chooser would stay behind the program that is.
        if !self.scripted {
            cx.activate(true);
        }
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(tr!("Add").into()) });
        cx.spawn_in(window, async move |this, cx| {
            let picked = asked.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.choosing = false;
                if let Ok(Ok(Some(paths))) = picked {
                    this.add_files(&paths, window, cx);
                }
                window.activate_window();
                let focus = this.field.focus_handle(cx);
                window.focus(&focus, cx);
            });
        })
        .detach();
    }

    /// A paste with files or a picture on the clipboard (a screenshot) puts them on the bar. Whether it did: where the clipboard holds words,
    /// the field pastes them. A picture that cannot go with the message is said in the bar's one line, and the words and the files already on the bar are as they were.
    fn paste_files(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match cx.read_from_clipboard().as_ref().map(crate::chat_ui::bar_paste) {
            Some(BarPaste::Files(files)) => {
                self.add_files(&files, window, cx);
                true
            }
            Some(BarPaste::Refused(said)) => {
                self.note = Some(said);
                cx.notify();
                true
            }
            Some(BarPaste::Words) | None => false,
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

    /// What the bar says when the pane that the person picked has gone before the send (b3115): the words would go to the default, an agent that nobody chose, so the bar says where they go
    /// instead of switching without a word. None while the pick is there, and where nothing was picked (the default that follows what waits is what the person was told to expect).
    pub fn gone_words(&self) -> Option<String> {
        let pane = self.picked.as_ref()?.pane()?;
        if self.agents.iter().any(|agent| &agent.pane == pane) {
            return None;
        }
        Some(tr_f!("That pane has gone: sending to {}", self.target().label()))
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
        out.push_str(&format!("gone: {}\n", self.gone_words().as_deref().unwrap_or("none")));
        out.push_str(&format!("chips: {}\n", self.chips.len()));
        for (ix, chip) in self.chips.iter().enumerate() {
            out.push_str(&format!("chip {}: {} ({})\n", ix + 1, chip.name(), if chip.picture { "picture" } else { "file" }));
        }
        let voice = match (self.dictation, self.listening) {
            (false, _) => "hidden",
            (true, false) => "shown",
            (true, true) => "listening",
        };
        out.push_str(&format!("voice: {voice}\n"));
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

    /// Which child of the box of the list the row `lit` is: a group that has rows has its heading first, and the heading is a child of the box as well. The very first row is
    /// taken with the heading over it, so that the head of the list is seen with the name of its group. None for a place that the list has no row at.
    fn child_of(&self, lit: usize) -> Option<usize> {
        let groups = self.groups();
        let (mut before, mut headings) = (0, 0);
        for group in [&groups.waiting, &groups.running, &groups.fresh] {
            if group.is_empty() {
                continue;
            }
            headings += 1;
            if lit < before + group.len() {
                return Some(if lit == 0 { 0 } else { lit + headings });
            }
            before += group.len();
        }
        None
    }

    /// Scrolls the list the least that shows the row that is lit whole: with more agents than the box has room for, the row that the list opened on or that a key moved to
    /// would be lit below its edge, a choice that nobody can see and that Return picks all the same.
    fn keep_lit_in_sight(&self, lit: usize) {
        if let Some(child) = self.child_of(lit) {
            self.list_scroll.scroll_to_item(child);
        }
    }

    fn send(&mut self, bring: bool, cx: &mut Context<Self>) {
        let target = self.target();
        let (text, chips) = self.draft(cx);
        cx.emit(QuickEvent::Send { target, text, chips, bring });
    }

    /// Whether there is something to send: words, or a file.
    fn has_something(&self, cx: &App) -> bool {
        !self.is_empty(cx) || !self.chips.is_empty()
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
                let (text, chips) = self.draft(cx);
                cx.emit(QuickEvent::Close { text, chips });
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
        // The bar's Command is the secondary modifier of the system, which is Control on a PC (`windows::secondary`), and its Control is the one that is the other system's.
        let held = &event.keystroke.modifiers;
        let mods = Mods {
            cmd: crate::keymap::windows::secondary(held),
            shift: held.shift,
            alt: held.alt,
            ctrl: crate::keymap::windows::other_than_secondary(held),
        };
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
                mark::tile_with(size, agent.tint(), face, None, theme, |_| div().into_any_element()).into_any_element()
            }
            (None, Target::NewTask) => quiet_tile(assets::SQUARE_PEN, size, theme),
            (None, _) => quiet_tile(assets::CHAT, size, theme),
        }
    }

    fn state_words(&self, target: &Target) -> Option<String> {
        let agent = self.agents.iter().find(|agent| Some(&agent.pane) == target.pane())?;
        Some(match agent.look {
            Look::Waiting => tr_f!("Waiting {}", crate::elapsed::span(agent.secs)),
            Look::Working => tr!("Working").to_string(),
            Look::Done => tr!("Done").to_string(),
            // A run that stopped at a limit of its plan says so and when it is over, as the head of its pane and the list of what goes on do (`limit_mark`, b5054): it ends by itself, it is no broken thing.
            Look::Error => self
                .faces
                .iter()
                .find(|face| Some(&face.key) == target.pane())
                .and_then(|face| face.message.as_deref().and_then(|said| crate::workspace::limit_mark::words_since(said, crate::limits::now(), face.for_secs)))
                .unwrap_or_else(|| tr!("Failed").to_string()),
            Look::Idle => tr!("Idle").to_string(),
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
            // A choice is as wide as its words, and no wider than the line it is on: one that is longer is cut with an ellipsis at the end of the line.
            let button = div()
                .id(("quick-entry-choice", n))
                .flex_none()
                .max_w_full()
                .h(px(22.0))
                .px(px(8.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .shaped(crate::design::Form::Chip)
                .bg(rest)
                .map(|button| crate::controls::fade_fill(button, lit))
                .cursor_pointer()
                .text_size(px(12.0))
                .text_color(theme.text)
                .child(div().flex_none().text_color(theme.text_dim).child(n.to_string()))
                .child(div().min_w_0().truncate().child(choice.clone()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let target = this.target();
                    cx.emit(QuickEvent::Choose { target, option: ix });
                }));
            probe::named(button, || format!("quick-entry-choice-{n}"))
        });
        // The ask comes first and keeps `ASK_LEAST` of the line; the choices follow it on the same line while they fit and go on under it when they do not (the card is as wide as it is
        // made, and what is longer than it is not cut off at its edge). With few choices that fit, the line is one, as it was.
        Some(
            div()
                .w_full()
                .px(px(SIDE))
                .py(px(8.0))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .bg(strip)
                .child(probe::named(
                    div()
                        .flex_1()
                        .min_w(px(ASK_LEAST))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(widgets::dot(theme.waiting, 8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(13.0))
                                .text_color(theme.warn)
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(tr_f!("{name} asks: {ask}", name = name, ask = ask))),
                        ),
                    || "quick-entry-ask".to_string(),
                ))
                .children(buttons)
                .into_any_element(),
        )
    }

    /// The chip that says who the words go to. What a pane is called may be as long as a title is, and a chip as wide as its words would push the buttons after it out of the
    /// card, where they are cut off: the chip gives way instead, the folder before the name (as a row of the rail does), and the name ends in an ellipsis.
    fn chip(&self, target: &Target, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let chip = div()
            .id("quick-entry-target")
            .min_w_0()
            .flex_shrink(1.0)
            .h(px(28.0))
            .pl(px(4.0))
            .pr(px(8.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .shaped(crate::design::Form::Control)
            .lit_shaped(&theme, Lit::Row)
            .when(self.list.is_some(), |this| this.selected_tone(&theme, Tone::Floating))
            .cursor_pointer()
            .child(self.tile(target, 20.0))
            .child(div().min_w_0().flex_shrink(1.0).truncate().text_size(px(13.0)).text_color(theme.text).font_weight(crate::theme::medium()).child(target.label()))
            .when_some(target.place().map(str::to_string), |this, place| {
                this.child(div().min_w_0().flex_shrink(2.0).truncate().text_size(px(12.0)).text_color(theme.text_dim).child(place))
            })
            .child(glyph(assets::CHEVRON_DOWN, 12.0, theme.text_dim))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_list(cx)));
        probe::named(chip, || "quick-entry-target".to_string()).into_any_element()
    }

    fn send_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let fills = design::primary(&theme);
        let lit = self.has_something(cx);
        let rest = if lit { fills.fill } else { mix(theme.chip, theme.text, 0.07) };
        let ink = if lit { fills.ink } else { theme.text_dim };
        let button = div()
            .id("quick-entry-send")
            .flex_none()
            .size(px(SEND))
            .flex()
            .items_center()
            .justify_center()
            .shaped(crate::design::Form::Round)
            .bg(rest)
            .when(lit, |this| crate::controls::fade_fill(this.cursor_pointer(), fills.hover))
            .child(glyph(assets::SEND, crate::controls::ICON, ink))
            .on_click(cx.listener(|this, _, _, cx| this.send(false, cx)));
        probe::named(button, || "quick-entry-send".to_string()).into_any_element()
    }

    /// The `+` at the left of the row: the system's chooser of files.
    fn attach_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        probe::named(
            widgets::round_button("quick-entry-attach", assets::PLUS, theme, 26.0)
                .tooltip(widgets::tip(tr!("Add files"), None, None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.pick_files(window, cx))),
            || "quick-entry-attach".to_string(),
        )
        .into_any_element()
    }

    /// The button that has the bar step aside for a frame to be drawn over the screen: the picture comes back as a chip.
    fn frame_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        probe::named(
            widgets::round_button("quick-entry-frame", assets::SCAN, theme, 26.0)
                .tooltip(widgets::tip(tr!(FRAME_TIP), None, None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    let (text, chips) = this.draft(cx);
                    cx.emit(QuickEvent::Frame { text, chips });
                })),
            || "quick-entry-frame".to_string(),
        )
        .into_any_element()
    }

    /// The microphone, when dictation is on in the settings: a tap listens, and what is said is typed in the field; it is lit while it listens.
    fn voice_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.dictation {
            return None;
        }
        let (theme, listening) = (self.theme, self.listening);
        Some(
            probe::named(
                widgets::round_button("quick-entry-voice", assets::MIC, theme, 26.0)
                    // accent: transient — the fill of the voice button while it listens
                    .when(listening, |button| button.bg(mix(theme.chip, theme.accent, 0.45)))
                    .tooltip(widgets::tip(if listening { tr!("Stop dictating") } else { tr!("Dictate") }, None, None, theme))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(QuickEvent::Dictate))),
                || "quick-entry-voice".to_string(),
            )
            .into_any_element(),
        )
    }

    /// The files on the bar, a chip for each: a small picture of it or a sheet, its name, and a cross that takes it off.
    fn chips_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.chips.is_empty() {
            return None;
        }
        let chips: Vec<AnyElement> = self.chips.iter().enumerate().map(|(ix, chip)| self.file_chip(ix, chip, cx)).collect();
        Some(div().w_full().px(px(SIDE)).flex().flex_wrap().gap(px(6.0)).children(chips).into_any_element())
    }

    fn file_chip(&self, ix: usize, chip: &Chip, cx: &mut Context<Self>) -> AnyElement {
        use gpui_kit::{ObjectFit, StyledImage as _, img};
        let theme = self.theme;
        let lead = if chip.picture {
            img(crate::picture_cache::source(chip.path.clone())).flex_none().size(px(18.0)).shaped(crate::design::Form::Chip).object_fit(ObjectFit::Cover).into_any_element()
        } else {
            glyph(assets::FILE, crate::controls::ICON, theme.text_dim).into_any_element()
        };
        let cross = probe::named(
            div()
                .id(("quick-entry-chip-remove", ix))
                .flex_none()
                .size(px(16.0))
                .flex()
                .items_center()
                .justify_center()
                .shaped(crate::design::Form::Round)
                .cursor_pointer()
                .lit_shaped(&theme, Lit::IconButton)
                .child(glyph(assets::CLOSE, crate::controls::ICON_SMALL, theme.text_dim))
                .on_click(cx.listener(move |this, _, _, cx| this.remove_chip(ix, cx))),
            move || format!("quick-entry-chip-remove-{}", ix + 1),
        );
        let body = div()
            .id(("quick-entry-chip", ix))
            .flex_none()
            .h(px(24.0))
            .pl(px(6.0))
            .pr(px(3.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .shaped(crate::design::Form::Chip)
            .bg(mix(theme.chip, theme.text, 0.06))
            .child(lead)
            .child(div().max_w(px(96.0)).truncate().text_size(px(12.0)).text_color(theme.text).child(chip.name()))
            .child(cross);
        probe::named(body, move || format!("quick-entry-chip-{}", ix + 1)).into_any_element()
    }

    fn list_view(&self, target: &Target, lit: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let groups = self.groups();
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut at = 0usize;
        for (heading, group) in [(tr!("Waiting for you"), &groups.waiting), (tr!("Running or idle"), &groups.running), (tr!("Start new"), &groups.fresh)] {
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
                    .font_weight(crate::theme::medium())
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
                    .shaped(crate::design::Form::Control)
                    .cursor_pointer()
                    .when(ix == lit, |this| this.selected_tone(&theme, Tone::Floating))
                    .when(ix != lit, |this| this.lit_shaped(&theme, Lit::Menu))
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
                    line = line.child(glyph(assets::CHECK, crate::controls::ICON, theme.text_dim));
                }
                let pick = row.clone();
                let line = line.on_click(cx.listener(move |this, _, window, cx| this.pick(pick.clone(), window, cx)));
                rows.push(probe::named(line, || format!("quick-entry-target-{ix}")).into_any_element());
            }
        }
        let list = div()
            .id("quick-entry-list")
            .w_full()
            .min_h_0()
            .max_h(px(quick_entry::LIST_MOST as f32))
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .elevated_over_apps(&theme, design::CARD)
            .p_0()
            .pb(px(design::HALF))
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
        .shaped(Form::of_side(size))
        .bg(widgets::quiet_tile(theme))
        .child(glyph(path, crate::controls::in_tile(size), theme.text_dim))
        .into_any_element()
}

impl Render for QuickEntryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The row that is lit is brought into the sight of the list once the list has been drawn: a box that is asked to scroll before its first frame drops the ask, so the
        // first frame of a list that was just opened asks for the next one.
        match self.list {
            Some(lit) if self.list_followed != Some(lit) => {
                if self.list_drawn {
                    self.keep_lit_in_sight(lit);
                    self.list_followed = Some(lit);
                } else {
                    window.request_animation_frame();
                }
            }
            Some(_) => {}
            None => self.list_followed = None,
        }
        self.list_drawn = self.list.is_some();
        let theme = self.theme;
        let target = self.target();
        // What is written decides how tall the field is: one line to five, as the text has lines.
        let lines = self.text(cx).split('\n').count().clamp(1, quick_entry::MOST_LINES);
        // What the shell said when it could not send comes first; then that the pane that was picked has gone, in the same quiet line (`gone_words`).
        let hint = match (&self.note, self.gone_words()) {
            (Some(note), _) => div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.warn).child(note.clone()),
            (None, Some(gone)) => div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.warn).child(gone),
            (None, None) => div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .child(quick_entry::foot_words()),
        };
        let field = probe::named(
            div()
                .w_full()
                .px(px(SIDE))
                .min_h(px(quick_entry::field_height(lines) as f32))
                .whole_letters_of(&self.field)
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
            .flex_none()
            .overflow_hidden()
            .elevated_over_apps(&theme, design::CARD)
            .p_0()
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
                    .children(self.chips_row(cx))
                    .child(field)
                    .child(
                        div()
                            .w_full()
                            .px(px(8.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(self.attach_button(cx))
                            .child(self.chip(&target, cx))
                            .child(hint)
                            .child(self.frame_button(cx))
                            .children(self.voice_button(cx))
                            .child(self.send_button(cx)),
                    ),
            );
        let card = probe::named(card, || "quick-entry-card".to_string());
        // The column is no taller than the window less its margins: where the window is shorter than the card and the list at its longest (a short screen at a large scale), the list gives way and scrolls
        // (`list_view`) and the card keeps its height.
        let room = window.viewport_size().height - px(2.0 * quick_entry::MARGIN as f32);
        let column = div()
            .absolute()
            .left(px(quick_entry::MARGIN as f32))
            .top(px(quick_entry::MARGIN as f32))
            .when(room > px(0.0), |this| this.max_h(room))
            .w(px(quick_entry::WIDTH as f32))
            .flex()
            .flex_col()
            .gap(px(quick_entry::GAP as f32))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                let (text, chips) = this.draft(cx);
                cx.emit(QuickEvent::Close { text, chips });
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
            .on_action(cx.listener(|this, _: &crate::actions::ClosePane, _, cx| {
                let (text, chips) = this.draft(cx);
                cx.emit(QuickEvent::Close { text, chips });
            }))
            // Files or a picture on the clipboard become chips; words are pasted by the field as ever.
            .capture_action(cx.listener(|this, _: &Paste, window, cx| {
                if this.paste_files(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.on_key(event, window, cx)))
            .child(column)
    }
}

/// The one name of the screen pointer on the Quick Entry frame button, matching the palette and Settings.
const FRAME_TIP: &str = tr_const!("Point at the screen");

#[cfg(all(test, feature = "offscreen"))]
mod amber_wrap_tests;

#[cfg(all(test, feature = "offscreen"))]
mod paste_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_button_uses_the_one_name_point_at_the_screen() {
        assert_eq!(FRAME_TIP, "Point at the screen");
        assert_eq!(FRAME_TIP, crate::palette::Command::PointAtScreen.title());
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod list_follow_tests;

#[cfg(all(test, feature = "offscreen"))]
mod card_most_tests;

#[cfg(all(test, feature = "offscreen"))]
mod long_name_tests;

#[cfg(all(test, feature = "offscreen"))]
mod scale_tests;

#[cfg(all(test, feature = "offscreen"))]
mod short_screen_tests;

#[cfg(all(test, feature = "offscreen"))]
mod gone_pane_tests;

#[cfg(all(test, feature = "offscreen"))]
mod limit_words_tests;
