#![cfg(feature = "gui")]

use super::foot_card::{FootCard, Sign, Way};
use super::{THREAD_META, THREAD_ROW, THREAD_SMALL, column_cap, field, glyph, in_column, send_colours, user_box};
use crate::assistant_rooms::{delivery::RoomCoordinator, mentions, record::{Attachment, Room, RoomId, State}, transcript::{DisplayRow, Sender, TopicDivider, Transcript}};
use crate::assistant_rooms::threads::{RoomThreadId, ReplyMode};
use crate::assistants::{id::AssistantId, lines::Pulse, snapshot::Snapshot};
use crate::design::{self, Form, Lit, Shaped, Surface, Tone, LG, MD, SM, XS};
use crate::field::Field;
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

impl super::ChatView {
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

pub(crate) struct Panel<'a> {
    pub room: Option<&'a RoomCoordinator>,
    pub pulses: &'a std::collections::HashMap<AssistantId, Pulse>,
    pub people: &'a Snapshot,
    pub project: &'a crate::assistants::id::ProjectId,
    pub choices: &'a [AssistantId],
    pub eligible: usize,
    pub dialog: Option<(gpui_kit::FocusHandle, bool)>,
    pub editing: Option<&'a [AssistantId]>,
    pub field: Entity<Field>,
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

fn picker_key(key: &str, at: usize, names: &[String]) -> Option<Action> {
    if names.is_empty() { return None; }
    match key {
        "up" => Some(Action::Select((at + names.len() - 1) % names.len())),
        "down" => Some(Action::Select((at + 1) % names.len())),
        "tab" | "enter" => Some(Action::Mention(names.get(at)?.clone())),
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

// Field has no internal padding. Include the inset that Thread's text area supplies.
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

    fn messages(&self, turns: &RoomCoordinator, cx: &Context<Workspace>) -> AnyElement {
        let theme = self.theme;
        let inset = px(design::pane_head().height);
        let mut stream = div().flex_1().min_h_0().px(px(MD)).pt(inset);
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
            let label = match (partial, delivery.state) {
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
                .text_color(theme.text_dim).child(self.face(&delivery.speaker))
                .child(div().min_w_0().flex_1().child(label));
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
        (self.width - 2.0 * MD).clamp(0.0, column_cap())
    }

    fn composer(&self, model: &RoomViewModel, ready: bool, cx: &Context<Workspace>) -> Div {
        let stop = model.can_stop_all;
        let action = model.primary();
        let key = if stop { "room-stop" } else { "room-send" };
        let label = if stop { tr!("Stop") } else { tr!("Send") };
        let colours = send_colours(self.theme, ready, stop);
        let mut button = div().id(key).size(px(field::SEND_CIRCLE)).flex_none().flex().items_center().justify_center()
            .shaped(Form::Round).bg(colours.fill).role(gpui_kit::Role::Button).aria_label(label)
            .tooltip(widgets::tip(label, None, None, self.theme));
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
        let focus = self.field.read(cx).focus.clone();
        let outline = RoomOutline { focus: focus.clone(), theme: self.theme };
        div().relative().flex().items_center().min_h(px(field::ONE_ROW)).gap(px(super::slots::GAP))
            .shaped(Form::Composer).bg(design::block_fill(&self.theme))
            .pl(px(field::SIDE_CONTROLS + field::PLUS_INSET)).pr(px(field::SIDE_CONTROLS + field::SEND_INSET))
            .child(probe::named(div().flex_none().child(attach), || "room-attach".into()))
            .child(div().min_w_0().flex_1().px(px(field::KIT_SIDE)).cursor_text()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| window.focus(&focus, cx))
                .child(self.field.clone()))
            .child(probe::named(button.child(mark), || key.into()))
            .child(outline)
    }

    fn mentions(&self, names: &[(AssistantId, String)], before: &str, cx: &Context<Workspace>) -> Option<(AnyElement, Vec<String>, usize)> {
        let query = mentions::query(before)?;
        if self.dismissed || self.more || self.managing || self.switching { return None; }
        let single = self.room.and_then(|turns| match &turns.room().reply_mode {
            ReplyMode::Single(id) => Some(id),
            _ => None,
        });
        let mut choices = names.iter().filter(|(id, name)| single.is_none_or(|only| only == id) && mentions::matches(name, query))
            .map(|(id, name)| (Some(id), name.clone())).collect::<Vec<_>>();
        // A member called All takes precedence in the address parser too.
        if single.is_none() && mentions::matches("all", query) && !names.iter().any(|(_, name)| name.eq_ignore_ascii_case("all")) {
            choices.push((None, "all".to_owned()));
        }
        if choices.is_empty() { return None; }
        let at = self.selection.min(choices.len() - 1);
        let width = MENU.min(self.column());
        let caret = controls::choice_shape::words_width(cx, before, THREAD_ROW, gpui_kit::FontWeight::NORMAL);
        let left = (TEXT_LEFT + caret).min(self.column() - width);
        let mut list = widgets::card_of(self.theme, design::POP).id("room-mentions").absolute().occlude().p(px(XS))
            .left(px(left)).bottom(px(field::ONE_ROW + XS)).w(px(width));
        let rows = ((self.height - 120.0) / design::card::ROW).floor().clamp(2.0, 6.0) as usize;
        // Keep the broadcast choice in sight while the member window follows the keyboard.
        let broadcast = choices.last().is_some_and(|(id, _)| id.is_none());
        let visible = rows - usize::from(broadcast);
        let first = at.saturating_sub(visible - 1).min(choices.len().saturating_sub(rows));
        for (i, (id, name)) in choices.iter().enumerate() {
            if id.is_some() && !(first..first + visible).contains(&i) { continue; }
            let (key, hint, face) = match id {
                Some(id) => (id.as_str(), self.status(id), Some(self.face(id))),
                None => ("all", tr!("Everyone in room"), None),
            };
            list = list.child(self.row(format!("room-suggest-{key}"), format!("@{name}"), Some(hint.into()), face,
                i == at, Action::Mention(name.clone()), cx));
        }
        Some((list.into_any_element(), choices.into_iter().map(|(_, name)| name).collect(), at))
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
        let state = if focused { controls::FieldState::Focused } else { controls::FieldState::Rest };
        let input = controls::field_well(&theme, state).h(px(controls::CONTROL)).mx(px(LG)).flex_none().child(self.field.clone());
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
        let field = self.field.read(cx).focus.clone();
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
        let mut submit = None;
        let mut picker = None;
        let mut menu = None;
        let mut warning = self.error.map(str::to_owned);
        if self.more || self.managing || self.switching { menu = Some(self.menu(turns, model.can_stop_all, cx)); }
        if turns.room().archived {
            body = body.track_focus(&self.field.read(cx).focus);
            foot = foot.child(self.archived(cx));
        } else {
            let draft = self.field.read(cx);
            let names = turns.room().members.iter().map(|id| (id.clone(), self.name(id))).collect::<Vec<_>>();
            let before = draft.text().get(..draft.caret(cx)).unwrap_or_default();
            let too_long = draft.text().len() > 16384;
            let new_topic = !too_long && TopicDivider::command_title(draft.text()).is_some();
            let mode = &turns.room().reply_mode;
            let suggestions = if too_long || new_topic { None } else { self.mentions(&names, before, cx) };
            let invalid = if too_long { Some(tr!("Shorten the room message").to_owned()) }
                else if new_topic { None } else { invalid_address(draft.text(), &names) };
            let needs_address = !too_long && !new_topic && !draft.text().trim().is_empty()
                && mentions::route(draft.text(), &names, mode).is_none();
            if invalid.is_none() && needs_address && suggestions.is_none() {
                foot = foot.child(div().text_size(px(THREAD_SMALL)).text_color(theme.text_dim)
                    .child(self.mode_label(mode)));
            }
            let ready = !needs_address && invalid.is_none() && !draft.text().trim().is_empty();
            if suggestions.is_none() { warning = warning.or(invalid); }
            if ready && !model.can_stop_all { submit = Some(Action::Send); }
            if new_topic {
                foot = foot.child(div().text_size(px(THREAD_SMALL)).text_color(theme.text_dim)
                    .child(tr!("Add --summary followed by the text to keep.")));
            }
            for file in self.files {
                let id = file.id.clone();
                let key = format!("room-remove-{}", id.as_str());
                let name = std::path::Path::new(&file.path).file_name().unwrap_or_default().to_string_lossy().into_owned();
                let remove = controls::chip(SharedString::from(key.clone()), tr!("Remove"), theme)
                    .on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                        ws.room_action(Action::Remove(id.clone()), window, cx);
                    }));
                foot = foot.child(div().flex().items_center().gap(px(SM)).child(div().truncate().child(name))
                    .child(probe::named(remove, move || key)));
            }
            foot = foot.child(self.composer(&model, ready, cx))
                .on_drop(cx.listener(|ws, paths: &gpui_kit::ExternalPaths, window, cx| {
                    ws.room_action(Action::Files(paths.paths().to_vec()), window, cx);
                }));
            if let Some((list, choices, at)) = suggestions {
                foot = foot.child(list);
                picker = Some((choices, at));
            }
        }
        if let Some(message) = warning {
            body = body.child(in_column(div().px(px(MD)).text_color(theme.warn).child(message)));
        }
        let menu_open = menu.is_some();
        let renaming = self.rename.is_some();
        let attach = self.attach.clone();
        body.child(div().flex_none().px(px(MD)).pb(px(field::FOOT_GAP)).child(in_column(foot))).children(menu)
            .capture_key_down(cx.listener(move |ws, event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() { return; }
                let key = event.keystroke.key.as_str();
                let action = if menu_open {
                    if key == "enter" && renaming { Some(Action::SaveName) } else { (key == "escape").then_some(Action::DismissMenu) }
                } else if attach.is_focused(window) && matches!(key, "enter" | "space") {
                    Some(Action::Attach)
                } else if let Some((choices, at)) = &picker {
                    picker_key(key, *at, choices)
                } else {
                    match key {
                        "escape" => Some(Action::Close),
                        "enter" => submit.clone(),
                        _ => None,
                    }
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
        let names = ["Lee".to_owned(), "all".to_owned()];
        assert!(matches!(picker_key("up", 0, &names), Some(Action::Select(1))));
        assert!(matches!(picker_key("down", 1, &names), Some(Action::Select(0))));
        for key in ["tab", "enter"] {
            assert!(matches!(picker_key(key, 1, &names), Some(Action::Mention(name)) if name == "all"));
        }
        assert!(matches!(picker_key("escape", 0, &names), Some(Action::Dismiss)));
        assert!(picker_key("enter", 0, &[]).is_none());
    }
}
