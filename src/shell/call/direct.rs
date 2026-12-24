//! A short Codex call. The separate preview never reads a Thread. Sharing recent
//! messages takes its own press and a fresh check of the same relay on this pane.
use super::*;
use crate::codex_bridge::ConfirmedThread;
use crate::codex_bridge::subscription::{Preview, Stage};
use crate::voice::turns::{Agent, Binding};

pub(super) struct Direct {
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
        Self { owner, stage: Stage::Offer, channel: None, context: None, checking: None, checked: None }
    }

    pub(super) fn what(&self) -> What {
        What::Direct { stage: self.stage, history: self.stage == Stage::Offer && self.context.is_some() }
    }

    pub(super) fn busy(&self) -> bool { matches!(self.stage, Stage::Connecting | Stage::Listening) }

    fn fail(&mut self) {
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
        self.config.voice.enabled && !self.voice.has_the_microphone() && self.visible
            && crate::notify::window_active(window) && self.call_seat_in_front(cx)
            && self.talk.seat.as_ref().is_some_and(|s| {
                s.workspace.read(cx).voice_target(s.pane, cx).is_ok_and(|t| t.binding == direct.owner && t.facts.link_up)
            })
    }

    pub(super) fn direct_offer_context(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) {
        if let (Some(direct), Some(seat)) = (&mut self.talk.direct, &self.talk.seat)
            && direct.ask(seat, now, cx)
        {
            self.call_beat_on(window, cx);
        }
    }

    pub(super) fn direct_begin(&mut self, history: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.direct_here(window, cx) {
            self.end_call(window, cx);
            return;
        }
        let now = self.call_clock();
        let (Some(direct), Some(seat)) = (&mut self.talk.direct, &self.talk.seat) else { return };
        if direct.stage != Stage::Offer { return }
        direct.stage = Stage::Connecting;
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
        if !self.direct_here(window,cx) {
            self.end_call(window,cx);
            return false;
        }
        let (Some(direct), Some(seat)) = (&mut self.talk.direct, &self.talk.seat) else { return false };
        direct.check(seat, now, cx);
        if let Some(stage) = direct.channel.as_ref().and_then(Preview::next) {
            direct.stage = stage;
            if stage == Stage::Listening {
                if let Some(seat) = self.talk.seat.as_mut() { seat.begun = Some(now); }
            } else {
                direct.channel = None;
                direct.checking = None;
                direct.context = None;
                direct.checked = None;
            }
        }
        let more = direct.busy() || direct.checking.is_some();
        self.call_refresh(now, cx);
        more
    }
}
