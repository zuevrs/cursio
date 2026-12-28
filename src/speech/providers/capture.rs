//! A bounded microphone stream for explicit recording or cloud dictation.
use super::*;
use crate::speech::local::{ear::{Pcm, Flow}, live::Mic, stream::{Reader, Stream}};
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, time::Duration};

pub(super) struct Capture {
    mic: Box<dyn Mic>,
    stream: Stream,
    cancelled: Arc<AtomicBool>,
}

impl Capture {
    pub(super) fn start(stream: Stream, mut reader: Reader, mic: Box<dyn Mic>, sink: Sink,
        finish: impl FnOnce(Vec<i16>, &AtomicBool) -> Option<Heard> + Send + 'static) -> Result<Self, String> {
        let capture = Self { mic, stream, cancelled: Arc::default() };
        let stop = capture.cancelled.clone();
        std::thread::Builder::new().name("voice-input".into()).spawn(move || {
            let mut samples = Vec::new();
            let result = loop {
                if stop.load(Ordering::Acquire) { return }
                let before = samples.len();
                match reader.read(&mut samples, Duration::from_millis(50)) {
                    Err(_) => break Heard::Failed(crate::speech::MIC_GONE.into()),
                    _ if samples.len() > MAX_SAMPLES => break Heard::Failed(crate::speech::INTERRUPTED.into()),
                    Ok(Flow::More) => if samples.len() > before {
                        if sink.unbounded_send(Heard::Level(audio::level(&samples[before..]))).is_err() { return }
                    },
                    Ok(Flow::End) => {
                        if stop.load(Ordering::Acquire) { return }
                        let Some(event) = finish(samples, &stop) else { return };
                        break event
                    }
                }
            };
            if !stop.load(Ordering::Acquire) { let _ = sink.unbounded_send(result); }
        }).map_err(|error| crate::io_words::why(&error))?;
        Ok(capture)
    }
}

impl Ear for Capture {
    fn lost(&self) -> Option<String> { self.mic.lost() }
    fn stop(&self) { self.mic.close(); self.stream.close(); }
    fn cancel(&self) { self.cancelled.store(true, Ordering::Release); self.stop(); }
}

impl Drop for Capture {
    fn drop(&mut self) { self.cancel(); }
}
