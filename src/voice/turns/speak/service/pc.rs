//! Keep the call's opt-in on its own speaker. Reader and sample speakers
//! start unconfigured, even while another window has a local call.
#[cfg(windows)]
use super::super::piper;
use super::{NoVoice, Reply, Source, SpeechId, Spoke};
use crate::voice::turns::Speaker;
use std::time::Instant;

pub(in crate::voice::turns::speak) struct Pc {
    #[cfg(windows)]
    local: Option<piper::Source>,
    #[cfg(windows)]
    reading: Option<piper::Reply>,
    system: Box<dyn Speaker>,
    refusal: Option<NoVoice>,
    source: Option<Source>,
    reply: Option<Reply>,
    installed: Option<SpeechId>,
}

impl Pc {
    pub(in crate::voice::turns::speak) fn new(system: Box<dyn Speaker>) -> Self {
        Self { #[cfg(windows)] local: None, #[cfg(windows)] reading: None, system, refusal: None, source: None, reply: None, installed: None }
    }

    fn interrupt(&mut self) {
        self.reply = None;
        #[cfg(windows)]
        { self.reading = None; }
        if let Some(id) = self.installed.take() {
            self.system.stop(id);
            // The worker may have finished between the last poll and stop.
            // That completion belongs to the retired provider, even on ID reuse.
            let _ = self.system.poll();
        }
    }
}

impl Speaker for Pc {
    fn local_service(&self) -> bool {
        self.source.is_some()
    }

    fn call_voice(&mut self, config: &crate::config::VoiceConfig) {
        let next = Source::selected(config);
        let refusal = if next.is_none() {
            crate::voice::sample::selection_for(config, false).validate().err()
        } else {
            None
        };
        #[cfg(windows)]
        {
            let local = if next.is_some() || config.piper_disabled || refusal.is_some() { None } else {
                piper::Source::from_paths(&config.piper_binary, &crate::speech::providers::packs::selected(&config.piper_model))
            };
            if self.local != local {
                self.interrupt();
                self.local = local;
            }
        }
        if self.source != next || self.refusal != refusal {
            self.refusal = refusal;
            self.interrupt();
            self.source = next;
        }
    }

    fn prepare(&mut self) {
        // Calls can reuse the same route. Stop even a queued request, then
        // discard any completion that won the race with stop.
        self.interrupt();
        #[cfg(windows)]
        if self.local.is_some() { return }
        if self.source.is_none() && self.refusal.is_none() {
            self.system.prepare();
        }
    }

    fn speak(&mut self, id: SpeechId, text: &str, language: &str) -> Result<(), NoVoice> {
        self.interrupt();
        if let Some(why) = &self.refusal {
            return Err(why.clone());
        }
        #[cfg(windows)]
        if let Some(local) = self.local.clone() {
            self.reading = Some(local.start_for(id, text, super::super::preferences().pace, language)?);
            return Ok(());
        }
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

    fn stop_with_progress(&mut self, id: SpeechId) -> Option<(u64, u32)> {
        #[cfg(windows)]
        if self.reading.as_ref().is_some_and(|r| r.id == id) {
            return self.reading.take()?.stop_with_progress();
        }
        let progress = self.reply.as_mut().filter(|r| r.id == id).and_then(Reply::stop_with_progress);
        self.stop(id);
        progress
    }

    fn stop(&mut self, id: SpeechId) {
        #[cfg(windows)]
        if self.reading.as_ref().is_some_and(|r| r.id == id) { self.reading = None; }
        if self.installed == Some(id) || self.reply.as_ref().is_some_and(|reply| reply.id == id) {
            self.interrupt();
        }
    }

    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
        #[cfg(windows)]
        if let Some(reply) = &mut self.reading {
            if self.system.audible() { return Vec::new() }
            let Some(result) = reply.poll() else { return Vec::new() };
            let id = reply.id;
            self.reading = None;
            return vec![(id, result)];
        }
        if let Some(reply) = &mut self.reply {
            // SAPI purges asynchronously. Allow synthesis in parallel, but
            // never enqueue PCM over a previous turn still being silenced.
            let Some(result) = reply.poll_when_quiet(!self.system.audible()) else { return Vec::new() };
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
        #[cfg(windows)]
        if let Some(reply) = &mut self.reading {
            return reply.began.take().map(|at| vec![(reply.id, at)]).unwrap_or_default();
        }
        if let Some(reply) = &mut self.reply {
            return reply.began.take().map(|at| vec![(reply.id, at)]).unwrap_or_default();
        }
        self.system.began()
    }

    fn busy(&self) -> bool {
        #[cfg(windows)]
        if self.reading.is_some() { return true }
        self.reply.is_some() || self.system.busy()
    }

    fn audible(&self) -> bool {
        #[cfg(windows)]
        if self.reading.is_some() { return true }
        self.reply.is_some() || self.system.audible()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Connection, Packet};
    use super::super::super::destination::Destination;
    use crate::voice::turns::{Call, ports::Quiet};
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Duration;

    fn pending(id: SpeechId, destination: Destination) -> (Pc, mpsc::Sender<Packet>, Arc<Mutex<Connection>>) {
        let (send, receive) = mpsc::channel();
        let socket = Arc::new(Mutex::new(Connection::default()));
        let mut speaker = Pc::new(Box::new(Quiet::new(Duration::ZERO)));
        speaker.reply = Some(Reply {
            id, destination, began: None, receive, socket: socket.clone(),
            until: Instant::now() + crate::testkit::slack_for(Duration::from_secs(3)), output: None, done: false,
        });
        (speaker, send, socket)
    }

    #[test]
    fn switch_and_stop_discard_only_the_matching_recording_before_opening_output() {
        let first = SpeechId::new(Call::next(), 1);
        let next = SpeechId::new(Call::next(), 1);
        let (mut call, old, socket) = pending(first, Destination::switched());
        let (mut peer, other, independent) = pending(next, Destination::stable());
        old.send(Packet::Pcm(vec![2, 17, 3, 5])).unwrap();
        assert_eq!(call.poll(), [(first, Spoke::Cut)]);
        assert!(call.began().is_empty() && !call.busy() && !call.audible());
        assert!(socket.lock().unwrap().stopped);
        assert!(old.send(Packet::Pcm(vec![1, 2])).is_err());
        assert!(call.poll().is_empty());

        peer.stop(first);
        assert!(peer.busy() && !independent.lock().unwrap().stopped);
        other.send(Packet::Pcm(vec![9, 8])).unwrap();
        peer.stop(next);
        peer.stop(next);
        assert!(independent.lock().unwrap().stopped);
        assert!(!peer.busy() && peer.poll().is_empty());
        assert!(other.send(Packet::Pcm(vec![3, 4])).is_err());

        call.speak(next, "Updated calculation", "en").unwrap();
        call.stop(first);
        assert_eq!(call.poll(), [(next, Spoke::Finished)]);
    }
}

#[cfg(test)]
mod replacement_tests;
