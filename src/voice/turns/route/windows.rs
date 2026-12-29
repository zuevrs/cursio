//! Read endpoint metadata in the calling thread's apartment without opening an audio stream.
use super::Route;
use crate::speech::mic_priority::{MicDevice, MicKind, WindowsEndpoint};
use crate::voice::turns::WindowsInput;
use std::ffi::c_void;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, IMMEndpoint, MMDeviceEnumerator,
    PKEY_AudioEndpoint_FormFactor, eCapture, eCommunications, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, STGM, STGM_READ};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear, PropVariantToStringAlloc, PropVariantToUInt32};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR};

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

fn owned(value: windows::core::PWSTR) -> Option<String> {
    if value.is_null() { return None }
    // SAFETY: GetId and PropVariantToStringAlloc both transfer a COM string.
    unsafe {
        let text = value.to_string().ok();
        CoTaskMemFree(Some(value.0.cast_const().cast()));
        text.filter(|s| !s.is_empty())
    }
}

fn capture(devices: &IMMDeviceEnumerator, id: &str) -> Option<IMMDevice> {
    if id.is_empty() || id.contains('\0') { return None }
    let wide: Vec<_> = id.encode_utf16().chain([0]).collect();
    // SAFETY: the terminated ID lives through GetDevice. Never activate a
    // render endpoint, a disabled device or a different returned ID.
    unsafe {
        let device = devices.GetDevice(PCWSTR(wide.as_ptr())).ok()?;
        let endpoint: IMMEndpoint = device.cast().ok()?;
        (endpoint.GetDataFlow().ok()? == eCapture && device.GetState().ok()? == DEVICE_STATE_ACTIVE
            && owned(device.GetId().ok()?)? == id).then_some(device)
    }
}

// Older Windows preferences use a WinMM key. Ask the driver for the
// corresponding endpoint ID instead of matching WASAPI friendly names.
fn legacy_inputs() -> Vec<(String, String)> {
    use windows::Win32::Media::Audio::{HWAVEIN, WAVEINCAPSW, waveInGetDevCapsW, waveInGetNumDevs, waveInMessage};
    const QUERY_ID: u32 = 2065;
    const QUERY_SIZE: u32 = 2066;
    // SAFETY: these two SDK messages take a device index rather than an open
    // wave handle. The size is in bytes and each destination lives through the call.
    unsafe {
        (0..waveInGetNumDevs()).filter_map(|index| {
            let device = HWAVEIN(index as usize as *mut c_void);
            let mut caps = WAVEINCAPSW::default();
            let mut size = 0u32;
            if waveInGetDevCapsW(index as usize, &mut caps, std::mem::size_of_val(&caps) as u32) != 0
                || waveInMessage(Some(device), QUERY_SIZE, Some(std::ptr::from_mut(&mut size) as usize), None) != 0
                || size == 0 || size > 65536 || size % 2 != 0 { return None }
            let mut buffer = vec![0u16; size as usize / 2];
            if waveInMessage(Some(device), QUERY_ID, Some(buffer.as_mut_ptr() as usize), Some(size as usize)) != 0 { return None }
            let id = String::from_utf16(&buffer[..buffer.iter().position(|c| *c == 0)?]).ok()?;
            let (maker, product, name) = (caps.wMid, caps.wPid, caps.szPname);
            let name = String::from_utf16_lossy(&name[..name.iter().position(|c| *c == 0).unwrap_or(name.len())]);
            Some((format!("winmm:{maker}:{product}:{name}"), id))
        }).collect()
    }
}

impl WindowsEndpoint {
    pub(crate) fn current(order: &[String]) -> Option<Self> {
        with_devices(|devices| {
            // SAFETY: roles are queried from the same live enumerator.
            let role = |role| unsafe { owned(devices.GetDefaultAudioEndpoint(eCapture, role).ok()?.GetId().ok()?) };
            let mut legacy = None;
            Self::resolve(order, |id| {
                let id = if id.starts_with("winmm:") {
                    Self::legacy(id, legacy.get_or_insert_with(legacy_inputs))?
                } else { id };
                capture(&devices, id).map(|_| id.to_string())
            }, role(eConsole), role(eMultimedia), role(eCommunications))
        })
    }

    pub(crate) fn online_ready(&self) -> bool {
        Self::current(&[]).as_ref() == Some(self) && self.online
    }

    pub(crate) fn saved() -> Option<Self> {
        Self::current(&crate::config::Config::load().0.voice.mic_priority)
    }

    /// Caller holds a COM apartment for the stream's lifetime.
    pub(crate) fn device(&self, devices: &IMMDeviceEnumerator) -> Option<IMMDevice> {
        capture(devices, &self.id)
    }

    pub(crate) fn devices() -> Vec<MicDevice> {
        // SAFETY: all endpoints are released before leaving the apartment.
        with_devices(|devices| unsafe {
            let inputs = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE).ok()?;
            Some((0..inputs.GetCount().ok()?).filter_map(|i| {
                let device = inputs.Item(i).ok()?;
                let id = owned(device.GetId().ok()?)?;
                let name = friendly_name(&device)?;
                Some(MicDevice { id, name, connected: true, kind: MicKind::Other })
            }).collect())
        }).unwrap_or_default()
    }
}

pub(super) fn input_id(order: &[String]) -> Option<(String, Option<u32>)> {
    WindowsEndpoint::current(order).map(|mic| (mic.id, None))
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

fn friendly_name(device: &IMMDevice) -> Option<String> {
    const FRIENDLY: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
    // SAFETY: the property is live until read_property clears it.
    read_property(device, &FRIENDLY, |value| unsafe { owned(PropVariantToStringAlloc(value).ok()?) })
}

fn form_factor(device: &IMMDevice) -> Option<u32> {
    // SAFETY: the property is live for this conversion.
    read_property(device, &PKEY_AudioEndpoint_FormFactor, |value| unsafe { PropVariantToUInt32(value).ok() })
}

fn read_property<T>(device: &IMMDevice, key: &PROPERTYKEY, convert: impl FnOnce(&PROPVARIANT) -> Option<T>) -> Option<T> {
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
        let read = (properties.get)(store.as_raw(), key, &mut value);
        let result = read.ok().ok().and_then(|_| convert(&value));
        let _ = PropVariantClear(&mut value);
        result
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
