//! Read the Mac's input devices and output route without changing system preferences.

use crate::speech::mic_priority::{MacInput, MicDevice, MicKind};
use super::{Port, Source, Transport, classify};
use crate::voice::turns::barge::Route;
use core_foundation::base::TCFType;
use core_foundation::string::{CFString, CFStringRef};
use std::ffi::c_void;
use std::mem::size_of;

type ObjectId = u32;
type Status = i32;

/// `AudioObjectPropertyAddress`.
#[repr(C)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyData(
        object: ObjectId,
        address: *const Address,
        qualifier_size: u32,
        qualifier: *const c_void,
        size: *mut u32,
        data: *mut c_void,
    ) -> Status;
    fn AudioObjectGetPropertyDataSize(object: ObjectId, address: *const Address, qualifier_size: u32,
        qualifier: *const c_void, size: *mut u32) -> Status;
    fn AudioObjectHasProperty(object: ObjectId, address: *const Address) -> u8;
}

/// The system's four-letter codes.
const fn code(text: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*text)
}

const SYSTEM: ObjectId = 1;
const DEFAULT_OUTPUT: u32 = u32::from_be_bytes([b'd', b'O', b'u', b't']);
const DEFAULT_INPUT: u32 = u32::from_be_bytes([b'd', b'I', b'n', b' ']);
const TRANSPORT: u32 = code(b"tran");
const SOURCE: u32 = code(b"ssrc");
const UID: u32 = code(b"uid ");
const GLOBAL: u32 = code(b"glob");
const OUTPUT: u32 = code(b"outp");
const INPUT: u32 = code(b"inpt");

fn address(selector: u32, scope: u32) -> Address {
    Address { selector, scope, element: 0 }
}

/// A property that is one whole number, if the object has it.
fn number(object: ObjectId, selector: u32, scope: u32) -> Option<u32> {
    let address = address(selector, scope);
    if unsafe { AudioObjectHasProperty(object, &address) } == 0 {
        return None;
    }
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe { AudioObjectGetPropertyData(object, &address, 0, std::ptr::null(), &mut size, (&mut value as *mut u32).cast()) };
    (status == 0 && size as usize == size_of::<u32>()).then_some(value)
}

fn string(object: ObjectId, selector: u32) -> Option<String> {
    let address = address(selector, GLOBAL);
    if unsafe { AudioObjectHasProperty(object, &address) } == 0 {
        return None;
    }
    let mut value: CFStringRef = std::ptr::null();
    let mut size = size_of::<CFStringRef>() as u32;
    let status = unsafe { AudioObjectGetPropertyData(object, &address, 0, std::ptr::null(), &mut size, (&mut value as *mut CFStringRef).cast()) };
    if status != 0 || value.is_null() {
        return None;
    }
    // The system hands the string over retained, and it is let go when this one is dropped.
    Some(unsafe { CFString::wrap_under_create_rule(value) }.to_string())
}

fn transport_of(value: u32) -> Transport {
    match &value.to_be_bytes() {
        b"bltn" => Transport::BuiltIn,
        b"usb " => Transport::Usb,
        b"blue" | b"blea" => Transport::Bluetooth,
        b"hdmi" | b"dprt" | b"thun" => Transport::Screen,
        b"airp" | b"eavb" => Transport::Network,
        b"virt" | b"grup" => Transport::Virtual,
        _ => Transport::Other,
    }
}

fn source_of(value: Option<u32>) -> Source {
    match value.map(u32::to_be_bytes) {
        Some(bytes) if &bytes == b"hdpn" => Source::Headphones,
        Some(bytes) if &bytes == b"ispk" => Source::Speakers,
        Some(_) => Source::Other,
        None => Source::Unsaid,
    }
}

/// What the system says of a device in one direction. The source is asked in that direction: a built-in output names what it goes out of in its output scope.
fn port(device: ObjectId, scope: u32) -> Port {
    let uid = string(device, UID).unwrap_or_default();
    let base = uid.strip_suffix(":input").or_else(|| uid.strip_suffix(":output")).unwrap_or(&uid).to_string();
    Port {
        device,
        base,
        transport: number(device, TRANSPORT, GLOBAL).map_or(Transport::Other, transport_of),
        source: source_of(number(device, SOURCE, scope)),
    }
}

fn default_device(selector: u32) -> Option<ObjectId> {
    number(SYSTEM, selector, GLOBAL).filter(|device| *device != 0)
}

fn bytes(object: ObjectId, property: &Address) -> Option<u32> {
    let mut size = 0;
    // SAFETY: CoreAudio writes the byte count to a live UInt32.
    let status = unsafe { AudioObjectGetPropertyDataSize(object, property, 0, std::ptr::null(), &mut size) };
    (status == 0).then_some(size)
}

impl MacInput {
    pub(crate) fn live(device: ObjectId) -> Option<Self> {
        if device == 0 || number(device, code(b"livn"), GLOBAL) != Some(1)
            || bytes(device, &address(code(b"stm#"), INPUT))? == 0 { return None }
        let uid = string(device, UID).filter(|uid| !uid.is_empty())?;
        Some(Self { device, uid, source: number(device, SOURCE, INPUT) })
    }

    fn lookup(uid: &str) -> Option<Self> {
        // kAudioHardwarePropertyTranslateUIDToDevice returns zero for an absent UID.
        let key = CFString::new(uid);
        let qualifier = key.as_concrete_TypeRef();
        let mut device = 0u32;
        let mut size = size_of::<ObjectId>() as u32;
        // SAFETY: the retained CFString lives through this synchronous lookup.
        let status = unsafe {
            AudioObjectGetPropertyData(SYSTEM, &address(code(b"uidd"), GLOBAL), size_of::<CFStringRef>() as u32,
                std::ptr::from_ref(&qualifier).cast(), &mut size, std::ptr::from_mut(&mut device).cast())
        };
        if status != 0 || size as usize != size_of::<ObjectId>() { return None }
        Self::live(device)
    }

    pub(crate) fn current(order: &[String]) -> Option<Self> {
        Self::resolve(order, Self::lookup, || {
            let input = Self::live(default_device(DEFAULT_INPUT)?)?;
            (default_device(DEFAULT_INPUT)? == input.device).then_some(input)
        })
    }

    pub(crate) fn still_connected(&self) -> bool {
        Self::live(self.device).as_ref() == Some(self)
    }

    pub(crate) fn name(&self) -> String {
        string(self.device, code(b"lnam")).unwrap_or_else(|| self.uid.clone())
    }

    pub(crate) fn devices() -> Vec<MicDevice> {
        let property = address(code(b"dev#"), GLOBAL);
        let Some(mut size) = bytes(SYSTEM, &property) else { return Vec::new() };
        let mut ids = vec![0u32; size as usize / size_of::<ObjectId>()];
        if ids.is_empty() || size as usize != std::mem::size_of_val(&ids[..]) { return Vec::new() }
        // SAFETY: the slice has exactly the advertised capacity. A shrinking
        // device list returns only the bytes actually filled.
        let status = unsafe {
            AudioObjectGetPropertyData(SYSTEM, &property, 0, std::ptr::null(), &mut size, ids.as_mut_ptr().cast())
        };
        if status != 0 { return Vec::new() }
        ids.truncate(size as usize / size_of::<ObjectId>());
        ids.into_iter().filter_map(Self::live).filter(|input| {
            !input.uid.starts_with("CADefaultDeviceAggregate") && number(input.device, code(b"hidn"), GLOBAL) != Some(1)
        }).map(|input| {
            let kind = match number(input.device, TRANSPORT, GLOBAL).map(transport_of) {
                Some(Transport::BuiltIn) => MicKind::BuiltIn,
                Some(Transport::Usb) => MicKind::Usb,
                Some(Transport::Bluetooth) => MicKind::Bluetooth,
                _ => MicKind::Other,
            };
            MicDevice { name: input.name(), id: input.uid, kind, connected: true }
        }).collect()
    }
}

pub(super) fn input_id(order: &[String]) -> Option<(String, Option<u32>)> {
    let input = MacInput::current(order)?;
    Some((format!("{}:{}", input.device, input.uid), input.source))
}

/// The jack can switch without changing the device id.
pub(in crate::voice::turns) fn playback_device() -> Option<(u32, Option<u32>)> {
    let device = default_device(DEFAULT_OUTPUT)?;
    Some((device, number(device, SOURCE, OUTPUT)))
}

/// Keep headset and echo classification on the same input as the call.
#[derive(Clone, Default)]
pub(super) struct InputRoutes {
    pub(super) order: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
}

impl super::Routes for InputRoutes {
    fn route(&mut self) -> Route {
        read_with(&self.order.borrow())
    }
}

pub fn read() -> Route {
    read_with(&[])
}

fn read_with(order: &[String]) -> Route {
    let output = default_device(DEFAULT_OUTPUT).map(|device| port(device, OUTPUT));
    let input = MacInput::current(order).map(|input| port(input.device, INPUT));
    classify(output.as_ref(), input.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_systems_codes_are_read_as_what_they_name() {
        assert_eq!(transport_of(code(b"bltn")), Transport::BuiltIn);
        assert_eq!(transport_of(code(b"usb ")), Transport::Usb);
        assert_eq!(transport_of(code(b"blue")), Transport::Bluetooth);
        assert_eq!(transport_of(code(b"blea")), Transport::Bluetooth);
        assert_eq!(transport_of(code(b"hdmi")), Transport::Screen);
        assert_eq!(transport_of(code(b"airp")), Transport::Network);
        assert_eq!(transport_of(code(b"grup")), Transport::Virtual);
        assert_eq!(transport_of(code(b"pci ")), Transport::Other);
        assert_eq!(transport_of(0), Transport::Other);
        assert_eq!(source_of(Some(code(b"hdpn"))), Source::Headphones);
        assert_eq!(source_of(Some(code(b"ispk"))), Source::Speakers);
        assert_eq!(source_of(Some(code(b"line"))), Source::Other);
        assert_eq!(source_of(None), Source::Unsaid);
    }
}
