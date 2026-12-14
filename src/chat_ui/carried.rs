//! The first message of a Thread that was continued in its own pane (`build77_thread_first`, t3): the agent was switched in the middle of the
//! work, the old messages stayed above a quiet note (`Continued with Codex · Summary`), and the new agent's first message is the pointer to the
//! brief (`handoff::first_prompt`). That message is not something the person typed, so it is not shown as a box of words; it is a small folded
//! card, `Carried over from Claude Code: 14 turns · Summary`, that opens to show what the agent was told and where the brief is.
//!
//! The row is told by what it is, not by what was saved about it: a user message that reads as the pointer AND has the note ahead of it. A person
//! who types the same words in an ordinary Thread has no such note and sees their own box. The find, the selection and the box's menu skip the
//! card (it is the window's, not the person's), and "copy the Thread" still has the pointer in it, as the agent has it.

use super::*;
use crate::handoff;

/// The words that the quiet note ahead of the card begins with: `Continued with Codex · Summary` (they are `handoff`'s, which a seed of the
/// conversation keeps the notes by: this file is only window).
pub(crate) use crate::handoff::CONTINUED;
use crate::design::{Form, Lit, Shaped};

/// How far ahead of the card the note may stand: the new session puts a few notes of its own between the two.
const NEAR: usize = 24;

/// What the card says: the agent the work came from, how many turns of the old Thread there were above it, the level of what went along (the
/// word of the note) and the file of the brief where there is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Facts {
    pub from: String,
    pub turns: usize,
    pub level: Option<String>,
    pub brief: Option<PathBuf>,
}

/// The key under which the card is open or shut (`ChatView::is_open`).
pub(super) fn key(ix: usize) -> String {
    format!("carried-{ix}")
}

/// What item `ix` is, when it is the card: a message that is not waiting for its turn, reads as the pointer, and has the note of the switch
/// somewhere in the few items ahead of it.
pub(super) fn facts_of(items: &[Item], ix: usize) -> Option<Facts> {
    let Item::User { text, queued: false, .. } = items.get(ix)? else { return None };
    let carried = handoff::carried_from(text)?;
    let above = &items[..ix];
    let note = note_ahead(above)?;
    // The note of a switch says the level of what went along and the turns above it are what went. The note of a return to an agent that was in the Thread (`handoff::back`) has neither: what
    // its card carries is only what the agent had not seen, which has no level and no count of turns above it.
    let (level, turns) = match note.strip_prefix(CONTINUED) {
        Some(rest) => (
            rest.rsplit_once(" \u{b7} ").map(|(_, level)| level.trim().to_string()).filter(|level| !level.is_empty()),
            above.iter().filter(|item| matches!(item, Item::User { queued: false, text, .. } if handoff::carried_from(text).is_none())).count(),
        ),
        None => (None, 0),
    };
    Some(Facts { from: carried.from, turns, level, brief: carried.file })
}

/// The note of the switch among the few items just ahead of a message: its whole words (`Continued with Codex · Summary`, or the note of a return, `Back in Claude Code's session of 14:10`).
fn note_ahead(above: &[Item]) -> Option<&str> {
    above.iter().rev().take(NEAR).find_map(|item| match item {
        Item::Note { text, bad: false } if handoff::is_seam(text) => Some(text.as_str()),
        _ => None,
    })
}

/// The note that stands over the card of a Thread, when it has one: what a Thread that went on with another agent is saved with, because the new
/// agent's session holds only the pointer and the note was the window's own (`SavedAgent.seam`). A note of a switch with no card after it (one that
/// did not go on) is no seam, and neither is anything in a Thread that was never switched: nothing is made up.
pub(crate) fn seam_of(items: &[Item]) -> Option<String> {
    (0..items.len()).filter(|ix| facts_of(items, *ix).is_some()).filter_map(|ix| note_ahead(&items[..ix])).next_back().map(str::to_string)
}

/// Whether item `ix` is the card (what the find and the selection ask).
pub(super) fn is_card(items: &[Item], ix: usize) -> bool {
    facts_of(items, ix).is_some()
}

/// The words of every card that `items` shows, top to bottom: what the window draws for the hops of a Thread that went on with another agent, and
/// what a script reads as `carried:` lines. A hop that the Thread shows twice is two lines of the same words here.
pub(crate) fn cards_of(items: &[Item]) -> Vec<String> {
    (0..items.len()).filter_map(|ix| facts_of(items, ix)).map(|facts| words(&facts)).collect()
}

/// The card's line: `Carried over from Claude Code: 14 turns · Summary`; what is not known is left out.
pub(super) fn words(facts: &Facts) -> String {
    let mut out = lead(facts);
    if let Some(level) = &facts.level {
        out.push_str(&format!(" \u{b7} {}", level_shown(level)));
    }
    out
}

/// A level of what a switch carried, as the window words it. The note keeps the English word that `HandoffMode::word` wrote (the card reads it back from the note, whatever the
/// language was when the note was written), and the window says that word in its own language. A tail of a note that is none of the three (an older note said
/// `the brief is in the card above`) is said as it was kept.
fn level_shown(level: &str) -> String {
    match handoff::HandoffMode::ALL.into_iter().find(|mode| mode.word() == level) {
        Some(mode) => tr!(mode.word()).to_string(),
        None => level.to_string(),
    }
}

/// The note of a switch as the window draws it where the window does not speak English. The Thread keeps the note in English (`Continued with Codex · Summary`, `CONTINUED`: the
/// card and the files of a session know it by those words), and a Russian window said that line in English among Russian words. None for an English window, which draws the note
/// as it was kept, and for a note that is not the note of a switch.
pub(crate) fn note_shown(text: &str) -> Option<String> {
    if crate::i18n::english() {
        return None;
    }
    // The note of a return to an agent that was in the Thread keeps its English words as well (`handoff::back`); the window says them in its own.
    match handoff::back::read_note(text) {
        Some(handoff::back::Note::Back { agent, clock }) => return Some(tr_f!("Back in {agent}'s session of {clock}", agent = agent, clock = clock)),
        Some(handoff::back::Note::Fresh { agent, why }) => {
            let why = if why == handoff::back::Why::CannotLoad.words() { tr!("it cannot open an old one") } else { tr!("the old one could not be opened") };
            return Some(tr_f!("A new session of {agent}: {why}", agent = agent, why = why));
        }
        None => {}
    }
    let rest = text.strip_prefix(CONTINUED)?;
    let (agent, level) = match rest.rsplit_once(" \u{b7} ") {
        Some((agent, level)) => (agent, Some(level.trim()).filter(|level| !level.is_empty())),
        None => (rest, None),
    };
    let mut out = tr_f!("Continued with {agent}", agent = agent);
    if let Some(level) = level {
        out.push_str(&format!(" \u{b7} {}", level_shown(level)));
    }
    Some(out)
}

/// What the card says before the level: where the work came from and how many turns of it there were.
fn lead(facts: &Facts) -> String {
    let mut out = tr_f!("Carried over from {}", facts.from);
    if facts.turns > 0 {
        out.push_str(&format!(": {}", tr_n!(facts.turns, "{n} turn", "{n} turns")));
    }
    out
}

/// The card's line as it is drawn: the words of `words`, with the dot and the level held together by spaces that a line does not break at. The card is
/// one line and a line that has not the room for the level leaves it whole for the next line, which the card does not show (the note over the card
/// says the level too); the one-line `truncate` of build77 ended the line in the middle of it (`Everythi...`).
pub(super) fn shown(facts: &Facts) -> String {
    let mut out = lead(facts);
    if let Some(level) = &facts.level {
        out.push_str(&format!(" \u{b7}\u{a0}{}", level_shown(level).replace(' ', "\u{a0}")));
    }
    out
}

/// The brief's file, when the card may offer it: only a file that is in the folder the window keeps its briefs in. The words of the message
/// are text from a conversation, and a path in them that points somewhere else is not something to open on its say.
pub(super) fn brief_link(facts: &Facts, dir: &Path) -> Option<PathBuf> {
    let file = facts.brief.as_ref()?;
    (file.starts_with(dir) && !file.components().any(|part| matches!(part, std::path::Component::ParentDir))).then(|| file.clone())
}

/// The message as the list shows it: a small card, folded, with its line and a chevron; open, what the agent was told (the pointer, not the
/// brief that may follow it) and a button to the brief's file. A press on the card opens and shuts it, as every folded thing of the Thread does.
pub(super) fn card(facts: &Facts, text: &str, ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let open = view.read_with(cx, |this, _| this.is_open(&key(ix), false)).unwrap_or(false);
    let name = format!("chat-carried-{ix}");
    let handle = view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).unwrap_or_else(|_| cx.focus_handle());
    let words_name = format!("chat-carried-words-{ix}");
    let said = named(
        // One line, cut at a word where the room is short: a line of `shown` ends where its last whole word ends, and the box is as wide as that.
        div().min_w_0().line_clamp(1).text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(shown(facts))),
        move || words_name.clone(),
    );
    let line = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, crate::controls::ICON_SMALL, theme.text_faint))
        .child(said);
    let body = open.then(|| {
        let told = text.split("\n\n").next().unwrap_or(text).to_string();
        let button = brief_link(facts, &crate::config::data_dir().join("handoffs")).map(|path| open_brief(path, ix, theme, view, cx));
        div()
            .w_full()
            .pt(px(S2))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(S2))
            .child(div().w_full().text_size(px(THREAD_META)).text_color(theme.text_faint).child(SharedString::from(told)))
            .children(button)
    });
    let on = view.clone();
    let card = div()
        .id(("chat-carried", ix))
        .w_full()
        .flex()
        .flex_col()
        .px(px(user_box::TEXT_IN))
        .py(px(S2))
        .shaped(Form::Control)
        .bg(user_box::ground(&theme))
        .edged(user_box::edge(&theme))
        .cursor_pointer()
        .child(line)
        .children(body)
        .on_click(move |_: &ClickEvent, _, cx| {
            on.update(cx, |this, cx| this.toggle(&key(ix), ix, cx)).ok();
        });
    let shown = name.clone();
    div().w_full().child(named(crate::controls::key_stop(card, &handle, name, &theme), move || shown.clone())).into_any_element()
}

/// The button that shows the brief's file in the window's Files (`chat-carried-brief-N`).
fn open_brief(path: PathBuf, ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let name = format!("chat-carried-brief-{ix}");
    let handle = view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).unwrap_or_else(|_| cx.focus_handle());
    let on = view.clone();
    let button = div()
        .id(("chat-carried-brief", ix))
        .flex_none()
        .h(px(PILL))
        .px(px(S1))
        .flex()
        .items_center()
        .cursor_pointer()
        .shaped(Form::Chip)
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .lit_shaped(&theme, Lit::Link)
        .child(tr!("Open the brief"))
        .on_click(move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            on.update(cx, |_, cx| cx.emit(ChatEvent::OpenFile(path.clone()))).ok();
        });
    let shown = name.clone();
    named(crate::controls::key_stop(button, &handle, name, &theme), move || shown.clone()).into_any_element()
}

impl ChatView {
    /// What each folded card of a hand-over says, in words, for a script (`chat`): the words of a card are not among the probes.
    pub fn carried_describe(&self, cx: &App) -> Vec<String> {
        let terminal = self.terminal.read(cx);
        let Some(log) = terminal.chat() else { return Vec::new() };
        cards_of(&log.items).into_iter().map(|words| format!("carried: {words}")).collect()
    }
}
