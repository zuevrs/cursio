//! What Windows says of the microphone without taking any sound from it: whether there is a default input, and how loud it hears now. The meter of an endpoint tells a peak and nothing of what was
//! said; no stream is opened on it, so it opens no microphone of its own and keeps nothing.

use super::trouble::Trouble;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::IUnknown;

/// Whether Windows has a default input: `Some(false)` where it says that there is none (no element found), `None` where it could not be asked.
pub fn has_input() -> Option<bool> {
    // SAFETY: plain calls on an interface that was made here, from the thread that entered COM (`system::apartment`).
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None::<&IUnknown>, CLSCTX_ALL).ok()?;
        match devices.GetDefaultAudioEndpoint(eCapture, eConsole) {
            Ok(_) => Some(true),
            Err(error) if Trouble::from_code(error.code().0, "") == Trouble::NoDevice => Some(false),
            Err(_) => None,
        }
    }
}

/// The meter of the default input.
pub struct Meter {
    meter: IAudioMeterInformation,
}

impl Meter {
    /// Where the default input has a meter. A level is a help to the person, so where it cannot be had the capture goes on without one.
    pub fn open() -> Option<Meter> {
        // SAFETY: as above; the meter is kept in the value that is returned, and let go of with it.
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None::<&IUnknown>, CLSCTX_ALL).ok()?;
            let device = devices.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
            let meter: IAudioMeterInformation = device.Activate(CLSCTX_ALL, None).ok()?;
            Some(Meter { meter })
        }
    }

    /// The loudest it heard since it was last asked, from 0 to 1.
    pub fn peak(&self) -> Option<f32> {
        // SAFETY: a plain call on the interface that this value holds.
        unsafe { self.meter.GetPeakValue() }.ok().map(|peak| peak.clamp(0.0, 1.0))
    }
}
