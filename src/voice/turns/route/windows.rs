//! Read endpoint metadata in the calling thread's apartment without opening an audio stream.
use super::Route;
use crate::voice::turns::WindowsInput;
use std::ffi::c_void;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, PKEY_AudioEndpoint_FormFactor, eCapture, eConsole, eMultimedia, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, STGM, STGM_READ};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear, PropVariantToUInt32};
use windows::core::{HRESULT, IUnknown, IUnknown_Vtbl, Interface};

fn with_devices<T>(read: impl FnOnce(IMMDeviceEnumerator) -> Option<T>) -> Option<T> {
    // SAFETY: reuse the caller's apartment on RPC_E_CHANGED_MODE. Drop all interfaces
    // inside the callback before balancing a successful initialization.
    unsafe {
        let entered = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let result = CoCreateInstance(&MMDeviceEnumerator, None::<&IUnknown>, CLSCTX_ALL).ok().and_then(read);
        if entered {
            CoUninitialize();
        }
        result
    }
}

pub(super) fn input_id() -> Option<(String, Option<u32>)> {
    // SAFETY: GetId returns a COM-allocated, zero-terminated endpoint identifier.
    with_devices(|devices| unsafe {
        let device = devices.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
        let name = device.GetId().ok()?;
        if name.is_null() {
            return None;
        }
        let owned = name.to_string().ok();
        CoTaskMemFree(Some(name.0.cast_const().cast()));
        owned.filter(|id| !id.is_empty()).map(|id| (id, None))
    })
}

// The Windows bindings hide OpenPropertyStore without the Shell PropertiesSystem
// feature. Only the prefixes through IMMDevice::OpenPropertyStore and
// IPropertyStore::GetValue are needed. Both interfaces inherit IUnknown.
#[repr(C)]
struct DeviceMethods {
    base: IUnknown_Vtbl,
    activate: usize,
    open: unsafe extern "system" fn(*mut c_void, STGM, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct PropertyMethods {
    base: IUnknown_Vtbl,
    count: usize,
    at: usize,
    get: unsafe extern "system" fn(*mut c_void, *const PROPERTYKEY, *mut PROPVARIANT) -> HRESULT,
}

fn form_factor(device: &IMMDevice) -> Option<u32> {
    // SAFETY: device is an IMMDevice. OpenPropertyStore returns an owned
    // IPropertyStore pointer, released via its IUnknown prefix on every exit.
    unsafe {
        let methods = &**device.as_raw().cast::<*const DeviceMethods>();
        let mut raw = std::ptr::null_mut();
        (methods.open)(device.as_raw(), STGM_READ, &mut raw).ok().ok()?;
        if raw.is_null() {
            return None;
        }
        let store = IUnknown::from_raw(raw);
        let properties = &**store.as_raw().cast::<*const PropertyMethods>();
        let mut value = PROPVARIANT::default();
        let read = (properties.get)(store.as_raw(), &PKEY_AudioEndpoint_FormFactor, &mut value);
        let factor = read.ok().ok().and_then(|_| PropVariantToUInt32(&value).ok());
        let _ = PropVariantClear(&mut value);
        factor
    }
}

pub(super) fn output_route() -> Route {
    with_devices(|devices| {
        // SAFETY: the enumerator is live in this apartment for the entire query.
        let device = unsafe { devices.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()?;
        let route = WindowsInput::output_route(form_factor(&device)?);
        if matches!(route, Route::Headset | Route::Headphones) {
            // Voice and PCM playback may use different default roles. Both must isolate.
            // SAFETY: this is the same enumerator and apartment as above.
            let media = unsafe { devices.GetDefaultAudioEndpoint(eRender, eMultimedia) }.ok()?;
            let other = WindowsInput::output_route(form_factor(&media)?);
            if !matches!(other, Route::Headset | Route::Headphones) { return Some(other) }
        }
        Some(route)
    }).unwrap_or(Route::Unknown)
}
