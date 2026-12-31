//! One shared-mode microphone, owned and released on the same COM thread.
use super::super::{provider::pcm::{PACKET_TIMEOUT, Pcm}, trouble::Trouble};
use crate::speech::local::{audio::RATE, ear::Pcm as _, live::Mic, session::{PacketClock, Ring}};
use super::{Facts, Provider, Recognizer, System, Way};
use std::sync::{Arc, Mutex, Weak};
use std::cell::Cell;
use crate::speech::mic_priority::{AUDIO, AudioLease, LoopbackBuffer, WindowsEndpoint};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use crate::voice::turns::{Processing, Routes, SystemRoutes};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY, AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, IAudioClient2, AudioClientProperties,
    AudioCategory_Communications, IAudioEffectsManager, IAcousticEchoCancellationControl,
    AUDIO_EFFECT, AUDIO_EFFECT_STATE_ON, AUDIO_EFFECT_STATE_OFF, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::core::{GUID, IUnknown, Interface, PCWSTR};

const ROUTE_CHECK: Duration = Duration::from_millis(100);

pub(in crate::speech::windows) fn format() -> WAVEFORMATEX {
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    }
}

// ksmedia.h. The pinned bindings put this constant behind Win32_Media_KernelStreaming.
const AUDIO_EFFECT_TYPE_ACOUSTIC_ECHO_CANCELLATION: GUID = GUID::from_u128(0x6f64adbe_8211_11e2_8c70_2c27d7f001fa);

/// SAPI and PCM can follow different default roles. A single reference can
/// vouch for both only while they resolve to the same endpoint.
fn render_id(devices: &IMMDeviceEnumerator) -> Option<String> {
    let read = |role| {
        // SAFETY: the enumerator belongs to this apartment. GetId transfers a COM string.
        unsafe {
            let id = devices.GetDefaultAudioEndpoint(eRender, role).ok()?.GetId().ok()?;
            if id.is_null() { return None }
            let text = id.to_string().ok();
            CoTaskMemFree(Some(id.0.cast_const().cast()));
            text.filter(|id| !id.is_empty())
        }
    };
    let id = read(eConsole)?;
    (id == read(eMultimedia)?).then_some(id)
}

struct Echo {
    effects: IAudioEffectsManager,
    devices: IMMDeviceEnumerator,
    reference: Option<String>,
}

impl Echo {
    fn new(client: &IAudioClient, devices: IMMDeviceEnumerator) -> Option<Self> {
        // SAFETY: services are queried only after shared-mode Initialize. The
        // terminated render ID lives until SetEchoCancellationRenderEndpoint returns.
        unsafe {
            let effects = client.GetService::<IAudioEffectsManager>().ok()?;
            let reference = render_id(&devices).filter(|id| {
                let wide: Vec<_> = id.encode_utf16().chain([0]).collect();
                client.GetService::<IAcousticEchoCancellationControl>()
                    .and_then(|control| control.SetEchoCancellationRenderEndpoint(PCWSTR(wide.as_ptr()))).is_ok()
            });
            Some(Self { effects, devices, reference })
        }
    }

    fn effect(&self) -> Option<bool> {
        let mut list: *mut AUDIO_EFFECT = std::ptr::null_mut();
        let mut count = 0;
        // SAFETY: a successful call transfers count entries to the caller.
        // Copy the state before releasing the entire array on this COM thread.
        unsafe {
            self.effects.GetAudioEffects(&mut list, &mut count).ok()?;
            if list.is_null() { return None }
            let state = std::slice::from_raw_parts(list, count as usize).iter()
                .find(|effect| effect.id == AUDIO_EFFECT_TYPE_ACOUSTIC_ECHO_CANCELLATION)
                .map(|effect| effect.state);
            CoTaskMemFree(Some(list.cast_const().cast()));
            match state {
                Some(AUDIO_EFFECT_STATE_ON) => Some(true),
                Some(AUDIO_EFFECT_STATE_OFF) => Some(false),
                _ => None,
            }
        }
    }

    fn read(&self) -> Processing {
        let bound = self.reference.as_ref().is_some_and(|id| render_id(&self.devices).as_ref() == Some(id));
        Processing::windows_aec(self.effect(), bound)
    }
}

/// One publication per capture, shared by the continuous reader and its watch.
/// Zero means the audio thread has not opened the stream yet.
#[derive(Clone, Default)]
struct Readback(Arc<AtomicU8>);

impl Readback {
    fn publish(&self, value: Processing) {
        let state = match value { Processing::Unknown => 1, Processing::Off => 2, Processing::On => 3 };
        self.0.store(state, Ordering::Release);
    }

    fn get(&self) -> Processing {
        match self.0.load(Ordering::Acquire) {
            2 => Processing::Off,
            3 => Processing::On,
            _ => Processing::Unknown,
        }
    }
}

/// A port reads only its own live producer. A dropped or replaced PCM cannot
/// lend its processing result to the next watch, even on the same device.
#[derive(Default)]
struct Observed(Mutex<Option<(Weak<Pcm>, Readback)>>);

impl Observed {
    fn current(&self, watching: bool) -> Processing {
        let Ok(current) = self.0.lock() else { return Processing::Unknown };
        let Some((pcm, state)) = current.as_ref() else { return Processing::Unknown };
        if pcm.upgrade().is_some_and(|pcm| (!watching || pcm.watch) && !pcm.closed()) {
            state.get()
        } else {
            Processing::Unknown
        }
    }

    fn attach(&self, pcm: &Arc<Pcm>, state: &Readback) {
        if let Ok(mut current) = self.0.lock() && !pcm.closed() {
            *current = Some((Arc::downgrade(pcm), state.clone()));
        }
    }
}

impl Provider for Observed {
    fn native_input(&self) -> bool { true }
    fn refusal(&self) -> Option<Trouble> { System.refusal() }
    fn facts(&self) -> Facts { System.facts() }
    fn record(&self, pcm: Arc<Pcm>) -> Result<(), Trouble> {
        super::apartment();
        if let Some(why) = self.refusal() { return Err(why) }
        capture(&pcm, |state| self.attach(&pcm, state))
    }
    fn open_pcm(&self, capture: u64, way: &Way, pcm: Arc<Pcm>) -> Result<Box<dyn Recognizer>, Trouble> {
        System.open_pcm(capture, way, pcm)
    }
    fn open_online(&self, capture: u64, way: &Way, pcm: &Pcm) -> Result<Box<dyn Recognizer>, Trouble> {
        System.open_online(capture, way, pcm)
    }
    fn open(&self, capture: u64, way: &Way) -> Result<Box<dyn Recognizer>, Trouble> {
        System.open(capture, way)
    }
}

impl crate::speech::windows::WindowsMic {
    pub(crate) fn observed() -> (Self, impl Fn(bool) -> Processing + Send + Sync) {
        let provider = Arc::new(Observed::default());
        (Self::with(provider.clone()), move |watching| provider.current(watching))
    }
}

struct Stream {
    clock: Cell<PacketClock>,
    stamp: Cell<Option<u64>>,
    echo: Option<Echo>,
    packets: IAudioCaptureClient,
    client: IAudioClient,
    // Field order releases the service and client before another stream can start.
    _lease: AudioLease<'static>,
}

impl Stream {
    fn open(endpoint: &WindowsEndpoint, cancelled: impl Fn() -> bool) -> Result<Self, Trouble> {
        let lease = AUDIO.claim(Duration::from_secs(2)).ok_or(Trouble::Busy)?;
        if cancelled() { return Err(Trouble::Unavailable) }
        let fail = |error: windows::core::Error| Trouble::from_code(error.code().0, "");
        // SAFETY: this thread has entered COM. Shared conversion supplies the exact
        // mono PCM format consumed by SAPI, independent of the endpoint mix rate.
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None::<&IUnknown>, CLSCTX_ALL).map_err(fail)?;
            let device = endpoint.device(&devices).ok_or(Trouble::DeviceLost)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(fail)?;
            // Non-raw shared communications. A refused request still permits
            // ordinary dictation and isolated playback, with no AEC claim.
            let properties = AudioClientProperties {
                cbSize: size_of::<AudioClientProperties>() as u32,
                eCategory: AudioCategory_Communications,
                ..Default::default()
            };
            let communications = client.cast::<IAudioClient2>()
                .and_then(|client| client.SetClientProperties(&properties)).is_ok();
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, &format(), None).map_err(fail)?;
            let packets = client.GetService().map_err(fail)?;
            let echo = if communications { Echo::new(&client, devices) } else { None };
            if cancelled() { return Err(Trouble::Unavailable) }
            client.Start().map_err(fail)?;
            Ok(Self { clock: Cell::default(), stamp: Cell::new(None), echo, packets, client, _lease: lease })
        }
    }

    fn processing(&self) -> Processing {
        self.echo.as_ref().map_or(Processing::Unknown, Echo::read)
    }

    fn packet(&self, samples: &mut Vec<i16>) -> windows::core::Result<bool> {
        // SAFETY: a successful nonempty GetBuffer owns exactly frames mono samples
        // until ReleaseBuffer. Silent packets need no data pointer. Copy before
        // handing audio over to a reader that may be on another thread.
        unsafe {
            let mut data = std::ptr::null_mut();
            let (mut frames, mut flags) = (0, 0);
            let (mut position, mut timestamp) = (0, 0);
            self.packets.GetBuffer(&mut data, &mut frames, &mut flags, Some(&mut position), Some(&mut timestamp))?;
            if frames == 0 { return Ok(false) }
            samples.clear();
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                samples.resize(frames as usize, 0);
            } else if !data.is_null() {
                let bytes = std::slice::from_raw_parts(data, frames as usize * 2);
                samples.extend(bytes.chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])));
            }
            self.packets.ReleaseBuffer(frames)?;
            // The first packet can legitimately signal a discontinuity. A later
            // gap invalidates the segment. Never bridge endpoints with silence.
            let mut clock = self.clock.get();
            let stamp = (flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 == 0).then_some(timestamp);
            let gap = flags & AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0 as u32 != 0;
            if samples.is_empty() || !clock.advance(position, frames, stamp, gap) {
                return Err(windows::core::Error::from_hresult(windows::Win32::Media::Audio::AUDCLNT_E_DEVICE_INVALIDATED));
            }
            self.clock.set(clock);
            self.stamp.set(stamp);
            Ok(true)
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: only started clients reach this point. Release the service before its client.
        unsafe { let _ = self.client.Stop(); }
    }
}

/// The COM thread owns the device until the call (not a SAPI request) ends.
pub(crate) struct Source {
    pub(crate) ring: Arc<Ring>,
    endpoint: String,
    processing: Readback,
    stop: Arc<AtomicBool>,
    lost: Arc<AtomicBool>,
}

impl Mic for Source {
    fn close(&self) { self.stop.store(true, Ordering::Release); }
    fn lost(&self) -> Option<String> { self.lost.load(Ordering::Acquire).then(|| Trouble::DeviceLost.say()) }
    fn processing(&self) -> Option<bool> {
        if self.stop.load(Ordering::Acquire) || self.lost.load(Ordering::Acquire) { return None }
        match self.processing.get() {
            Processing::On => Some(true),
            Processing::Off => Some(false),
            Processing::Unknown => None,
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) { self.close(); }
}

impl Source {
    fn start(endpoint: WindowsEndpoint, ring: Arc<Ring>) -> Result<Self, Trouble> {
        let stop = Arc::new(AtomicBool::new(false));
        let lost = Arc::new(AtomicBool::new(false));
        let processing = Readback::default();
        let source = Self { processing: processing.clone(), ring: ring.clone(), endpoint: endpoint.id.clone(), stop: stop.clone(), lost: lost.clone() };
        std::thread::Builder::new().name("voice-wasapi".into()).spawn(move || {
            super::apartment();
            let closed = || stop.load(Ordering::Acquire);
            let capture = || -> Result<(), Trouble> {
                if super::settings::microphone_refused() { return Err(Trouble::Denied) }
                let stream = Stream::open(&endpoint, closed)?;
                let mut last = Instant::now();
                let mut verified = None;
                let mut samples = Vec::new();
                while !closed() {
                    if verified.is_none_or(|at: Instant| at.elapsed() >= ROUTE_CHECK) {
                        if WindowsEndpoint::saved().is_none_or(|now| now.id != endpoint.id)
                            || super::settings::microphone_refused() { return Err(Trouble::DeviceLost) }
                        processing.publish(stream.processing());
                        verified = Some(Instant::now());
                    }
                    if stream.packet(&mut samples).map_err(|_| Trouble::DeviceLost)? {
                        last = Instant::now();
                        ring.packet(stream.stamp.get(), &samples);
                    } else if last.elapsed() >= PACKET_TIMEOUT {
                        return Err(Trouble::DeviceLost);
                    } else { std::thread::sleep(Duration::from_millis(5)); }
                }
                Ok(())
            };
            let result = capture();
            processing.publish(Processing::Unknown);
            if result.is_err() { lost.store(true, Ordering::Release); }
        }).map_err(|_| Trouble::Unavailable)?;
        Ok(source)
    }
}

impl WindowsEndpoint {
    pub(crate) fn open_call(ring: Arc<Ring>) -> Result<Box<dyn Mic>, String> {
        let endpoint = Self::saved().ok_or_else(|| Trouble::NoDevice.say())?;
        Source::start(endpoint, ring).map(|source| Box::new(source) as Box<dyn Mic>).map_err(|why| why.say())
    }
}

fn continuous(pcm: &Pcm, endpoint: &WindowsEndpoint, owner: Arc<super::super::provider::pcm::Call>,
    attach: impl FnOnce(&Readback)) -> Result<(), Trouble> {
    let (ring, lost, processing) = {
        let mut slot = owner.source.lock().unwrap_or_else(|e| e.into_inner());
        if pcm.closed() { return Ok(()) }
        if slot.is_none() { *slot = Some(Source::start(endpoint.clone(), Ring::new())?); }
        let source = slot.as_ref().ok_or(Trouble::DeviceLost)?;
        if source.endpoint != endpoint.id { return Err(Trouble::DeviceLost) }
        (source.ring.clone(), source.lost.clone(), source.processing.clone())
    };
    drop(owner);
    attach(&processing);
    // A watch must never adopt packets buffered before the route was verified.
    if pcm.watch {
        let deadline = Instant::now() + PACKET_TIMEOUT;
        while processing.0.load(Ordering::Acquire) == 0 {
            if pcm.closed() { return Ok(()) }
            if lost.load(Ordering::Acquire) || Instant::now() >= deadline { return Err(Trouble::DeviceLost) }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    let mut reader = ring.reader();
    let mut block = Vec::new();
    let mut verified = None;
    while !pcm.closed() {
        if lost.load(Ordering::Acquire) { return Err(Trouble::DeviceLost) }
        if pcm.watch && verified.is_none_or(|at: Instant| at.elapsed() >= ROUTE_CHECK) {
            if !processing.get().permits_watch(SystemRoutes.route()) { return Err(Trouble::DeviceLost) }
            verified = Some(Instant::now());
        }
        block.clear();
        reader.read(&mut block, Duration::from_millis(5)).map_err(|_| Trouble::DeviceLost)?;
        if !block.is_empty() { pcm.push(&block); }
    }
    Ok(())
}

pub(super) fn record(pcm: &Pcm) -> Result<(), Trouble> {
    capture(pcm, |_| {})
}

fn capture(pcm: &Pcm, attach: impl FnOnce(&Readback)) -> Result<(), Trouble> {
    let fail = |error: windows::core::Error| Trouble::from_code(error.code().0, "");
    let endpoint = pcm.endpoint.as_ref().ok_or(Trouble::NoDevice)?;
    if let Some(call) = &pcm.call {
        return continuous(pcm, endpoint, call.upgrade().ok_or(Trouble::DeviceLost)?, attach);
    }
    let stream = Stream::open(endpoint, || pcm.closed())?;
    let processing = Readback::default();
    attach(&processing);
    let mut verified = None;
    let mut samples = Vec::new();
    let mut last = Instant::now();
    while !pcm.closed() {
        // A Bluetooth profile switch can reroute playback before the driver
        // invalidates capture. Never feed an unverified watch to the detector.
        if verified.is_none_or(|at: Instant| at.elapsed() >= ROUTE_CHECK) {
            if WindowsEndpoint::saved().is_none_or(|now| now.id != endpoint.id) { return Err(Trouble::DeviceLost) }
            processing.publish(stream.processing());
            if pcm.watch && !processing.get().permits_watch(SystemRoutes.route()) {
                return Err(Trouble::DeviceLost)
            }
            verified = Some(Instant::now());
        }
        if stream.packet(&mut samples).map_err(fail)? {
            last = Instant::now();
            pcm.push(&samples);
        } else if last.elapsed() >= PACKET_TIMEOUT {
            return Err(Trouble::DeviceLost);
        } else {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    Ok(())
}

impl WindowsEndpoint {
    pub(crate) fn test_mic(order: &[String], cancel: &AtomicBool) -> Result<LoopbackBuffer, Trouble> {
        super::apartment();
        if super::settings::microphone_refused() { return Err(Trouble::Denied) }
        let endpoint = Self::current(order).ok_or(Trouble::NoDevice)?;
        let stream = Stream::open(&endpoint, || cancel.load(Ordering::Acquire))?;
        let mut audio = LoopbackBuffer::default();
        let mut samples = Vec::new();
        let mut last = Instant::now();
        let deadline = last + Duration::from_secs(11);
        while !cancel.load(Ordering::Acquire) && Instant::now() < deadline {
            if stream.packet(&mut samples).map_err(|error| Trouble::from_code(error.code().0, ""))? {
                last = Instant::now();
                audio.push(&samples);
                samples.fill(0);
                let (a, b) = audio.samples();
                if a.len() + b.len() >= RATE as usize * 10 {
                    drop(stream);
                    if Self::current(order).is_none_or(|now| now.id != endpoint.id) { return Err(Trouble::DeviceLost) }
                    return Ok(audio)
                }
            } else if last.elapsed() >= PACKET_TIMEOUT {
                break;
            } else {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        Err(Trouble::DeviceLost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_retired_capture_cannot_lend_its_effect_to_a_replacement() {
        let port = Observed::default();
        let first = Arc::new(Pcm::default());
        let state = Readback::default();
        port.attach(&first, &state);
        assert_eq!(port.current(false), Processing::Unknown);
        state.publish(Processing::On);
        assert_eq!(port.current(false), Processing::On);
        assert_eq!(port.current(true), Processing::Unknown);
        first.discard();
        assert_eq!(port.current(false), Processing::Unknown);
        let next = Arc::new(Pcm::default());
        let replacement = Readback::default();
        port.attach(&next, &replacement);
        port.attach(&first, &state);
        assert_eq!(port.current(false), Processing::Unknown);
        replacement.publish(Processing::Off);
        assert_eq!(port.current(false), Processing::Off);
        drop(next);
        assert_eq!(port.current(false), Processing::Unknown);
    }
}
