//! The calls of Windows behind `backdrop`, declared here as `os_time` and `os_identity` declare theirs: nothing is linked but the system libraries that have them,
//! and no crate is added. Nothing here writes a setting of the system; what is set is the window's own.

use std::ffi::c_void;
use std::sync::OnceLock;

/// `DWMWA_USE_IMMERSIVE_DARK_MODE`: whether the window is dark for the system's own drawing. Mica takes its tone from it, and so does the line round the window.
pub const DARK_MODE: u32 = 20;
/// `DWMWA_SYSTEMBACKDROP_TYPE` (Windows 11 22H2, build 22621): which of the system's materials DWM draws behind the window.
pub const SYSTEM_BACKDROP_TYPE: u32 = 38;

/// The values of `DWMWA_SYSTEMBACKDROP_TYPE` that are used (`DWM_SYSTEMBACKDROP_TYPE`): none, Mica, the system's acrylic and the tabbed Mica.
pub const BACKDROP_NONE: u32 = 1;
pub const BACKDROP_MICA: u32 = 2;
pub const BACKDROP_ACRYLIC: u32 = 3;
pub const BACKDROP_MICA_ALT: u32 = 4;

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(window: isize, attribute: u32, value: *const c_void, size: u32) -> i32;
    fn DwmGetWindowAttribute(window: isize, attribute: u32, value: *mut c_void, size: u32) -> i32;
    fn DwmExtendFrameIntoClientArea(window: isize, margins: *const Margins) -> i32;
}

/// `MARGINS`: how far the system's frame reaches into the window; -1 on every side is the whole window.
#[repr(C)]
struct Margins {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn RtlGetVersion(info: *mut OsVersion) -> i32;
}

/// `OSVERSIONINFOW`.
#[repr(C)]
struct OsVersion {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    service_pack: [u16; 128],
}

/// The build number of the Windows that this runs on (26200 is Windows 11 25H2), asked once; 0 when the system does not say. It is not the version that the program's manifest
/// claims, which a program without a manifest for the newer versions is told as 6.2 by `GetVersionEx`: `RtlGetVersion` tells the real one, as GPUI asks it when it decides
/// what it can give a window.
pub fn build_number() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| {
        let mut info = OsVersion { size: size_of::<OsVersion>() as u32, major: 0, minor: 0, build: 0, platform: 0, service_pack: [0; 128] };
        // SAFETY: `info` is a whole `OSVERSIONINFOW` with its size said, which the call fills and does not keep.
        let status = unsafe { RtlGetVersion(&mut info) };
        if status == 0 { info.build } else { 0 }
    })
}

/// Sets a whole-number attribute of the window (`DwmSetWindowAttribute`); the system's answer, 0 for done.
pub fn set(window: isize, attribute: u32, value: u32) -> i32 {
    // SAFETY: `value` is a 4-byte whole number that stays where it is through the call, which reads those four bytes and keeps no pointer; a window that is not this process's
    // or is gone is refused with an answer, not a crash.
    unsafe { DwmSetWindowAttribute(window, attribute, std::ptr::from_ref(&value).cast(), size_of::<u32>() as u32) }
}

/// Lets the system's frame reach over the whole window (`DwmExtendFrameIntoClientArea`, -1 on every side), which is what a material of the system is drawn on; the system's
/// answer, 0 for done.
pub fn extend_frame(window: isize) -> i32 {
    let margins = Margins { left: -1, right: -1, top: -1, bottom: -1 };
    // SAFETY: `margins` is a whole `MARGINS` that the call reads and does not keep; a window that is not this process's or is gone is refused with an answer, not a crash.
    unsafe { DwmExtendFrameIntoClientArea(window, &margins) }
}

/// Reads a whole-number attribute of the window (`DwmGetWindowAttribute`): none when the system does not have the attribute (an older Windows) or refuses.
pub fn get(window: isize, attribute: u32) -> Option<u32> {
    let mut value = 0u32;
    // SAFETY: `value` is a 4-byte whole number that the call fills and does not keep.
    let answer = unsafe { DwmGetWindowAttribute(window, attribute, std::ptr::from_mut(&mut value).cast(), size_of::<u32>() as u32) };
    (answer == 0).then_some(value)
}
