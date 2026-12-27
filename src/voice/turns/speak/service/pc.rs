//! Keep the call's opt-in on its own speaker. Reader and sample speakers
//! start unconfigured, even while another window has a local call.
use super::{NoVoice, Reply, Source, SpeechId, Spoke};
use crate::voice::turns::Speaker;
use std::time::Instant;

pub(in crate::voice::turns::speak) struct Pc {
    system: Box<dyn Speaker>,
    source: Option<Source>,
    reply: Option<Reply>,
    installed: Option<SpeechId>,
}

impl Pc {
    pub(in crate::voice::turns::speak) fn new(system: Box<dyn Speaker>) -> Self {
        Self { system, source: None, reply: None, installed: None }
    }

    fn interrupt(&mut self) {
        self.reply = None;
        if let Some(id) = self.installed.take() {
            self.system.stop(id);
        }
    }
}

impl Speaker for Pc {
    fn local_service(&self) -> bool {
        self.source.is_some()
    }

    fn call_voice(&mut self, config: &crate::config::VoiceConfig) {
        let next = Source::selected(config);
        if self.source != next {
            self.interrupt();
            self.source = next;
        }
    }

    fn prepare(&mut self) {
        // Calls can reuse the same route. Stop even a queued request, then
        // discard any completion that won the race with stop.
        self.interrupt();
        let _ = self.system.poll();
        if self.source.is_none() {
            self.system.prepare();
        }
    }

    fn speak(&mut self, id: SpeechId, text: &str, language: &str) -> Result<(), NoVoice> {
        self.interrupt();
        if let Some(source) = self.source.clone() {
            let prefs = super::super::preferences();
            if prefs.anywhere { return Err(NoVoice::Unavailable); }
            self.reply = Some(source.start(id, text, prefs.pace)?);
        } else {
            self.system.speak(id, text, language)?;
            self.installed = Some(id);
        }
        Ok(())
    }

    fn stop(&mut self, id: SpeechId) {
        if self.installed == Some(id) || self.reply.as_ref().is_some_and(|reply| reply.id == id) {
            self.interrupt();
        }
    }

    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
        if let Some(reply) = &mut self.reply {
            let Some(result) = reply.poll() else { return Vec::new() };
            let id = reply.id;
            self.reply = None;
            return vec![(id, result)];
        }
        let ended = self.system.poll();
        if ended.iter().any(|(id, _)| Some(*id) == self.installed) {
            self.installed = None;
        }
        ended
    }

    fn began(&mut self) -> Vec<(SpeechId, Instant)> {
        if let Some(reply) = &mut self.reply {
            return reply.began.take().map(|at| vec![(reply.id, at)]).unwrap_or_default();
        }
        self.system.began()
    }

    fn busy(&self) -> bool {
        self.reply.is_some() || self.system.busy()
    }

    fn audible(&self) -> bool {
        self.reply.is_some() || self.system.audible()
    }
}
