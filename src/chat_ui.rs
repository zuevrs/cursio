//! The conversation with an agent that speaks ACP, shown as one: what the user
//! said and what the agent said, set as messages; what it did as cards that
//! open to show what came of it; what it asks as buttons. Not a screen of
//! text that a terminal draws, though that screen is there in the pane all
//! the same, and is one click away (the pane's header has both).
//!
//! What is shown is `chat::ChatLog`, which the terminal of the pane builds
//! from what `cursio acp` says of its conversation. What the user does here
//! (a message, an answer, a stop) is said back to it, and it does it as it
//! does what is typed.
//!
//! The pieces are the library's: the list of messages (`MessageScroller`,
//! which keeps to the end of it while that is where the reader is, and has a
//! scrollbar and a way back to the end), the message and its bubble, the
//! Markdown (`TextView`), the buttons, the field to write in (`Textarea`).

use crate::acp::{Detail, Step, StepStatus};
use crate::actions::{OfferAccept, OfferClose, OfferDown, OfferUp};
use crate::assets;
use crate::chat::{self, Ask, AskKind, How, Item, Tool, ToolState};
use crate::chat_offer::{self, Kind as OfferKind, Offer};
use crate::probe::named;
use crate::terminal::Terminal;
use crate::theme::Theme;
use crate::widgets::{self, round_button};
use crate::workspace::glyph;
use gpui_kit::component::attachment::{Attachment, AttachmentContent, AttachmentDescription, AttachmentMedia, AttachmentTitle};
use gpui_kit::component::bubble::{Bubble, BubbleVariant};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::message::{Message, MessageAlignment, MessageContent};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::shimmer::ShimmerText;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, EntityInputHandler as _, EventEmitter, ExternalPaths, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, PathPromptOptions, Render, SharedString, StatefulInteractiveElement, Styled,
    StyleRefinement, Subscription, WeakEntity, Window, div, px, relative,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

/// How big what is said is.
const TEXT: f32 = 13.5;
/// How big what the agent did is, in the cards.
const SMALL: f32 = 12.0;
/// The most lines of what a step printed that are shown.
const MOST_DETAIL: usize = 48;
/// The most files that go along with one message.
const MOST_FILES: usize = 8;
/// The most commands or files that are offered while a message is written, and how many of them are in sight.
const OFFERS_MOST: usize = 40;
const OFFERS_SHOWN: usize = 7;
/// How tall a row of the offers is.
const OFFER_ROW: f32 = 30.0;

/// What is offered while a message is written: the word that is completed, and what goes in its place.
struct Offering {
    word: chat_offer::Word,
    rows: Vec<Offer>,
    /// The row that is chosen.
    at: usize,
}

/// A file that goes along with the message that is being written.
struct Attached {
    path: String,
    size: u64,
}

/// What the conversation asks of the window.
pub enum ChatEvent {
    /// The keyboard came to the field.
    Focused,
}

impl EventEmitter<ChatEvent> for ChatView {}

pub struct ChatView {
    terminal: Entity<Terminal>,
    theme: Theme,
    /// The font that code and what a step printed are set in.
    mono: SharedString,
    composer: Entity<TextareaState>,
    /// Where the keyboard is when it is in the field to write in.
    pub focus: FocusHandle,
    list: Entity<MessageScrollerState>,
    /// What each row was like when it was last measured: a row that is
    /// different is measured again.
    sigs: Vec<u64>,
    /// How much of the conversation was told when it was last looked at.
    told: u64,
    /// The steps whose details are shown against what is usual for them, and the thoughts that are open.
    flipped: HashSet<String>,
    /// Whether there is nothing written yet.
    empty: bool,
    /// What the field says when nothing is written: whom it speaks to, or what it is wanted for.
    says: String,
    /// Which of the offers of a question in which any may be chosen are chosen, by the question.
    picks: HashMap<u64, Vec<usize>>,
    /// The question that the keyboard was last turned to the field for.
    turned: Option<u64>,
    /// The files that go along with the message that is being written.
    files: Vec<Attached>,
    /// Whether the agent is on this computer, where the files are: a file is sent as where it is.
    local: bool,
    /// What is offered for the word that is being written, if there is a word to complete.
    offering: Option<Offering>,
    /// The files of the project of the agent, by their paths from where it works: asked for at the first `@`.
    index: Option<Arc<Vec<String>>>,
    /// Where the files in `index` are, and where they are being looked for.
    indexed_for: Option<PathBuf>,
    indexing_for: Option<PathBuf>,
    _subscriptions: Vec<Subscription>,
}

impl ChatView {
    pub fn new(terminal: Entity<Terminal>, theme: Theme, mono: SharedString, local: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
                .placeholder("Message\u{2026}")
        });
        let focus = gpui_kit::Focusable::focus_handle(&composer, cx);
        let count = terminal.read(cx).chat().map_or(0, |log| log.items.len());
        let list = cx.new(|cx| MessageScrollerState::new(count, cx));
        let sigs = terminal.read(cx).chat().map(|log| log.items.iter().map(signature).collect()).unwrap_or_default();
        let told = terminal.read(cx).chat().map_or(0, |log| log.told);
        let subscriptions = vec![
            cx.subscribe_in(&composer, window, |this, _, event: &InputEvent, window, cx| match event {
                // Return sends; Shift and Return begin another line.
                InputEvent::PressEnter { shift: false, .. } => this.send(window, cx),
                InputEvent::Change => {
                    let empty = this.composer.read(cx).value().trim().is_empty();
                    if empty != this.empty {
                        this.empty = empty;
                        cx.notify();
                    }
                    this.offer(cx);
                }
                InputEvent::Focus => cx.emit(ChatEvent::Focused),
                _ => {}
            }),
            // What the program tells, and what the pane does, change what is shown.
            cx.observe_in(&terminal, window, |this, _, window, cx| {
                this.sync(cx);
                this.address(window, cx);
                cx.notify();
            }),
        ];
        // The seconds that it has been at work are counted on the screen.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this.update(cx, |this, cx| {
                    if this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some()) {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut view = ChatView {
            terminal,
            theme,
            mono,
            composer,
            focus,
            list,
            sigs,
            told,
            flipped: HashSet::new(),
            empty: true,
            says: String::new(),
            picks: HashMap::new(),
            turned: None,
            files: Vec::new(),
            local,
            offering: None,
            index: None,
            indexed_for: None,
            indexing_for: None,
            _subscriptions: subscriptions,
        };
        view.address(window, cx);
        view
    }

    /// What the empty field says: whom it is that is written to, or, when a question waits that can be answered
    /// in words, that it is for that. A question that can only be answered in words has the keyboard.
    fn address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (who, free, words_only, has_commands) = match self.terminal.read(cx).chat() {
            Some(log) => {
                let asked = log.asked().filter(|ask| ask.shape.free.is_some());
                (
                    log.who.clone(),
                    asked.and_then(|ask| ask.shape.free.clone()),
                    asked.filter(|ask| ask.offers.is_empty()).map(|ask| ask.id),
                    !log.commands.is_empty(),
                )
            }
            None => Default::default(),
        };
        // What can be asked for while writing is said where it is written, as long as the field is empty.
        let hints = match (has_commands, self.local) {
            (true, true) => "  \u{b7}  / for commands, @ for files",
            (true, false) => "  \u{b7}  / for commands",
            (false, true) => "  \u{b7}  @ for files",
            (false, false) => "",
        };
        let placeholder = match (free, who.is_empty()) {
            (Some(words), _) => words,
            (None, true) => "Message\u{2026}".to_string(),
            (None, false) => format!("Message {who}\u{2026}{hints}"),
        };
        if placeholder != self.says {
            self.composer.update(cx, |input, cx| input.set_placeholder(placeholder.clone(), window, cx));
            self.says = placeholder;
        }
        if let Some(ask) = words_only
            && self.turned != Some(ask)
        {
            self.turned = Some(ask);
            window.focus(&self.focus, cx);
        }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// Types, as the input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        let text = text.to_string();
        self.composer.update(cx, |input, cx| input.replace(text, window, cx));
        cx.notify();
    }

    /// What is written, for a test to read.
    pub fn draft(&self, cx: &App) -> String {
        self.composer.read(cx).value().to_string()
    }

    /// What the list is told when the conversation changes: rows that came, and rows that are not as they
    /// were.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(log) = self.terminal.read(cx).chat() else {
            return;
        };
        if log.told == self.told {
            return;
        }
        let told = log.told;
        let sigs: Vec<u64> = log.items.iter().map(signature).collect();
        let before = std::mem::replace(&mut self.sigs, sigs.clone());
        self.told = told;
        if sigs.len() < before.len() {
            // It began again: all of it is to be told as new, and what was opened is shut.
            self.flipped.clear();
            self.list.update(cx, |list, cx| list.reset(sigs.len(), cx));
            return;
        }
        let changed: Vec<usize> = (0..before.len()).filter(|&at| before[at] != sigs[at]).collect();
        if sigs.len() > before.len() {
            let added = sigs.len() - before.len();
            self.list.update(cx, |list, cx| {
                list.append(added, cx);
            });
        }
        for at in changed {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(at..at + 1, cx);
            });
        }
    }

    /// Sends what is written: to the agent, or, when a question waits that can be answered in words, as the answer.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().trim().to_string();
        if !self.terminal.read(cx).chat().is_some_and(|log| log.ready && !log.over) {
            return;
        }
        let asked = self.terminal.read(cx).chat().and_then(|log| log.asked().filter(|ask| ask.shape.free.is_some()).cloned());
        // Files alone can be sent; an answer is words.
        if text.is_empty() && (asked.is_some() || self.files.is_empty()) {
            return;
        }
        match asked {
            Some(ask) if ask.shape.multi => self.submit_pick(ask.id, Some(text), cx),
            Some(ask) => self.terminal.read(cx).send_chat(&chat::Input::Reply { ask: ask.id, text }),
            None => {
                let files = std::mem::take(&mut self.files).into_iter().map(|file| file.path).collect();
                self.terminal.read(cx).send_chat(&chat::Input::Say { text, files });
            }
        }
        self.composer.update(cx, |input, cx| input.set_value("", window, cx));
        // What was said is at the end of it.
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        self.empty = true;
        cx.notify();
    }

    /// What is written is read again: what is offered goes with the word that the caret is at the end of. Commands
    /// are the agent's own, and are offered at a `/` that begins the message; files are those of the project, at an
    /// `@` (where the agent is on this computer).
    fn offer(&mut self, cx: &mut Context<Self>) {
        let (text, cursor) = {
            let composer = self.composer.read(cx);
            (composer.value().to_string(), composer.cursor())
        };
        // A question that waits is answered in the field, and the message is not what is written.
        let (commands, usable) = match self.terminal.read(cx).chat() {
            Some(log) if log.ready && !log.over && log.asked().is_none() => (log.commands.clone(), true),
            _ => (Vec::new(), false),
        };
        // Where the agent works is where the pane is; what the conversation says of it is for reading, and is the way
        // to it when the pane does not know.
        let root = self.terminal.read(cx).cwd.clone().or_else(|| {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            self.terminal.read(cx).chat().and_then(|log| crate::projects::expand_root(&log.cwd, home.as_deref()))
        });
        let word = if usable { chat_offer::word_at(&text, cursor) } else { None };
        let rows = match &word {
            Some(word) if word.kind == OfferKind::Command => {
                let rows = chat_offer::commands(&commands, &word.typed, OFFERS_MOST);
                // What is typed is all of the one command that goes with it: Enter is for sending it.
                if text.get(word.range.clone()).is_some_and(|typed| chat_offer::is_all_typed(&rows, typed)) {
                    Vec::new()
                } else {
                    rows
                }
            }
            Some(word) if self.local && root.is_some() => {
                let root = root.unwrap_or_default();
                self.want_index(&root, cx);
                match &self.index {
                    Some(index) if self.indexed_for.as_ref() == Some(&root) => chat_offer::files(index, &word.typed, OFFERS_MOST),
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        };
        self.offering = match word {
            Some(word) if !rows.is_empty() => Some(Offering { word, rows, at: 0 }),
            _ => None,
        };
        cx.notify();
    }

    /// The files of where the agent works are looked for, once, when the first `@` is typed.
    fn want_index(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.indexed_for.as_deref() == Some(root) || self.indexing_for.as_deref() == Some(root) {
            return;
        }
        self.indexing_for = Some(root.to_path_buf());
        let root = root.to_path_buf();
        cx.spawn(async move |this, cx| {
            let index = cx.background_executor().spawn(async move { crate::disk::index(&root) }).await;
            this.update(cx, |this, cx| {
                this.index = Some(Arc::new(index));
                this.indexed_for = this.indexing_for.take();
                this.offer(cx);
            })
            .ok();
        })
        .detach();
    }

    /// The arrows choose among the offers, and go round at the ends.
    fn offer_step(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(offering) = self.offering.as_mut() {
            let count = offering.rows.len() as isize;
            offering.at = (offering.at as isize + by).rem_euclid(count.max(1)) as usize;
            cx.notify();
        }
    }

    /// The chosen offer is put in place of the word that was being written, and a file goes along with the message.
    fn offer_accept(&mut self, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Offering { word, rows, at: chosen }) = self.offering.take() else {
            return;
        };
        let Some(offer) = rows.get(at.unwrap_or(chosen)).cloned() else {
            return;
        };
        let text = self.composer.read(cx).value().to_string();
        // The editor counts in UTF-16 units.
        let units = |upto: usize| text.get(..upto).map_or(0, |head| head.encode_utf16().count());
        let range = units(word.range.start)..units(word.range.end);
        let said = offer.text();
        self.composer.update(cx, |composer, cx| composer.replace_text_in_range(Some(range), &said, window, cx));
        window.focus(&self.focus, cx);
        if let Offer::File(path) = &offer
            && let Some(root) = self.indexed_for.clone()
        {
            self.attach(&[root.join(path)], cx);
        }
        cx.notify();
    }

    /// The offers are let go, with what is written left as it is.
    fn offer_close(&mut self, cx: &mut Context<Self>) {
        if self.offering.take().is_some() {
            cx.notify();
        }
    }

    /// What is offered, for a test to read: what the rows say, and which is chosen.
    pub fn offers(&self) -> Option<(Vec<String>, usize)> {
        self.offering.as_ref().map(|offering| (offering.rows.iter().map(Offer::title).collect(), offering.at))
    }

    /// The list of offers, above the field.
    fn offers_list(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let offering = self.offering.as_ref()?;
        let theme = self.theme;
        let top = if offering.at < OFFERS_SHOWN { 0 } else { offering.at + 1 - OFFERS_SHOWN };
        let rows = offering.rows.iter().enumerate().skip(top).take(OFFERS_SHOWN).map(|(at, offer)| {
            let chosen = at == offering.at;
            let (title, note) = (offer.title(), offer.note());
            named(
                div()
                    .id(("offer", at))
                    .h(px(OFFER_ROW))
                    .px(px(10.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .when(chosen, |this| this.bg(theme.row_selected))
                    .hover(|style| style.bg(theme.pill_hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.offer_accept(Some(at), window, cx)))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(matches!(offer, Offer::Command(_)), |this| this.font_family(self.mono.clone()))
                            .text_color(theme.text)
                            .child(SharedString::from(title)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(note)),
                    ),
                move || format!("offer-{at}"),
            )
        });
        Some(
            div()
                .absolute()
                .left(px(2.0))
                .right(px(2.0))
                .bottom(relative(1.0))
                .mb(px(6.0))
                .p(px(4.0))
                .flex()
                .flex_col()
                .gap(px(1.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(theme.overlay_border)
                .bg(theme.overlay)
                .shadow_md()
                .children(rows)
                .child(
                    div()
                        .px(px(10.0))
                        .pt(px(3.0))
                        .pb(px(1.0))
                        .text_size(px(10.5))
                        .text_color(theme.text_faint)
                        .child("\u{2191}\u{2193} to choose  \u{b7}  Enter or Tab to take it  \u{b7}  Esc to leave it"),
                )
                .into_any_element(),
        )
    }

    /// Asks which files are to go along with the next message.
    fn pick_files(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await {
                this.update(cx, |this, cx| this.attach(&paths, cx)).ok();
            }
        })
        .detach();
    }

    /// Files that go along with the next message: only files, each once, and not so many.
    pub fn attach(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if !self.local {
            return;
        }
        for path in paths {
            let (Some(text), Ok(meta)) = (path.to_str(), std::fs::metadata(path)) else {
                continue;
            };
            if meta.is_file() && self.files.len() < MOST_FILES && !self.files.iter().any(|file| file.path == text) {
                self.files.push(Attached { path: text.to_string(), size: meta.len() });
            }
        }
        cx.notify();
    }

    /// A file is not to go along after all.
    fn detach(&mut self, at: usize, cx: &mut Context<Self>) {
        if at < self.files.len() {
            self.files.remove(at);
            cx.notify();
        }
    }

    /// What goes along, for a test to read.
    pub fn attached(&self) -> Vec<String> {
        self.files.iter().map(|file| file.path.clone()).collect()
    }

    /// The files that go along with what is being written, as cards above the field, each with a way to take it
    /// back.
    fn files_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.files.is_empty() {
            return None;
        }
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let cards = self.files.iter().enumerate().map(|(at, file)| {
            let view = view.clone();
            let card = file_card(&file.path, Some(file.size), ("chat-file", at), theme).on_remove(move |_, _, cx| {
                view.update(cx, |this, cx| this.detach(at, cx)).ok();
            });
            named(div().flex_none().child(card), move || format!("chat-file-{at}"))
        });
        Some(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .pt(px(4.0))
                .pb(px(8.0))
                .pr(px(6.0))
                .children(cards)
                .into_any_element(),
        )
    }

    fn answer(&mut self, ask: u64, choice: Option<usize>, cx: &mut Context<Self>) {
        self.terminal.read(cx).send_chat(&chat::Input::Answer { ask, choice });
    }

    /// Which of the offers of a question are chosen, in the order they were.
    fn picks_of(&self, ask: u64) -> Vec<usize> {
        self.picks.get(&ask).cloned().unwrap_or_default()
    }

    /// An offer of a question in which any may be chosen is chosen, or is not any more.
    fn toggle_pick(&mut self, ask: u64, offer: usize, row: usize, cx: &mut Context<Self>) {
        let picks = self.picks.entry(ask).or_default();
        match picks.iter().position(|chosen| *chosen == offer) {
            Some(at) => {
                picks.remove(at);
            }
            None => picks.push(offer),
        }
        self.list.update(cx, |list, cx| {
            list.remeasure_items(row..row + 1, cx);
        });
        cx.notify();
    }

    /// What is chosen is the answer, and words of the user's own with it where there are some.
    fn submit_pick(&mut self, ask: u64, text: Option<String>, cx: &mut Context<Self>) {
        let chosen = self.picks_of(ask);
        self.terminal.read(cx).send_chat(&chat::Input::Pick { ask, chosen, text });
        self.picks.remove(&ask);
    }

    /// Changes a setting of the session: the agent is asked, and what it says is what it is.
    fn set(&mut self, id: String, value: String, cx: &mut Context<Self>) {
        self.terminal.read(cx).send_chat(&chat::Input::Set { id, value });
    }

    // ---- what can be changed

    /// What can be changed in the session (the mode, the model, how hard it thinks), as chips under the field,
    /// each of which opens a menu of its values.
    fn settings_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let log = self.terminal.read(cx).chat()?;
        if log.settings.is_empty() || !log.ready || log.over {
            return None;
        }
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let chips = log.settings.iter().enumerate().map(|(at, setting)| {
            let (id, name, current) = (setting.id.clone(), setting.name.clone(), setting.current.clone());
            let choices = setting.choices.clone();
            let view = view.clone();
            let label = chip_label(setting);
            let button = Button::new(("setting", at))
                .label(SharedString::from(label))
                .ghost()
                .compact()
                .with_size(Size::XSmall)
                .text_size(px(11.5))
                .text_color(theme.text_dim)
                .dropdown_caret(true)
                .tab_stop(false);
            // No tip on the chip: it would be drawn over the menu, which has the name of the setting at its head.
            let chip = button.dropdown_menu_with_anchor(Anchor::BottomLeft, {
                let (id, current) = (id.clone(), current.clone());
                move |mut menu, _, _| {
                    menu = menu.min_w(px(250.0)).max_h(px(340.0)).scrollable(true);
                    menu = menu.item(PopupMenuItem::label(SharedString::from(name.clone())));
                    for choice in &choices {
                        let (view, id, value) = (view.clone(), id.clone(), choice.value.clone());
                        let (title, note) = (choice.name.clone(), choice.note.clone());
                        let key = format!("chat-setting-{}-{}", id, crate::probe::slug(&choice.value, || "value".to_string()));
                        menu = menu.item(
                            PopupMenuItem::element(move |_, _| {
                                named(
                                    div()
                                        .w_full()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.0))
                                        .child(div().text_size(px(12.5)).truncate().child(SharedString::from(title.clone())))
                                        .when(!note.is_empty() && note != title, |this| {
                                            this.child(
                                                div().text_size(px(11.0)).opacity(0.62).truncate().child(SharedString::from(note.clone())),
                                            )
                                        }),
                                    {
                                        let key = key.clone();
                                        move || key.clone()
                                    },
                                )
                            })
                            .checked(choice.value == current)
                            .on_click(move |_, _, cx| {
                                view.update(cx, |this, cx| this.set(id.clone(), value.clone(), cx)).ok();
                            }),
                        );
                    }
                    menu
                }
            });
            named(div().flex_none().child(chip), move || format!("chat-setting-{id}"))
        });
        Some(div().flex().items_center().gap(px(2.0)).ml(px(-6.0)).children(chips).into_any_element())
    }

    /// Asks the agent to stop what it is doing, if it is doing something or waits to be answered.
    fn stop(&mut self, cx: &mut Context<Self>) {
        let busy = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some());
        if busy {
            self.terminal.read(cx).send_chat(&chat::Input::Cancel);
        }
    }

    /// Opens what a row has to show, or closes it.
    fn toggle(&mut self, key: &str, row: usize, cx: &mut Context<Self>) {
        if !self.flipped.remove(key) {
            self.flipped.insert(key.to_string());
        }
        self.list.update(cx, |list, cx| {
            list.remeasure_items(row..row + 1, cx);
        });
        cx.notify();
    }

    /// Whether what a row shows is shown: what is usual for it (`usual`), turned over if the user did.
    fn is_open(&self, key: &str, usual: bool) -> bool {
        usual != self.flipped.contains(key)
    }

    // ---- the line under the messages

    /// How far the plan has come and which step is at work, as a chip above the field, while the plan has steps to take:
    /// it takes the list to the plan, which has scrolled out of sight by then.
    fn plan_chip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(progress) = self.terminal.read(cx).chat().and_then(chat::ChatLog::progress) else {
            crate::probe::forget_named("chat-plan-chip");
            return None;
        };
        let theme = self.theme;
        let item = progress.item;
        let chip = div()
            .id("chat-plan-chip")
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(9.0))
            .py(px(3.0))
            .rounded_full()
            .bg(theme.chip)
            .border_1()
            .border_color(theme.card_border)
            .cursor_pointer()
            .hover(|style| style.bg(theme.pill_hover))
            .text_size(px(11.5))
            .text_color(theme.text_dim)
            .tooltip(widgets::tip("Plan", Some("Go to the plan in the conversation"), None, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.list.update(cx, |list, cx| {
                    list.scroll_to_item(item, cx);
                });
            }))
            .child(widgets::dot(theme.accent, 6.0))
            .child(div().flex_none().font_weight(FontWeight::MEDIUM).child(SharedString::from(progress.words())))
            .when_some(progress.step(), |this, step| {
                this.child(div().min_w_0().truncate().text_color(theme.text_faint).child(SharedString::from(step)))
            });
        Some(
            div()
                .flex_none()
                .min_w_0()
                .flex()
                .px(px(10.0))
                .pb(px(6.0))
                .child(named(chip, || "chat-plan-chip".to_string()))
                .into_any_element(),
        )
    }

    /// What is going on, in a line above the field: it is starting, it is at work, it waits to be answered, it
    /// is over.
    fn status(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let usage = usage_chip(log, theme);
        let line = div()
            .flex_none()
            .h(px(28.0))
            .px(px(10.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(12.0))
            .text_color(theme.text_dim);
        if log.over {
            return Some(
                line.child(widgets::dot(theme.text_faint, 6.0))
                    .child("The conversation has ended")
                    .into_any_element(),
            );
        }
        // Starting, unless it is the user who is waited for (the way to sign in to the agent is asked before it is up).
        if !log.ready && log.asked().is_none() {
            return Some(
                line.child(widgets::breathing(widgets::dot(theme.accent, 6.0), "chat-start"))
                    .child(SharedString::from(format!("Starting {}\u{2026}", if log.who.is_empty() { "the agent" } else { &log.who })))
                    .into_any_element(),
            );
        }
        if let Some(ask) = log.asked() {
            return Some(
                line.child(widgets::dot(theme.warn, 6.0))
                    .child(div().text_color(theme.warn).font_weight(FontWeight::MEDIUM).child("Waiting for you"))
                    .child(div().min_w_0().flex_1().truncate().text_color(theme.text_faint).child(SharedString::from(
                        ask.title.lines().find(|line| !line.trim().is_empty()).unwrap_or_default().to_string(),
                    )))
                    .children(usage)
                    .into_any_element(),
            );
        }
        // Nothing is going on: what the session has used of its context is what the line is for, where it is told.
        let Some(working) = log.working.as_ref() else {
            return usage.map(|chip| line.justify_end().child(chip).into_any_element());
        };
        let secs = working.for_how_long().as_secs();
        let doing = working.doing.clone();
        let label = if widgets::moves() {
            ShimmerText::new("Working").id("chat-working").font_weight(FontWeight::MEDIUM).into_any_element()
        } else {
            div().font_weight(FontWeight::MEDIUM).child("Working").into_any_element()
        };
        Some(
            line.child(widgets::breathing(widgets::dot(theme.accent, 6.0), "chat-working-dot"))
                .child(label)
                .when_some(doing, |this, doing| {
                    this.child(div().min_w_0().flex_1().truncate().text_color(theme.text_faint).child(SharedString::from(doing)))
                })
                .child(div().flex_none().text_color(theme.text_faint).child(SharedString::from(format!("{secs}s"))))
                .child(
                    div().flex_none().ml_auto().flex().items_center().gap(px(8.0)).children(usage).child(named(
                        round_button("chat-stop", assets::STOP, theme, 22.0)
                            .tooltip(widgets::tip("Stop", Some("Ask the agent to stop what it is doing"), Some("Ctrl-C".to_string()), theme))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.stop(cx))),
                        || "chat-stop".to_string(),
                    )),
                )
                .into_any_element(),
        )
    }
}

/// What the session has used of its context and what it cost, as a chip at the end of the line above the field. A context
/// that is nearly full is a warning: the agent has to sum it up soon, or let go of some of it.
fn usage_chip(log: &chat::ChatLog, theme: Theme) -> Option<AnyElement> {
    let Some((usage, words)) = log.usage.as_ref().and_then(|usage| usage.words().map(|words| (usage, words))) else {
        crate::probe::forget_named("chat-usage");
        return None;
    };
    let color = match usage.percent() {
        Some(95..) => theme.danger,
        Some(80..) => theme.warn,
        _ => theme.text_faint,
    };
    let chip = div()
        .id("chat-usage")
        .flex_none()
        .text_size(px(11.5))
        .text_color(color)
        .tooltip(widgets::tip_with("Context".to_string(), usage.details(), theme))
        .child(SharedString::from(words));
    Some(named(chip, || "chat-usage".to_string()).into_any_element())
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let terminal = self.terminal.clone();
        let mono = self.mono.clone();
        let (who, usable, nothing) = terminal
            .read(cx)
            .chat()
            .map(|log| (log.who.clone(), log.ready && !log.over, log.ready && !log.over && log.items.is_empty()))
            .unwrap_or_default();

        let rows = {
            let (terminal, view, mono) = (terminal.clone(), view.clone(), mono.clone());
            MessageScroller::new("chat-list", self.list.clone(), move |ix, window, cx| {
                let item = terminal.read(cx).chat().and_then(|log| log.items.get(ix)).cloned();
                match item {
                    Some(item) => row(&item, ix, theme, &mono, &view, window, cx),
                    None => div().into_any_element(),
                }
            })
            .with_row_style(StyleRefinement::default().pb(px(12.0)).px(px(2.0)))
            .with_list_style(StyleRefinement::default().pt(px(10.0)).pb(px(6.0)))
            .with_jump_button_label("Latest")
        };

        let sending = (!self.empty || !self.files.is_empty()) && usable;
        let clip = (self.local && usable).then(|| {
            named(
                round_button("chat-attach", assets::CLIP, theme, 24.0)
                    .tooltip(widgets::tip("Attach files", Some("Or drop them on the field"), None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_files(cx))),
                || "chat-attach".to_string(),
            )
        });
        let chips = self.settings_row(cx);
        let settings = (clip.is_some() || chips.is_some()).then(|| {
            div().flex().items_center().gap(px(2.0)).ml(px(-6.0)).children(clip).children(chips).into_any_element()
        });
        let files = self.files_row(cx);
        let offers = self.offers_list(cx);
        let composer = div()
            .flex_none()
            .relative()
            .px(px(2.0))
            .pb(px(2.0))
            .children(offers)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pl(px(12.0))
                    .pr(px(6.0))
                    .pt(px(6.0))
                    .pb(if settings.is_some() { px(4.0) } else { px(6.0) })
                    .rounded(px(12.0))
                    .bg(theme.chip)
                    .border_1()
                    .border_color(if self.focus.is_focused(window) { theme.card_focus_border } else { theme.card_border })
                    .when(self.local, |this| {
                        this.drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(theme.accent))
                            .on_drop(cx.listener(|this, dropped: &ExternalPaths, _, cx| this.attach(dropped.paths(), cx)))
                    })
                    .children(files)
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(6.0))
                            .child(
                                div()
                                .flex_1()
                                .min_w_0()
                                .py(px(2.0))
                                .key_context(if self.offering.is_some() { "Composer Offering" } else { "Composer" })
                                .on_action(cx.listener(|this, _: &OfferUp, _, cx| this.offer_step(-1, cx)))
                                .on_action(cx.listener(|this, _: &OfferDown, _, cx| this.offer_step(1, cx)))
                                .on_action(cx.listener(|this, _: &OfferAccept, window, cx| this.offer_accept(None, window, cx)))
                                .on_action(cx.listener(|this, _: &OfferClose, _, cx| this.offer_close(cx)))
                                .child(
                                    Textarea::new(&self.composer)
                                        .appearance(false)
                                        .bordered(false)
                                        .disabled(!usable)
                                        .text_size(px(TEXT)),
                                ),
                            )
                            .child(named(
                                round_button("chat-send", assets::SEND, theme, 28.0)
                                    .selected(sending)
                                    .tooltip(widgets::tip(
                                        "Send",
                                        Some("Enter sends, Shift and Enter begin a new line"),
                                        Some("\u{21a9}".to_string()),
                                        theme,
                                    ))
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send(window, cx))),
                                || "chat-send".to_string(),
                            )),
                    )
                    .children(settings),
            );

        let status = self.status(cx);
        let plan = self.plan_chip(cx);
        named(
            div()
                .size_full()
                .min_h_0()
                .flex()
                .flex_col()
                .key_context("Chat")
                // Ctrl-C stops the agent, as it does on the screen of the program; the field has no use for it.
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    let keys = &event.keystroke;
                    let plain = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt && !keys.modifiers.shift;
                    // Escape stops it too, when there is nothing written that it would be taken for.
                    let escape = keys.key == "escape" && plain && this.empty && this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some());
                    let interrupt = keys.key == "c" && keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt;
                    if escape || interrupt {
                        this.stop(cx);
                        cx.stop_propagation();
                    }
                }))
                .child(div().flex_1().min_h_0().relative().child(rows).when(nothing, |this| this.child(greeting(&who, theme))))
                .children(status)
                .children(plan)
                .child(composer),
            || "chat".to_string(),
        )
    }
}

/// What the conversation shows before anything is said: who it is with, and how to begin.
fn greeting(who: &str, theme: Theme) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .px(px(24.0))
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_dim)
                .child(SharedString::from(if who.is_empty() { "The agent is ready".to_string() } else { format!("{who} is ready") })),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(theme.text_faint)
                .child("Write below. Enter sends, Shift and Enter begin a new line."),
        )
        .into_any_element()
}

/// What a chip says of a setting: its value, with what it is when that is not plain from the value.
fn chip_label(setting: &chat::Setting) -> String {
    let value = setting.current_name();
    let short: String = if value.chars().count() > 34 {
        let mut cut: String = value.chars().take(33).collect();
        cut.push('\u{2026}');
        cut
    } else {
        value.to_string()
    };
    match setting.category.as_str() {
        "model" => short,
        "thought_level" => format!("Thinking: {short}"),
        "mode" => format!("Mode: {short}"),
        _ => format!("{}: {short}", setting.name),
    }
}

// ---- what a row is --------------------------------------------------------------------------

/// What tells a row apart from what it was: when it is different, it is measured again.
fn signature(item: &Item) -> u64 {
    let mut hasher = DefaultHasher::new();
    match item {
        Item::User { text, queued, files } => (0u8, text, queued, files).hash(&mut hasher),
        Item::Said(text) => (1u8, text).hash(&mut hasher),
        Item::Thought(text) => (2u8, text.len()).hash(&mut hasher),
        Item::Tool(tool) => (
            3u8,
            &tool.title,
            match tool.state {
                ToolState::Running => 0u8,
                ToolState::Done => 1,
                ToolState::Failed => 2,
                ToolState::Stopped => 3,
            },
            tool.details.len(),
            tool.whole.len(),
        )
            .hash(&mut hasher),
        Item::Plan(steps) => {
            4u8.hash(&mut hasher);
            for step in steps {
                (&step.what, step.status as u8).hash(&mut hasher);
            }
        }
        Item::Ask(ask) => (
            5u8,
            ask.id,
            ask.answer.is_some(),
            ask.details.len(),
            ask.offers.len(),
            ask.title.len(),
            ask.shape.multi,
            ask.shape.notes.len(),
            ask.shape.free.is_some(),
        )
            .hash(&mut hasher),
        Item::Footer { how, words, secs } => (6u8, *how as u8, words, secs).hash(&mut hasher),
        Item::Note { text, bad } => (7u8, text, bad).hash(&mut hasher),
    }
    hasher.finish()
}

/// What is written of how a conversation ended is a mark and some words.
fn ended(how: How, theme: Theme) -> (&'static str, gpui_kit::Hsla) {
    match how {
        How::Fine => (assets::CHECK, theme.ok),
        How::Stopped => (assets::STOP, theme.warn),
        How::Failed => (assets::ALERT, theme.danger),
    }
}

/// One thing of the conversation, as a row of the list.
fn row(item: &Item, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, _window: &mut Window, cx: &mut App) -> AnyElement {
    match item {
        Item::User { text, queued, files } => user_row(text, files, *queued, ix, theme),
        Item::Said(text) => said_row(text, ix, theme),
        Item::Thought(text) => thought_row(text, ix, theme, view, cx),
        Item::Tool(tool) => tool_row(tool, ix, theme, mono, view, cx),
        Item::Plan(steps) => plan_row(steps, theme),
        Item::Ask(ask) => ask_row(ask, ix, theme, mono, view, cx),
        Item::Footer { how, words, secs } => {
            let (icon, color) = ended(*how, theme);
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(11.5))
                .text_color(if *how == How::Failed { theme.danger } else { theme.text_faint })
                .child(glyph(icon, 11.0, color))
                .child(SharedString::from(format!("{words} \u{b7} {}", seconds(*secs))))
                .into_any_element()
        }
        Item::Note { text, bad } => div()
            .w_full()
            .font_family(mono.clone())
            .text_size(px(11.5))
            .text_color(if *bad { theme.danger } else { theme.text_faint })
            .child(SharedString::from(text.clone()))
            .into_any_element(),
    }
}

fn seconds(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs} s"),
        60..=3599 => format!("{} min {} s", secs / 60, secs % 60),
        _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
    }
}

/// What the agent says: Markdown, with a way to copy what it said, all of it or the code in it, that shows where
/// the pointer is.
fn said_row(text: &str, ix: usize, theme: Theme) -> AnyElement {
    let group: SharedString = format!("said-{ix}").into();
    div()
        .w_full()
        .relative()
        .group(group.clone())
        .text_size(px(TEXT))
        .text_color(theme.text)
        .line_height(relative(1.55))
        .child(TextView::markdown(("said", ix), text.to_string()).code_block_actions(move |block, _, _| {
            let code = block.code();
            let mut hasher = DefaultHasher::new();
            code.hash(&mut hasher);
            Clipboard::new(SharedString::from(format!("copy-code-{ix}-{:x}", hasher.finish())))
                .value(code)
                .tooltip("Copy the code")
        }))
        .child(
            div()
                .absolute()
                .top(px(-8.0))
                .right(px(0.0))
                .rounded(px(widgets::RADIUS))
                .bg(theme.chip)
                .border_1()
                .border_color(theme.card_border)
                .opacity(0.0)
                .group_hover(group, |style| style.opacity(1.0))
                .child(named(
                    div().child(Clipboard::new(("copy-said", ix)).value(SharedString::from(text.to_string())).tooltip("Copy the message")),
                    move || format!("chat-copy-{ix}"),
                )),
        )
        .into_any_element()
}

/// A file, as a card: a picture of it when it is one, else what kind it is.
fn file_card(path: &str, size: Option<u64>, id: (&'static str, usize), theme: Theme) -> Attachment {
    let name = Path::new(path).file_name().map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned());
    let extension = Path::new(path).extension().map(|extension| extension.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let image = matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp");
    let media = if image {
        AttachmentMedia::new().src(PathBuf::from(path))
    } else {
        AttachmentMedia::new().child(glyph(assets::FILE, 14.0, theme.text_dim))
    };
    let kind = if extension.is_empty() { "File".to_string() } else { extension.to_ascii_uppercase() };
    let about = match size {
        Some(bytes) => format!("{kind} \u{b7} {}", bytes_shown(bytes)),
        None => kind,
    };
    Attachment::new()
        .id(id)
        .with_size(Size::XSmall)
        .tooltip(SharedString::from(path.to_string()))
        .media(media)
        .content(
            AttachmentContent::new()
                .title(AttachmentTitle::new(SharedString::from(name)))
                .description(AttachmentDescription::new(SharedString::from(about))),
        )
}

/// How big a file is, in the words of the one who looks at it.
fn bytes_shown(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.0} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

fn user_row(text: &str, files: &[String], queued: bool, ix: usize, theme: Theme) -> AnyElement {
    let bubble = Bubble::new()
        .alignment(MessageAlignment::End)
        .with_variant(BubbleVariant::Tinted)
        .child(div().text_size(px(TEXT)).text_color(theme.text).whitespace_normal().child(SharedString::from(text.to_string())));
    let message = Message::new()
        .id(("user", ix))
        .alignment(MessageAlignment::End)
        .content(MessageContent::new().bubble(bubble))
        .when(queued, |message| {
            message.footer(
                gpui_kit::component::message::MessageFooter::new()
                    .content_inset(false)
                    .child("Waits until the agent is free"),
            )
        });
    // What went along is above the words, at the same edge.
    let cards = files.iter().enumerate().map(|(at, path)| div().flex_none().child(file_card(path, None, ("user-file", ix * 100 + at), theme)));
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .opacity(if queued { 0.7 } else { 1.0 })
        .when(!files.is_empty(), |this| this.child(div().w_full().flex().flex_wrap().justify_end().gap(px(6.0)).children(cards)))
        .when(!text.trim().is_empty() || queued, |this| this.child(message))
        .into_any_element()
}

/// A line that stands for what an agent thought, which opens.
fn thought_row(text: &str, ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let key = format!("thought-{ix}");
    let open = view.read_with(cx, |this, _| this.is_open(&key, false)).unwrap_or(false);
    let toggle = view.clone();
    let header = div()
        .id(("thought", ix))
        .flex()
        .items_center()
        .gap(px(5.0))
        .cursor_pointer()
        .text_size(px(12.0))
        .text_color(theme.text_faint)
        .hover(|style| style.text_color(theme.text_dim))
        .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 11.0, theme.text_faint))
        .child("Thinking")
        .on_click(move |_: &ClickEvent, _, cx| {
            let key = key.clone();
            toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
        });
    let header = named(header, move || format!("chat-thought-{ix}"));
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(header)
        .when(open, |this| {
            this.child(
                div()
                    .pl(px(16.0))
                    .text_size(px(12.5))
                    .text_color(theme.text_dim)
                    .line_height(relative(1.5))
                    .child(TextView::markdown(("thinking", ix), text.to_string())),
            )
        })
        .into_any_element()
}

/// What the agent did: a line with its mark, which opens to show what came of it.
fn tool_row(tool: &Tool, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    // By its place in the conversation: an agent may number its tools again in the next turn.
    let key = format!("tool-{ix}");
    // What changed a file is shown, as it is what is looked for; what was printed is not.
    let edits = tool.details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    // How many lines it changed, when all of them are in sight.
    let counts = change_counts(&tool.details);
    let open = !tool.details.is_empty() && view.read_with(cx, |this, _| this.is_open(&key, edits)).unwrap_or(edits);
    let mark: AnyElement = match tool.state {
        ToolState::Running => widgets::breathing(widgets::dot(theme.accent, 7.0), ("tool-dot", ix)),
        ToolState::Done => glyph(assets::CHECK, 12.0, theme.ok).into_any_element(),
        ToolState::Failed => glyph(assets::CLOSE, 12.0, theme.danger).into_any_element(),
        ToolState::Stopped => glyph(assets::STOP, 10.0, theme.text_faint).into_any_element(),
    };
    let more = tool.details.len();
    let toggle = view.clone();
    let header = div()
        .id(("tool", ix))
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(6.0))
        .when(more > 0, |this| {
            this.cursor_pointer().hover(|style| style.bg(theme.pill_hover)).on_click({
                let key = key.clone();
                move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                }
            })
        })
        .child(div().w(px(14.0)).flex_none().flex().items_center().justify_center().child(mark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.5))
                .text_color(match tool.state {
                    ToolState::Failed => theme.danger,
                    ToolState::Stopped => theme.text_dim,
                    _ => theme.text,
                })
                .child(SharedString::from(tool.title.clone())),
        )
        .when_some(counts, |this, counts| this.child(counts_chip(counts, theme, mono)))
        .when(!edits && tool.kind != "other" && !tool.kind.is_empty(), |this| {
            this.child(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(tool.kind.clone())))
        })
        .when(more > 0, |this| {
            this.child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 11.0, theme.text_faint))
        });
    let header = named(header, move || format!("chat-tool-{ix}"));
    let mut card = div()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(widgets::RADIUS))
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .child(header);
    // Where the card has only a part of what was printed, it has a way to the rest of it, and back.
    let can_open = !tool.whole.is_empty();
    let all = can_open && view.read_with(cx, |this, _| this.is_open(&format!("all-{ix}"), false)).unwrap_or(false);
    if open {
        card = card.child(if all { details_most(&tool.whole, usize::MAX, theme, mono) } else { details(&tool.details, theme, mono) });
    }
    card = card.children(all_control(tool, ix, open && can_open, all, theme, view));
    card.into_any_element()
}

/// How many lines were added and how many taken away, when what is shown of a change is all of it (a change of which
/// some is not in sight has no count to give).
fn change_counts(lines: &[Detail]) -> Option<(usize, usize)> {
    let edits = lines.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    (edits && !lines.iter().any(|detail| matches!(detail, Detail::More(_)))).then(|| {
        lines.iter().fold((0usize, 0usize), |(added, removed), detail| match detail {
            Detail::Added(_) => (added + 1, removed),
            Detail::Removed(_) => (added, removed + 1),
            _ => (added, removed),
        })
    })
}

/// `+3 −2`, in the colours of the lines it counts.
fn counts_chip((added, removed): (usize, usize), theme: Theme, mono: &SharedString) -> Div {
    div()
        .flex_none()
        .flex()
        .gap(px(5.0))
        .text_size(px(11.0))
        .font_family(mono.clone())
        .child(div().text_color(theme.ok).child(SharedString::from(format!("+{added}"))))
        .child(div().text_color(theme.danger).child(SharedString::from(format!("\u{2212}{removed}"))))
}

/// The lines of what a step printed or changed, as a code view shows them.
fn details(lines: &[Detail], theme: Theme, mono: &SharedString) -> Div {
    details_most(lines, MOST_DETAIL, theme, mono)
}

/// The same, with so many lines of them at most: a card that was opened to show all it has is let show them all.
fn details_most(lines: &[Detail], most: usize, theme: Theme, mono: &SharedString) -> Div {
    let shown = lines.iter().take(most);
    div()
        .w_full()
        .flex()
        .flex_col()
        .py(px(4.0))
        .border_t_1()
        .border_color(theme.card_border)
        .font_family(mono.clone())
        .text_size(px(SMALL))
        .children(shown.map(|line| {
            let (mark, text, color, fill) = match line {
                Detail::Output(text) => ("\u{2502}", text.clone(), theme.text_dim, None),
                Detail::File(path) => ("~", path.clone(), theme.accent, None),
                Detail::Added(text) => ("+", text.clone(), theme.ok, Some(theme.ok.opacity(0.10))),
                Detail::Removed(text) => ("\u{2212}", text.clone(), theme.danger, Some(theme.danger.opacity(0.10))),
                Detail::Same(text) => (" ", text.clone(), theme.text_dim, None),
                Detail::Skip(count) => ("\u{2026}", format!("{count} unchanged lines"), theme.text_faint, None),
                Detail::More(count) => ("\u{2026}", format!("{count} more lines"), theme.text_faint, None),
                Detail::Left(count) => ("\u{2026}", format!("{count} lines left out"), theme.text_faint, None),
            };
            div()
                .w_full()
                .flex()
                .gap(px(8.0))
                .px(px(10.0))
                .when_some(fill, |this, fill| this.bg(fill))
                .text_color(color)
                .child(div().w(px(10.0)).flex_none().child(mark))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(text)))
        }))
        .when(lines.len() > most, |this| {
            this.child(
                div()
                    .px(px(28.0))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(format!("\u{2026} {} more lines", lines.len() - most))),
            )
        })
}

/// What the way to the whole of what a tool printed says: how many lines it opens to, of how many that were printed
/// when it cannot hold them all.
fn all_words(kept: usize, left: usize) -> String {
    if left == 0 { format!("Show all {kept} lines") } else { format!("Show {kept} of {} lines", kept + left) }
}

/// The way to the whole of what a tool printed, under the lines that its card shows of it, and the way back. A script
/// finds it by a name that says which way it goes, so that the name of the way that is not offered is not there.
fn all_control(tool: &Tool, ix: usize, shown: bool, all: bool, theme: Theme, view: &WeakEntity<ChatView>) -> Option<AnyElement> {
    let (way, other) = if all { ("less", "all") } else { ("all", "less") };
    crate::probe::forget_named(&format!("chat-tool-{other}-{ix}"));
    if !shown {
        crate::probe::forget_named(&format!("chat-tool-{way}-{ix}"));
        return None;
    }
    let (kept, left) = tool.whole_lines();
    let words = if all { "Show less".to_string() } else { all_words(kept, left) };
    let key = format!("all-{ix}");
    let toggle = view.clone();
    let control = div()
        .id(("tool-all", ix))
        .w_full()
        .px(px(28.0))
        .py(px(5.0))
        .border_t_1()
        .border_color(theme.card_border)
        .cursor_pointer()
        .text_size(px(11.5))
        .text_color(theme.accent)
        .hover(|style| style.bg(theme.pill_hover))
        .child(SharedString::from(words))
        .on_click(move |_: &ClickEvent, _, cx| {
            let key = key.clone();
            toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
        });
    Some(named(control, move || format!("chat-tool-{way}-{ix}")).into_any_element())
}

/// What it means to do, as a list that is ticked off.
fn plan_row(steps: &[Step], theme: Theme) -> AnyElement {
    let done = steps.iter().filter(|step| step.status == StepStatus::Done).count();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .px(px(12.0))
        .py(px(9.0))
        .rounded(px(widgets::RADIUS))
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_dim)
                .child("Plan")
                .child(div().text_color(theme.text_faint).child(SharedString::from(format!("{done}/{}", steps.len())))),
        )
        .children(steps.iter().map(|step| {
            let (mark, color): (AnyElement, _) = match step.status {
                StepStatus::Done => (glyph(assets::CHECK, 12.0, theme.ok).into_any_element(), theme.text_faint),
                StepStatus::Doing => (widgets::dot(theme.accent, 7.0).into_any_element(), theme.text),
                StepStatus::Pending => (
                    div().size(px(7.0)).rounded_full().border_1().border_color(theme.text_faint).into_any_element(),
                    theme.text_dim,
                ),
            };
            div()
                .flex()
                .items_start()
                .gap(px(8.0))
                .text_size(px(12.5))
                .text_color(color)
                .when(step.status == StepStatus::Doing, |this| this.font_weight(FontWeight::MEDIUM))
                .child(div().w(px(14.0)).h(px(18.0)).flex_none().flex().items_center().justify_center().child(mark))
                .child(div().flex_1().min_w_0().child(SharedString::from(step.what.clone())))
        }))
        .into_any_element()
}

/// What was asked and answered: a line with what the answer was, which opens to show what it was about.
fn answered_row(ask: &Ask, answer: &chat::Answer, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    // Its buttons are gone: a script is not to find them where they were.
    crate::probe::forget_named(&format!("chat-ask-{}-", ask.id));
    let (icon, color) = match (answer.ok, &answer.label) {
        (true, _) => (assets::CHECK, theme.ok),
        (false, Some(_)) => (assets::CLOSE, theme.danger),
        (false, None) => (assets::CLOSE, theme.text_faint),
    };
    let said = answer.label.clone().unwrap_or_else(|| "Left unanswered".to_string());
    // What a change was is what is looked for, as it is with the tools: it stays open.
    let key = format!("ask-{}", ask.id);
    let edits = ask.details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    let counts = change_counts(&ask.details);
    let more = !ask.details.is_empty();
    let open = more && view.read_with(cx, |this, _| this.is_open(&key, edits)).unwrap_or(edits);
    let toggle = view.clone();
    let header = div()
        .id(("answered", ix))
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(6.0))
        .text_size(px(12.5))
        .text_color(theme.text_dim)
        .when(more, |this| {
            this.cursor_pointer().hover(|style| style.bg(theme.pill_hover)).on_click({
                let key = key.clone();
                move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                }
            })
        })
        .child(div().w(px(14.0)).flex_none().flex().items_center().justify_center().child(glyph(icon, 12.0, color)))
        .map(|header| {
            // What is asked to be let is the tool, which the card above it is of: the answer is the news.
            if ask.what == AskKind::Permission {
                header
                    .child(div().flex_none().child(SharedString::from(said)))
                    .child(div().min_w_0().truncate().text_color(theme.text_faint).child(SharedString::from(ask.title.clone())))
            } else {
                header
                    .child(div().min_w_0().truncate().child(SharedString::from(ask.title.clone())))
                    .child(div().flex_none().ml_auto().text_color(theme.text_faint).child(SharedString::from(said)))
            }
        })
        .when(more, |this| {
            this.child(
                div()
                    .flex_none()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .when_some(counts, |this, counts| this.child(counts_chip(counts, theme, mono)))
                    .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 11.0, theme.text_faint)),
            )
        });
    let header = named(header, move || format!("chat-answered-{ix}"));
    let mut card = div()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(widgets::RADIUS))
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .child(header);
    if open {
        card = card.child(details(&ask.details, theme, mono));
    }
    card.into_any_element()
}

/// What the agent asks: what it wants to do, and the buttons to answer with. Once it is answered it is a line.
///
/// A question that has more to say of its choices (words that go with them), or many of them, or that may take
/// more than one, shows them as rows to choose from; a few short ones are buttons. A question that may be answered
/// in words says that the field below is where.
fn ask_row(ask: &Ask, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (kind, tone) = match ask.what {
        AskKind::Permission => ("Permission", theme.warn),
        AskKind::Question => ("Question", theme.accent),
        AskKind::Plan => ("Plan", theme.accent),
    };
    if let Some(answer) = &ask.answer {
        return answered_row(ask, answer, ix, theme, mono, view, cx);
    }
    let id = ask.id;
    let shape = &ask.shape;
    let picks = view.read_with(cx, |this, _| this.picks_of(id)).unwrap_or_default();
    let as_rows = ask.what == AskKind::Question
        && (shape.multi
            || shape.notes.iter().any(|note| !note.is_empty())
            || ask.offers.len() > 3
            || ask.offers.iter().any(|offer| offer.chars().count() > 26));

    let options: AnyElement = if as_rows {
        div()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .children(ask.offers.iter().enumerate().map(|(at, offer)| {
                let note = shape.notes.get(at).filter(|note| !note.is_empty()).cloned();
                let chosen = picks.contains(&at);
                let recommended = shape.pick == Some(at);
                let multi = shape.multi;
                let answer = view.clone();
                let mark: AnyElement = if multi {
                    div()
                        .mt(px(1.0))
                        .size(px(16.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(if chosen { tone } else { theme.text_faint })
                        .when(chosen, |this| this.bg(tone).child(glyph(assets::CHECK, 11.0, theme.on_fill)))
                        .into_any_element()
                } else {
                    div()
                        .mt(px(1.0))
                        .size(px(16.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(if recommended { tone } else { theme.text_faint })
                        .when(recommended, |this| this.child(div().size(px(6.0)).rounded_full().bg(tone)))
                        .into_any_element()
                };
                let option = div()
                    .id(("ask-option", id as usize * 64 + at))
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(10.0))
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(if chosen { tone.opacity(0.7) } else { theme.card_border })
                    .bg(if chosen { tone.opacity(0.12) } else { theme.chip })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.pill_hover))
                    .child(mark)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(div().min_w_0().child(SharedString::from(offer.clone())))
                                    .when(recommended, |this| {
                                        this.child(
                                            div()
                                                .flex_none()
                                                .px(px(6.0))
                                                .rounded(px(4.0))
                                                .bg(tone.opacity(0.16))
                                                .text_size(px(10.5))
                                                .text_color(tone)
                                                .child("Recommended"),
                                        )
                                    }),
                            )
                            .when_some(note, |this, note| {
                                this.child(
                                    div()
                                        .text_size(px(12.0))
                                        .line_height(relative(1.45))
                                        .text_color(theme.text_dim)
                                        .child(SharedString::from(note)),
                                )
                            }),
                    )
                    .on_click(move |_: &ClickEvent, _, cx| {
                        answer
                            .update(cx, |this, cx| {
                                if multi {
                                    this.toggle_pick(id, at, ix, cx);
                                } else {
                                    this.answer(id, Some(at), cx);
                                }
                            })
                            .ok();
                    });
                named(option, move || format!("chat-ask-{id}-{at}"))
            }))
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_wrap()
            .gap(px(6.0))
            .children(ask.offers.iter().enumerate().map(|(at, offer)| {
                let lowered = offer.to_lowercase();
                let rejects = ["reject", "deny", "no", "don't", "do not", "cancel", "skip"]
                    .iter()
                    .any(|word| lowered == *word || lowered.starts_with(&format!("{word} ")));
                let answer = view.clone();
                let button = Button::new(("ask", id as usize * 64 + at))
                    .label(SharedString::from(offer.clone()))
                    .with_size(Size::Small)
                    .h(px(28.0))
                    .px(px(12.0))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .tab_stop(false)
                    .map(|button| {
                        if rejects {
                            button.ghost()
                        } else if shape.pick == Some(at) || (shape.pick.is_none() && at == 0 && ask.what != AskKind::Question) {
                            button.primary()
                        } else {
                            button.outline()
                        }
                    })
                    .on_click(move |_: &ClickEvent, _, cx| {
                        answer.update(cx, |this, cx| this.answer(id, Some(at), cx)).ok();
                    });
                named(button, move || format!("chat-ask-{id}-{at}"))
            }))
            .into_any_element()
    };

    // What it asks: the first paragraph is the question, the others are what is to be known to answer it.
    let mut paragraphs = ask.title.split("\n\n").map(str::trim).filter(|part| !part.is_empty());
    let question = paragraphs.next().unwrap_or_default().to_string();
    let more: Vec<String> = paragraphs.map(str::to_string).collect();

    // What the card has below the choices: sending what is chosen, and letting go.
    let skip = {
        let answer = view.clone();
        named(
            Button::new(("ask-skip", id as usize))
                .label("Skip")
                .with_size(Size::Small)
                .h(px(28.0))
                .px(px(12.0))
                .text_size(px(12.5))
                .ghost()
                .tab_stop(false)
                .on_click(move |_: &ClickEvent, _, cx| {
                    answer.update(cx, |this, cx| this.answer(id, None, cx)).ok();
                }),
            move || format!("chat-ask-{id}-skip"),
        )
    };
    let send = shape.multi.then(|| {
        let answer = view.clone();
        let count = picks.len();
        named(
            Button::new(("ask-send", id as usize))
                .label(SharedString::from(if count == 0 { "Send".to_string() } else { format!("Send {count}") }))
                .with_size(Size::Small)
                .h(px(28.0))
                .px(px(14.0))
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .primary()
                .tab_stop(false)
                .on_click(move |_: &ClickEvent, _, cx| {
                    answer.update(cx, |this, cx| this.submit_pick(id, None, cx)).ok();
                }),
            move || format!("chat-ask-{id}-send"),
        )
    });
    let has_choices = !ask.offers.is_empty();

    div()
        .id(("ask", ix))
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(10.0))
        .rounded(px(widgets::RADIUS))
        .bg(tone.opacity(0.07))
        .border_1()
        .border_color(tone.opacity(0.35))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().flex_none().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(tone).child(kind))
                .when_some(shape.step, |this, (at, of)| {
                    this.child(
                        div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(format!("{} of {of}", at + 1))),
                    )
                })
                .when_some(shape.head.clone(), |this, head| {
                    this.child(
                        div()
                            .ml_auto()
                            .max_w(px(200.0))
                            .truncate()
                            .px(px(7.0))
                            .py(px(1.0))
                            .rounded(px(5.0))
                            .bg(theme.card_border)
                            .text_size(px(11.0))
                            .text_color(theme.text_dim)
                            .child(SharedString::from(head)),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(relative(1.4))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(SharedString::from(question)),
                )
                .children(more.into_iter().map(|part| {
                    div()
                        .text_size(px(12.5))
                        .line_height(relative(1.45))
                        .text_color(theme.text_dim)
                        .child(SharedString::from(part))
                })),
        )
        .when(!ask.details.is_empty(), |this| {
            this.child(
                div()
                    .rounded(px(widgets::RADIUS - 2.0))
                    .bg(theme.card_border)
                    .child(details(&ask.details, theme, mono).border_t_0()),
            )
        })
        .when(has_choices, |this| this.child(options))
        .when_some(shape.free.clone().filter(|_| true), |this, words| {
            this.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .text_size(px(11.5))
                    .text_color(theme.text_faint)
                    .child(glyph(assets::CHEVRON_DOWN, 11.0, theme.text_faint))
                    .child(SharedString::from(if has_choices { format!("Or write your own below \u{b7} {words}") } else { "Write the answer below".to_string() })),
            )
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .children(send)
                .when(ask.what == AskKind::Question, |this| this.child(skip)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_that_is_different_is_not_the_same_row() {
        let said = Item::Said("one".to_string());
        assert_eq!(signature(&said), signature(&Item::Said("one".to_string())));
        assert_ne!(signature(&said), signature(&Item::Said("one two".to_string())));
        let tool = |state, details: Vec<Detail>| Item::Tool(Tool { id: "t".into(), title: "Read".into(), kind: "read".into(), state, details, whole: Vec::new() });
        assert_ne!(signature(&tool(ToolState::Running, vec![])), signature(&tool(ToolState::Done, vec![])));
        assert_ne!(
            signature(&tool(ToolState::Done, vec![])),
            signature(&tool(ToolState::Done, vec![Detail::Output("x".into())]))
        );
        // The same words of another kind are not the same.
        assert_ne!(signature(&Item::Said("x".into())), signature(&Item::Thought("x".into())));
    }

    #[test]
    fn a_row_that_has_more_to_open_to_is_not_the_same_row_and_the_way_to_it_says_how_much_there_is() {
        let tool = |whole: Vec<Detail>| {
            Item::Tool(Tool { id: "t".into(), title: "Run".into(), kind: "execute".into(), state: ToolState::Done, details: vec![], whole })
        };
        assert_ne!(signature(&tool(vec![])), signature(&tool(vec![Detail::Output("x".into())])));
        assert_eq!(all_words(60, 0), "Show all 60 lines");
        assert_eq!(all_words(240, 4760), "Show 240 of 5000 lines");
    }

    #[test]
    fn how_long_it_took_is_said_in_the_units_that_fit() {
        assert_eq!(seconds(0), "0 s");
        assert_eq!(seconds(59), "59 s");
        assert_eq!(seconds(61), "1 min 1 s");
        assert_eq!(seconds(3600), "1 h 0 min");
        assert_eq!(seconds(3 * 3600 + 25 * 60 + 9), "3 h 25 min");
    }

    #[test]
    fn what_is_asked_of_probes_is_named_by_what_it_is() {
        // The names that scripted runs click by are made of the ask and the offer.
        assert_eq!(format!("chat-ask-{}-{}", 3, 1), "chat-ask-3-1");
        assert_eq!(crate::probe::slug("Allow once", || "x".to_string()), "allow-once");
    }
}
