//! The Thread's screen control and the single desktop share. Both the header
//! and the composer use the same picker, owner checks and controller commands.

pub(super) mod authority;

use super::slots::{Entry, Slot};
use super::*;
use crate::screen::attended_ui as share;

/// How this Thread stands to the one share that the desktop has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stand {
    /// Nothing is shared, or a share is over: the list of what to show opens.
    Free,
    /// This Thread holds the share: it is being asked about, it is starting or it goes on.
    Mine,
    /// Another Thread holds it.
    Taken,
}

/// How the Thread called `owner` stands to the share `ui` holds.
pub(super) fn stand(ui: &share::Ui, owner: &str) -> Stand {
    match ui.step() {
        share::Step::Idle | share::Step::Ended(_) => Stand::Free,
        _ if ui.is_of(owner) => Stand::Mine,
        _ => Stand::Taken,
    }
}

/// What the person is told where a share cannot begin, in the words of a line of the Thread.
pub(super) fn cannot_words(why: &share::Cannot) -> String {
    match why {
        share::Cannot::Busy => tr!("Another Thread is showing its screen").to_string(),
        share::Cannot::Remote | share::Cannot::NoAgent => tr!("A window cannot be shown from this Thread").to_string(),
    }
}

/// The windows are asked to draw again: a share changed, and every Thread, the strip and the marks read it. The panels over the screen follow it once the window that changed it is done
/// being updated (`screen_strip::sync`).
pub(crate) fn changed(cx: &mut App) {
    cx.refresh_windows();
    cx.defer(super::screen_strip::sync);
}

/// A press of the person on the share, asked of the screen's state first and, where it means something to the controller, handed to it. The share's state is never held while the controller
/// is called (`attended_ui::send`). The Thread's own controls and the strip's are the same press.
pub(super) fn press(intent: share::Intent, cx: &mut App) {
    if let Some(request) = share::with(|ui| ui.intend(intent)) {
        share::send(request);
    }
    changed(cx);
}

/// The Thread called `owner` is closed: a share it holds is over with it, and the controller is told to let go.
pub(super) fn let_go(owner: &str, cx: &mut App) {
    let request = share::with(|ui| if ui.is_of(owner) { ui.intend(share::Intent::Close) } else { None });
    if let Some(request) = request {
        share::send(request);
    }
    changed(cx);
}

/// A Thread that is closed takes its share with it: nothing is shown to an agent that no Thread holds.
pub(super) fn stop_when_let_go(cx: &mut Context<ChatView>) {
    let owner = crate::screen::attended::thread_name(cx.entity_id().as_u64());
    cx.on_release(move |_, cx| {
        let_go(&owner, cx);
        if let Some(station) = crate::screen::attended_host::station::the_app() {
            station.thread_ended(&owner);
        }
    })
    .detach();
}

impl ChatView {
    /// What this Thread is called to the share: the desktop has one share at a time, and the Thread that holds it is told apart from the others by this. It is the name that the screen control
    /// knows the Thread by, so that what it hears and lends for this Thread is the same Thread's.
    pub(super) fn share_owner(&self, cx: &Context<Self>) -> String {
        crate::screen::attended::thread_name(cx.entity_id().as_u64())
    }

    /// Only a successfully submitted turn can return control. Merely opening
    /// the microphone, editing a draft or failing to send leaves the pause alone.
    pub(super) fn share_turn_sent(&self, stamp: Option<(u64, u64)>, cx: &mut Context<Self>) {
        let Some(stamp) = stamp else { return };
        let Some(station) = crate::screen::attended_host::station::the_app() else { return };
        let owner = self.share_owner(cx);
        let starting = share::with(|ui| {
            if !ui.is_of(&owner) || ui.control_stamp() != stamp || !self.can_hand_over_share(ui.call_of(&owner))
                || (cx.active_window().is_none() && !ui.handed_to(&owner)) { return None }
            match ui.step() {
                share::Step::Starting(_) => Some(true),
                share::Step::Live(_) => Some(false),
                _ => None,
            }
        });
        match starting {
            None => return,
            Some(false) => return station.turn_sent(&owner, stamp),
            Some(true) => {}
        }
        // The picker first grants a view, then applies the selected access.
        // Follow only this transition. Never grant access on behalf of a prompt.
        cx.spawn(async move |view, cx| {
            for _ in 0..20 {
                cx.background_executor().timer(std::time::Duration::from_millis(50)).await;
                let pending = view.update(cx, |chat, cx| {
                    let mut ready = None;
                    let wait = share::with(|ui| {
                        if !ui.is_of(&owner) || !chat.can_hand_over_share(ui.call_of(&owner))
                            || cx.active_window().is_none() { return false }
                        let now = ui.control_stamp();
                        if now == stamp { return matches!(ui.step(), share::Step::Starting(_)) }
                        let Some(live) = ui.live() else { return false };
                        if stamp.0.checked_add(1) != Some(now.0) || live.asking.is_some()
                            || matches!(live.paused, Some(share::PauseWhy::Person | share::PauseWhy::Agent)) { return false }
                        if live.reach == share::Reach::Look || !ui.strip_up() { return true }
                        ready = Some(now);
                        false
                    });
                    if let Some(now) = ready { station.turn_sent(&owner, now); }
                    wait
                });
                if !matches!(pending, Ok(true)) { break }
            }
        }).detach();
    }

    /// Who gets the pictures: the agent of this Thread by the name it is shown under, none where the Thread has no agent yet.
    pub(super) fn share_agent(&self, cx: &App) -> Option<String> {
        let who = self.terminal.read(cx).chat().map(|log| log.who.clone())?;
        Some(crate::vendors::by_name(&who).map_or(who, |id| id.spec().display_name.to_string()))
    }

    /// The picker addresses the bot. Consent and recipient checks keep the provider name.
    pub(super) fn share_addressee(&self, provider: &str, cx: &App) -> String {
        self.addressee(cx).map(|bot| bot.name.trim().to_owned())
            .filter(|name| !name.is_empty()).unwrap_or_else(|| provider.to_owned())
    }

    pub(super) fn share_generation(&self, cx: &App) -> u64 {
        let terminal = self.terminal.read(cx);
        let session = terminal.chat().and_then(|log| log.session.as_deref());
        crate::vendors::session_actions::Target::generation_of(terminal.restarts(), session)
    }

    pub(super) fn screen_picker(&self, agent: String, cx: &App) -> screen_choose::Picker {
        screen_choose::Picker {
            agent,
            session: self.share_generation(cx),
            call: self.screen_call(),
            generation: share::with(|ui| ui.control_stamp().0),
        }
    }

    /// The key of the card of the agent that runs in this Thread, as window control knows agents by. None for a Thread that is not on this computer, one whose agent has not said it is up,
    /// has ended or is not chosen yet, and one whose agent has no card: window control is lent to an agent that is running, and never to one that is on its way or gone.
    pub(crate) fn attended_agent(&self, cx: &App) -> Option<&'static str> {
        if !self.local {
            return None;
        }
        let log = self.terminal.read(cx).chat().filter(|log| log.ready && !log.over && !log.agentless)?;
        Some(crate::vendors::by_name(&log.who)?.spec().key)
    }

    /// What the agent of this Thread said at its start, in the form of the answer to `initialize` that window control reads (`attended_agent::capabilities::initialize_of`), so that what the agent takes
    /// (a picture, a word in the middle of a turn) is what it said and not what a missing word is read as. Nothing where the program has told nothing of it.
    pub(crate) fn attended_initialize(&self, cx: &App) -> serde_json::Value {
        match self.terminal.read(cx).chat() {
            Some(log) => crate::screen::attended_agent::capabilities::initialize_of(&log.said_now()),
            None => serde_json::json!({}),
        }
    }

    /// Keep the emergency gesture available when dictation owns the composer.
    pub(super) fn share_escape_pressed(&mut self, cx: &mut Context<Self>) -> bool {
        let first = self.share_escape.take();
        if !self.has_live_share(cx) { return false }
        let now = widgets::now();
        if first.is_some_and(|at| now.saturating_duration_since(at).as_millis() <= 700) {
            press(share::Intent::Stop, cx);
        } else {
            self.share_escape = Some(now);
        }
        true
    }

    /// The pane header and its shortcut share the same popup and recipient checks.
    pub(super) fn header_share(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        use share::{Command, Reach};
        if !self.local || !share::connected() { return }
        let Some(agent) = self.share_agent(cx) else { return };
        let picker = self.screen_picker(agent, cx);
        let owner = self.share_owner(cx);
        let (stand, stamp, call, live) = share::with(|ui| (
            stand(ui, &owner), ui.control_stamp(), ui.call_of(&owner),
            ui.live().filter(|_| ui.is_of(&owner)).map(|live| (live.scope.clone(), live.reach, live.paused.is_some())),
        ));
        if stand == Stand::Mine && live.is_none() {
            let preview = share::with(|ui| matches!(ui.step(), share::Step::Preview(_)));
            self.press_share(if preview { share::Intent::Cancel } else { share::Intent::Stop }, window, cx);
            return;
        }
        let can_control = self.can_hand_over_share(call);
        self.open_popup_with("chat-screen-list", at, Anchor::TopRight, move |menu, view, theme, window, cx| {
            let Some((scope, reach, paused)) = live else {
                return screen_choose::list(view, picker, theme, stand)(menu, window, cx);
            };
            let allow = can_control && !paused && !scope.is_display();
            let (handoff, resume) = share::with(|ui| (
                ui.work_and_front(&owner).filter(|_| allow),
                ui.front_and_resume(&owner).filter(|_| can_control),
            ));
            let front = match &scope {
                share::Scope::Window { app, .. } if !app.trim().is_empty() => Some(tr_f!("Switch to {app}", app = app.trim())),
                _ => None,
            };
            let target = view.clone();
            let recipient = picker.clone();
            let item = move |name: &'static str, words: String, icon: &'static str, command: Command| {
                let view = target.clone();
                let picker = recipient.clone();
                let scope = scope.clone();
                let owner = owner.clone();
                let danger = command == Command::Stop;
                let selected = command == Command::Access(reach);
                let enabled = command != Command::Access(Reach::Work) || allow;
                let words = SharedString::from(words);
                // The kit reserves one leading icon column for every row once the submenu has an icon.
                // Inherit its row height and type and put the check in its trailing column.
                crate::controls::menu_item(move |_, _| {
                    let row = div().id(name).flex_1().min_w_0().truncate().child(words.clone())
                        .when(danger, |row| row.text_color(theme.danger));
                    let row = named(row, move || name.to_string());
                    row.when(name == "voice-access-pause", |row| named(row, || "voice-toggle".into()))
                })
                .icon(Icon::empty().path(icon).text_color(if danger { theme.danger } else { theme.text_dim }))
                .checked(selected).disabled(!enabled)
                .on_click(move |_, window, cx| {
                    view.update(cx, |this, cx| {
                        this.close_small_menu(window, cx);
                        if !enabled || !this.local || !share::connected() || this.share_owner(cx) != owner
                            || !picker.current(this.share_agent(cx).as_deref(), this.share_generation(cx), this.screen_call(), stamp.0) {
                            return;
                        }
                        let valid = share::with(|ui| {
                            let now = ui.control_stamp();
                            if !ui.is_of(&owner) || ui.call_of(&owner) != call || now.0 != stamp.0 { return false }
                            let Some(live) = ui.live().filter(|live| live.scope == scope) else { return false };
                            // Revocation and Stop stay available throughout this lease. All other
                            // commands must still be the action offered when the menu opened.
                            match &command {
                                Command::Stop | Command::Access(Reach::Look) => true,
                                _ if now != stamp => false,
                                Command::Access(Reach::Work) => live.paused.is_none() && !scope.is_display(),
                                Command::WorkAndFront { .. } => ui.work_and_front(&owner).as_ref() == Some(&command),
                                Command::FrontAndResume { .. } => ui.front_and_resume(&owner).as_ref() == Some(&command),
                                Command::Pause => live.paused.is_none(),
                                Command::Resume => live.paused.is_some() && ui.front_and_resume(&owner).is_none(),
                                Command::Front => true,
                                _ => false,
                            }
                        });
                        if valid { this.voice_command(command.clone(), window, cx); }
                    }).ok();
                })
            };
            let toggle = if paused {
                item("voice-access-pause", tr!("Resume sharing").into(), assets::PLAY, resume.unwrap_or(Command::Resume))
            } else {
                item("voice-access-pause", tr!("Pause sharing").into(), "icons/pause.svg", Command::Pause)
            };
            let stop = item("voice-access-stop", tr!("Stop sharing").into(), assets::STOP, Command::Stop);
            let room = f32::from(crate::scale::viewport(window).height - at.y) - 2.0 * S2;
            menu.min_w(px(220.0)).max_h(px(room.max(1.0))).check_side(gpui_kit::component::Side::Right)
                .label(tr!("Access"))
                .item(item("voice-access-look", tr!("View only").into(), assets::EYE, Command::Access(Reach::Look)))
                .item(item("voice-access-work", tr!("Control allowed").into(), assets::HAND, Command::Access(Reach::Work)))
                .separator()
                .submenu_with_icon(Some(Icon::empty().path(assets::DESKTOP).text_color(theme.text_dim)), tr!("Choose window"), window, cx, move |menu, window, cx| {
                    // Switching focus is a separate, explicit choice about the current window.
                    let mut menu = menu;
                    if let Some(words) = &front {
                        menu = menu.item(item("voice-access-front", words.clone(), assets::OPEN, Command::Front));
                    }
                    if let Some(command) = &handoff {
                        menu = menu.item(item("voice-access-work-front", tr!("Allow control and switch").into(), assets::HAND, command.clone()));
                    }
                    screen_choose::rows(menu, &view, picker.clone(), theme, window, cx)
                })
                .item(toggle).item(stop)
        }, window, cx);
    }

    /// The composer still needs a slot and overflow rows. The header only needs
    /// the element, anchored below its button.
    pub(super) fn screen_entry(&mut self, theme: Theme, ink: gpui_kit::Hsla, usable: bool, coming: bool, cx: &mut Context<Self>) -> Option<Entry> {
        if !self.local || !share::connected() { return None }
        if !usable {
            return coming.then(|| Entry::new(Slot::Screen, div().flex_none().size(px(slots::HEIGHT)).into_any_element()));
        }
        let picker = self.screen_picker(self.share_agent(cx)?, cx);
        let owner = self.share_owner(cx);
        let (stand, asking) = share::with(|ui| (stand(ui, &owner), matches!(ui.step(), share::Step::Preview(_))));
        let rows = screen_choose::listed(cx.weak_entity(), picker, theme, stand, asking);
        let button = self.screen_button(theme, ink, Anchor::BottomRight, cx)?;
        Some(Entry::new(Slot::Screen, button).listed(rows))
    }

    pub(crate) fn screen_header_entry(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.screen_button(self.theme, self.theme.text_dim, Anchor::TopRight, cx)
    }

    fn screen_button(&self, theme: Theme, ink: gpui_kit::Hsla, anchor: Anchor, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.local || !share::connected() { return None }
        let owner = self.share_owner(cx);
        let (stand, asking, scope) = share::with(|ui| {
            (stand(ui, &owner), matches!(ui.step(), share::Step::Preview(_)), ui.live().filter(|_| ui.is_of(&owner)).map(|live| live.scope.clone()))
        });
        if stand == Stand::Mine && scope.is_none() {
            let (words, intent) = if asking { (tr!("Cancel"), share::Intent::Cancel) } else { (tr!("Stop"), share::Intent::Stop) };
            let button = round_button("chat-screen", assets::DESKTOP, Theme { text_dim: theme.text, ..theme }, 28.0)
                .stop("chat-screen").tooltip(widgets::tip_of(words.to_string(), None, theme))
                .bg(theme.pill_hover)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.press_share(intent, window, cx)));
            return Some(named(button, || "chat-screen".into()).into_any_element());
        }
        if self.attended_agent(cx).is_none() && stand != Stand::Mine { return None }
        let agent = self.share_agent(cx)?;
        let picker = self.screen_picker(agent.clone(), cx);
        let none = gpui_kit::transparent_black();
        let look = ButtonCustomVariant::new(cx).color(if scope.is_some() { theme.pill_hover } else { none })
            .foreground(ink).hover(design::hover(&theme, Tone::Raised)).active(design::pressed(&theme, Tone::Raised));
        let words = if scope.is_some() { tr!("Change window or access").to_string() } else { tr_f!("Share a window with {agent}", agent = self.share_addressee(&agent, cx)) };
        let list = screen_choose::list(cx.weak_entity(), picker, theme, stand);
        let button = screen_base(scope.as_ref()).custom(look);
        let control = widgets::list_button("chat-screen-list", button, anchor, list, widgets::tip_of(words, None, theme));
        Some(named(control, || "chat-screen".into()).into_any_element())
    }

    /// A press of the person on this Thread's controls of the share (`press`), and the screen follows how this Thread looks from now on.
    pub(super) fn press_share(&mut self, intent: share::Intent, window: &mut Window, cx: &mut Context<Self>) {
        let owner = self.share_owner(cx);
        if !share::with(|ui| ui.is_of(&owner)) {
            return;
        }
        super::screen_strip::follow(self.theme, cx);
        press(intent, cx);
        self.share_keyboard_back(window, cx);
        cx.notify();
    }

    pub(super) fn answer_share(&mut self, generation: u64, shown: &share::Ask, allow: bool, window: &mut Window, cx: &mut Context<Self>) {
        let owner = self.share_owner(cx);
        let request = share::with(|ui| {
            if !ui.is_of(&owner) || (allow && shown.kind == share::AskKind::Work && !self.can_hand_over_share(ui.call_of(&owner))) {
                return None;
            }
            authority::answer(ui, generation, shown, allow)
        });
        if let Some(request) = request {
            share::send(request);
        }
        changed(cx);
        self.share_keyboard_back(window, cx);
        cx.notify();
    }

    pub(super) fn withdraw_screen_authority(&self, cx: &mut Context<Self>) {
        let owner = self.share_owner(cx);
        if share::with(|ui| authority::withdraw(ui, &owner)) {
            changed(cx);
        }
    }

    /// The person has read how a share ended: the card goes, and the button is free again.
    pub(super) fn dismiss_share(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let owner = self.share_owner(cx);
        share::with(|ui| {
            if ui.is_of(&owner) {
                ui.dismiss();
            }
        });
        changed(cx);
        self.share_keyboard_back(window, cx);
        cx.notify();
    }

    /// A control of the share that had the keyboard (the lit button, a way of its cards) goes with the press that was made on it: the keyboard goes back to the field it came from, and not to nowhere,
    /// where every key after it would find no window to go to (the same as for the Stop of a program in the tray). A press of the pointer does not move the keyboard, so it has nothing to give back.
    fn share_keyboard_back(&self, window: &mut Window, cx: &mut Context<Self>) {
        if crate::controls::stop_here(window).is_some_and(|here| here.starts_with("chat-screen")) {
            window.focus(&self.focus, cx);
        }
    }

    /// Words that were said or typed wait for the person (`share::Needs::of` the answer of the screen control to them): what they wait for is asked on the screen, by hand. Where this Thread shows no
    /// window yet, a line says that one is to be shown first, since there is none to be given the right to work. The words are not heard again after a yes: they are said again. What the screen
    /// control did or said is told as a plain note, as any thing that happened is: none of it is a failure.
    pub(super) fn screen_needs(&mut self, needs: share::Needs, cx: &mut Context<Self>) {
        let owner = self.share_owner(cx);
        let (asked, shown) = share::with(|ui| {
            let eligible = self.can_hand_over_share(ui.call_of(&owner));
            (authority::request(ui, &owner, eligible, needs), ui.shows_window(&owner))
        });
        if needs.authority && !asked && !shown {
            self.terminal.update(cx, |terminal, cx| terminal.note_plainly(tr!("Share a window first."), cx));
        }
        changed(cx);
        cx.notify();
    }

    /// Typed words are heard by the screen control of this Thread before they are said to the agent, as spoken ones are (`attended::Ears`: the same words and the same rules). Words that it takes
    /// (a stop, a point at the error) are no message to the agent: they leave the field, and what came of them is told here (`screen_heard`). Refusals end the turn and the person hears why in a
    /// line. Where the host has no screen control, nothing is heard and nothing is changed. Whether the words were taken.
    pub(super) fn hear_typed(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use crate::screen::attended::{Ears, thread_name};
        let Some(ears) = Ears::shared(thread_name(cx.entity_id().as_u64())) else { return false };
        if let Some(working) = self.agent_at_work(cx) {
            ears.agent_works(working);
        }
        let hearing = ears.typed(text);
        if !hearing.goes_on() {
            self.leave_the_command(window, cx);
        }
        self.screen_heard(&hearing, cx)
    }

    /// A message with files in it is not read by the screen control as words are: a file is no word to stop with, and the words that go with it are for the agent. It is the person talking to the agent
    /// as much as words alone are, though, so a window that is lent to this Thread waits for it, and what was asked of the person's yes is not asked any more (`Ears::talked`). Nothing is taken.
    pub(super) fn talked_typed(&mut self, cx: &mut Context<Self>) {
        use crate::screen::attended::{Ears, thread_name};
        if let Some(ears) = Ears::shared(thread_name(cx.entity_id().as_u64())) {
            if let Some(working) = self.agent_at_work(cx) {
                ears.agent_works(working);
            }
            ears.talked();
        }
    }

    /// What this Thread says and asks of words that its screen control heard, however they came to it: typed, dictated or said in a conversation (the one place that the three tell the Thread, so that a
    /// word is answered the same way by each). A refusal ends the turn with a reason; words that it took are no message to the agent, a line says what came of them
    /// and what they wait for from the person is asked on the screen (`screen_needs`). Nothing here gives the agent anything or lends a window: a word asks, and only the person's own hand on the
    /// screen gives. Whether the words were taken.
    pub(crate) fn screen_heard(&mut self, hearing: &crate::screen::attended::Hearing, cx: &mut Context<Self>) -> bool {
        use crate::screen::attended::Hearing;
        match hearing {
            Hearing::Go => false,
            Hearing::Refused { reason, .. } => {
                self.terminal.update(cx, |terminal, cx| terminal.note_plainly(reason, cx));
                !hearing.goes_on()
            }
            Hearing::Taken(told) => {
                let says = told.says().to_string();
                if !says.trim().is_empty() {
                    self.terminal.update(cx, |terminal, cx| terminal.note_plainly(&says, cx));
                }
                if let Some(needs) = share::Needs::of(&told.reply) {
                    self.screen_needs(needs, cx);
                }
                true
            }
        }
    }

    /// Reuse strip dictation's checked delivery (including shared_turn) without
    /// consuming the Thread draft, attachments, or the field's slash commands.
    pub(super) fn strip_message(&mut self, generation: u64, session: u64, text: &str, cx: &mut Context<Self>) -> bool {
        use crate::screen::attended::Ears;
        use crate::voice::turns::Delivery;
        let owner = self.share_owner(cx);
        let current = |chat: &Self, cx: &App| {
            chat.attended_agent(cx).is_some() && chat.share_generation(cx) == session && share::with(|ui| {
                ui.control_stamp().0 == generation && ui.is_of(&owner)
                    && ui.call_of(&owner).is_none_or(|id| Some(id) == chat.screen_call())
                    && ui.live().is_some_and(|live| chat.share_agent(cx).as_ref() == Some(&live.agent))
            })
        };
        if text.trim().is_empty() || !current(self, cx) { return false }
        if let Some(ears) = Ears::shared(owner.clone()) {
            if let Some(working) = self.agent_at_work(cx) { ears.agent_works(working); }
            if self.screen_heard(&ears.typed(text), cx) { return true }
        }
        if !current(self, cx) { return false }
        let delivery = if self.voice_at_work(false, cx).steers { Delivery::Steer } else { Delivery::Turn };
        self.say_by_voice_placed(text, false, delivery, None, cx).is_ok()
    }

    /// The picker submits the original process identity with the person's
    /// window choice. A display still needs approval of the exact picture.
    pub(super) fn pick_to_show(&mut self, scope: share::Scope, listed: Option<crate::screen::Program>, picker: screen_choose::Picker, access: super::screen_card::Access, window: &mut Window, cx: &mut Context<Self>) {
        let generation = share::with(|ui| ui.control_stamp().0);
        if self.attended_agent(cx).is_none() {
            self.terminal.update(cx, |terminal, cx| terminal.note(&cannot_words(&share::Cannot::NoAgent), cx));
            return;
        }
        if !picker.current(self.share_agent(cx).as_deref(), self.share_generation(cx), self.screen_call(), generation) {
            return;
        }
        // Switching targets keeps the original lifetime. A conversation that
        // began during an independent share cannot acquire it through the list.
        let owner = self.share_owner(cx);
        let call = share::with(|ui| if ui.is_of(&owner) && ui.live().is_some() { ui.call_of(&owner) } else { picker.call });
        let agent = picker.agent;
        let display = scope.is_display();
        super::screen_strip::follow(self.theme, cx);
        // A share of this Thread that goes on is ended first and the card of the new choice takes its place (`Command::Select`): nothing of the old lease is lent to the new window.
        if let Err(why) = share::command(&owner, share::Command::Select { agent: agent.clone(), scope: scope.clone(), listed, call }) {
            self.terminal.update(cx, |terminal, cx| terminal.note(&cannot_words(&why), cx));
        } else {
            super::screen_strip::selected(picker.session, cx);
            // The first display grant requests a local picture. Only the later
            // Share on that exact picture can authorize a display.
            let request = share::with(|ui| {
                if !ui.is_of(&owner) || ui.call_of(&owner) != call
                    || !matches!(ui.step(), share::Step::Preview(preview) if preview.scope == scope
                        && preview.recipient.agent == agent && preview.picture.is_none()) { return None }
                let request = ui.intend(share::Intent::Share)?;
                Some((request, ui.control_stamp().0))
            });
            if let Some((request, generation)) = request {
                if !display { super::screen_strip::after_grant(generation, access, cx); }
                share::send(request);
                self.share_keyboard_back(window, cx);
            }
        }
        changed(cx);
        cx.notify();
    }
}

/// The library's round button as the bar draws it, in the box of every control of the bar and with no fill of its own: what the list button of the screen is made of. It is a stop of the Tab
/// key (Enter and Space press it), as the `+` is.
fn screen_base(scope: Option<&share::Scope>) -> Button {
    Button::new("chat-screen-button")
        .icon(Icon::empty().path(assets::DESKTOP))
        // The library draws the picture at three quarters of the size it is given: this makes it one of the sizes of a picture, as `widgets::round_button` does.
        .with_size(Size::Size(px(crate::controls::round_picture(28.0) * 4.0 / 3.0)))
        .shaped(Form::Round)
        .h(px(28.0))
        .when(scope.is_none(), |button| button.w(px(28.0)).p_0())
        .when_some(scope, |button, scope| {
            let name = super::screen_card::app_name(scope);
            button.px(px(8.0)).label(crate::graphemes::middle(&name, 16))
        })
        .cursor_pointer()
        .tab_stop(true)
        .key_context(crate::controls::stop_context("chat-screen"))
}
