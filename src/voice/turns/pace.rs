//! How long a spoken turn takes, in numbers and nothing else.
//!
//! A conversation that feels slow can only be mended by what was measured of it. A turn is counted from the person's last words (`Machine::spoke_until`) to four moments: the message handed to
//! the Thread, the reply ready to be read, the voice asked for it, and the first sound of that voice. The last two are kept apart on purpose. What is asked of the voice is the conversation's own,
//! and the time that the system then takes to choose a voice and make a sound is the system's (`Speaker::began`): a number that joined them would blame one for the other. The reply is ready when its
//! first whole phrase is told ahead of the end of the turn (`Seen::Early`), and else when the turn is over (`reply`), so how long after the agent's last words that was is counted too. Only moments
//! are held here and only numbers are logged, so no word that a person said or an agent answered goes into a log through it.

use super::ids::SpeechId;
use log::info;
use std::time::{Duration, Instant};

/// The moments of one turn, each as the time since the person's last words. A moment that did not come (a turn that has no reply, a voice that cannot tell when it began) is none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Gaps {
    pub sent: Option<Duration>,
    pub ready: Option<Duration>,
    /// How long after the agent's last words the reply was ready: what the end of the turn was waited for.
    pub after_told: Option<Duration>,
    pub queued: Option<Duration>,
    pub began: Option<Duration>,
}

#[derive(Default)]
pub(super) struct Pace {
    /// The person's last words of the message that went, where they are known: nothing is counted without them.
    spoke: Option<Instant>,
    /// When the agent last said something in the turn that is waited for.
    told: Option<Instant>,
    gaps: Gaps,
    /// The voice that was asked to say the reply: only its first sound is counted.
    voice: Option<SpeechId>,
}

impl Pace {
    /// A message went to the Thread: a turn is counted from here, and what was counted of the one before it is let go of.
    pub(super) fn sent(&mut self, spoke: Option<Instant>, now: Instant) {
        *self = Pace { spoke, ..Pace::default() };
        self.gaps.sent = self.since(now);
        if let Some(sent) = self.gaps.sent {
            info!("voice pace: message handed over {} ms after the last words", sent.as_millis());
        }
    }

    /// The agent said something in the turn that is waited for.
    pub(super) fn told(&mut self, now: Instant) {
        if self.gaps.sent.is_some() && self.gaps.ready.is_none() {
            self.told = Some(now);
        }
    }

    /// The reply of the turn is ready to be read.
    pub(super) fn ready(&mut self, now: Instant) {
        if self.gaps.sent.is_none() || self.gaps.ready.is_some() {
            return;
        }
        self.gaps.ready = self.since(now);
        self.gaps.after_told = self.told.map(|told| now.saturating_duration_since(told));
        if let (Some(ready), Some(sent)) = (self.gaps.ready, self.gaps.sent) {
            info!(
                "voice pace: reply ready {} ms after the last words, {} ms after the message was handed over, {} ms after the agent's last words",
                ready.as_millis(),
                ready.saturating_sub(sent).as_millis(),
                self.gaps.after_told.map_or(0, |after| after.as_millis())
            );
        }
    }

    /// The voice was asked to say the reply. This is the conversation's end of the wait: the sound comes later, by the system.
    pub(super) fn queued(&mut self, voice: SpeechId, now: Instant) {
        if self.gaps.ready.is_none() || self.gaps.queued.is_some() {
            return;
        }
        self.voice = Some(voice);
        self.gaps.queued = self.since(now);
        if let (Some(queued), Some(ready)) = (self.gaps.queued, self.gaps.ready) {
            info!("voice pace: voice asked for {} ms after the last words, {} ms after the reply was ready", queued.as_millis(), queued.saturating_sub(ready).as_millis());
        }
    }

    /// The system says that `voice` began to sound, at `at`. A voice that is not the one that was asked for the reply is no part of the turn.
    pub(super) fn began(&mut self, voice: SpeechId, at: Instant) {
        if self.voice != Some(voice) || self.gaps.began.is_some() {
            return;
        }
        self.gaps.began = self.since(at);
        if let (Some(began), Some(queued)) = (self.gaps.began, self.gaps.queued) {
            info!("voice pace: first sound {} ms after the last words, {} ms after the voice was asked for", began.as_millis(), began.saturating_sub(queued).as_millis());
        }
    }

    fn since(&self, at: Instant) -> Option<Duration> {
        self.spoke.map(|spoke| at.saturating_duration_since(spoke))
    }

    /// What was counted of the turn that is, or was last, measured.
    #[cfg(test)]
    pub(super) fn gaps(&self) -> Gaps {
        self.gaps
    }
}

#[cfg(test)]
mod tests {
    use super::super::ids::Call;
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn speech(n: u32) -> SpeechId {
        SpeechId::new(Call(1), n)
    }

    #[test]
    fn a_turn_is_counted_from_the_last_words_and_the_ask_for_the_voice_is_told_from_its_first_sound() {
        let base = Instant::now();
        let at = |n: u64| base + ms(n);
        let mut pace = Pace::default();
        pace.sent(Some(at(500)), at(3800));
        pace.told(at(8700));
        pace.told(at(8800));
        pace.ready(at(9000));
        pace.queued(speech(2), at(9010));
        // Another voice that begins is not this turn's.
        pace.began(speech(3), at(9100));
        assert_eq!(pace.gaps().began, None);
        pace.began(speech(2), at(9400));
        assert_eq!(pace.gaps(), Gaps { sent: Some(ms(3300)), ready: Some(ms(8500)), after_told: Some(ms(200)), queued: Some(ms(8510)), began: Some(ms(8900)) });
        // What is told twice counts once.
        pace.began(speech(2), at(9900));
        pace.ready(at(9950));
        assert_eq!(pace.gaps().began, Some(ms(8900)));
        assert_eq!(pace.gaps().ready, Some(ms(8500)));
    }

    #[test]
    fn nothing_is_counted_without_the_last_words_or_out_of_order_and_a_new_turn_begins_afresh() {
        let base = Instant::now();
        let at = |n: u64| base + ms(n);
        let mut pace = Pace::default();
        // A voice that is asked for before any reply of a turn was ready is nobody's.
        pace.queued(speech(1), at(100));
        pace.began(speech(1), at(200));
        assert_eq!(pace.gaps(), Gaps::default());
        pace.sent(None, at(300));
        pace.ready(at(400));
        assert_eq!(pace.gaps(), Gaps::default(), "the last words are not known, so nothing is counted");
        pace.sent(Some(at(0)), at(1000));
        pace.ready(at(2000));
        pace.sent(Some(at(5000)), at(6000));
        assert_eq!(pace.gaps(), Gaps { sent: Some(ms(1000)), ..Gaps::default() }, "the turn before it is let go of");
        // A reply that is ready and a voice that never tells when it began: the ask is counted and the sound is not.
        pace.ready(at(7000));
        pace.queued(speech(4), at(7100));
        assert_eq!(pace.gaps(), Gaps { sent: Some(ms(1000)), ready: Some(ms(2000)), after_told: None, queued: Some(ms(2100)), began: None });
    }
}
