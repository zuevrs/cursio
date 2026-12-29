//! One WinMM stream per utterance. A notification or another window can
//! never be stopped by resetting this handle.
use std::cell::{Cell, UnsafeCell};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{
    CALLBACK_NULL, WAVERR_STILLPLAYING, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, waveOutClose,
    waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite,
};
use windows::core::PSTR;

const SIZE: u32 = size_of::<WAVEHDR>() as u32;

pub(super) struct Output {
    device: HWAVEOUT,
    buffer: Option<(Box<UnsafeCell<WAVEHDR>>, Vec<u8>)>,
    bytes_per_second: u32,
    deadline: Option<Instant>,
    prepared: Cell<bool>,
    failed: Cell<bool>,
}

impl Output {
    pub(super) fn at_rate(rate: u32) -> Option<Self> {
        let bytes_per_second = rate.checked_mul(2).filter(|rate| *rate != 0)?;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: bytes_per_second,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut device = HWAVEOUT::default();
        // SAFETY: both pointers are live through open. No callback outlives it.
        if unsafe { waveOutOpen(Some(&mut device), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) } != 0 {
            return None;
        }
        Some(Self { device, buffer: None, bytes_per_second, deadline: None, prepared: Cell::new(false), failed: Cell::new(false) })
    }

    pub(super) fn push(&mut self, pcm: &[u8]) -> bool {
        if self.buffer.is_some() || pcm.is_empty() || pcm.len() % 2 != 0 { return false; }
        let Ok(length) = u32::try_from(pcm.len()) else { return false };
        let mut bytes = pcm.to_vec();
        let header = Box::new(UnsafeCell::new(WAVEHDR {
            lpData: PSTR(bytes.as_mut_ptr()),
            dwBufferLength: length,
            ..Default::default()
        }));
        // SAFETY: neither allocation moves or resizes while the driver owns it.
        unsafe {
            if waveOutPrepareHeader(self.device, header.get(), SIZE) != 0 { return false; }
            let result = waveOutWrite(self.device, header.get(), SIZE);
            self.prepared.set(true);
            self.buffer = Some((header, bytes));
            if result != 0 { return false; }
        }
        // A short recording also needs a bounded wait if a device disappears.
        let seconds = length.div_ceil(self.bytes_per_second);
        self.deadline = Some(Instant::now() + Duration::from_secs(u64::from(seconds) + 5));
        true
    }

    pub(super) fn stop_with_progress(self) -> Option<(u64, u32)> {
        use windows::Win32::Media::{Audio::waveOutGetPosition, MMTIME, TIME_BYTES, TIME_SAMPLES};
        let mut at = MMTIME { wType: TIME_SAMPLES, ..Default::default() };
        // SAFETY: query this live device before Drop resets it. Drivers can
        // substitute a different unit, so only read the corresponding field.
        let samples = unsafe {
            if waveOutGetPosition(self.device, &mut at, size_of::<MMTIME>() as u32) != 0 { return None }
            match at.wType {
                TIME_SAMPLES => at.u.sample,
                TIME_BYTES => at.u.cb / 2,
                _ => return None,
            }
        };
        let limit = self.buffer.as_ref()?.1.len() / 2;
        Some((u64::from(samples).min(limit as u64), self.bytes_per_second / 2))
    }

    pub(super) fn busy(&self) -> bool {
        if !self.prepared.get() { return false; }
        let Some((header, _)) = &self.buffer else { return false };
        // SAFETY: WinMM returns STILLPLAYING until the buffer is released.
        // Never read driver-mutated flags through a Rust reference.
        let result = unsafe { waveOutUnprepareHeader(self.device, header.get(), SIZE) };
        if result == WAVERR_STILLPLAYING && self.deadline.is_some_and(|end| Instant::now() < end) {
            return true;
        }
        self.prepared.set(result != 0);
        self.failed.set(result != 0);
        false
    }

    pub(super) fn failed(&self) -> bool {
        self.failed.get()
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // SAFETY: reset returns pending buffers. If the driver still retains
        // one, keep its storage alive even when the device has disappeared.
        unsafe {
            if self.prepared.get() && let Some((header, bytes)) = self.buffer.take() {
                waveOutReset(self.device);
                if waveOutUnprepareHeader(self.device, header.get(), SIZE) != 0 {
                    std::mem::forget((header, bytes));
                }
            }
            waveOutClose(self.device);
        }
    }
}
