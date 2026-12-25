//! A Codex call. The separate preview never reads a Thread. Sharing recent
//! messages takes its own press and a fresh check of the same relay on this pane.
use super::*;
use crate::codex_bridge::ConfirmedThread;
use crate::codex_bridge::subscription::{Preview, Stage, WindowPress};
use crate::voice::turns::{Agent, Binding};

use crate::screen::attended_ui as share;
use crate::screen::attended_host::station;

struct WindowCall {
    thread: String,
    call: u64,
    mark: Option<String>,
    until: Instant,
}

impl WindowCall {
    fn current(&self) -> bool {
        share::with(|ui| ui.call_of(&self.thread)) == Some(self.call)
            && self.mark.as_ref().is_none_or(|m| station::tool_wait_of(Agent::Codex.key(), &self.thread).1.as_ref() == Some(m))
    }
}

impl Drop for WindowCall {
    fn drop(&mut self) {
        if let Some(request) = share::with(|ui| ui.finish_call_share(&self.thread, self.call)) {
            share::send(request);
        }
    }
}

pub(super) struct Direct {
    local_intro: Option<Intro>,
    offer: Option<share::Command>,
    control: Option<WindowCall>,
    owner: Binding,
    stage: Stage,
    channel: Option<Preview>,
    context: Option<ConfirmedThread>,
    checking: Option<(String, Instant)>,
    checked: Option<Instant>,
}

impl Direct {
    pub(super) fn offer(target: &call::Target) -> Option<Self> {
        let b = &target.binding;
        if b.agent != Agent::Codex || !b.host.is_empty() || !b.account.is_empty()
            || crate::flavour::scripted()
            || !crate::codex_bridge::subscription::available() {
            return None;
        }
        Some(Self::new(b.clone()))
    }

    pub(super) fn new(owner: Binding) -> Self {
        Self { local_intro: None, offer: None, control: None, owner, stage: Stage::Offer, channel: None, context: None, checking: None, checked: None }
    }

    pub(super) fn restore_local(self, seat: &mut Seat) {
        if let Some(intro) = self.local_intro {
            seat.intro = Some(intro);
            seat.begun = None;
        }
    }

    pub(super) fn what(&self, call: u64) -> What {
        What::Direct { call, stage: self.stage, window: self.stage == Stage::Offer && self.offer.is_some(), history: self.stage == Stage::Offer && self.context.is_some() }
    }

    pub(super) fn busy(&self) -> bool { matches!(self.stage, Stage::Connecting | Stage::Listening) }

    pub(super) fn controlling(&self) -> bool {
        self.stage == Stage::Listening || (self.busy() && self.control.is_some())
    }

    fn fail(&mut self) {
        self.control = None;
        self.channel = None;
        self.context = None;
        self.checking = None;
        self.checked = None;
        self.stage = Stage::Failed;
    }

    fn ask(&mut self, seat: &Seat, now: Instant, cx: &App) -> bool {
        let Some(request) = seat.workspace.read(cx).read_codex_thread(seat.pane, cx) else { return false };
        self.checking = Some((request, now + Duration::from_secs(2)));
        true
    }

    /// The offer is a local read only. A second read after the press must confirm
    /// both the same id and the same generation. Never fall back to another call.
    fn check(&mut self, seat: &Seat, now: Instant, cx: &App) {
        let Some((request, until)) = &self.checking else {
            if self.busy() && let Some(last) = self.checked && now.saturating_duration_since(last) >= Duration::from_secs(1)
                && (now.saturating_duration_since(last) > Duration::from_secs(3) || !self.ask(seat, now, cx))
            {
                self.fail();
            }
            return;
        };
        let found = match seat.workspace.read(cx).codex_thread_reply(seat.pane, request, cx) {
            Ok(None) if now < *until => return,
            Ok(found) if now < *until => found,
            _ => None,
        };
        self.checking = None;
        if self.stage == Stage::Offer {
            self.context = found;
            return;
        }
        let Some(owner) = found.filter(|owner| self.context.as_ref() == Some(owner)) else {
            self.fail();
            return;
        };
        self.checked = Some(now);
        if self.channel.is_none() {
            self.channel = Preview::begin_in_thread(owner);
            if self.channel.is_none() { self.fail() }
        }
    }
}

impl Shell {
    fn direct_here(&self, window: &Window, cx: &App) -> bool {
        let Some(direct) = self.talk.direct.as_ref() else { return false };
        self.config.voice.enabled && !self.voice.has_the_microphone()
            && self.call_in_front(window, cx)
            && self.talk.seat.as_ref().is_some_and(|s| {
                s.workspace.read(cx).voice_target(s.pane, cx).is_ok_and(|t| t.binding == direct.owner && t.facts.link_up)
            })
    }

    pub(super) fn direct_offer_context(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(thread) = self.call_thread_in_front(cx)
            && let Some(direct) = self.talk.direct.as_mut()
        {
            direct.offer = share::with(|ui| ui.work_and_front(&thread));
        }
        if let (Some(direct), Some(seat)) = (&mut self.talk.direct, &self.talk.seat)
            && direct.ask(seat, now, cx)
        {
            self.call_beat_on(window, cx);
        }
    }

    // Bind the visible offer to the original view-only grant. Never transfer
    // consent to a different share, even if its window title is identical.
    pub(super) fn direct_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.direct_here(window, cx) { return }
        let Some(thread) = self.call_thread_in_front(cx) else { return };
        let now = self.call_clock();
        let (Some(direct), Some(seat)) = (&mut self.talk.direct, &mut self.talk.seat) else { return };
        if direct.stage != Stage::Offer { return }
        let Some(command) = direct.offer.take() else { return };
        if !share::with(|ui| ui.bind_window_call(&thread, &command, seat.number)) { return }
        direct.checking = None;
        direct.context = None;
        direct.checked = None;
        direct.control = Some(WindowCall { thread: thread.clone(), call: seat.number, mark: None, until: now + Duration::from_secs(4) });
        direct.stage = Stage::Connecting;
        direct.local_intro = seat.intro.take();
        seat.focus = Some(true);
        if share::command(&thread, command).is_err() { direct.fail(); }
        self.call_refresh(now, cx);
        self.call_beat_on(window, cx);
    }

    pub(super) fn direct_begin(&mut self, history: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.direct_here(window, cx) {
            self.end_call(window, cx);
            return;
        }
        let now = self.call_clock();
        let (Some(direct), Some(seat)) = (&mut self.talk.direct, &mut self.talk.seat) else { return };
        if direct.stage != Stage::Offer { return }
        direct.stage = Stage::Connecting;
        direct.local_intro = seat.intro.take();
        seat.focus = Some(true);
        if history {
            if direct.context.is_none() || !direct.ask(seat, now, cx) { direct.fail() }
        } else {
            direct.context = None;
            direct.checking = None;
            direct.channel = Preview::begin();
            if direct.channel.is_none() { direct.fail() }
        }
        self.call_refresh(now, cx);
        self.call_beat_on(window, cx);
    }

    pub(super) fn direct_tick(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.call_carry_follows(window, cx);
        if !self.direct_here(window,cx) {
            self.end_call(window,cx);
            return false;
        }
        let owner = self.call_thread_in_front(cx);
        let (Some(direct), Some(seat)) = (&mut self.talk.direct, &self.talk.seat) else { return false };
        // A call may acquire a window after audio starts, but only through
        // the picker of this call and an explicit switch under its own grant.
        if direct.stage == Stage::Listening && direct.control.is_none()
            && let Some(thread) = owner
            && share::with(|ui| ui.call_of(&thread) == Some(seat.number) && ui.handed_to(&thread)
                && ui.live().is_some_and(|live| live.reach == share::Reach::Work && live.listening
                    && live.paused.is_none() && !live.scope.is_display()))
        {
            direct.control = Some(WindowCall { thread, call: seat.number, mark: None, until: now });
        }
        if let Some(control) = &mut direct.control {
            let handed = share::with(|ui| ui.handed_to(&control.thread) && ui.live().is_some_and(|live|
                live.reach == share::Reach::Work && live.listening && live.paused.is_none() && !live.scope.is_display()));
            if !control.current() || (!handed && (direct.channel.is_some() || now >= control.until)) {
                self.end_call(window, cx);
                return false;
            }
            if handed && control.mark.is_none() {
                let owner = control.thread.clone();
                let Some(mark) = station::tool_wait_of(Agent::Codex.key(), &owner).1 else {
                    self.end_call(window, cx);
                    return false;
                };
                control.mark = Some(mark.clone());
                let action = WindowPress {
                    used: Vec::new(),
                    parse: crate::voice::turns::exact_order,
                    apply: Box::new(move |title, stop| station::voice_press(&owner, &mark, title, stop)),
                };
                if let Some(channel) = direct.channel.as_ref() {
                    if !channel.attach(action) { direct.fail(); }
                } else {
                    direct.channel = Preview::for_window(action);
                    if direct.channel.is_none() { direct.fail(); }
                }
            }
        }
        direct.check(seat, now, cx);
        if let Some(stage) = direct.channel.as_ref().and_then(Preview::next) {
            direct.stage = stage;
            if stage == Stage::Listening {
                if let Some(seat) = self.talk.seat.as_mut() { seat.begun = Some(now); }
            } else {
                direct.channel = None;
                direct.control = None;
                direct.checking = None;
                direct.context = None;
                direct.checked = None;
            }
        }
        let more = direct.busy() || direct.checking.is_some();
        if !more { self.call_carry_ends(); }
        self.call_refresh(now, cx);
        more
    }
}
