//! An explicitly selected call voice. Only this utterance crosses the socket.
//! Network and device queues are bounded separately. Only a framed end and a drained device confirm playback.
use super::{NoVoice, Pace, SpeechId, Spoke};
#[cfg(not(test))]
use super::super::pcm_out::Output;
#[cfg(test)]
use tests::Output;
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

mod http;
mod identifier;
#[cfg(target_os = "macos")]
pub(super) use http::container;
#[cfg(any(windows, test))]
pub(super) mod pc;
#[cfg(test)]
mod tests;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Source {
    port: u16,
    model: String,
    voice: String,
}

fn failed() -> NoVoice {
    NoVoice::Failed(tr!("Check the local speech service and audio output, then try again").to_string())
}

impl Source {
    pub(super) fn selected(config: &crate::config::VoiceConfig) -> Option<Self> {
        config.speech_service_enabled.then(|| Self {
            port: config.speech_service_port,
            model: config.speech_service_model.clone(),
            voice: config.speech_service_voice.clone(),
        })
    }

    pub(super) fn start(self, id: SpeechId, text: &str, pace: Pace) -> Result<Reply, NoVoice> {
        let body = self.request(text, pace).ok_or_else(|| NoVoice::Failed(
            tr!("Check the local speech port, model and voice, then retry with a shorter reply").to_string()
        ))?;
        Reply::launch(id, super::destination::Destination::capture(), move |until, socket, send| {
            http::post(self.port, body, until, socket, send)
        })
    }

    fn request(&self, text: &str, pace: Pace) -> Option<String> {
        if self.port == 0 || !identifier::valid(&self.model) || !identifier::valid(&self.voice)
            || text.len() > 8192 || text.trim().is_empty() || text.contains('\0')
        {
            return None;
        }
        let speed = match pace {
            Pace::Slow => 0.8,
            Pace::Normal => 1.0,
            Pace::Fast => 1.25,
        };
        Some(serde_json::json!({
            "model": self.model, "voice": self.voice, "input": text, "response_format": "pcm", "speed": speed
        }).to_string())
    }
}

// Stop can race with connect. Publish the socket before writing any text.
#[derive(Default)]
struct Connection {
    stopped: bool,
    stream: Option<TcpStream>,
}

const PLAYBACK: Duration = Duration::from_secs(60);
const QUEUE: usize = 8;

#[derive(Debug)]
enum Packet {
    Pcm(Vec<u8>),
    End,
    Error(http::ResponseError),
}

pub(super) struct Reply {
    destination: super::destination::Destination,
    pub(super) id: SpeechId,
    pub(super) began: Option<Instant>,
    receive: mpsc::Receiver<Packet>,
    socket: Arc<Mutex<Connection>>,
    until: Instant,
    output: Option<Output>,
    done: bool,
}

impl Reply {
    pub(super) fn stop_with_progress(&mut self) -> Option<(u64, u32)> {
        self.output.take().and_then(Output::stop_with_progress)
    }

    fn launch(
        id: SpeechId,
        destination: super::destination::Destination,
        fetch: impl FnOnce(Instant, &Mutex<Connection>, &mpsc::SyncSender<Packet>) -> Option<Result<(), http::ResponseError>> + Send + 'static,
    ) -> Result<Self, NoVoice> {
        let socket = Arc::new(Mutex::new(Connection::default()));
        let worker = socket.clone();
        let (send, receive) = mpsc::sync_channel(QUEUE);
        let until = Instant::now() + Duration::from_secs(25);
        std::thread::Builder::new().name("local-speech".into()).spawn(move || {
            if let Some(result) = fetch(until, &worker, &send) {
                let _ = send.send(result.map_or_else(Packet::Error, |()| Packet::End));
            }
        }).map_err(|_| failed())?;
        Ok(Reply { id, destination, began: None, receive, socket, until, output: None, done: false })
    }

    pub(super) fn poll(&mut self) -> Option<Spoke> {
        self.poll_when_quiet(true)
    }

    fn poll_when_quiet(&mut self, quiet: bool) -> Option<Spoke> {
        let failure = || Some(Spoke::Failed(failed()));
        if self.destination.changed() { return Some(Spoke::Cut); }
        if let Some(output) = &self.output {
            output.busy();
            if output.failed() { return failure(); }
        }
        // Never block the window or keep draining a producer faster than the device.
        for _ in 0..QUEUE {
            if self.done { break }
            if Instant::now() >= self.until { return failure(); }
            if !quiet || self.output.as_ref().is_some_and(|out| !out.has_room()) { return None }
            let pcm = match self.receive.try_recv() {
                Ok(Packet::Pcm(bytes)) => bytes,
                Ok(Packet::End) => { self.done = true; break }
                Ok(Packet::Error(http::ResponseError::Rejected)) => return Some(Spoke::Failed(NoVoice::Failed(
                    tr!("The local service rejected speech. Check the model and voice, retry or turn off Local speech service").to_string()
                ))),
                Ok(Packet::Error(http::ResponseError::InvalidAudio)) => return Some(Spoke::Failed(NoVoice::Failed(
                    tr!("Check the local model and voice. The service must return 24 kHz mono PCM16. Retry or turn off Local speech service").to_string()
                ))),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => return Some(Spoke::Failed(NoVoice::Failed(
                    tr!("Start the local speech service and check its port. Retry or turn off Local speech service").to_string()
                ))),
            };
            let first = self.output.is_none();
            if first {
                self.output = Output::at_rate(24_000);
                if self.destination.changed() { return Some(Spoke::Cut); }
            }
            let Some(output) = &mut self.output else { return failure() };
            if !output.push(&pcm) { return failure(); }
            if first {
                self.began = Some(Instant::now());
                self.until += PLAYBACK;
            }
        }
        if !self.done { return None }
        let Some(output) = &self.output else { return failure() };
        if output.busy() { None } else if output.failed() { failure() } else { Some(Spoke::Finished) }
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        let mut connection = self.socket.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        connection.stopped = true;
        if let Some(stream) = connection.stream.take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}
