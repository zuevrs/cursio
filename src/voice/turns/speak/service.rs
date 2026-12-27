//! An explicitly selected call voice. Only this utterance crosses the socket.
//! Validate the complete recording before handing any samples to the window.
use super::{NoVoice, Pace, SpeechId, Spoke};
#[cfg(not(test))]
use super::super::pcm_out::Output;
#[cfg(test)]
use tests::Output;
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

mod http;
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
        Reply::launch(id, super::destination::Destination::capture(), move |until, socket| {
            http::post(self.port, body, until, socket)
        })
    }

    fn request(&self, text: &str, pace: Pace) -> Option<String> {
        let valid = |s: &str| {
            !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
                && !s.contains("://") && !s.starts_with(['/', '\\']) && !s.contains("..")
        };
        if self.port == 0 || !valid(&self.model) || !valid(&self.voice)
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

pub(super) struct Reply {
    destination: super::destination::Destination,
    pub(super) id: SpeechId,
    pub(super) began: Option<Instant>,
    receive: mpsc::Receiver<Result<Vec<u8>, http::ResponseError>>,
    socket: Arc<Mutex<Connection>>,
    until: Instant,
    output: Option<Output>,
}

impl Reply {
    fn launch(
        id: SpeechId,
        destination: super::destination::Destination,
        fetch: impl FnOnce(Instant, &Mutex<Connection>) -> Option<Result<Vec<u8>, http::ResponseError>> + Send + 'static,
    ) -> Result<Self, NoVoice> {
        let socket = Arc::new(Mutex::new(Connection::default()));
        let worker = socket.clone();
        let (send, receive) = mpsc::channel();
        let until = Instant::now() + Duration::from_secs(25);
        std::thread::Builder::new().name("local-speech".into()).spawn(move || {
            if let Some(pcm) = fetch(until, &worker) {
                let _ = send.send(pcm);
            }
        }).map_err(|_| failed())?;
        Ok(Reply { id, destination, began: None, receive, socket, until, output: None })
    }

    pub(super) fn poll(&mut self) -> Option<Spoke> {
        self.poll_when_quiet(true)
    }

    fn poll_when_quiet(&mut self, quiet: bool) -> Option<Spoke> {
        let failure = || Some(Spoke::Failed(failed()));
        if self.destination.changed() { return Some(Spoke::Cut); }
        if self.output.is_none() {
            if Instant::now() >= self.until { return failure(); }
            if !quiet { return None; }
            let pcm = match self.receive.try_recv() {
                Ok(Ok(bytes)) => bytes,
                Ok(Err(http::ResponseError::Rejected)) => return Some(Spoke::Failed(NoVoice::Failed(
                    tr!("The local service rejected speech. Check the model and voice, retry or turn off Local speech service").to_string()
                ))),
                Ok(Err(http::ResponseError::InvalidAudio)) => return Some(Spoke::Failed(NoVoice::Failed(
                    tr!("Check the local model and voice. The service must return 24 kHz mono PCM16. Retry or turn off Local speech service").to_string()
                ))),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => return Some(Spoke::Failed(NoVoice::Failed(
                    tr!("Start the local speech service and check its port. Retry or turn off Local speech service").to_string()
                ))),
            };
            let Some(mut output) = Output::at_rate(24_000) else { return failure() };
            if self.destination.changed() { return Some(Spoke::Cut); }
            if !output.push(&pcm) { return failure(); }
            self.began = Some(Instant::now());
            self.output = Some(output);
        }
        let output = self.output.as_ref()?;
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
