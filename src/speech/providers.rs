//! Selection is independent of window control. Installation, microphone
//! permission and subscription entitlement are separate checks.
use super::local::{audio, catalogue::Platform, pins};
use crate::config::{VoiceConfig, VoiceRecognizer, voice_provider::{Cloud, CloudInput}};
use super::{Access, Ear, Grant, Heard, Settings, Sink};

mod cloud;
mod capture;
pub(crate) mod packs;
#[cfg(test)]
mod piper_verify_tests;
#[cfg(test)]
mod tests;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Provider {
    System, Parakeet, Piper, Live(&'static str), External(Cloud),
}

pub(crate) struct Bridge {
    pub id: &'static str,
    pub installed: fn() -> bool,
}

pub(crate) const BRIDGES: &[Bridge] = &[
    Bridge { id: "codex-v3", installed: || {
        #[cfg(any(target_os = "macos", windows))]
        { crate::codex_bridge::subscription::installed() }
        #[cfg(not(any(target_os = "macos", windows)))]
        { false }
    }},
    Bridge { id: "claude", installed: || false },
];

pub(crate) fn registry(platform: Platform) -> impl Iterator<Item = Provider> {
    let desktop = matches!(platform, Platform::MacArm | Platform::WindowsX64);
    [Provider::System, Provider::Parakeet, Provider::Piper].into_iter().filter(move |_| desktop)
        .chain(BRIDGES.iter().map(|bridge| Provider::Live(bridge.id)))
        .chain([Cloud::OpenAI, Cloud::OpenRouter, Cloud::ElevenLabs, Cloud::Grok].map(Provider::External))
}

pub(crate) fn bridge_installed(id: &str) -> bool {
    BRIDGES.iter().any(|bridge| bridge.id == id && (bridge.installed)())
}

pub(crate) fn input(config: &VoiceConfig) -> Provider {
    if config.recognizer == VoiceRecognizer::Local { Provider::Parakeet }
    else if let Some(cloud) = &config.cloud_input { Provider::External(cloud.provider) }
    else { Provider::System }
}

pub(crate) fn pack_supported(platform: Platform, model: &pins::Model, language: &str) -> bool {
    registry(platform).any(|p| p == Provider::Parakeet) && model.takes(language)
}

pub(crate) fn cloud_access(config: &CloudInput) -> Access {
    if !cloud::configured(config) { return Access::Refused(super::INTERRUPTED.into()) }
    let here = super::standing();
    if !here.can_ask { return Access::Refused(super::system::not_bundled()) }
    match here.microphone {
        Grant::Given => Access::Ready,
        Grant::NotAsked => Access::Undecided,
        _ => Access::Refused(super::INTERRUPTED.into()),
    }
}

pub(crate) fn listen(config: &CloudInput, settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    listen_call(config, settings, sink, false)
}

pub(crate) fn listen_call(config: &CloudInput, settings: &Settings, sink: Sink, continuous: bool) -> Result<Box<dyn Ear>, String> {
    if cfg!(feature = "offscreen") || cloud_access(config) != Access::Ready { return Err(super::INTERRUPTED.into()) }
    let (stream, reader) = super::local::stream::stream();
    let mic = super::system::open_microphone(stream.clone(), settings.keep.clone())?;
    let config = config.clone();
    let capture = capture::Capture::start(stream, reader, mic, sink, continuous, move |samples, stop| {
        Some(cloud::transcribe(&config, &samples, stop).map(Heard::Said)
            .unwrap_or_else(|| Heard::Failed(super::INTERRUPTED.into())))
    })?;
    Ok(super::Counted::on(&super::OPEN, Box::new(capture)))
}

const LIMIT: usize = 10 * 1024 * 1024;
const MAX_SAMPLES: usize = 300 * audio::RATE as usize;

/// Called on explicit submission with the active ACP agent's prompt capabilities.
/// Limit the entire message. Canonical PCM excludes hidden metadata and trailers.
pub(crate) fn attachment(config: &VoiceConfig, audio_capable: bool, subscription: bool,
    existing_bytes: usize, wav: &[u8]) -> Option<serde_json::Value> {
    if !config.raw_audio || subscription || !audio_capable
        || existing_bytes.checked_add(wav.len())? > LIMIT { return None }
    let samples = audio::wav::decode(wav).ok()?;
    if samples.is_empty() || samples.len() > MAX_SAMPLES || audio::wav::encode(&samples) != wav { return None }
    Some(serde_json::json!({"type":"audio", "mimeType":"audio/wav", "data":crate::mcp::base64(wav)}))
}

/// The composer owns the recording until explicit submission. Recheck the
/// live Thread identity and capability, including after an agent switch.
pub(crate) struct Recording<A = crate::voice::turns::Agent> {
    target: crate::voice::turns::Binding<A>,
    wav: Vec<u8>,
}

impl<A: Eq> Recording<A> {
    pub(crate) fn seconds(&self) -> usize {
        self.wav.len().saturating_sub(44).div_ceil(2 * audio::RATE as usize)
    }

    #[cfg(test)]
    pub(crate) fn fixture(target: crate::voice::turns::Binding<A>, samples: &[i16]) -> Self {
        Self { target, wav: audio::wav::encode(samples) }
    }

    pub(crate) fn submit(&self, config: &VoiceConfig, target: &crate::voice::turns::Binding<A>,
        agent: &crate::vendors::session_actions::Said, subscription: bool, existing: usize) -> Option<serde_json::Value> {
        if self.target != *target { return None }
        attachment(config, agent.audio, subscription, existing, &self.wav)
    }
}

/// None leaves the caller on dictation. Once recording begins it can never
/// fall back to a transcriber, even if the destination disappears.
pub(crate) fn record<A: Clone + Send + 'static>(config: &VoiceConfig, target: &crate::voice::turns::Binding<A>,
    agent: &crate::vendors::session_actions::Said, subscription: bool, sink: Sink,
    draft: std::sync::mpsc::SyncSender<Recording<A>>) -> Result<Option<Box<dyn Ear>>, String> {
    if !config.raw_audio || !agent.audio || subscription { return Ok(None) }
    if cfg!(feature = "offscreen") || super::standing().microphone != Grant::Given {
        return Err(super::INTERRUPTED.into())
    }
    let (stream, reader) = super::local::stream::stream();
    let mic = super::system::open_microphone(stream.clone(), None)?;
    let target = target.clone();
    let capture = capture::Capture::start(stream, reader, mic, sink, false, move |samples, stop| {
        if samples.is_empty() { return Some(Heard::Failed(super::NO_SPEECH.into())) }
        let wav = audio::wav::encode(&samples);
        if !stop.load(std::sync::atomic::Ordering::Acquire) && draft.try_send(Recording { target, wav }).is_err() {
            return Some(Heard::Failed(super::INTERRUPTED.into()))
        }
        None
    })?;
    Ok(Some(super::Counted::on(&super::OPEN, Box::new(capture))))
}

impl Provider {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::System => tr!("System"),
            Self::Parakeet => tr!("Parakeet"),
            Self::Piper => tr!("Piper (local)"),
            Self::Live(id) => id,
            Self::External(Cloud::OpenAI) => tr!("OpenAI"),
            Self::External(Cloud::OpenRouter) => tr!("OpenRouter"),
            Self::External(Cloud::ElevenLabs) => tr!("ElevenLabs"),
            Self::External(Cloud::Grok) => tr!("Grok"),
        }
    }

    pub(crate) fn selectable_input(self, cloud: Option<&CloudInput>) -> bool {
        match self {
            Self::System | Self::Parakeet => true,
            Self::External(id) => cloud.is_some_and(|config| config.provider == id),
            Self::Live(_) | Self::Piper => false,
        }
    }
}
