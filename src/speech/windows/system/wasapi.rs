//! One shared-mode microphone, owned and released on the same COM thread.
use super::super::{provider::pcm::{PACKET_TIMEOUT, Pcm}, trouble::Trouble};
use crate::speech::local::audio::RATE;
use crate::speech::mic_priority::{AUDIO, AudioLease, LoopbackBuffer, WindowsEndpoint};
use std::sync::atomic::{AtomicBool, Ordering};
use crate::voice::turns::{Route, Routes, SystemRoutes};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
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
            Ok(Self { packets, client, _lease: lease })
        }
    }

    fn packet(&self, samples: &mut Vec<i16>) -> windows::core::Result<bool> {
        // SAFETY: a successful nonempty GetBuffer owns exactly frames mono samples
        // until ReleaseBuffer. Silent packets need no data pointer. Copy before
        // handing audio over to a reader that may be on another thread.
        unsafe {
            let mut data = std::ptr::null_mut();
            let (mut frames, mut flags) = (0, 0);
            self.packets.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            if frames == 0 { return Ok(false) }
            samples.clear();
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                samples.resize(frames as usize, 0);
            } else if !data.is_null() {
                let bytes = std::slice::from_raw_parts(data, frames as usize * 2);
                samples.extend(bytes.chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])));
            }
            self.packets.ReleaseBuffer(frames)?;
            Ok(!samples.is_empty())
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: only started clients reach this point. Release the service before its client.
        unsafe { let _ = self.client.Stop(); }
    }
}

pub(super) fn record(pcm: &Pcm) -> Result<(), Trouble> {
    // The driver also rechecks the route before draining every batch of levels.
    if pcm.watch && !matches!(SystemRoutes.route(), Route::Headset | Route::Headphones) {
        return Err(Trouble::Unavailable);
    }
    let fail = |error: windows::core::Error| Trouble::from_code(error.code().0, "");
    let endpoint = pcm.endpoint.as_ref().ok_or(Trouble::NoDevice)?;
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
