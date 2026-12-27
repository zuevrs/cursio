//! The Mac's own answer to where the voice goes: the default output and input as CoreAudio names them. It opens no device and reads no sound.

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

/// The system's stable name of a device.
fn uid(object: ObjectId) -> Option<String> {
    let address = address(UID, GLOBAL);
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
    let uid = uid(device).unwrap_or_default();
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

/// Compare the whole input UID and source, even when both routes classify alike.
pub(super) fn input_id() -> Option<(String, Option<u32>)> {
    let device = default_device(DEFAULT_INPUT)?;
    let name = uid(device).filter(|name| !name.is_empty())?;
    let source = number(device, SOURCE, INPUT);
    // The default can move between the three property reads. A reattached
    // device can also retain its UID while the original stream is dead.
    if default_device(DEFAULT_INPUT)? != device {
        return None;
    }
    Some((format!("{device}:{name}"), source))
}

/// The jack can switch without changing the device id.
pub(in crate::voice::turns) fn playback_device() -> Option<(u32, Option<u32>)> {
    let device = default_device(DEFAULT_OUTPUT)?;
    Some((device, number(device, SOURCE, OUTPUT)))
}

/// The route now: asks the system which are the default output and input and how they are joined. Opens nothing and reads no sound.
pub fn read() -> Route {
    let output = default_device(DEFAULT_OUTPUT).map(|device| port(device, OUTPUT));
    let input = default_device(DEFAULT_INPUT).map(|device| port(device, INPUT));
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
