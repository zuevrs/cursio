//! The Thread's side of the lines that plugins add to its menus (`[[message_actions]]`, `[[draft_transforms]]`, `plugin_action`): the lines it draws where a person chose words, the asking, the card
//! that shows what came back before anything is done with it, and the one Undo of a rewrite of the draft.
//!
//! Nothing here runs a plugin and no plugin is held here. The window gives the Thread a way to ask which lines are offered for some words (`set_action_source`, so that a plugin that was turned off a moment
//! ago is never offered), and a press goes back to the window as `ChatEvent::PluginAct`, which checks the line once more and has the plugin's code asked. What the plugin answers comes back by its ticket
//! (`plugin_act_heard`); an answer is read as words (`plugin_action::outcome`), bound to the Thread, the account, the words that were chosen and the selection that was made (`plugin_action::bind`), and shown on
//! the card over the field with where it would go. Only a press on its main way puts the words there, once, and only if nothing they depend on has changed since: it is the card's `Shown::accept`.
//!
//! What this file never does: send a message, write a file or run a program; take more words from the Thread than the ones that were chosen; keep an answer that came late; or give the keyboard to the field
//! of a Thread that is not in front (a rewrite is put in with the caret placed quietly, as a draft that comes back is).

use super::foot_card::{FootCard, Sign, Way};
use super::thread_card::Row;
use super::*;
use crate::plugin_action::anchors::{self, Masked, Rebuilt};
use crate::plugin_action::bind::{self, Binding, Stale};
use crate::plugin_action::material::Material;
use crate::plugin_action::outcome::{self, Outcome};
use crate::plugin_action::preview::{Plan, Put, Shown};
use crate::plugin_host::actions::{Offer as ActOffer, OnDraft, OnMessage};
use crate::plugin_message::Role;
use crate::scrollsave::SavedChip;
use std::ops::Range;
use std::rc::Rc;

/// How long the Thread waits for a plugin's answer before it gives the asking up: a function is given two seconds by the host and may wait behind another call, so this is longer; an answer that comes after
/// is of no use to anybody (its ticket is no longer waited for).
pub(super) const ANSWER_WITHIN: Duration = Duration::from_secs(6);

/// The most points of height that the words on the card take before they scroll.
pub(super) const SAID_MOST: f32 = 220.0;

/// The least that the words on the card are given where the room over the field is short: a few lines, which the person scrolls.
pub(super) const SAID_LEAST: f32 = 48.0;

/// What the card is made of besides its words, in points: the head, three rows and the gap under it, and room for two rows more (the hidden characters, a remark that wraps).
pub(super) const CARD_CHROME: f32 = 160.0;

/// What a card that hangs over the field keeps clear of the top of the pane, in points.
pub(super) const CARD_CLEAR: f32 = 8.0;

/// How tall the words on the card may stand, where `room` points lie between the top of the pane and the top of the field, which is where a card hangs from over the field of an empty Thread (none
/// where the card stands in the flow and takes its room from the list, as every card does): what is left of the room after the rest of the card, no more than `SAID_MOST` and no less than `SAID_LEAST`.
pub(super) fn said_most(room: Option<f32>) -> f32 {
    room.map_or(SAID_MOST, |room| (room - CARD_CHROME - CARD_CLEAR).clamp(SAID_LEAST, SAID_MOST))
}

/// How many letters of the words that stood before a rewrite the card says.
const WAS_LETTERS: usize = 64;

/// What the window is asked the lines of: the words of a message (the selected words, or the whole message of that role), or the draft (all of it, or the words selected in it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActWhat {
    Message(OnMessage, Role),
    Draft(OnDraft),
}

/// A line that a plugin adds, as the window tells the Thread of it: the line (whose it is, where its words go) and what the menu says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActLine {
    pub offer: ActOffer,
    pub label: String,
    /// What the line was offered for.
    pub what: ActWhat,
}

/// How the Thread asks the window which lines plugins offer for some words.
pub type ActSource = Rc<dyn Fn(&App, ActWhat) -> Vec<ActLine>>;

/// What a press on a line asks of the window (`ChatEvent::PluginAct`): the line, what it was picked for, the ticket that its answer comes back under, and the one argument that the plugin's function is
/// called with, made here from the words that were chosen and nothing else (`Material::argument`).
#[derive(Clone, Debug, PartialEq)]
pub struct ActAsk {
    pub offer: ActOffer,
    pub what: ActWhat,
    pub ticket: u64,
    pub argument: serde_json::Value,
}

/// What of the Thread an answer is put back to: the message (its row, and the excerpt of it that was selected) or the stretch of the draft.
enum Held {
    Message { ix: usize, excerpt: Option<String> },
    Draft { range: Range<usize>, whole: bool, was: String, masked: Masked },
}

/// An asking that waits for its answer. Dropping it drops the clock, so that a Thread that went on does not time out something that is gone.
struct Waiting {
    ticket: u64,
    offer: ActOffer,
    what: ActWhat,
    material: Material,
    binding: Binding,
    held: Held,
    _clock: gpui_kit::Task<()>,
}

/// A card that stands over the field with what a plugin made.
struct Standing {
    shown: Shown,
    what: ActWhat,
    held: Held,
}

/// The draft as it was: what Undo of a rewrite puts back.
struct Saved {
    text: String,
    chips: Vec<SavedChip>,
    selected: Range<usize>,
}

/// What a yes made of the draft: the draft as it was and the revision of what it came to, so that Undo takes it back only while it stands as the yes left it.
struct Changed {
    before: Saved,
    after: u64,
    plugin: String,
}

/// What the Thread keeps of the lines of plugins: how to ask the window, the asking that waits, the card that stands and the rewrite that can be taken back.
#[derive(Default)]
pub(super) struct Acts {
    source: Option<ActSource>,
    waiting: Option<Waiting>,
    shown: Option<Standing>,
    changed: Option<Changed>,
}

impl Acts {
    /// The rewrite that Undo would take back is let go of: the draft was written in, sent or cleared.
    pub(super) fn let_go_of_change(&mut self) {
        self.changed = None;
    }
}

/// The lines for the draft, as the menu of the field shows them: those for the words selected in it when there are some (and those for the whole draft, which say so), and those for the whole draft otherwise.
pub(super) fn draft_lines(source: &ActSource, selection: bool, cx: &App) -> Vec<ActLine> {
    let mut lines = if selection { source(cx, ActWhat::Draft(OnDraft::Selection)) } else { Vec::new() };
    let whole = source(cx, ActWhat::Draft(OnDraft::Draft));
    lines.extend(whole.into_iter().map(|line| if selection { ActLine { label: tr_f!("{} (whole draft)", line.label), ..line } } else { line }));
    lines
}

/// The message at `item` as a plugin may be given it: whose it is and its words (the Markdown that the agent wrote, what the person typed). Nothing that is no message (a thought, a call, a note), and not a
/// message that waits for its turn.
fn message_words(item: &Item) -> Option<(Role, String)> {
    match item {
        Item::Said(text) if !text.trim().is_empty() => Some((Role::Agent, text.clone())),
        Item::User { text, queued: false, .. } if !text.trim().is_empty() => chat_msgs::plain(item).map(|words| (Role::User, words)),
        _ => None,
    }
}

/// The revision that a line run on a message is bound to: the row, the message's words and the excerpt that was selected in it.
fn message_revision(ix: usize, words: &str, excerpt: Option<&str>) -> u64 {
    bind::Revision::new().number(ix).text(words).number(usize::from(excerpt.is_some())).text(excerpt.unwrap_or_default()).done()
}

/// Whether `selected` is a stretch of the words of this message, as the window shows them: the Markdown of the agent with its marks taken off (with and without the places that its links go to), or what a person typed.
/// Blanks of every kind count as one, so that the line breaks that a selection makes between blocks do not matter, and so do the markers of a list, which the window draws in its own way (`plugin_action::within`).
fn lies_in(item: &Item, selected: &str) -> bool {
    let flat = |words: &str| words.split_whitespace().collect::<Vec<_>>().join(" ");
    let wanted = flat(selected);
    if wanted.is_empty() {
        return false;
    }
    let shown: Vec<String> = match item {
        Item::Said(markdown) => vec![chat_msgs::plain_seen(markdown), chat_msgs::plain_of(markdown)],
        Item::User { .. } => chat_msgs::plain(item).into_iter().collect(),
        _ => return false,
    };
    shown.iter().any(|words| flat(words).contains(&wanted) || crate::plugin_action::within::lies_in(words, selected))
}

/// What is said when a line was picked in a menu that was opened over a message that is not the one at its row any more: nothing was asked.
pub(super) fn message_changed_words() -> String {
    tr!("The message changed, so nothing was done").to_string()
}

/// The first line of some words that has a letter in it, cut to `WAS_LETTERS`: what a card says of words that were there before.
fn excerpt_of(words: &str) -> String {
    let line = words.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    let head = crate::graphemes::head(line, WAS_LETTERS);
    if head.len() < line.len() || words.trim().lines().count() > 1 { format!("{head}\u{2026}") } else { head.to_string() }
}

/// What is said when a plugin's function did not give an answer: the host's own words, by the code that the half says it with. The words of the plugin's own error are not in them.
fn failed_words(name: &str, why: &str) -> String {
    let code = why.split_once(':').map_or(why, |(code, _)| code).trim();
    match code {
        crate::plugin_proto::ERR_TIMEOUT => tr_f!("{} took too long, so nothing was done", name),
        crate::plugin_proto::ERR_UNKNOWN_METHOD => tr_f!("{} has no code for that line, so nothing was done", name),
        crate::plugin_proto::ERR_REFUSED if why.contains("is not running") => tr_f!("{} is not running, so nothing was done", name),
        _ => tr_f!("{} could not do that, so nothing was done", name),
    }
}

impl ChatView {
    /// The window tells the Thread how to ask for the lines that plugins offer. Without it no menu has a line of a plugin.
    pub fn set_action_source(&mut self, source: ActSource) {
        self.acts.source = Some(source);
    }

    /// How the menu of the field asks for the lines of plugins: none where the Thread is of another computer or has no way to ask.
    pub(super) fn draft_act_source(&self) -> Option<ActSource> {
        self.acts.source.clone().filter(|_| self.local)
    }

    /// The lines that plugins offer for `what`, none in a Thread of another computer (its plugins' code runs here, and the words of that Thread are not this window's to give).
    pub(super) fn act_lines(&self, what: ActWhat, cx: &App) -> Vec<ActLine> {
        if !self.local {
            return Vec::new();
        }
        self.acts.source.as_ref().map(|source| source(cx, what)).unwrap_or_default()
    }

    /// The lines of the menu of the message at `ix`: those for the whole message, of its role, none for a message that is still being written or is no message.
    pub(super) fn message_act_lines(&self, ix: usize, cx: &App) -> Vec<ActLine> {
        let role = self.terminal.read(cx).chat().and_then(|log| {
            if chat_msgs::in_flight(log, ix) {
                return None;
            }
            message_words(log.items.get(ix)?).map(|(role, _)| role)
        });
        role.map(|role| self.act_lines(ActWhat::Message(OnMessage::Message, role), cx)).unwrap_or_default()
    }

    /// `More` on the bar over selected words: the lines that plugins offer for those words of ONE message, in the small menu where the pointer was let go. The bar and the selection are let go of here, without the
    /// step back to the field, which would take the keyboard from the menu.
    pub(super) fn open_selection_acts(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some((at, (ix, role))) = self.picked.as_ref().and_then(|picked| picked.one.map(|one| (picked.at, one))) else { return };
        if !self.selection_lies_in(ix, &text, cx) {
            return;
        }
        // The menu stays open while the Thread goes on: its lines are tied to the message as it stands now, and a pick runs on that message or on none (`pick_message_act`).
        let Some(seen) = self.message_mark(ix, cx) else { return };
        let door = cx.weak_entity();
        let lines: Vec<small_menu::Line> = self
            .act_lines(ActWhat::Message(OnMessage::Selection, role), cx)
            .into_iter()
            .map(|line| {
                let (door, excerpt, name) = (door.clone(), text.clone(), format!("{}-{}", line.offer.provider.plugin, line.offer.provider.id));
                let label = line.label.clone();
                small_menu::Line::new(label, name, move |_, cx| {
                    door.update(cx, |this, cx| this.pick_message_act(&line, ix, Some(excerpt.clone()), Some(seen), cx)).ok();
                })
            })
            .collect();
        self.open_small_menu("chat-selection-acts", at, lines, window, cx);
        gpui_kit::base::TextSelection::clear(window, cx);
        self.picked = None;
        self.his_pick = None;
        self.code_pick = None;
        cx.notify();
    }

    /// Whether the words that were selected lie in the words of the one message at `ix`, and in no other: a selection that began and ended in one row can still reach into the rows beside it, and a plugin is
    /// given the words of one message only. The words are looked for in the message as the window shows it, with blanks of any kind as one.
    pub(super) fn selection_lies_in(&self, ix: usize, selected: &str, cx: &App) -> bool {
        self.terminal.read(cx).chat().and_then(|log| log.items.get(ix)).is_some_and(|item| lies_in(item, selected))
    }

    /// Who the Thread is, for what an answer is bound to: its session, which start of its agent and which agent, and the account that the agent is on. None where the Thread has no log.
    fn act_identity(&self, cx: &App) -> Option<(String, String)> {
        let log = self.terminal.read(cx).chat()?;
        let said = log.said_now();
        Some((format!("{}#{}#{}", log.session.clone().unwrap_or_default(), said.run, log.who), said.account.clone()))
    }

    /// What `held` is bound to now, in the live Thread: none where what it stood for is gone (the row is no message any more, the log is gone).
    fn live_binding(&self, held: &Held, cx: &App) -> Option<Binding> {
        let (thread, account) = self.act_identity(cx)?;
        match held {
            Held::Message { ix, excerpt } => {
                let (_, words) = message_words(self.terminal.read(cx).chat()?.items.get(*ix)?)?;
                Some(Binding { thread, account, revision: message_revision(*ix, &words, excerpt.as_deref()), selection: None })
            }
            Held::Draft { whole, .. } => {
                let field = self.composer.read(cx);
                let chips = prompt_chips::kept(field.tokens(), 0);
                Some(Binding { thread, account, revision: bind::draft_revision(&field.value(), &chips), selection: (!*whole).then(|| field.selected_range()) })
            }
        }
    }

    /// What the message at `ix` stands as in the Thread now, as a number (`message_revision`): what a menu that was opened over it is tied to (`pick_message_act`). None where the row is no message that a
    /// line may be run on: a thought, a call, a note, a message that is still being written or waits for its turn, or a row that is not there.
    pub(super) fn message_mark(&self, ix: usize, cx: &App) -> Option<u64> {
        let log = self.terminal.read(cx).chat()?;
        if chat_msgs::in_flight(log, ix) {
            return None;
        }
        let (_, words) = message_words(log.items.get(ix)?)?;
        Some(message_revision(ix, &words, None))
    }

    /// A line of a menu that was opened over the message at `ix` when it stood as `seen` (`message_mark`) was picked. A menu stays open while the Thread goes on, and the number of a row names no message: the
    /// rows can have been cut back, told again or written over since, and what stands at `ix` now is not what the person had in front of them. So the plugin is asked only while the message is the very one the
    /// menu was opened over (the same row, the same words); otherwise nothing is asked and the Thread says so. Both menus come in here.
    pub(super) fn pick_message_act(&mut self, line: &ActLine, ix: usize, excerpt: Option<String>, seen: Option<u64>, cx: &mut Context<Self>) {
        if self.message_mark(ix, cx) != seen {
            self.quiet_once(&message_changed_words(), cx);
            return;
        }
        self.begin_message_act(line, ix, excerpt, cx);
    }

    /// The plugin is asked about the message as it stands at `ix` (all of its words, or the `excerpt` of it that was selected): only those words go to the plugin. A pick in a menu comes by
    /// `pick_message_act`, which first sees that the message is the one the menu was opened over.
    pub(super) fn begin_message_act(&mut self, line: &ActLine, ix: usize, excerpt: Option<String>, cx: &mut Context<Self>) {
        let Some((role, words)) = self.terminal.read(cx).chat().and_then(|log| if chat_msgs::in_flight(log, ix) { None } else { message_words(log.items.get(ix)?) }) else { return };
        let (on, made) = match &excerpt {
            Some(excerpt) => (OnMessage::Selection, Material::excerpt(role, excerpt)),
            None => (OnMessage::Message, Material::message(role, &words)),
        };
        let material = match made {
            Ok(material) => material,
            Err(unfit) => {
                self.quiet_once(&unfit.words(), cx);
                return;
            }
        };
        let Some((thread, account)) = self.act_identity(cx) else { return };
        let binding = Binding { thread, account, revision: message_revision(ix, &words, excerpt.as_deref()), selection: None };
        self.start_act(line.offer.clone(), ActWhat::Message(on, role), material, binding, Held::Message { ix, excerpt }, cx);
    }

    /// A rewrite of the draft was picked, for the words selected in it (`on`) or for all of it: the plugin is given those words, with a mark for each chip in them, and nothing else of the Thread.
    pub(super) fn begin_draft_act(&mut self, line: &ActLine, cx: &mut Context<Self>) {
        let ActWhat::Draft(on) = line.what else { return };
        let (text, chips, selected) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), prompt_chips::kept(field.tokens(), 0), field.selected_range())
        };
        let whole = on == OnDraft::Draft;
        let range = if whole { 0..text.len() } else { selected };
        if !whole && range.is_empty() {
            self.quiet_once(&tr!("Select some words of the draft first").to_string(), cx);
            return;
        }
        let masked = match anchors::mask(&text, range.clone(), &chips) {
            Ok(masked) => masked,
            Err(trouble) => {
                self.quiet_once(&trouble.words(), cx);
                return;
            }
        };
        let material = match Material::draft(masked.clone(), whole) {
            Ok(material) => material,
            Err(unfit) => {
                self.quiet_once(&unfit.words(), cx);
                return;
            }
        };
        let Some((thread, account)) = self.act_identity(cx) else { return };
        let binding = Binding { thread, account, revision: bind::draft_revision(&text, &chips), selection: (!whole).then(|| range.clone()) };
        let was = text.get(range.clone()).unwrap_or_default().to_string();
        self.start_act(line.offer.clone(), ActWhat::Draft(on), material, binding, Held::Draft { range, whole, was, masked }, cx);
    }

    /// The asking goes to the window under a ticket of its own and waits for its answer for `ANSWER_WITHIN`; the card that stood before is put away. A rewrite that could be taken back stays so: an asking
    /// that ends without writing anything (given up, failed, too slow, nothing to make) must not cost the person the way back from the rewrite before it. Writing another rewrite, a word typed, or words put
    /// in the draft ends it (`put_rewrite`, `let_go_of_change`).
    fn start_act(&mut self, offer: ActOffer, what: ActWhat, material: Material, binding: Binding, held: Held, cx: &mut Context<Self>) {
        let ticket = crate::plugin_action::next_ticket();
        let argument = material.argument(&offer.provider.id);
        self.acts.shown = None;
        let clock = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(ANSWER_WITHIN).await;
            this.update(cx, |this, cx| this.plugin_act_timed_out(ticket, cx)).ok();
        });
        self.acts.waiting = Some(Waiting { ticket, offer: offer.clone(), what, material, binding, held, _clock: clock });
        cx.emit(ChatEvent::PluginAct(Box::new(ActAsk { offer, what, ticket, argument })));
        cx.notify();
    }

    /// The plugin did not answer in time: nothing is done, and an answer that comes later has nobody waiting for it.
    fn plugin_act_timed_out(&mut self, ticket: u64, cx: &mut Context<Self>) {
        if self.acts.waiting.as_ref().is_some_and(|waiting| waiting.ticket == ticket) {
            self.acts.waiting = None;
            self.quiet_once(&Stale::Slow.words(), cx);
            cx.notify();
        }
    }

    /// The window could not ask the plugin (it is turned off, taken away or changed since the menu stood open, or this window does not run its code): nothing is done. Whether the asking was this Thread's.
    pub fn plugin_act_refused(&mut self, ticket: u64, why: Stale, cx: &mut Context<Self>) -> bool {
        if self.acts.waiting.as_ref().is_none_or(|waiting| waiting.ticket != ticket) {
            return false;
        }
        self.acts.waiting = None;
        self.quiet_once(&why.words(), cx);
        cx.notify();
        true
    }

    /// What the plugin answered for asking `ticket`, or why it did not. The answer is read as words, held to what it was asked about, and shown on a card; it is dropped, with one quiet line, where it is not
    /// words, is not for this Thread, or is too late. Whether the answer was this Thread's.
    pub fn plugin_act_heard(&mut self, ticket: u64, answer: Result<serde_json::Value, String>, cx: &mut Context<Self>) -> bool {
        if self.acts.waiting.as_ref().is_none_or(|waiting| waiting.ticket != ticket) {
            return false;
        }
        let Some(Waiting { offer, what, material, binding, held, .. }) = self.acts.waiting.take() else { return false };
        let name = offer.plugin_name.clone();
        cx.notify();
        let answer = match answer {
            Ok(answer) => answer,
            Err(why) => {
                self.quiet_once(&failed_words(&name, &why), cx);
                return true;
            }
        };
        let made = match outcome::read(&answer) {
            Err(refused) => {
                self.quiet_once(&tr_f!("{}: {}", name, refused.words()), cx);
                return true;
            }
            Ok(Outcome::Nothing { note }) => {
                let words = if note.is_empty() { tr_f!("{} had nothing to make", name) } else { tr_f!("{} made nothing: {}", name, note) };
                self.quiet_once(&words, cx);
                return true;
            }
            Ok(Outcome::Made(made)) => made,
        };
        let Some(now) = self.live_binding(&held, cx) else {
            self.quiet_once(&Stale::Thread.words(), cx);
            return true;
        };
        if let Some(stale) = binding.stale_against(&now) {
            self.quiet_once(&stale.words(), cx);
            return true;
        }
        let plan = match &held {
            Held::Message { .. } => Plan::Put { target: offer.target },
            Held::Draft { range, whole, was, masked } => match masked.rebuild(&made.text) {
                Err(trouble) => {
                    self.quiet_once(&tr_f!("{}: {}", name, trouble.words()), cx);
                    return true;
                }
                Ok(rebuilt) if rebuilt.text == *was => {
                    self.quiet_once(&tr_f!("{} made no change", name), cx);
                    return true;
                }
                Ok(rebuilt) => Plan::Replace { whole: *whole, range: range.clone(), was: was.clone(), now: rebuilt },
            },
        };
        let shown = Shown::new(binding, offer, plan, made, material.given_words());
        self.acts.shown = Some(Standing { shown, what, held });
        cx.notify();
        true
    }

    /// The card is said yes to: the words go where the line says, if nothing they depend on has changed since the line was picked and the plugin still offers that line. Otherwise nothing goes, and one quiet
    /// line says why.
    fn plugin_act_accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Standing { shown, what, held }) = self.acts.shown.take() else { return };
        cx.notify();
        let Some(now) = self.live_binding(&held, cx) else {
            self.quiet_once(&Stale::Thread.words(), cx);
            return;
        };
        if !self.act_lines(what, cx).iter().any(|line| line.offer == *shown.offer()) {
            self.quiet_once(&Stale::Plugin.words(), cx);
            return;
        }
        let plugin = shown.offer().plugin_name.clone();
        match shown.accept(&now) {
            Err(stale) => self.quiet_once(&stale.words(), cx),
            Ok(delivery) => match delivery.put() {
                Put::Replace { range, now } => self.put_rewrite(range, &now, plugin, window, cx),
                Put::Draft(words) => self.put_in_draft(&words, window, cx),
                Put::NewThread(words) => cx.emit(ChatEvent::ImplementPlan(words)),
                Put::Clipboard(words) => cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(words)),
            },
        }
    }

    /// The draft as the field holds it now, with its chips and its selection.
    fn draft_saved(&self, cx: &App) -> Saved {
        let field = self.composer.read(cx);
        Saved { text: field.value().to_string(), chips: prompt_chips::kept(field.tokens(), 0), selected: field.selected_range() }
    }

    /// The field takes `saved` back, the chips as chips where their words stand as they were. The keyboard is not taken: where it is it stays, and a Thread that is not in front is not given it. The
    /// words are another draft now, as a typed word makes them, so what Undo kept of the chips before them is let go of, and the places that wait for a picture (a list of files that is open) are told of
    /// the change, which the field does not say of itself here.
    fn put_draft_back(&mut self, saved: &Saved, window: &mut Window, cx: &mut Context<Self>) {
        self.composer.update(cx, |input, cx| {
            input.set_value(prompt_chips::restored(&saved.text, &saved.chips), window, cx);
            input.set_selected_range(saved.selected.clone(), cx);
        });
        self.placing_follows(cx);
        self.detached.clear();
        self.pasted = None;
        self.taken_paste = None;
        self.empty = saved.text.trim().is_empty();
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// A rewrite goes into the draft: the stretch is replaced and every chip stands where its mark was put. What the draft was is kept for the one Undo. The caret is placed after the new words.
    fn put_rewrite(&mut self, range: Range<usize>, now: &Rebuilt, plugin: String, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.draft_saved(cx);
        let Some((text, chips)) = anchors::replaced(&before.text, range.clone(), &before.chips, now) else {
            self.quiet_once(&Stale::Words.words(), cx);
            return;
        };
        let end = range.start + now.text.len();
        let after = bind::draft_revision(&text, &chips);
        self.put_draft_back(&Saved { text, chips, selected: end..end }, window, cx);
        self.acts.changed = Some(Changed { before, after, plugin });
    }

    /// Words go into the draft after what is written, a blank line between, as every other thing that is put in the field for the person to go on with. Chips stay as chips.
    fn put_in_draft(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_some() {
            self.add_text(words, window, cx);
            return;
        }
        // The words are written in, so the rewrite that stood is not the last thing done to them any more.
        self.acts.let_go_of_change();
        let before = self.draft_saved(cx);
        let text = format!("{}{}", before.text, added(&before.text, words));
        let end = text.len();
        self.put_draft_back(&Saved { text, chips: before.chips, selected: end..end }, window, cx);
    }

    /// Undo, while the draft stands as a rewrite left it: it is what stood before, once. The next Undo is the field's own. Whether the key was this one's. The key comes here after the steps of the chips
    /// (`render`): what was taken off or pasted after the rewrite is later than it. The card's own button comes here whatever stands, so those steps are kept through the words that go back, and are
    /// still Undo's afterwards.
    pub(super) fn undo_plugin_change(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(Changed { before, after, .. }) = self.acts.changed.take() else { return false };
        let now = self.draft_saved(cx);
        if bind::draft_revision(&now.text, &now.chips) != after {
            return false;
        }
        let steps = (std::mem::take(&mut self.detached), self.pasted.take(), self.taken_paste.take());
        self.put_draft_back(&before, window, cx);
        (self.detached, self.pasted, self.taken_paste) = steps;
        true
    }

    /// Escape, with a card up or an asking waiting: it is put away and nothing is done; a rewrite that stood before it can still be taken back. False where there is none, and so where only a rewrite
    /// stands that could be taken back: Escape is then the Thread's own (it stops the agent), and Undo is what takes the rewrite back.
    pub(crate) fn cancel_plugin_act(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.acts.waiting.is_none() && self.acts.shown.is_none() {
            return false;
        }
        self.acts.waiting = None;
        self.acts.shown = None;
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    /// Some plugins are not what they were (`plugin_host::actions::withdrawn`: turned off, taken away, written again and waiting to be approved, or approved again as other code): the asking that waits and the
    /// card that stands are put away at once if they are of one of them, with one quiet line, so that no press is left on a card of a plugin that is not on and an answer that comes late finds nobody. The
    /// draft, its chips, the words and where the keyboard is are the person's and stay as they are, and so does the one Undo of a rewrite that was made before. Whether anything was put away.
    pub fn withdraw_plugin_acts(&mut self, plugins: &[String], cx: &mut Context<Self>) -> bool {
        let gone = |offer: &ActOffer| plugins.iter().any(|plugin| *plugin == offer.provider.plugin);
        let asking = self.acts.waiting.as_ref().is_some_and(|waiting| gone(&waiting.offer));
        let card = self.acts.shown.as_ref().is_some_and(|standing| gone(standing.shown.offer()));
        if !asking && !card {
            return false;
        }
        if asking {
            self.acts.waiting = None;
        }
        if card {
            self.acts.shown = None;
        }
        self.quiet_once(&Stale::Plugin.words(), cx);
        cx.notify();
        true
    }

    /// What a test reads of the state of the lines of plugins: one line each for the asking that waits, the card that stands and the rewrite that could be taken back.
    #[cfg(test)]
    pub(crate) fn plugin_act_describe(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(waiting) = &self.acts.waiting {
            out.push(format!("plugin act waiting: plugin={} line={} ticket={}", waiting.offer.provider.plugin, waiting.offer.provider.id, waiting.ticket));
        }
        if let Some(standing) = &self.acts.shown {
            let shown = &standing.shown;
            out.push(format!(
                "plugin act card: plugin={} line={} target={} hidden={} words={:?}",
                shown.offer().provider.plugin,
                shown.offer().provider.id,
                shown.target().word(),
                shown.hidden(),
                shown.text()
            ));
        }
        if let Some(changed) = &self.acts.changed {
            out.push(format!("plugin act changed: plugin={} undo=yes", changed.plugin));
        }
        out
    }

    /// What a test does where a hand picks `line` in the menu of the message at `ix` (or of the words `excerpt` that are selected in it), all of it: the plugin is asked as the menu asks it
    /// (`begin_message_act`), and the window hears of it as `ChatEvent::PluginAct`.
    #[cfg(test)]
    pub(crate) fn plugin_act_pick(&mut self, line: &ActLine, ix: usize, excerpt: Option<String>, cx: &mut Context<Self>) {
        self.begin_message_act(line, ix, excerpt, cx);
    }

    /// What a test does where a hand picks the rewrite `line` in the menu of the field, for the words that are selected in the draft or for all of it: the plugin is asked as the menu asks it
    /// (`begin_draft_act`), and the window hears of it as `ChatEvent::PluginAct`.
    #[cfg(test)]
    pub(crate) fn plugin_act_pick_draft(&mut self, line: &ActLine, cx: &mut Context<Self>) {
        self.begin_draft_act(line, cx);
    }

    /// Whether the asking that waits or the card of what a plugin made stands over the field: the bar over selected words gives its place to it, for the card stands on the same edge of the field and is
    /// about the very words that are selected.
    pub(super) fn plugin_card_stands(&self) -> bool {
        self.acts.waiting.is_some() || self.acts.shown.is_some()
    }

    /// How much room lies over the field, in points of the design, for a card that hangs over it where the field stands in the middle of the pane (an empty Thread): from the top of the pane to the top of the
    /// field's card, as the last frame measured them. None before a frame has.
    fn room_over_the_field(&self, cx: &App) -> Option<f32> {
        let pane = self.rest.marks.pane_top()?;
        let words = self.composer.read(cx).text_bounds()?;
        let card = f32::from(words.origin.y) - crate::scale::lens(super::field::TOP);
        Some(crate::scale::design(card - pane))
    }

    /// The card over the field: the asking that waits (with its Cancel), what a plugin made (with where it would go, Cancel and the main way), or the rewrite that stands and can be taken back (Undo). None where
    /// the place over the field is taken, and where there is none of them. Where the field stands in the middle of the pane (`middle`) the card hangs over it and has no list to take room from, so the words on
    /// it keep to what room there is (`said_most`): its Cancel and its main way never leave the window.
    pub(super) fn plugin_act_strip(&mut self, asking: bool, middle: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-plugin-act");
        if asking {
            return None;
        }
        let theme = self.theme;
        let words_most = said_most(if middle { self.room_over_the_field(cx) } else { None });
        let cancel = |cx: &mut Context<Self>| {
            Way::new("chat-plugin-act-cancel", tr!("Cancel"), cx.listener(|this, _: &ClickEvent, window, cx| {
                this.cancel_plugin_act(window, cx);
            }))
        };
        if let Some(waiting) = &self.acts.waiting {
            let card = FootCard::new(theme, "chat-plugin-act", Sign::Working, tr_f!("Asking {}...", waiting.offer.plugin_name)).note(waiting.offer.title.clone()).ways([cancel(cx)]);
            return Some(card.width(self.foot_width()).element());
        }
        if let Some(standing) = &self.acts.shown {
            let shown = &standing.shown;
            let name = shown.offer().plugin_name.clone();
            let mut rows: Vec<Row> = Vec::new();
            if let Plan::Replace { was, .. } = shown.plan() {
                rows.push(Row::new(("plugin-act-was", 0)).quiet().name(tr!("Now")).figures(div().min_w_0().truncate().text_size(px(super::thread_card::FIGURE)).text_color(theme.text_faint).child(SharedString::from(excerpt_of(was)))));
            }
            rows.push(Row::new(("plugin-act-given", 0)).quiet().name(tr_f!("Given to the plugin: {}", shown.given())));
            if !shown.note().is_empty() {
                rows.push(Row::new(("plugin-act-note", 0)).quiet().wraps().name(tr_f!("{} says: {}", name, shown.note())));
            }
            if shown.hidden() > 0 {
                rows.push(Row::new(("plugin-act-hidden", 0)).quiet().name(tr_n!(shown.hidden(), "{n} hidden character left out", "{n} hidden characters left out")));
            }
            let go = Way::new("chat-plugin-act-go", shown.go_label(), cx.listener(|this, _: &ClickEvent, window, cx| this.plugin_act_accept(window, cx))).main();
            let note = format!("{} \u{b7} {}", shown.offer().title, shown.goes_words());
            let card = FootCard::new(theme, "chat-plugin-act", Sign::Info, tr_f!("{} made this", name))
                .note(note)
                .said(shown.text().to_string())
                .said_most(words_most)
                .rows(rows)
                .ways([cancel(cx), go]);
            return Some(card.width(self.foot_width()).element());
        }
        if let Some(changed) = &self.acts.changed {
            let undo = Way::new("chat-plugin-act-undo", tr!("Undo"), cx.listener(|this, _: &ClickEvent, window, cx| {
                if !this.undo_plugin_change(window, cx) {
                    cx.notify();
                }
            }))
            .main();
            let card = FootCard::new(theme, "chat-plugin-act", Sign::Info, tr_f!("Draft changed by {}", changed.plugin)).ways([undo]);
            return Some(card.width(self.foot_width()).element());
        }
        None
    }
}
