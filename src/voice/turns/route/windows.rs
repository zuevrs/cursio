//! Query the capture endpoint on the calling thread, as the speech meter does.
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::core::IUnknown;

pub(super) fn input_id() -> Option<(String, Option<u32>)> {
    // SAFETY: use the caller's apartment if already initialized with a different
    // model. Release all interfaces before balancing a successful initialization.
    unsafe {
        let entered = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let id = (|| {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None::<&IUnknown>, CLSCTX_ALL).ok()?;
            let device = devices.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
            let name = device.GetId().ok()?;
            if name.is_null() {
                return None;
            }
            // GetId returns a COM-allocated, zero-terminated endpoint identifier.
            let owned = name.to_string().ok();
            CoTaskMemFree(Some(name.0.cast_const().cast()));
            owned.filter(|id| !id.is_empty())
        })();
        if entered {
            CoUninitialize();
        }
        id.map(|id| (id, None))
    }
}
