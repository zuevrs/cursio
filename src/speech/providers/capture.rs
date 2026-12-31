//! A bounded microphone stream for explicit recording, dictation and cloud calls.
use super::*;
use crate::speech::local::{ear::{Pcm, Flow}, live::Mic, stream::{Reader, Stream}};
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, time::Duration};

// Inspect complete 20 ms RMS frames on the sample clock, independent of
// callback size. Leading silence and isolated clicks cannot arm the endpoint.
#[derive(Default)]
struct Endpoint {
    cursor: usize,
    voiced: usize,
    quiet: usize,
}

impl Endpoint {
    fn finished(&mut self, samples: &[i16]) -> bool {
        const FRAME: usize = audio::RATE as usize / 50;
        for frame in samples[self.cursor..].chunks_exact(FRAME) {
            self.cursor += FRAME;
            if audio::level(frame) >= audio::Cut::default().speech_from as f32 / 8000.0 {
                self.voiced += 1;
                self.quiet = 0;
            } else {
                self.quiet += 1;
                if self.voiced < 5 && self.quiet >= 5 { self.voiced = 0; }
            }
        }
        self.voiced >= 5 && self.quiet >= 35
    }
}

pub(super) struct Capture {
    mic: Box<dyn Mic>,
    stream: Stream,
    cancelled: Arc<AtomicBool>,
}

impl Capture {
    pub(super) fn start(stream: Stream, mut reader: Reader, mic: Box<dyn Mic>, sink: Sink, continuous: bool,
        finish: impl FnOnce(Vec<i16>, &AtomicBool) -> Option<Heard> + Send + 'static) -> Result<Self, String> {
        let capture = Self { mic, stream, cancelled: Arc::default() };
        let stop = capture.cancelled.clone();
        let stream = capture.stream.clone();
        std::thread::Builder::new().name("voice-input".into()).spawn(move || {
            let mut samples = Vec::new();
            let mut endpoint = Endpoint::default();
            let result = loop {
                if stop.load(Ordering::Acquire) || sink.is_closed() { return }
                let before = samples.len();
                match reader.read(&mut samples, Duration::from_millis(50)) {
                    Err(_) => break Heard::Failed(crate::speech::MIC_GONE.into()),
                    _ if samples.len() > MAX_SAMPLES => break Heard::Failed(crate::speech::INTERRUPTED.into()),
                    Ok(Flow::More) => if samples.len() > before {
                        if sink.unbounded_send(Heard::Level(audio::level(&samples[before..]))).is_err() { return }
                        // Close only this capture's PCM source. Reader drains any
                        // last callback and reports loss before a single final.
                        if continuous && endpoint.finished(&samples) { stream.close(); }
                    },
                    Ok(Flow::End) => {
                        if stop.load(Ordering::Acquire) || sink.is_closed() { return }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::local::stream::stream;
    use futures::channel::mpsc::unbounded;
    use std::sync::mpsc;

    struct FakeMic;
    impl Mic for FakeMic { fn close(&self) {} }

    #[test]
    fn short_pauses_and_split_frames_do_not_cut_off_resumed_speech() {
        let mut endpoint = Endpoint::default();
        let mut pcm = vec![0; 32000];
        assert!(!endpoint.finished(&pcm));
        pcm.extend([900; 16000]);
        pcm.extend([0; 11199]);
        assert!(!endpoint.finished(&pcm));
        pcm.extend([900; 3201]);
        assert!(!endpoint.finished(&pcm));
        pcm.extend([0; 11200]);
        assert!(endpoint.finished(&pcm));
    }

    #[test]
    fn explicit_recording_waits_for_release_after_a_long_pause() {
        let (source, reader) = stream();
        let (sink, mut heard) = unbounded();
        let capture = Capture::start(source.clone(), reader, Box::new(FakeMic), sink, false, |pcm, _| {
            Some(Heard::Said(pcm.len().to_string()))
        }).unwrap();
        let mut pcm = vec![0.1; 16000];
        pcm.extend([0.0; 32000]);
        assert!(source.push(16000.0, &pcm));
        fn next(heard: &mut futures::channel::mpsc::UnboundedReceiver<Heard>) -> Option<Heard> {
            futures::executor::block_on(futures::StreamExt::next(heard))
        }
        assert!(matches!(next(&mut heard), Some(Heard::Level(_))));
        assert!(source.push(16000.0, &[0.1; 320]));
        capture.stop();
        assert!(matches!(next(&mut heard), Some(Heard::Level(_))));
        assert_eq!(next(&mut heard), Some(Heard::Said("48320".into())));
    }

    #[test]
    fn hands_free_finishes_once_without_stop_and_a_cancelled_reply_cannot_escape() {
        for cancel in [false, true] {
            let (source, reader) = stream();
            let (sink, mut heard) = unbounded();
            let (started, request) = mpsc::channel();
            let (release, wait) = mpsc::channel();
            let capture = Capture::start(source.clone(), reader, Box::new(FakeMic), sink, true, move |pcm, stop| {
                started.send(pcm.len()).unwrap();
                wait.recv().unwrap();
                assert_eq!(stop.load(Ordering::Acquire), cancel);
                Some(Heard::Said("answer".into()))
            }).unwrap();
            assert!(source.push(16000.0, &vec![0.1; 16000]));
            assert!(source.push(16000.0, &vec![0.0; 11200]));
            assert_eq!(request.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).unwrap(), 27200);
            if cancel { capture.cancel(); } else { capture.stop(); }
            assert!(!source.push(16000.0, &[0.1]));
            release.send(()).unwrap();
            let mut finals = vec![];
            while let Some(event) = futures::executor::block_on(futures::StreamExt::next(&mut heard)) {
                if !matches!(event, Heard::Level(_)) { finals.push(event); }
            }
            assert_eq!(finals, if cancel { vec![] } else { vec![Heard::Said("answer".into())] });
        }
    }
}
