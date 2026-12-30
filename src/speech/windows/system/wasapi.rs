//! One shared-mode microphone, owned and released on the same COM thread.
use super::super::{provider::pcm::{PACKET_TIMEOUT, Pcm}, trouble::Trouble};
use crate::speech::local::{audio::RATE, ear::Pcm as _, live::Mic, session::{PacketClock, Ring}};
use std::sync::Arc;
use std::cell::Cell;
use crate::speech::mic_priority::{AUDIO, AudioLease, LoopbackBuffer, WindowsEndpoint};
use std::sync::atomic::{AtomicBool, Ordering};
use crate::voice::turns::{Route, Routes, SystemRoutes};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY, AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::IUnknown;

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

struct Stream {
    clock: Cell<PacketClock>,
    stamp: Cell<Option<u64>>,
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
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, &format(), None).map_err(fail)?;
            let packets = client.GetService().map_err(fail)?;
            if cancelled() { return Err(Trouble::Unavailable) }
            client.Start().map_err(fail)?;
            Ok(Self { clock: Cell::default(), stamp: Cell::new(None), packets, client, _lease: lease })
        }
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
    stop: Arc<AtomicBool>,
    lost: Arc<AtomicBool>,
}

impl Mic for Source {
    fn close(&self) { self.stop.store(true, Ordering::Release); }
    fn lost(&self) -> Option<String> { self.lost.load(Ordering::Acquire).then(|| Trouble::DeviceLost.say()) }
    fn processing(&self) -> Option<bool> { Some(false) }
}

impl Drop for Source {
    fn drop(&mut self) { self.close(); }
}

impl Source {
    fn start(endpoint: WindowsEndpoint, ring: Arc<Ring>) -> Result<Self, Trouble> {
        let stop = Arc::new(AtomicBool::new(false));
        let lost = Arc::new(AtomicBool::new(false));
        let source = Self { ring: ring.clone(), endpoint: endpoint.id.clone(), stop: stop.clone(), lost: lost.clone() };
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
            if capture().is_err() { lost.store(true, Ordering::Release); }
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

fn continuous(pcm: &Pcm, endpoint: &WindowsEndpoint, owner: Arc<super::super::provider::pcm::Call>) -> Result<(), Trouble> {
    let (ring, lost) = {
        let mut slot = owner.source.lock().unwrap_or_else(|e| e.into_inner());
        if pcm.closed() { return Ok(()) }
        if slot.is_none() { *slot = Some(Source::start(endpoint.clone(), Ring::new())?); }
        let source = slot.as_ref().ok_or(Trouble::DeviceLost)?;
        if source.endpoint != endpoint.id { return Err(Trouble::DeviceLost) }
        (source.ring.clone(), source.lost.clone())
    };
    drop(owner);
    let mut reader = ring.reader();
    let mut block = Vec::new();
    let mut verified = None;
    while !pcm.closed() {
        if lost.load(Ordering::Acquire) { return Err(Trouble::DeviceLost) }
        if pcm.watch && verified.is_none_or(|at: Instant| at.elapsed() >= ROUTE_CHECK) {
            if !matches!(SystemRoutes.route(), Route::Headset | Route::Headphones) { return Err(Trouble::DeviceLost) }
            verified = Some(Instant::now());
        }
        block.clear();
        reader.read(&mut block, Duration::from_millis(5)).map_err(|_| Trouble::DeviceLost)?;
        if !block.is_empty() { pcm.push(&block); }
    }
    Ok(())
}

pub(super) fn record(pcm: &Pcm) -> Result<(), Trouble> {
    // The driver also rechecks the route before draining every batch of levels.
    if pcm.watch && !matches!(SystemRoutes.route(), Route::Headset | Route::Headphones) {
        return Err(Trouble::Unavailable);
    }
    let fail = |error: windows::core::Error| Trouble::from_code(error.code().0, "");
    let endpoint = pcm.endpoint.as_ref().ok_or(Trouble::NoDevice)?;
    if let Some(call) = &pcm.call {
        return continuous(pcm, endpoint, call.upgrade().ok_or(Trouble::DeviceLost)?);
    }
    let stream = Stream::open(endpoint, || pcm.closed())?;
    if WindowsEndpoint::saved().is_none_or(|now| now.id != endpoint.id) {
        return Err(Trouble::DeviceLost)
    }
    let mut verified = None;
    let mut samples = Vec::new();
    let mut last = Instant::now();
    while !pcm.closed() {
        // A Bluetooth profile switch can reroute playback before the driver
        // invalidates capture. Never feed an unverified watch to the detector.
        if pcm.watch && verified.is_none_or(|at: Instant| Instant::now() >= at + ROUTE_CHECK) {
            if !matches!(SystemRoutes.route(), Route::Headset | Route::Headphones) {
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
