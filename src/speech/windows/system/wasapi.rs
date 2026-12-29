//! One shared-mode microphone, owned and released on the same COM thread.
use super::super::{provider::pcm::{PACKET_TIMEOUT, Pcm}, trouble::Trouble};
use crate::speech::local::audio::RATE;
use crate::voice::turns::{Route, Routes, SystemRoutes};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, eCapture, eConsole,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::IUnknown;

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
}

impl Stream {
    fn open() -> windows::core::Result<Self> {
        // SAFETY: this thread has entered COM. Shared conversion supplies the exact
        // mono PCM format consumed by SAPI, independent of the endpoint mix rate.
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None::<&IUnknown>, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eCapture, eConsole)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, &format(), None)?;
            let packets = client.GetService()?;
            client.Start()?;
            Ok(Self { packets, client })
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
    if !matches!(SystemRoutes.route(), Route::Headset | Route::Headphones) {
        return Err(Trouble::Unavailable);
    }
    let fail = |error: windows::core::Error| Trouble::from_code(error.code().0, "");
    let stream = Stream::open().map_err(fail)?;
    let mut samples = Vec::new();
    let mut last = Instant::now();
    while !pcm.closed() {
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
