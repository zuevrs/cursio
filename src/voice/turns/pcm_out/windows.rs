//! One WinMM stream per utterance. A notification or another window can
//! never be stopped by resetting this handle.
use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{
    CALLBACK_NULL, WAVERR_STILLPLAYING, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, waveOutClose,
    waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite,
};
use windows::core::PSTR;

const SIZE: u32 = size_of::<WAVEHDR>() as u32;

type Buffer = (Box<UnsafeCell<WAVEHDR>>, Vec<u8>);

pub(super) struct Output {
    device: HWAVEOUT,
    buffers: RefCell<VecDeque<Buffer>>,
    submitted: u64,
    bytes_per_second: u32,
    deadline: Cell<Option<Instant>>,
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
        Some(Self { device, buffers: RefCell::default(), submitted: 0, bytes_per_second, deadline: Cell::default(), failed: Cell::new(false) })
    }

    pub(super) fn has_room(&self) -> bool {
        !self.failed.get() && self.buffers.borrow().len() < 8
    }

    pub(super) fn push(&mut self, pcm: &[u8]) -> bool {
        if !self.has_room() || pcm.is_empty() || pcm.len() % 2 != 0 { return false; }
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
            self.buffers.get_mut().push_back((header, bytes));
            if result != 0 { return false; }
        }
        self.submitted += u64::from(length / 2);
        // Only a release may extend the watchdog for an outstanding buffer.
        self.deadline.get_mut().get_or_insert_with(|| Instant::now() + Duration::from_secs(6));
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
        Some((u64::from(samples).min(self.submitted), self.bytes_per_second / 2))
    }

    pub(super) fn busy(&self) -> bool {
        let mut buffers = self.buffers.borrow_mut();
        while let Some((header, _)) = buffers.front() {
            // SAFETY: the two allocations stay fixed until WinMM releases this header.
            let result = unsafe { waveOutUnprepareHeader(self.device, header.get(), SIZE) };
            if result == WAVERR_STILLPLAYING && self.deadline.get().is_some_and(|end| Instant::now() < end) {
                return true;
            }
            if result != 0 {
                self.failed.set(true);
                return false;
            }
            buffers.pop_front();
            self.deadline.set((!buffers.is_empty()).then(|| Instant::now() + Duration::from_secs(6)));
        }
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
            let buffers = self.buffers.get_mut();
            if !buffers.is_empty() { waveOutReset(self.device); }
            for (header, bytes) in buffers.drain(..) {
                if waveOutUnprepareHeader(self.device, header.get(), SIZE) != 0 {
                    std::mem::forget((header, bytes));
                }
            }
            waveOutClose(self.device);
        }
    }
}
