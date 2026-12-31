#![cfg(feature = "gui")]

use super::ask_card::{self, Act, Foot};
use crate::assistant_rooms::record::TurnReservation;
use crate::workspace::notify_actions::Declined;
use std::rc::Rc;
use super::foot_card::{FootCard, Sign, Way};
use super::{PROSE, THREAD_META, THREAD_ROW, THREAD_SMALL, column_cap, field, glyph, in_column, send_colours, user_box};
use crate::assistant_rooms::{delivery::RoomCoordinator, mentions, record::{Attachment, Room, RoomId, State}, transcript::{DisplayRow, Sender, TopicDivider, Transcript}};
use crate::assistant_rooms::threads::{RoomThreadId, ReplyMode};
use crate::assistants::{id::AssistantId, lines::Pulse, snapshot::Snapshot};
use crate::design::{self, Form, Lit, Shaped, Surface, Tone, LG, MD, SM, XS};
use super::{media_row, narrow, send_ways, slots};
use crate::chat_offer::{self, Builtin, Offer};
use crate::field::Field;
use crate::whole_letters::WholeLetters as _;
use gpui_kit::component::input::{Paste, Textarea, TextareaState};
use gpui_kit::component::Sizable as _;
use gpui_kit::Focusable as _;
use crate::scale::px;
use crate::theme::Theme;
use crate::workspace::{Workspace, assistant_identity};
use crate::{assets, controls, probe, widgets};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::{AnyElement, ClickEvent, Context, Div, Entity, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, div};

const FACE: f32 = 20.0;
const MENU: f32 = 280.0;

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum Dispatch {
    #[default]
    Checking,
    Sent,
    Rejected,
}

/// Only the reviewed paths can go. A converted picture would be a different file.
pub(crate) fn reviewed_files(files: Vec<crate::assistants::handover::File>, no_images: bool) -> Option<Vec<String>> {
    if files.len() > super::MOST_FILES { return None; }
    files.into_iter().map(|file| {
        let path = std::path::Path::new(&file.path);
        let kind = super::picture_files::sniff(path);
        if file.bytes > crate::chat::MOST_FILE || (no_images && (super::is_picture(path) || kind.is_some()))
            || kind.is_some_and(|kind| super::picture_files::must_be_made(path, kind)) { return None; }
        Some(file.path)
    }).collect()
}

/// Shared by the buttons of one live card. A reused ask number alone is
/// insufficient to identify a command or one page of a question.
#[derive(PartialEq)]
pub(crate) struct RoomAsk {
    ask: crate::chat::Ask,
    session: Option<String>,
    row: usize,
    question: String,
    buttons: Vec<(Act, usize, String)>,
    tool: Option<String>,
}

impl RoomAsk {
    pub(crate) fn denies(&self, button: usize) -> bool {
        matches!(self.buttons.get(button), Some((Act::Reject, _, _)))
    }
}

impl super::ChatView {
    pub(crate) fn room_ask(&self, start: usize, prompt: &str, cx: &gpui_kit::App) -> Option<RoomAsk> {
        use crate::chat::{AskKind, Item};
        let log = self.terminal.read(cx).chat()?;
        if log.over || log.asked().is_none() { return None }
        let (ask, row) = self.ask_now(cx)?;
        let rows = log.items.get(start..)?;
        let last = rows.iter().rposition(|item| matches!(item, Item::User { .. } | Item::Footer { .. }))?;
        if start + last >= row || !matches!(&rows[last], Item::User { text, queued: false, .. }
            if reviewed_message(Some(prompt), text)) { return None }

        let tool = super::govern::call_of(&log.items, row, &ask.title);
        let spec = ask_card::spec_of(&ask_card::in_the_voice(&ask, tool), tool.map_or("", |call| call.kind.as_str()), None, None);
        let mut question = spec.question.clone();
        let mut buttons = Vec::new();
        if !spec.secret && !spec.sign_in && !self.ask.draft.sent {
            match &spec.foot {
                Foot::Permit { allow, reject, .. } => {
                    // Use the Thread's protocol mapping, never a positional yes or a persistent grant.
                    let once = |at: usize, way: &str| ask.shape.ways.is_empty()
                        || ask.shape.ways.get(at).is_some_and(|kind| kind == way);
                    if let Some(no) = reject && once(no.offer, "reject_once") {
                        buttons.push((Act::Reject, no.offer, tr!("Deny").to_owned()));
                    }
                    if once(allow.offer, "allow_once") {
                        buttons.push((Act::Allow, allow.offer, tr!("Approve").to_owned()));
                    }
                    for note in spec.notes.iter().chain(spec.plan.iter()) {
                        question.push('\n');
                        question.push_str(note);
                    }
                    for detail in &spec.code {
                        use crate::acp::Detail;
                        let (prefix, text) = match detail {
                            Detail::Output(text) | Detail::File(text) => ("", text),
                            Detail::Added(text) => ("+ ", text),
                            Detail::Removed(text) => ("- ", text),
                            _ => continue,
                        };
                        question.push('\n');
                        question.push_str(prefix);
                        question.push_str(text);
                        if question.len() > 2048 { break; }
                    }
                }
                Foot::Pick if ask.what == AskKind::Question && spec.answers_by_pick() && spec.rows.len() <= 6 => {
                    for (at, choice) in spec.rows.iter().enumerate() {
                        buttons.push((Act::Row(at), choice.offer, crate::wire::without_turning(&choice.label).into_owned()));
                    }
                }
                _ => {}
            }
        }
        let mut question = crate::wire::without_turning(&question).into_owned();
        if question.len() > 2048 {
            question = format!("{}…", crate::graphemes::head_bytes(&question, 2048));
        }
        Some(RoomAsk { ask, session: log.session.clone(), row, question, buttons, tool: tool.map(|call| call.title.clone()) })
    }

    /// Room sessions have a per-topic grant instead of a private assistant
    /// binding. The host checks that grant before this synchronous response.
    pub(crate) fn answer_room_ask(&mut self, lease: &TurnReservation, shown: &RoomAsk, button: usize,
        window: &mut gpui_kit::Window, cx: &mut Context<Self>) -> Result<usize, Declined>
    {
        if self.ask_now(cx).as_ref().is_none_or(|(ask, row)| *row != shown.row || ask != &shown.ask) {
            return Err(Declined::Changed);
        }
        let &(_, offer, _) = shown.buttons.get(button).ok_or(Declined::Changed)?;
        let terminal = self.terminal.read(cx);
        if terminal.draft_scope() != Some(lease.session.as_str()) || !room_scope(Some(&lease.session))
            || terminal.chat().is_none_or(|log| log.over || log.session != shown.session)
        {
            return Err(Declined::Moved);
        }
        if !shown.denies(button) && shown.ask.what == crate::chat::AskKind::Permission {
            use crate::workspace::assistant_toolbox::access;
            if std::iter::once(shown.ask.title.as_str()).chain(shown.tool.as_deref())
                .filter_map(access::tool).any(|key| !access::permits(lease.speaker.as_str(), &key))
            { return Err(Declined::NotSent(tr!("Blocked in assistant settings"))); }
        }
        self.ask_sync(window, cx);
        if self.ask.draft.sent { return Err(Declined::Answered) }
        if self.ask.draft.other || !self.ask.field.read(cx).text().is_empty() || !self.ask.files.paths().is_empty() {
            return Err(Declined::Begun);
        }
        let input = crate::chat::Input::Answer { ask: shown.ask.id, choice: Some(offer) };
        if !self.terminal.read(cx).send_chat(&input) {
            return Err(Declined::NotSent(tr!("Not sent: reconnecting")));
        }
        // Keep both the Room and Thread quiet until the acknowledgement.
        let place = self.ask.of;
        self.ask.draft.sent = true;
        self.ask.draft.failed = None;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(2500)).await;
            let _ = this.update(cx, |chat, cx| {
                if chat.ask.of == place && chat.ask.draft.sent {
                    chat.ask.draft.sent = false;
                    cx.notify();
                }
            });
        }).detach();
        cx.notify();
        Ok(offer)
    }

    /// A Room grant lasts for one synchronous send. The ordinary startup queue
    /// cannot retain or recreate that grant when the agent later becomes ready.
    pub(crate) fn room_ready(&self, cx: &gpui_kit::App) -> bool {
        self.can_flush_held(cx) && self.held.is_empty() && !self.restarting && self.edit_session.is_none()
            && self.terminal.read(cx).chat().is_some_and(|log| log.working.is_none() && super::rows::waiting_at_end(log) == 0)
    }

    /// The Room already journaled this exact prompt as uncertain. Keep its
    /// recovery there, without creating a second draft or a held Thread send.
    fn dispatch_room(&mut self, words: String, files: Vec<String>, cx: &mut Context<Self>) -> bool {
        self.budget_look_again(cx);
        if !self.room_ready(cx) || !self.handover_clear(cx) || self.attach.audio.is_some()
            || self.isolation_now(cx).is_some_and(|choice| choice.worktree || choice.making.is_some())
        {
            return false;
        }
        self.room_dispatch = Some(words.clone());
        let sent = self.tell(&crate::chat::Input::Say { text: words, files }, cx);
        self.room_dispatch = None;
        sent
    }

    pub(crate) fn send_room_after(&mut self, words: String, state: std::rc::Rc<std::cell::Cell<Dispatch>>,
        verify: gpui_kit::Task<Option<Vec<String>>>, current: impl FnOnce(&gpui_kit::App) -> bool + 'static,
        window: &gpui_kit::Window, cx: &mut Context<Self>)
    {
        cx.spawn_in(window, async move |this, cx| {
            let paths = verify.await;
            let sent = this.update_in(cx, |this, _, cx| {
                let Some(paths) = paths else { return false };
                current(cx) && this.dispatch_room(words, paths, cx)
            });
            state.set(if matches!(sent, Ok(true)) { Dispatch::Sent } else { Dispatch::Rejected });
        }).detach();
    }
}

/// A recovered Room draft may still contain a startup row from an older build.
/// Only the Room driver can authorize that session, never an ordinary queue flush.
pub(crate) fn room_scope(scope: Option<&str>) -> bool {
    scope.and_then(|scope| scope.split_once(':')).and_then(|(id, _)| RoomId::parse(id)).is_some()
}

pub(super) fn reviewed_message(reviewed: Option<&str>, text: &str) -> bool {
    reviewed.is_some_and(|prompt| !text.is_empty() && (text == prompt || text == crate::chat_restart::displayed_user_text(prompt)))
}

#[test]
fn room_dispatch_only_covers_the_current_reviewed_message() {
    assert!(reviewed_message(Some("first"), "first"));
    assert!(!reviewed_message(Some("first"), "second"));
    assert!(!reviewed_message(None, "first"));
    assert!(!reviewed_message(Some(""), ""));
}

#[cfg(all(test, feature = "offscreen"))]
#[gpui_kit::test]
fn a_cold_or_restored_room_never_retries_through_the_thread_queue(cx: &mut gpui_kit::TestAppContext) {
    use crate::chat::Event;
    let (_guard, _handle, terminal, view) = super::window_tests::chat_window(cx, true, Vec::new());
    let _link = crate::terminal::pretend_link_up();
    super::window_tests::forget_told();
    let scope = format!("{}:0:bot:project", RoomId::fresh().unwrap().as_str());
    terminal.update(cx, |terminal, _| {
        terminal.set_draft_scope(Some(scope));
        terminal.picks_wait = true;
    });
    view.update(cx, |chat, cx| {
        assert!(!chat.dispatch_room("че бандиты".into(), Vec::new(), cx));
        assert!(chat.held_words().is_empty());
        chat.hold("че бандиты".into(), Vec::new(), cx);
    });
    terminal.update(cx, |terminal, cx| {
        terminal.picks_wait = false;
        cx.notify();
    });
    view.update(cx, |chat, cx| {
        assert!(chat.can_flush_held(cx));
        let before = chat.terminal.read(cx).chat().unwrap().items.len();
        chat.flush_held(cx);
        assert_eq!(chat.held_words(), ["че бандиты"]);
        assert_eq!(chat.terminal.read(cx).chat().unwrap().items.len(), before);
        assert!(super::window_tests::said_so().is_empty());
        chat.give_up_held();
        assert!(chat.dispatch_room("че бандиты".into(), Vec::new(), cx));
        assert!(chat.room_dispatch.is_none());
        assert_eq!(super::window_tests::said_so().len(), 1);
    });
    terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: false, session: None }], cx));
    assert!(!cx.update(|cx| view.read(cx).room_ready(cx)));
}

#[cfg(all(test, feature = "offscreen"))]
#[gpui_kit::test]
fn room_approvals_use_the_live_ask_and_only_the_once_offers(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::AppContext as _;
    use crate::chat::{AskKind, Event, Shape};
    let speaker = AssistantId::fresh(|_| false).unwrap();
    let room = Room::new(RoomId::fresh().unwrap(), "Review", Room::home_project().clone(),
        vec![speaker.clone(), AssistantId::fresh(|_| false).unwrap()]);
    let lease = RoomCoordinator::new(room).reserve(speaker, "request", "review", 1).unwrap();
    let ask = |id| Event::Ask {
        id, what: AskKind::Permission, title: "Run tests?".into(), details: vec![],
        offers: vec!["Reject".into(), "Always allow".into(), "Allow once".into()],
        shape: Shape { ways: vec!["reject_once".into(), "allow_always".into(), "allow_once".into()], ..Default::default() },
    };
    let events = vec![Event::User { text: "review".into(), queued: false, files: vec![] },
        Event::Working { doing: None, secs: 0 }, ask(1)];
    let (_guard, handle, terminal, view) = super::window_tests::chat_window(cx, true, events);
    let _link = crate::terminal::pretend_link_up();
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, _| terminal.set_draft_scope(Some(lease.session.clone())));
        view.update(cx, |chat, cx| {
            assert!(chat.room_ask(0, "another turn", cx).is_none());
            let shown = chat.room_ask(0, "review", cx).unwrap();
            assert_eq!(shown.buttons.len(), 2);
            let yes = shown.buttons.iter().position(|(act, ..)| *act == Act::Allow).unwrap();
            let mut other = lease.clone();
            other.session.push_str(":other");
            assert_eq!(chat.answer_room_ask(&other, &shown, yes, window, cx), Err(Declined::Moved));
            assert_eq!(chat.answer_room_ask(&lease, &shown, yes, window, cx), Ok(2));
            assert_eq!(chat.answer_room_ask(&lease, &shown, yes, window, cx), Err(Declined::Answered));
            terminal.update(cx, |terminal, cx| terminal.hears(&[
                Event::Answered { id: 1, label: Some("Allow once".into()), ok: true }, ask(2),
            ], cx));
            chat.ask_sync(window, cx);
            assert_eq!(chat.answer_room_ask(&lease, &shown, yes, window, cx), Err(Declined::Changed));
            let next = chat.room_ask(0, "review", cx).unwrap();
            let no = next.buttons.iter().position(|(act, ..)| *act == Act::Reject).unwrap();
            assert_eq!(chat.answer_room_ask(&lease, &next, no, window, cx), Ok(0));
        });
    }).unwrap();
}

pub struct RoomViewModel {
    pub can_stop_all: bool,
}

impl RoomViewModel {
    pub fn from_room(room: &RoomCoordinator, _: &Theme) -> Self {
        Self { can_stop_all: room.active().is_some() || room.pending() != 0 }
    }

    fn primary(&self) -> Action {
        if self.can_stop_all { Action::StopAll } else { Action::Send }
    }
}

#[derive(Clone)]
pub(crate) enum Action {
    Close, Edit, Save, Archive, Restore, Delete, Send, Toggle(AssistantId), Mention(String),
    More, DismissMenu, Select(usize), Dismiss, Retry(Option<String>), StopAll, NewBot,
    Reply(AssistantId), Files(Vec<std::path::PathBuf>), Remove(RoomId),
    Threads, NewThread, Switch(RoomThreadId), Rename, SaveName, Mode(ReplyMode), Attach,
    Queue, Voice, MentionFile(String), Command, EditQueued, PasteError(String),
    Compact,
    StopSpeaker(TurnReservation),
    AnswerSpeaker(TurnReservation, Rc<RoomAsk>, usize),
    OpenSpeaker(TurnReservation, Rc<RoomAsk>),
}

/// A hit beyond recent scrollback gets a bounded view of its own topic.
/// Never put historical messages back into the coordinator's live context.
pub(crate) struct SearchView {
    past: Option<Transcript>,
    row: std::cell::Cell<Option<usize>>,
}

impl SearchView {
    pub(crate) fn at(history: &Transcript, turn: &str, index: usize) -> Option<Self> {
        let (_, target) = history.search("").nth(index)?;
        if target.turn_id != turn { return None }
        if let Some(row) = history.recent().iter().position(|item| {
            matches!(item, DisplayRow::Message(entry) if std::ptr::eq(*entry, target))
        }) {
            return Some(Self { past: None, row: Some(row).into() });
        }
        let topics = history.dividers();
        let topic = topics.partition_point(|(at, _)| *at <= index);
        let mut past = Transcript::default();
        let mut start = index.saturating_sub(63);
        if let Some((at, divider)) = topic.checked_sub(1).map(|i| &topics[i]) {
            start = start.max(*at);
            past.new_topic(divider.clone());
        }
        let end = topics.get(topic).map_or(usize::MAX, |(at, _)| *at);
        for (_, entry) in history.search("").skip(start).take((end - start).min(127)) {
            past.append(entry.clone());
        }
        let row = index - start + usize::from(topic != 0);
        Some(Self { past: Some(past), row: Some(row).into() })
    }
}

#[derive(Clone)]
pub(crate) enum RoomField {
    Name(Entity<Field>),
    Draft(Entity<TextareaState>),
}

impl RoomField {
    pub(crate) fn focus(&self, cx: &gpui_kit::App) -> gpui_kit::FocusHandle {
        match self {
            Self::Name(name) => name.read(cx).focus.clone(),
            Self::Draft(input) => input.focus_handle(cx),
        }
    }
}

pub(crate) fn draft(window: &mut gpui_kit::Window, cx: &mut Context<TextareaState>) -> TextareaState {
    TextareaState::new(window, cx).scroll_bounce(false).auto_grow(field::REST_ROWS, field::MAX_ROWS)
        .submit_on_enter(true).placeholder(tr!("Message all bots, or @name for one"))
}

// A Room delivery has no way to steer a live turn. Both send keys wait for its last recipient.
fn send_facts(working: bool, files: bool, choice: send_ways::Choice) -> send_ways::SendFacts {
    send_ways::SendFacts { working, files, choice, stopping: false, asked: false, steers: false, takes_files: false, slash: false }
}

pub(crate) fn entered(working: bool, secondary: bool, config: &crate::config::Config) -> Option<Action> {
    use send_ways::{SendAs, SendKey};
    let choice = send_ways::Choice::of(config);
    let key = if secondary { SendKey::Command } else { SendKey::Plain };
    if key == SendKey::Plain && choice.with == crate::config::SendWith::CommandReturn { return None }
    Some(match send_ways::ways(send_facts(working, false, choice)).of_key(key) {
        SendAs::Send => Action::Send,
        SendAs::Queue | SendAs::Steer => Action::Queue,
    })
}

fn margin(width: f32) -> f32 { narrow::margin(narrow::class(width)) }

fn column_width(width: f32) -> f32 {
    (width - 2.0 * margin(width)).clamp(0.0, column_cap())
}

pub(crate) fn thread_only(text: &str) -> bool {
    chat_offer::slash_name(text).and_then(|(name, _)| Builtin::named(name))
        .is_some_and(|cmd| !matches!(cmd, Builtin::New | Builtin::Compact))
}

fn compact_words(text: &str) -> Option<&str> {
    let text = text.trim();
    let (cmd, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    cmd.eq_ignore_ascii_case("/compact").then(|| rest.trim())
}

/// A Room topic has a new session per speaker. The recap in its title is for
/// the person only. Only words they supply may cross a private audience boundary.
pub(crate) fn topic(text: &str, history: &Transcript, at: u64) -> Option<TopicDivider> {
    let Some(rest) = compact_words(text) else { return TopicDivider::chosen(text, at) };
    let summary = rest.strip_prefix("--summary").filter(|s| s.is_empty() || s.starts_with(char::is_whitespace))
        .unwrap_or(rest).trim();
    let mut title = tr!("Summary").to_owned();
    if summary.is_empty() {
        let recent = history.entries().skip(history.entries().len().saturating_sub(3));
        for row in recent {
            let excerpt = crate::graphemes::head(row.text.trim(), 44).split_whitespace().collect::<Vec<_>>().join(" ");
            if !excerpt.is_empty() { title.push_str(" · "); title.push_str(&excerpt); }
        }
    }
    Some(TopicDivider {
        title, created_at_ms: at,
        carry_summary: (!summary.is_empty()).then(|| crate::graphemes::head_bytes(summary, 4096).to_owned()),
    })
}

pub(crate) fn topic_blocked(files: usize, busy: bool, queued: usize) -> Option<String> {
    if files != 0 {
        let count = tr_n!(files, "{n} attachment", "{n} attachments");
        return Some(tr_f!("Remove {name}", name = count));
    }
    (busy || queued != 0).then(|| tr!("Wait for this assistant to finish replying").to_owned())
}

pub(crate) fn slash_query(text: &str, caret: usize) -> Option<String> {
    if caret != text.len() { return None }
    let word = chat_offer::word_at(text, caret)?;
    (word.kind == chat_offer::Kind::Command).then_some(word.typed)
}

// Keep the standard token verbatim in inline code. An unquoted @ is a recipient
// in the Room protocol, even in the middle of prose. Never infer a broadcast
// from an unrecognised address or let a file name introduce another address.
fn file_token(path: &str) -> Option<String> {
    if path.contains(['`', '"', '\n', '\r']) || path.match_indices('@').any(|(i, _)| mentions::address_start(&path[..i])) {
        return None;
    }
    let token = Offer::File(path.to_owned()).text();
    Some(format!("`{}` ", token.trim_end()))
}

#[derive(Default)]
pub(crate) struct DraftLayout {
    last: std::cell::Cell<field::Last>,
    refused: std::cell::Cell<Option<field::Refusal>>,
    limit: std::cell::Cell<Option<usize>>,
    found: std::cell::RefCell<crate::file_find::Narrowing>,
}

type Picker = (AnyElement, Vec<Option<Action>>, usize);

pub(crate) struct Panel<'a> {
    pub room: Option<&'a RoomCoordinator>,
    pub pulses: &'a std::collections::HashMap<AssistantId, Pulse>,
    pub people: &'a Snapshot,
    pub project: &'a crate::assistants::id::ProjectId,
    pub choices: &'a [AssistantId],
    pub eligible: usize,
    pub dialog: Option<(gpui_kit::FocusHandle, bool)>,
    pub editing: Option<&'a [AssistantId]>,
    pub field: RoomField,
    pub index: Option<&'a std::sync::Arc<Vec<String>>>,
    pub layout: &'a DraftLayout,
    pub config: &'a crate::config::Config,
    pub queued: usize,
    pub asks: std::collections::HashMap<&'a str, &'a Rc<RoomAsk>>,
    pub stopped: &'a [String],
    pub saving: bool,
    pub adding_files: bool,
    pub listening: bool,
    pub attach: gpui_kit::FocusHandle,
    pub scroll: &'a ScrollHandle,
    pub search: Option<&'a SearchView>,
    pub managing: bool,
    pub more: bool,
    pub switching: bool,
    pub rename: Option<Entity<Field>>,
    pub selection: usize,
    pub dismissed: bool,
    pub paused: bool,
    pub files: &'a [Attachment],
    pub width: f32,
    pub height: f32,
    pub reserved: f32,
    pub button: f32,
    pub veil: (Hsla, f32),
    pub deleting: bool,
    pub error: Option<&'a str>,
    pub theme: Theme,
}

fn room_pick_hint(eligible: usize, choices: usize, selected: usize) -> Option<&'static str> {
    if choices > eligible { return Some(tr!("Deselect unavailable bots.")); }
    (selected < 2).then(|| tr!("Select 2+ bots"))
}

fn picker_key(key: &str, at: usize, names: &[Option<Action>]) -> Option<Action> {
    if names.is_empty() { return None; }
    match key {
        "up" => Some(Action::Select((at + names.len() - 1) % names.len())),
        "down" => Some(Action::Select((at + 1) % names.len())),
        "tab" | "enter" => names.get(at)?.clone(),
        "escape" => Some(Action::Dismiss),
        _ => None,
    }
}

fn invalid_address(text: &str, names: &[(AssistantId, String)]) -> Option<String> {
    if !text.contains('@') || mentions::recipients(text, names).is_some() { return None; }
    for (at, _) in text.match_indices('@').rev() {
        let before = &text[..at];
        if !mentions::address_start(before) { continue; }
        if mentions::recipients(&text[at..], names).is_none() {
            let token = text[at + 1..].split(|c: char| c.is_whitespace() || c == ',').next().unwrap_or_default();
            return Some(tr_f!("No member named @{name}", name = crate::graphemes::head(token, 32)));
        }
    }
    Some(tr!("Check the assistant mention").to_owned())
}

// Like the Thread, paint the edge over the capsule so focus never moves its contents.
#[derive(IntoElement)]
struct RoomOutline {
    focus: gpui_kit::FocusHandle,
    theme: Theme,
}

impl gpui_kit::RenderOnce for RoomOutline {
    fn render(self, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) -> impl IntoElement {
        let ringed = field::ring_shown(self.focus.is_focused(window), window.last_input_was_keyboard());
        let ring = window.use_keyed_state("room-outline", cx, |_, _| (false, 0usize));
        let (previous, mut epoch) = *ring.read(cx);
        if ringed != previous {
            epoch += 1;
            ring.update(cx, |state, _| *state = (ringed, epoch));
        }
        let (rest, lit) = (self.theme.form_border(), self.theme.form_border_lit());
        let (from, to) = if ringed { (rest, lit) } else { (lit, rest) };
        let outline = div().absolute().top_0().left_0().size_full().shaped(Form::Composer)
            .border_1().border_color(to).lit_border_on_hover(lit);
        widgets::eased(epoch != 0 && widgets::moves(), outline, ("room-ring", epoch), widgets::Dur::FAST, move |edge, time| {
            edge.border_color(crate::theme::mix(from, to, widgets::settle(time)))
        })
    }
}

// The text area supplies the last inset itself.
const TEXT_LEFT: f32 = field::SIDE + field::PLUS_CIRCLE + super::slots::GAP + field::KIT_SIDE;

/// The header needs the window to follow the same hover fade as the other heads.
#[derive(IntoElement)]
struct RoomHead {
    workspace: Entity<Workspace>,
    head: Div,
    mode: Option<(Div, bool)>,
    managing: bool,
    more: bool,
    theme: Theme,
}

impl gpui_kit::RenderOnce for RoomHead {
    fn render(self, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) -> impl IntoElement {
        let Self { workspace, head, mode, managing, more, theme } = self;
        workspace.update(cx, |_, cx| {
            let (pointed, shown) = Workspace::room_head_reveal(window, cx);
            let leaving = !*pointed.read(cx) && shown > 0.0;
            let head_group = "room-head";
            let mut head = head.id(head_group).group(head_group).on_hover(move |now, _, cx| {
                pointed.update(cx, |pointed, cx| {
                    if *pointed != *now {
                        *pointed = *now;
                        cx.notify();
                    }
                });
            });
            let icon = |key: &'static str, icon, label, action, selected| {
                let action = if selected { Action::DismissMenu } else { action };
                // Keep the picture through the fade out and while its menu owns the pointer.
                let group = if selected || leaving { controls::NO_GROUP } else { head_group };
                let button = controls::icon_button(key, icon, theme).chrome().shown_with(group).selected(selected)
                    .opacity(if selected { 1.0 } else { shown }).tip_said(label, None)
                    .on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        ws.room_action(action.clone(), window, cx);
                    }));
                probe::named(button, || key.into())
            };
            let mut buttons = div().flex_none().flex().items_center().gap(px(design::rhythm::BETWEEN_BUTTONS));
            if let Some((chip, constrained)) = mode {
                head = head.child(chip.opacity(if constrained || more { 1.0 } else { shown }));
                buttons = buttons
                    .child(icon("room-new-thread", assets::PLUS, tr!("New Thread"), Action::NewThread, false))
                    .child(icon("room-members", assets::BOT, tr!("Members"), Action::Edit, managing));
            }
            head.child(buttons.child(icon("room-more", assets::MORE, tr!("More"), Action::More, more)))
        })
    }
}

impl Panel<'_> {
    fn name(&self, id: &AssistantId) -> String {
        self.people.get(id).map(|one| one.name.clone()).unwrap_or_else(|| id.as_str().to_owned())
    }

    fn member_scope(&self, id: &AssistantId) -> String {
        let Some(one) = self.people.get(id) else { return tr!("Unavailable").into() };
        let project = match self.room.map(RoomCoordinator::room) {
            Some(room) if room.members.contains(id) => room.member_project(self.people, id),
            _ => Room::candidate(one, self.project),
        };
        match project.and_then(|scope| one.bound_folder(scope)) {
            Some(place) if crate::assistants::store::is_home(&place.root) => tr!("Personal").into(),
            Some(place) => std::path::Path::new(&place.root).file_name().and_then(|name| name.to_str())
                .unwrap_or(&place.root).to_owned(),
            None => tr!("Unavailable").into(),
        }
    }

    fn speaking(&self, id: &AssistantId) -> bool {
        self.room.is_some_and(|room| room.leases().any(|lease| &lease.speaker == id))
    }

    fn status(&self, id: &AssistantId) -> &'static str {
        match self.pulses.get(id) {
            Some(Pulse::Waiting) => tr!("Waiting"),
            Some(Pulse::Failed) => tr!("Failed"),
            Some(Pulse::Working) => tr!("Working"),
            _ if self.speaking(id) => tr!("Working"),
            Some(Pulse::Done) => tr!("Done"),
            _ => tr!("Idle"),
        }
    }

    fn face(&self, id: &AssistantId) -> Div {
        assistant_identity::still_avatar(id, FACE, self.theme)
    }

    fn stack(&self, members: &[AssistantId]) -> Div {
        let mut stack = div().id("room-people").flex().flex_none().items_center();
        for (index, id) in members.iter().take(3).enumerate() {
            let mut tile = div().id(SharedString::from(id.as_str().to_owned())).relative().flex_none().size(px(FACE));
            if index != 0 { tile = tile.ml(px(-6.0)).child(Workspace::room_cutout(FACE, self.theme)); }
            stack = stack.child(tile.child(assistant_identity::RoomFace {
                id: id.clone(), speaking: self.speaking(id), size: FACE, theme: self.theme,
            }));
        }
        if members.len() > 3 {
            stack = stack.child(div().ml(px(XS)).text_size(px(THREAD_SMALL)).text_color(self.theme.text_dim)
                .child(format!("+{}", members.len() - 3)));
        }
        div().flex_none().child(stack)
    }

    fn mode_label(&self, mode: &ReplyMode) -> String {
        match mode {
            ReplyMode::All => tr!("All").into(),
            ReplyMode::Mentions => tr_f!("Only {agent}", agent = "@name"),
            ReplyMode::Single(id) => tr_f!("Only {agent}", agent = self.name(id)),
        }
    }

    fn header(&self, turns: &RoomCoordinator, cx: &Context<Workspace>) -> RoomHead {
        let style = design::pane_head();
        let mut head = div().absolute().top_0().left_0().right_0().occlude().h(px(style.height)).flex().items_center().gap(px(style.gap))
            .pl(px(style.left)).pr(px(style.right + self.reserved));
        let room = turns.room();
        let available = self.width - self.reserved;
        if available > 360.0 { head = head.child(self.stack(&room.members)); }
        let title = room.thread(turns.thread_id()).map(|t| t.title).filter(|s| !s.is_empty()).unwrap_or(tr!("New Thread"));
        let title = if available > 440.0 { format!("{} · {title}", room.title) } else { title.to_owned() };
        let trigger = div().id("room-threads").flex().h(px(self.button)).min_w_0().items_center().gap(px(XS))
            .shaped(Form::Control).lit_shaped(&self.theme, Lit::Tab).cursor_pointer().focusable().tab_stop(true)
            .role(gpui_kit::Role::Button).aria_label(SharedString::from(format!("{} · {title}", tr!("Threads"))))
            .focus_visible({ let theme = self.theme; move |style| style.shadow(design::focus_ring(&theme)) })
            .child(div().min_w_0().truncate().text_size(px(THREAD_META)).text_color(self.theme.text)
                .font_weight(crate::theme::medium()).child(title))
            .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, self.theme.text_faint));
        let switch = if self.switching { Action::DismissMenu } else { Action::Threads };
        let trigger = trigger.on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| ws.room_action(switch.clone(), window, cx)));
        head = head.child(div().flex_1().min_w_0().flex().child(probe::named(trigger, || "room-threads".into())));
        let mode = (!room.archived).then(|| {
            let action = if self.more { Action::DismissMenu } else { Action::More };
            let chip = controls::chip("room-mode", self.mode_label(&room.reply_mode), self.theme).chrome().chevron()
                .max_w(px(available * 0.3)).on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                    ws.room_action(action.clone(), window, cx);
                }));
            let slot = div().flex_none().child(probe::named(chip, || "room-mode".into()));
            (slot, !matches!(room.reply_mode, ReplyMode::All))
        });
        RoomHead { workspace: cx.entity(), head, mode, managing: self.managing, more: self.more, theme: self.theme }
    }

    fn row(&self, key: String, label: String, hint: Option<SharedString>, lead: Option<Div>, selected: bool,
        action: Action, cx: &Context<Workspace>) -> AnyElement {
        let row = widgets::menu_row(SharedString::from(key.clone()), label, hint,
            lead.map(IntoElement::into_any_element), true, selected, self.theme).h(px(design::card::ROW)).flex_none()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                ws.room_action(action.clone(), window, cx);
            }));
        probe::named(row, || key).into_any_element()
    }

    fn menu(&self, turns: &RoomCoordinator, busy: bool, cx: &Context<Workspace>) -> AnyElement {
        let theme = self.theme;
        let width = MENU.min((self.width - 2.0 * SM).max(0.0));
        let right = (self.reserved + SM).min((self.width - width - SM).max(0.0));
        let mut menu = widgets::card_of(theme, design::POP).absolute().occlude().p(px(XS))
            .top(px(design::pane_head().height)).right(px(right)).w(px(width));
        let room = turns.room();
        let limit = (self.height - 140.0).clamp(56.0, 336.0);
        if self.switching {
            if let Some(field) = &self.rename {
                let input = controls::field_well(&theme, controls::FieldState::Focused).h(px(32.0)).child(field.clone());
                menu = menu.child(probe::named(input, || "room-thread-title".into()))
                    .child(self.row("room-thread-save".into(), tr!("Save").into(), None, None, false, Action::SaveName, cx));
            } else {
                let mut rows = div().id("room-thread-list").max_h(px(limit)).overflow_y_scroll();
                for (i, t) in room.threads().enumerate() {
                    let title = if t.title.is_empty() { tr!("New Thread") } else { t.title };
                    let selected = t.id == turns.thread_id();
                    let hint = if t.unread() != 0 { Some(t.unread().to_string().into()) }
                        else if t.pending() { Some("…".into()) } else { None };
                    let lead = div().text_size(px(THREAD_SMALL)).text_color(theme.text_dim).child((i + 1).to_string());
                    rows = rows.child(self.row(format!("room-thread-{}", t.id.as_str()), title.into(), hint,
                        Some(lead), selected, Action::Switch(t.id.clone()), cx));
                }
                menu = menu.child(rows);
                if !room.archived {
                    menu = menu.child(design::divider(&theme, Tone::Floating))
                        .child(self.row("room-thread-rename".into(), tr!("Rename…").into(), None, None, false, Action::Rename, cx));
                }
            }
        }
        if self.more && !room.archived {
            let mut rows = div().id("room-mode-list").max_h(px(limit)).overflow_y_scroll()
                .child(div().px(px(SM)).py(px(XS)).text_size(px(THREAD_SMALL)).text_color(theme.text_dim).child(tr!("Reply")));
            for (key, mode) in [("room-mode-all", ReplyMode::All), ("room-mode-mentions", ReplyMode::Mentions)] {
                rows = rows.child(self.row(key.into(), self.mode_label(&mode), None, None, mode == room.reply_mode, Action::Mode(mode), cx));
            }
            for id in &room.members {
                let mode = ReplyMode::Single(id.clone());
                rows = rows.child(self.row(format!("room-mode-{}", id.as_str()), self.mode_label(&mode), None,
                    Some(self.face(id)), mode == room.reply_mode, Action::Mode(mode), cx));
            }
            menu = menu.child(rows).child(design::divider(&theme, Tone::Floating));
        }
        if self.managing {
            let mut rows = div().id("room-management").max_h(px((self.height - 140.0).clamp(56.0, 336.0))).overflow_y_scroll();
            for member in [true, false] {
                let mut first = true;
                for id in self.choices.iter().filter(|id| turns.room().members.contains(id) == member) {
                    if first {
                        let label = if member { tr!("In room") } else { tr!("Add assistant") };
                        rows = rows.child(div().px(px(SM)).py(px(XS)).text_size(px(THREAD_SMALL)).text_color(theme.text_dim).child(label));
                        first = false;
                    }
                    let mark = if member { assets::CHECK } else { assets::PLUS };
                    let lead = div().flex().gap(px(SM)).items_center().child(glyph(mark, controls::ICON_SMALL, theme.text_dim)).child(self.face(id));
                    rows = rows.child(self.row(format!("room-{}", id.as_str()), self.name(id), Some(self.member_scope(id).into()),
                        Some(lead), false, Action::Toggle(id.clone()), cx));
                }
            }
            menu = menu.child(rows);
        }
        if !self.switching && !busy && !room.archived && !room.threads().any(|t| t.pending()) {
            menu = menu.child(self.row("room-archive".into(), tr!("Archive room").into(), None,
                Some(div().child(glyph(assets::ARCHIVE, controls::ICON, theme.text_dim))), false, Action::Archive, cx));
        }
        if self.more {
            menu = menu.child(self.row("room-close".into(), tr!("Close room").into(), None,
                Some(div().child(glyph(assets::CLOSE, controls::ICON, theme.text_dim))), false, Action::Close, cx));
        }
        let menu = menu.on_mouse_down_out(cx.listener(|ws, _, window, cx| ws.room_action(Action::DismissMenu, window, cx)));
        controls::mount(menu, "room-menu")
    }

    fn answer(&self, key: &str, words: &str) -> AnyElement {
        let safe = super::library_safe::shared(SharedString::from(words.to_owned()));
        super::TextView::markdown(SharedString::from(format!("room-answer-{key}")), safe)
            .style(super::code_blocks::prose_style(self.theme))
            .on_link_click(|url, _, _, cx| {
                if url.starts_with("https://") || url.starts_with("http://") { crate::links::clicked(url, cx); }
            }).into_any_element()
    }

    fn speaker_button(&self, key: String, label: String, action: Action, cx: &Context<Workspace>) -> AnyElement {
        let button = controls::chip(SharedString::from(key.clone()), label, self.theme)
            .on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                ws.room_action(action.clone(), window, cx);
            }));
        probe::named(button, move || key).into_any_element()
    }

    fn approval(&self, lease: &TurnReservation, shown: &Rc<RoomAsk>, cx: &Context<Workspace>) -> Div {
        let op = &lease.operation_id;
        let mut actions = div().flex().flex_wrap().items_center().gap(px(XS));
        for (index, (act, _, label)) in shown.buttons.iter().enumerate() {
            let name = match act { Act::Allow => "approve".into(), Act::Reject => "deny".into(), _ => format!("pick-{index}") };
            actions = actions.child(self.speaker_button(format!("room-{name}-{op}"), label.clone(),
                Action::AnswerSpeaker(lease.clone(), shown.clone(), index), cx));
        }
        actions = actions.child(self.speaker_button(format!("room-open-thread-{op}"), tr!("Open Thread").into(),
            Action::OpenSpeaker(lease.clone(), shown.clone()), cx));
        let card = ask_card::frame(self.theme, shown.ask.id)
            .child(div().id("room-question").min_w_0().max_h(px(self.height * 0.3)).overflow_y_scroll()
                .text_size(px(THREAD_META)).child(shown.question.clone()))
            .child(actions);
        div().child(div().id(SharedString::from(format!("room-ask-{op}"))).child(card))
    }

    fn messages(&self, turns: &RoomCoordinator, cx: &Context<Workspace>) -> AnyElement {
        let theme = self.theme;
        let inset = px(design::pane_head().height);
        let mut stream = div().flex_1().min_h_0().px(px(margin(self.width))).pt(inset);
        let mut previous = None;
        let now = super::running_card::now_secs();
        let history = self.search.and_then(|hit| hit.past.as_ref()).unwrap_or_else(|| turns.history());
        if let Some(row) = self.search.and_then(|hit| hit.row.take()) {
            // Align a search hit below the overlaid header once GPUI has measured the rows.
            let scroll = self.scroll.clone();
            let view = cx.entity().downgrade();
            stream = stream.on_children_prepainted(move |_, _, cx| {
                if let Some(hit) = scroll.bounds_for_item(row) {
                    scroll.set_offset(gpui_kit::point(px(0.0), scroll.bounds().top() + inset - hit.top()));
                }
                let view = view.clone();
                cx.defer(move |cx| { let _ = view.update(cx, |_, cx| cx.notify()); });
            });
        }
        let mut stream = stream.id("room-stream").overflow_y_scroll().track_scroll(self.scroll);
        for item in history.recent() {
            let entry = match item {
                DisplayRow::Message(entry) => entry,
                DisplayRow::Topic(topic, _) => {
                    let title = if topic.title.is_empty() { tr!("New topic") } else { topic.title.as_str() };
                    let label = match topic.carry_summary.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                        Some(summary) => format!("{title} · {}", crate::graphemes::head(summary, 160)),
                        None => title.to_owned(),
                    };
                    let rule = || div().flex_1().h(px(1.0)).bg(design::line(&theme, Tone::Raised));
                    let boundary = div().flex().items_center().gap(px(SM)).py(px(SM))
                        .child(rule())
                        .child(div().min_w_0().max_w(gpui_kit::relative(0.8)).truncate()
                            .text_size(px(THREAD_SMALL)).text_color(theme.text_dim).child(label))
                        .child(rule());
                    stream = stream.child(in_column(boundary));
                    previous = None;
                    continue;
                }
            };
            let mut row = div().flex().py(px(SM));
            match &entry.sender {
                Sender::User => {
                    let text = div().min_w_0().text_size(px(THREAD_ROW)).line_height(px(field::LINE)).child(entry.text.clone());
                    row = row.justify_end().child(text.max_w(gpui_kit::relative(0.9)).px(px(user_box::TEXT_IN))
                        .py(px(SM)).shaped(Form::Card).bg(user_box::ground(&theme)));
                    previous = None;
                }
                Sender::Assistant(id) => {
                    row = row.flex_col().gap(px(XS));
                    if previous != Some(id) {
                        let age = crate::elapsed::short(now.saturating_sub(entry.timestamp / 1000));
                        row = row.child(div().flex().items_center().gap(px(SM)).child(self.face(id))
                            .child(div().min_w_0().truncate().font_weight(crate::theme::medium()).child(self.name(id)))
                            .child(div().text_size(px(THREAD_SMALL)).text_color(theme.text_dim).child(age)));
                    }
                    row = row.child(self.answer(&entry.turn_id, &entry.text));
                    if !turns.room().archived && turns.room().members.contains(id) {
                        let key = format!("room-reply-{}", entry.turn_id);
                        let to = id.clone();
                        let reply = controls::chip(SharedString::from(key.clone()), tr!("Reply"), theme)
                            .on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                                ws.room_action(Action::Reply(to.clone()), window, cx);
                            }));
                        row = row.child(div().flex().child(probe::named(reply, move || key)));
                    }
                    previous = Some(id);
                }
            }
            stream = stream.child(in_column(row));
        }
        let mut first_retry = true;
        for delivery in turns.deliveries() {
            let partial = turns.partial(&delivery.operation_id);
            let name = self.name(&delivery.speaker);
            let lease = turns.leases().find(|lease| lease.operation_id == delivery.operation_id);
            let ask = lease.and_then(|lease| self.asks.get(lease.operation_id.as_str()).map(|shown| (lease, *shown)));
            let label = match (partial, delivery.state) {
                _ if ask.is_some() => format!("{name} · {}", tr!("Needs you")),
                (_, State::NoReply) if self.stopped.contains(&delivery.operation_id) => format!("{name} · {}", tr!("Stopped")),
                (Some(_), _) => tr_f!("{name} is answering", name = name),
                (_, State::Queued) => tr_f!("Waiting to send to {name}", name = name),
                (_, State::Uncertain) => tr_f!("Delivery to {name} uncertain. Check their Thread.", name = name),
                (_, State::Confirmed) => continue,
                (_, State::NoReply) => format!("{name} · {}", tr!("No answer")),
                (_, State::Skipped) => format!("{name} · {}", tr!("Skipped")),
                (_, State::Failed) => format!("{name} · {}", tr!("Failed")),
                (_, State::Stopped) => format!("{name} · {}", tr!("Stopped")),
            };
            let mut line = div().flex().items_center().gap(px(SM)).py(px(XS)).text_size(px(THREAD_SMALL))
                .text_color(if ask.is_some() { theme.warn } else { theme.text_dim }).child(self.face(&delivery.speaker))
                .child(div().min_w_0().flex_1().child(label));
            if let Some(lease) = lease {
                line = line.child(self.speaker_button(format!("room-stop-{}", lease.operation_id), tr!("Stop").into(),
                    Action::StopSpeaker(lease.clone()), cx));
            }
            if partial.is_none() && (delivery.state == State::Uncertain || (self.paused && delivery.state == State::Queued)) {
                let retry = delivery.state == State::Uncertain;
                let operation = retry.then(|| delivery.operation_id.clone());
                let key = if first_retry { "room-retry".to_owned() } else { format!("room-retry-{}", delivery.operation_id) };
                first_retry = false;
                let button = controls::chip(SharedString::from(key.clone()), if retry { tr!("Retry") } else { tr!("Resume") }, theme)
                    .on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                        ws.room_action(Action::Retry(operation.clone()), window, cx);
                    }));
                line = line.child(probe::named(button, move || key));
            }
            stream = stream.child(in_column(line));
            if let Some((lease, shown)) = ask {
                stream = stream.child(in_column(self.approval(lease, shown, cx)));
            }
            if let Some(words) = partial.filter(|text| !text.is_empty()) {
                stream = stream.child(in_column(div().child(self.answer(&delivery.operation_id, words))));
            }
        }
        stream.into_any_element()
    }

    fn archived(&self, cx: &Context<Workspace>) -> AnyElement {
        let delete = Way::new("room-delete", if self.deleting { tr!("Delete room permanently") } else { tr!("Delete") },
            cx.listener(|ws, _: &ClickEvent, window, cx| ws.room_action(Action::Delete, window, cx)));
        let restore = Way::new("room-restore", tr!("Restore"),
            cx.listener(|ws, _: &ClickEvent, window, cx| ws.room_action(Action::Restore, window, cx))).main();
        FootCard::new(self.theme, "room-archived", Sign::Info, tr!("Room archived"))
            .ways([delete, restore]).width(self.column()).element()
    }

    fn column(&self) -> f32 {
        column_width(self.width)
    }

    fn shape(&self, draft: &TextareaState, text: &str, cx: &gpui_kit::App) -> field::Shape {
        let bar = self.column() - 2.0 * field::SIDE_CONTROLS;
        let items = [slots::Slot::Attach, slots::Slot::Voice, slots::Slot::Send]
            .map(|slot| slots::Item { slot, width: slots::HEIGHT });
        let measure = |line: &str| controls::choice_shape::words_width(cx, line, PROSE, gpui_kit::FontWeight::NORMAL);
        let wanted = field::room_for_line(text, measure).unwrap_or_default();
        let row = slots::one_row_for(bar, &items, None, None, wanted);
        let fits = row.fits && field::fits_one_line(text, row.text, measure);
        let last = field::Last { kit_rows: draft.display_map().wrap_row_count(), ..self.layout.last.get() };
        let (rows, refused) = field::rows_planned(fits, wanted, bar, last, self.layout.refused.get());
        let shape = field::shape(rows, !self.files.is_empty(), row.fits.then_some(row.text));
        self.layout.last.set(field::Last { row: shape == field::Shape::OneRow, wanted, kit_rows: 0 });
        self.layout.refused.set(refused);
        shape
    }

    fn attachments(&self, cx: &Context<Workspace>) -> gpui_kit::Stateful<Div> {
        let mut strip = div().id("room-files").flex().items_center().overflow_x_scroll().gap(px(media_row::GAP))
            .mx(px(field::SIDE)).mb(px(field::GAP));
        for (i, file) in self.files.iter().enumerate() {
            let id = file.id.clone();
            let key = format!("room-remove-{}", id.as_str());
            let chip = match media_row::look_of(&file.path, false) {
                media_row::Shape::Thumb => media_row::thumbnail(&file.path, None, Some(file.bytes),
                    ("room-thumb", i), &format!("room-thumb-{i}"), None, None, self.theme),
                media_row::Shape::Card => super::cards::file_chip(super::cards::file_card(&file.path, None,
                    Some(file.bytes), None, ("room-file", i), self.theme), ("room-chip", i)),
            };
            let remove = controls::small_button(SharedString::from(key.clone()), assets::CLOSE, self.theme)
                .tip_said(tr!("Remove"), None).on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    ws.room_action(Action::Remove(id.clone()), window, cx);
                }));
            strip = strip.child(div().flex().flex_none().items_center().child(chip).child(probe::named(remove, move || key)));
        }
        strip
    }

    fn composer(&self, draft: &Entity<TextareaState>, shape: field::Shape, model: &RoomViewModel, ready: bool, cx: &Context<Workspace>) -> Div {
        let stop = model.can_stop_all;
        let action = model.primary();
        let key = if stop { "room-stop" } else { "room-send" };
        let label = if stop { tr!("Stop all") } else { tr!("Send") };
        let colours = send_colours(self.theme, ready, stop);
        let mut button = div().id(key).size(px(field::SEND_CIRCLE)).flex_none().flex().items_center().justify_center()
            .shaped(Form::Round).bg(colours.fill).role(gpui_kit::Role::Button).aria_label(label);
        let facts = send_facts(stop, !self.files.is_empty(), send_ways::Choice::of(self.config));
        let tip = send_ways::tip(facts);
        let mut rows: Vec<widgets::TipRow> = tip.rows.into_iter()
            .map(|(word, key)| (word.into(), key.map(SharedString::from))).collect();
        if stop { rows.insert(0, (label.into(), None)); }
        button = button.tooltip(widgets::tip_rows_of(rows, tip.hint.map(SharedString::from), self.theme));
        if ready || stop {
            button = controls::fade_fill_with_press(button.cursor_pointer(), colours.hover)
                .active(move |style| style.bg(colours.press))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    ws.room_action(action.clone(), window, cx);
                }));
        }
        let mark = if stop { controls::stop_mark(colours.text) } else { glyph(assets::SEND, controls::ICON_SMALL, colours.text) };
        use gpui_kit::component::button::{ButtonCustomVariant, ButtonVariants as _};
        let fills = super::attach_fills(&self.theme);
        let look = ButtonCustomVariant::new(cx).color(gpui_kit::transparent_black())
            .foreground(field::working::signs(self.theme, stop).0).hover(fills.hover).active(fills.pressed);
        let attach = super::plus_base(&self.attach).custom(look).tooltip(tr!("Attach files"))
            .on_click(cx.listener(|ws, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                ws.room_action(Action::Attach, window, cx);
            }));
        let focus = draft.focus_handle(cx);
        let outline = RoomOutline { focus: focus.clone(), theme: self.theme };
        let full = self.files.len() >= 8;
        let input = div().min_w_0().cursor_text().whole_letters_of(draft)
            .capture_action(cx.listener(move |ws, _: &Paste, window, cx| {
                let Some(item) = cx.read_from_clipboard() else { return };
                let Some(size) = super::picture_size_on(&item) else { return };
                cx.stop_propagation();
                let action = if full {
                    Action::PasteError(tr!("Review the updated draft and attachments before sending.").into())
                } else if let Some(why) = super::refusal_words(tr!("Pasted image"), size, false, "") {
                    Action::PasteError(why)
                } else if let Some(picture) = super::picture_on(&item) {
                    match super::keep_picture(&picture, &super::pasted_dir()) {
                        Ok(path) => Action::Files(vec![path]),
                        Err(error) => Action::PasteError(crate::io_words::why(&error)),
                    }
                } else { return };
                ws.room_action(action, window, cx);
            }))
            .on_action(cx.listener(|_, _: &crate::actions::PasteClipboard, window, cx| window.dispatch_action(Box::new(Paste), cx)))
            .child(Textarea::new(draft).appearance(false).bordered(false).xsmall().text_size(px(PROSE)).line_height(px(field::LINE)));
        let voice = controls::icon_button("room-voice", assets::MIC, self.theme).selected(self.listening)
            .tip_said(if self.listening { tr!("Stop recording") } else { tr!("Dictate") }, None)
            .on_click(cx.listener(|ws, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                ws.room_action(Action::Voice, window, cx);
            }));
        let mut card = div().relative().flex().flex_col().min_h(px(field::rest_height(shape)))
            .shaped(Form::Composer).bg(design::block_fill(&self.theme))
            .on_drop(cx.listener(|ws, paths: &gpui_kit::ExternalPaths, window, cx| {
                ws.room_action(Action::Files(paths.paths().to_vec()), window, cx);
            }));
        let mut bar = div().flex().items_center().gap(px(slots::GAP))
            .pl(px(field::SIDE_CONTROLS + field::PLUS_INSET)).pr(px(field::SIDE_CONTROLS + field::SEND_INSET))
            .child(probe::named(div().flex_none().child(attach), || "room-attach".into()));
        if shape == field::Shape::OneRow {
            let editor = draft.clone();
            bar = bar.h(px(field::ONE_ROW)).child(input.flex_1())
                .on_children_prepainted(move |_, window, cx| {
                    if editor.read(cx).display_map().wrap_row_count() > field::REST_ROWS { window.request_animation_frame(); }
                });
        } else {
            let mut top = div().w_full().min_w_0().flex().flex_col().pt(px(field::TOP)).pb(px(field::GAP));
            if !self.files.is_empty() { top = top.child(self.attachments(cx)); }
            card = card.child(top.child(input.px(px(field::TEXT_INSET))));
            bar = bar.pb(px(field::BOTTOM)).child(div().flex_1());
        }
        card.on_mouse_down(MouseButton::Left, move |_, window, cx| window.focus(&focus, cx))
            .child(bar.child(probe::named(voice, || "room-voice".into()))
                .child(probe::named(button.child(mark), || key.into())))
            .child(outline)
    }

    fn suggestions(&self, names: &[(AssistantId, String)], text: &str, caret: usize, shape: field::Shape,
        cx: &Context<Workspace>) -> Option<Picker>
    {
        if self.dismissed || self.more || self.managing || self.switching { return None; }
        let before = text.get(..caret)?;
        let mut choices = Vec::new();
        if let Some(typed) = slash_query(text, caret) {
            let mut commands = Builtin::ALL;
            commands.sort_by_key(|cmd| match cmd { Builtin::New => 0, Builtin::Compact => 1, _ => 2 });
            for command in commands {
                let Some(name) = command.names().iter().find(|name| mentions::matches(name, &typed)) else { continue };
                let (hint, action) = match command {
                    Builtin::New => (tr!("New topic"), Some(Action::Command)),
                    Builtin::Compact => (tr!("Compact context"), Some(Action::Compact)),
                    _ => (command.about(), None),
                };
                choices.push((format!("room-command-{name}"), format!("/{name}"), Some(hint.into()), None, action));
            }
        } else {
            let query = mentions::query(before)?;
            let single = self.room.and_then(|turns| match &turns.room().reply_mode {
                ReplyMode::Single(id) => Some(id),
                _ => None,
            });
            for (id, name) in names {
                if single.is_none_or(|only| only == id) && mentions::matches(name, query) {
                    choices.push((format!("room-suggest-{}", id.as_str()), format!("@{name}"),
                        Some(self.status(id).into()), Some(self.face(id)), Some(Action::Mention(name.clone()))));
                }
            }
            if single.is_none() && mentions::matches("all", query) && !names.iter().any(|(_, name)| name.eq_ignore_ascii_case("all")) {
                choices.push(("room-suggest-all".into(), "@all".into(), Some(tr!("Everyone in room").into()), None,
                    Some(Action::Mention("all".to_owned()))));
            }
            let files = self.index.map(|index| {
                self.layout.found.borrow_mut().is_for(index);
                chat_offer::files_kept(index, query, 8, Some(&self.layout.found))
            }).unwrap_or_default();
            for offer in files {
                let Offer::File(path) = offer else { continue };
                if let Some(token) = file_token(&path) {
                    let icon = crate::files_list::icon_small_of(&path, false);
                    choices.push((format!("room-file-{}", choices.len()), path, None,
                        Some(div().child(glyph(icon, controls::ICON, self.theme.text_dim))), Some(Action::MentionFile(token))));
                }
            }
        }
        if choices.is_empty() { return None; }
        let at = self.selection.min(choices.len() - 1);
        let width = MENU.min(self.column());
        let line = before.rsplit('\n').next().unwrap_or_default();
        let offset = controls::choice_shape::words_width(cx, line, PROSE, gpui_kit::FontWeight::NORMAL);
        let inset = if shape == field::Shape::OneRow { TEXT_LEFT } else { field::SIDE };
        let left = (inset + offset).min(self.column() - width);
        let mut list = widgets::card_of(self.theme, design::POP).id("room-mentions").occlude().p(px(XS)).w(px(width))
            .overflow_y_scroll();
        let rows = ((self.height - 120.0) / design::card::ROW).floor().clamp(2.0, 6.0) as usize;
        let actions = choices.iter().map(|row| row.4.clone()).collect();
        let scroll = ScrollHandle::new();
        scroll.scroll_to_item(at);
        list = list.track_scroll(&scroll);
        for (i, (key, label, hint, face, action)) in choices.into_iter().enumerate() {
            let child = if let Some(action) = action {
                self.row(key, label, hint, face, i == at, action, cx)
            } else {
                widgets::menu_row(SharedString::from(key.clone()), label.clone(), hint.clone(), None, false, i == at, self.theme)
                    .h(px(design::card::ROW)).flex_none().tooltip(widgets::tip(tr!("Thread only"), None, None, self.theme))
                    .into_any_element()
            };
            list = list.child(child);
        }
        let list = list.max_h(px(rows as f32 * design::card::ROW + 2.0 * XS));
        let popup = div().absolute().left(px(left)).bottom(gpui_kit::relative(1.0)).pb(px(XS)).child(list);
        Some((popup.into_any_element(), actions, at))
    }

    fn pick_row(&self, member: Option<&AssistantId>, selected: &[AssistantId], cx: &Context<Workspace>) -> AnyElement {
        let theme = self.theme;
        let (key, name, action) = match member {
            Some(id) => (format!("room-{}", id.as_str()), self.name(id), Action::Toggle(id.clone())),
            None => ("room-new-bot".to_owned(), tr!("New bot").to_owned(), Action::NewBot),
        };
        let row = div().id(SharedString::from(key.clone())).flex().items_center().gap(px(SM)).px(px(SM))
            .flex_none().shaped(Form::Control).cursor_pointer().focusable().tab_stop(true)
            .role(gpui_kit::Role::Button).aria_label(SharedString::from(name.clone()))
            .focus_visible(move |style| style.shadow(design::focus_ring(&theme)));
        let mut row = row.lit_shaped(&theme, Lit::Row);
        if let Some(id) = member {
            let picked = selected.contains(id);
            let mut label = div().flex_1().min_w_0().flex().items_center().gap(px(XS))
                .child(div().min_w_0().max_w_full().truncate().child(name));
            if let Some(one) = self.people.get(id).filter(|one| !one.role.trim().is_empty()) {
                label = label.child(div().flex_1().min_w_0().truncate().text_size(px(THREAD_SMALL)).text_color(theme.text_dim)
                    .child(format!("· {}", one.role)));
            }
            let check = div().size(px(LG)).flex_none().flex().items_center().justify_center().shaped(Form::Round);
            let check = if picked {
                check.bg(theme.accent).child(glyph(assets::CHECK, 11.0, theme.on_fill))
            } else {
                check.border(px(1.5)).border_color(theme.text.opacity(0.22))
            };
            let folder = self.member_scope(id);
            let pill = div().max_w(px(104.0)).truncate().shaped(Form::Round).bg(design::selected(&theme, Tone::Floating))
                .px(px(7.0)).py(px(2.0)).text_size(px(11.0)).text_color(theme.text_dim).child(folder.clone());
            row = row.h(px(40.0)).aria_selected(picked).aria_description(SharedString::from(folder))
                .child(self.face(id)).child(label).child(pill).child(check);
        } else {
            row = row.h(px(36.0)).text_color(theme.text_dim)
                .child(div().size(px(FACE)).flex_none().flex().items_center().justify_center()
                    .child(glyph(assets::PLUS, controls::ICON_SMALL, theme.text_dim)))
                .child(name);
        }
        let row = row.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                ws.room_action(action.clone(), window, cx);
            }));
        probe::named(row, || key).into_any_element()
    }

    fn new_room(&self, selected: &[AssistantId], trap: &gpui_kit::FocusHandle, focused: bool, cx: &Context<Workspace>) -> AnyElement {
        let theme = self.theme;
        let hint = room_pick_hint(self.eligible, self.choices.len(), selected.len());
        let ready = hint.is_none();
        let hint = hint.map(str::to_owned).unwrap_or_else(|| {
            tr_n!(selected.len(), "{n} bot · Room lives in Cursio", "{n} bots · Room lives in Cursio")
        });
        let count = tr_f!("{selected} of {total}", selected = selected.len(), total = self.eligible);
        let close = controls::small_button("room-close", assets::CLOSE, theme).tip_said(tr!("Close"), None)
            .on_click(cx.listener(|ws, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                ws.room_action(Action::Close, window, cx);
            }));
        let head = div().flex().flex_none().h(px(46.0)).items_center().px(px(LG))
            .child(div().flex_1().text_size(px(14.0)).font_weight(crate::theme::medium()).child(tr!("New room")))
            .child(probe::named(close, || "room-close".into()));
        let RoomField::Name(title) = &self.field else { return div().into_any_element() };
        let state = if focused { controls::FieldState::Focused } else { controls::FieldState::Rest };
        let input = controls::field_well(&theme, state).h(px(controls::CONTROL)).mx(px(LG)).flex_none().child(title.clone());
        let members = div().flex().flex_none().items_center().mt(px(LG)).mb(px(XS)).px(px(LG))
            .text_size(px(THREAD_SMALL)).text_color(theme.text_dim)
            .child(div().flex_1().child(tr!("Members"))).child(count);
        let list = div().id("room-stream").min_h_0().overflow_y_scroll().mx(px(SM))
            .children(self.choices.iter().map(|id| self.pick_row(Some(id), selected, cx)))
            .child(self.pick_row(None, selected, cx));
        let cancel = widgets::button("room-cancel", tr!("Cancel"), widgets::Kind::Quiet, theme).px(px(SM))
            .on_click(cx.listener(|ws, _: &ClickEvent, window, cx| ws.room_action(Action::Close, window, cx)));
        let create = widgets::button("room-save", tr!("Create room"), widgets::Kind::Primary, theme).px(px(MD))
            .disabled(!ready).on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                if ready { ws.room_action(Action::Save, window, cx); }
            }));
        let footer = div().flex().flex_none().items_center().gap(px(XS)).px(px(LG)).pt(px(MD)).pb(px(LG))
            .child(div().flex_1().min_w_0().text_size(px(THREAD_SMALL)).line_height(px(LG)).text_color(theme.text_dim).child(hint))
            .child(probe::named(cancel, || "room-cancel".into())).child(probe::named(create, || "room-save".into()));
        let field = title.read(cx).focus.clone();
        let sheet = widgets::card_of(theme, design::SHEET).w(px(400.0)).max_w_full().max_h_full()
            .text_size(px(THREAD_META)).text_color(theme.text)
            .child(head).child(probe::named(input, || "room-name".into())).child(members).child(list)
            .children(self.error.map(|message| div().px(px(LG)).pb(px(XS)).text_color(theme.warn).child(message.to_owned())))
            .child(footer)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let scrim = div().id("room-scrim").w(px(self.width)).h(px(self.height)).occlude().bg(theme.scrim)
            .flex().items_center().justify_center().p(px(SM))
            .capture_key_down(cx.listener(move |ws, event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() { return; }
                let action = match event.keystroke.key.as_str() {
                    "escape" => Action::Close,
                    "enter" if ready && field.is_focused(window) => Action::Save,
                    _ => return,
                };
                cx.stop_propagation();
                window.prevent_default();
                ws.room_action(action, window, cx);
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|ws, _, window, cx| {
                cx.stop_propagation();
                window.prevent_default();
                ws.room_action(Action::Close, window, cx);
            }))
            .child(probe::named(sheet, || "assistant-room".into()));
        probe::named(scrim, || "room-scrim".into()).focus_trap("room-trap", trap).into_any_element()
    }

    pub(super) fn content(&self, model: Option<RoomViewModel>, cx: &mut Context<Workspace>) -> AnyElement {
        if let (Some(selected), Some((trap, focused))) = (self.editing, &self.dialog) {
            return self.new_room(selected, trap, *focused, cx);
        }
        let (Some(turns), Some(model)) = (self.room, model) else { return div().into_any_element() };
        let theme = self.theme;
        let (ink, peak) = self.veil;
        let veil = design::veil_with(ink, design::pane_head().height + 28.0, move |_| peak);
        let mut body = div().relative().flex().flex_col().size_full().text_size(px(THREAD_META)).text_color(theme.text)
            .child(self.messages(turns, cx)).child(veil).child(self.header(turns, cx));
        let mut foot = div().relative().flex().flex_col().gap(px(XS));
        let RoomField::Draft(editor) = &self.field else { return div().into_any_element() };
        let mut picker = None;
        let mut menu = None;
        let mut warning = self.error.map(str::to_owned);
        if self.more || self.managing || self.switching { menu = Some(self.menu(turns, model.can_stop_all, cx)); }
        if turns.room().archived {
            body = body.track_focus(&editor.focus_handle(cx));
            foot = foot.child(self.archived(cx));
        } else {
            let most = field::most_rows(Some(self.height), if self.files.is_empty() { 0.0 } else { media_row::THUMB + field::GAP });
            if self.layout.limit.replace(Some(most)).unwrap_or(field::MAX_ROWS) != most {
                editor.update(cx, |input, cx| input.set_auto_grow(field::REST_ROWS, most, cx));
            }
            let draft = editor.read(cx);
            let text = draft.value();
            let shape = self.shape(draft, &text, cx);
            let names = turns.room().members.iter().map(|id| (id.clone(), self.name(id))).collect::<Vec<_>>();
            let too_long = text.len() > 16384;
            let new_topic = !too_long && (TopicDivider::command_title(&text).is_some() || compact_words(&text).is_some());
            let mode = &turns.room().reply_mode;
            let suggestions = if too_long || new_topic { None } else { self.suggestions(&names, &text, draft.cursor(), shape, cx) };
            let invalid = if too_long { Some(tr!("Shorten the room message").to_owned()) }
                else if thread_only(&text) { Some(tr!("Thread only").to_owned()) }
                else if new_topic { topic_blocked(self.files.len(), model.can_stop_all, self.queued) }
                else { invalid_address(&text, &names) };
            let needs_address = !too_long && !new_topic && !text.trim().is_empty()
                && mentions::route(&text, &names, mode).is_none();
            if invalid.is_none() && needs_address && suggestions.is_none() {
                foot = foot.child(div().text_size(px(THREAD_SMALL)).text_color(theme.text_dim)
                    .child(self.mode_label(mode)));
            }
            let ready = !self.saving && !self.adding_files && !needs_address && invalid.is_none() && !text.trim().is_empty();
            if self.adding_files || self.saving {
                foot = foot.child(div().text_size(px(THREAD_SMALL)).text_color(theme.text_dim)
                    .child(if self.adding_files { tr!("Loading…") } else { tr!("Saving…") }));
            }
            if suggestions.is_none() { warning = warning.or(invalid); }
            if self.queued > 0 {
                let count = tr_f!("{n} queued", n = self.queued);
                let queued = controls::chip("room-queue", count, theme).on_click(cx.listener(|ws, _: &ClickEvent, window, cx| {
                    ws.room_action(Action::EditQueued, window, cx);
                }));
                foot = foot.child(div().flex().child(probe::named(queued, || "room-queue".into())));
            }
            if new_topic && warning.is_none() {
                foot = foot.child(div().text_size(px(THREAD_SMALL)).text_color(theme.text_dim)
                    .child(tr!("Add --summary followed by the text to keep.")));
            }
            foot = foot.child(self.composer(editor, shape, &model, ready, cx));
            if let Some((list, choices, at)) = suggestions {
                foot = foot.child(list);
                picker = Some((choices, at));
            }
        }
        if let Some(message) = warning {
            body = body.child(div().px(px(margin(self.width))).child(in_column(div().text_color(theme.warn).child(message))));
        }
        let menu_open = menu.is_some();
        let renaming = self.rename.is_some();
        let attach = self.attach.clone();
        body.child(div().flex_none().px(px(margin(self.width))).pb(px(super::S2)).child(in_column(foot))).children(menu)
            .capture_key_down(cx.listener(move |ws, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                // Only plain picker keys are ours. The kit handles IME, Shift+Return
                // and emits PressEnter with the platform's secondary modifier.
                let action = if event.keystroke.modifiers.modified() {
                    None
                } else if menu_open {
                    if key == "enter" && renaming { Some(Action::SaveName) } else { (key == "escape").then_some(Action::DismissMenu) }
                } else if attach.is_focused(window) && matches!(key, "enter" | "space") {
                    Some(Action::Attach)
                } else if let Some((choices, at)) = &picker {
                    if matches!(key, "enter" | "tab") && choices.get(*at).is_some_and(Option::is_none) {
                        cx.stop_propagation();
                        window.prevent_default();
                        return;
                    }
                    picker_key(key, *at, choices)
                } else {
                    (key == "escape").then_some(Action::Close)
                };
                if let Some(action) = action {
                    cx.stop_propagation();
                    window.prevent_default();
                    ws.room_action(action, window, cx);
                }
            })).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_rooms::record::{Room, RoomId};
    use crate::assistants::id::ProjectId;
    use crate::theme::Appearance;

    #[test]
    fn room_column_keeps_the_thread_margins_and_width_cap() {
        for width in [narrow::SMALL_FROM, narrow::MEDIUM_FROM, narrow::WIDE_FROM, column_cap() * 2.0] {
            let sides = 2.0 * narrow::margin(narrow::class(width));
            assert_eq!(column_width(width), (width - sides).min(column_cap()));
        }
        assert_eq!(column_width(0.0), 0.0);
    }

    #[test]
    fn return_writes_a_line_only_when_the_secondary_key_sends() {
        use crate::config::{Config, SendWith, SendWhileWorking};
        let mut keys = Config::default();
        keys.send_with = Some(SendWith::Return);
        keys.send_while_working = Some(SendWhileWorking::Steer);
        assert!(matches!(entered(false, false, &keys), Some(Action::Send)));
        assert!(matches!(entered(true, false, &keys), Some(Action::Queue)));
        assert!(matches!(entered(true, true, &keys), Some(Action::Queue)));
        keys.send_with = Some(SendWith::CommandReturn);
        assert!(entered(false, false, &keys).is_none());
        assert!(entered(true, false, &keys).is_none());
        assert!(matches!(entered(false, true, &keys), Some(Action::Send)));
        assert!(matches!(entered(true, true, &keys), Some(Action::Queue)));
    }

    #[test]
    fn a_file_offer_keeps_the_bot_address_and_cannot_create_a_broadcast() {
        let names = ["Lee", "Mo"].map(|name| (AssistantId::fresh(|_| false).unwrap(), name.to_owned()));
        let index = vec!["src/my file.rs".to_owned()];
        let query = mentions::query("@Lee check @file").unwrap();
        let offers = chat_offer::files_kept(&index, query, 8, None);
        let Offer::File(path) = &offers[0] else { panic!("expected a file") };
        let token = file_token(path).unwrap();
        assert!(token.contains(offers[0].text().trim()));
        let text = format!("@Lee check {token}");
        assert_eq!(mentions::recipients(&text, &names), Some(vec![names[0].0.clone()]));
        assert!(mentions::route(&token, &names, &ReplyMode::Mentions).is_none());
        assert!(mentions::recipients(&format!("@missing {token}"), &names).is_none());
        assert_eq!(mentions::recipients(&format!("@all {token}"), &names), mentions::recipients("@all", &names));
        assert!(file_token("src/a @all").is_none());
    }

    #[test]
    fn commands_complete_only_the_first_word_of_an_otherwise_empty_draft() {
        assert_eq!(slash_query("/", 1).as_deref(), Some(""));
        assert_eq!(slash_query("/ne", 3).as_deref(), Some("ne"));
        for text in ["ask /new", "/new title", "/src/file", " /new", "text\n/new"] {
            assert!(slash_query(text, text.len()).is_none());
        }
        assert!(slash_query("/ne title", 3).is_none());
        assert!(thread_only("/model"));
        assert!(!thread_only("/new topic --summary context"));
        assert!(!thread_only("look in /model"));
    }

    #[test]
    fn compact_starts_fresh_and_only_explicit_text_is_shared() {
        let mut history = Transcript::default();
        let member = AssistantId::fresh(|_| false).unwrap();
        history.append(crate::assistant_rooms::transcript::RoomEntry {
            sender: Sender::User, text: "private".into(), timestamp: 1, turn_id: "one".into(),
        });
        assert!(!thread_only("/compact"));
        assert!(topic("/compactly", &history, 2).is_none());
        let divider = topic("/compact", &history, 2).unwrap();
        assert!(divider.title.contains("private"));
        history.new_topic(divider);
        assert!(history.context(&member).is_empty());
        assert_eq!(history.search("private").count(), 1);
        let explicit = topic("/compact --summary keep @Lee", &history, 3).unwrap();
        assert_eq!(explicit.carry_summary.as_deref(), Some("keep @Lee"));
        assert!(topic_blocked(1, false, 0).is_some());
        assert!(topic_blocked(0, true, 0).is_some());
        assert!(topic_blocked(0, false, 1).is_some());
        assert!(topic_blocked(0, false, 0).is_none());
    }

    #[test]
    fn search_locates_the_exact_message_across_dividers_and_context_eviction() {
        use crate::assistant_rooms::transcript::RoomEntry;
        let mut history = Transcript::default();
        for n in 0..300 {
            if n == 4 || n == 290 {
                history.new_topic(TopicDivider::chosen("/new test", n).unwrap());
            }
            history.append(RoomEntry { sender: Sender::User, text: n.to_string(), turn_id: (n / 2).to_string(), timestamp: n });
        }
        for index in [0, 4, 101, 289, 290, 299] {
            let hit = SearchView::at(&history, &(index / 2).to_string(), index).unwrap();
            let rows = hit.past.as_ref().unwrap_or(&history).recent();
            assert!(matches!(rows[hit.row.take().unwrap()], DisplayRow::Message(entry) if entry.text == index.to_string()));
            assert!(hit.row.take().is_none());
        }
        assert!(SearchView::at(&history, "stale", 4).is_none());
        assert!(SearchView::at(&history, "150", 300).is_none());
        assert_eq!(history.entries().len(), 10);
    }

    // Every active bot counts, whether its folder is personal or in a Project.
    #[test]
    fn room_picks_need_any_two_active_bots_and_no_stale_selection() {
        assert!(room_pick_hint(0, 0, 0).is_some());
        assert!(room_pick_hint(1, 2, 2).is_some());
        assert!(room_pick_hint(2, 3, 2).is_some());
        assert!(room_pick_hint(2, 2, 1).is_some());
        assert!(room_pick_hint(2, 2, 2).is_none());
        assert!(room_pick_hint(4, 4, 2).is_none());
        assert!(room_pick_hint(4, 4, 4).is_none());
    }

    #[test]
    fn stop_all_replaces_send_until_the_last_recipient_is_cancelled() {
        let theme = Theme::new(Appearance::Dark);
        let members = vec![AssistantId::fresh(|_| false).unwrap(), AssistantId::fresh(|_| false).unwrap()];
        let room = Room::new(RoomId::fresh().unwrap(), "Review", ProjectId::of("", std::path::Path::new("repo")), members.clone());
        let mut turns = RoomCoordinator::new(room);
        let primary = |turns: &RoomCoordinator| RoomViewModel::from_room(turns, &theme).primary();
        assert!(matches!(primary(&turns), Action::Send));
        let first = turns.address(&members, "r", "ask", 1).unwrap();
        assert!(matches!(primary(&turns), Action::StopAll));
        turns.finish(&first, "done", 2).unwrap();
        assert!(matches!(primary(&turns), Action::StopAll));
        let second = turns.next_turn(3).unwrap();
        if matches!(primary(&turns), Action::StopAll) { turns.stop_room(); }
        assert!(turns.finish(&second, "late", 4).is_err());
        assert!(matches!(primary(&turns), Action::Send));
        assert_eq!(turns.history().entries().len(), 2);
    }

    #[test]
    fn picker_wraps_and_inserts_without_sending() {
        let names = ["Lee", "all"].map(|name| Some(Action::Mention(name.to_owned())));
        assert!(matches!(picker_key("up", 0, &names), Some(Action::Select(1))));
        assert!(matches!(picker_key("down", 1, &names), Some(Action::Select(0))));
        for key in ["tab", "enter"] {
            assert!(matches!(picker_key(key, 1, &names), Some(Action::Mention(name)) if name == "all"));
        }
        assert!(matches!(picker_key("escape", 0, &names), Some(Action::Dismiss)));
        assert!(picker_key("enter", 0, &[]).is_none());
    }
}
