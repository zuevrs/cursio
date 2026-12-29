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

    /// Who gets the pictures: the agent of this Thread by the name it is shown under, none where the Thread has no agent yet.
    pub(super) fn share_agent(&self, cx: &App) -> Option<String> {
        let who = self.terminal.read(cx).chat().map(|log| log.who.clone())?;
        Some(crate::vendors::by_name(&who).map_or(who, |id| id.spec().display_name.to_string()))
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
        let words = if scope.is_some() { tr!("Change window or access").to_string() } else { tr_f!("Show a window to {agent}", agent = agent) };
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

    /// Share is the only consent in the picker. A window
    /// that is chosen is told to the controller as it is at that moment, with the program that the list showed behind it and when it began, as the list noted them when it was made (`listed`),
    /// so that the yes is to that window and to none that has come to have its number, or its pid, by then.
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
