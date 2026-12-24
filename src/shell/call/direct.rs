//! An explicit, separate Codex voice preview. The Thread owns the controls and
//! the lifetime, never the temporary conversation's transcript or credentials.
use super::*;
use crate::codex_bridge::subscription::{Preview, Stage};
use crate::voice::turns::{Agent, Binding};

pub(super) struct Direct {
    owner: Binding,
    stage: Stage,
    channel: Option<Preview>,
}

impl Direct {
    pub(super) fn offer(target: &call::Target) -> Option<Self> {
        let b = &target.binding;
        if b.agent != Agent::Codex || !b.host.is_empty() || !b.account.is_empty()
            || std::env::var_os("CODEX_HOME").is_some() || crate::flavour::scripted()
            || !crate::codex_bridge::subscription::installed() {
            return None;
        }
        Some(Self { owner: b.clone(), stage: Stage::Offer, channel: None })
    }

    #[cfg(test)]
    pub(super) fn fixture(owner: Binding) -> Self {
        Self { owner, stage: Stage::Offer, channel: None }
    }

    pub(super) fn what(&self) -> What { What::Direct(self.stage) }
    pub(super) fn busy(&self) -> bool { self.channel.is_some() }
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

    pub(super) fn direct_begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.direct_here(window, cx) {
            self.end_call(window, cx);
            return;
        }
        let Some(direct) = self.talk.direct.as_mut() else { return };
        if direct.stage != Stage::Offer { return }
        direct.channel = Preview::begin();
        direct.stage = if direct.busy() { Stage::Connecting } else { Stage::Failed };
        self.call_refresh(self.call_clock(), cx);
        self.call_beat_on(window, cx);
    }

    pub(super) fn direct_tick(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.direct_here(window,cx) {
            self.end_call(window,cx);
            return false;
        }
        let Some(direct) = self.talk.direct.as_mut() else { return false };
        if let Some(stage) = direct.channel.as_ref().and_then(Preview::next) {
            direct.stage = stage;
            if stage == Stage::Listening {
                if let Some(seat) = self.talk.seat.as_mut() { seat.begun = Some(now); }
            } else {
                direct.channel = None;
            }
        }
        let more = direct.busy();
        self.call_refresh(now, cx);
        more
    }
}
