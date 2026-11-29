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

/// `DWMWA_WINDOW_CORNER_PREFERENCE` (Windows 11, build 22000): whether DWM rounds the corners of the window, and `DWMWCP_DONOTROUND`, the value that says never.
pub const WINDOW_CORNER_PREFERENCE: u32 = 33;
pub const CORNER_DO_NOT_ROUND: u32 = 1;
/// `DWMWA_BORDER_COLOR` (Windows 11, build 22000): the colour of the line DWM draws round a window, and `DWMWA_COLOR_NONE`, the value that says no line at all.
pub const BORDER_COLOR: u32 = 34;
pub const BORDER_NONE: u32 = 0xFFFF_FFFE;
/// `DWMWA_VISIBLE_FRAME_BORDER_THICKNESS` (Windows 11, build 22000): how many pixels thick the line is that DWM draws round the window now; read only.
pub const BORDER_THICKNESS: u32 = 37;
/// `DWMWA_NCRENDERING_ENABLED` (read only) and `DWMWA_NCRENDERING_POLICY`: whether DWM draws the frame of the window, and with it the shadow round the window, and the policy
/// value `DWMNCRP_DISABLED`, which says it is not to. A window that has no frame styles has nothing of its own to lose by it.
pub const NC_RENDERING_ENABLED: u32 = 1;
pub const NC_RENDERING_POLICY: u32 = 2;
pub const NC_RENDERING_OFF: u32 = 1;

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(window: isize, attribute: u32, value: *const c_void, size: u32) -> i32;
    fn DwmGetWindowAttribute(window: isize, attribute: u32, value: *mut c_void, size: u32) -> i32;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn RtlGetVersion(info: *mut OsVersion) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *const c_void;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowLongPtrW(window: isize, index: i32) -> isize;
    fn SetWindowLongPtrW(window: isize, index: i32, value: isize) -> isize;
    fn SetWindowPos(window: isize, after: isize, x: i32, y: i32, width: i32, height: i32, flags: u32) -> i32;
}

/// `ACCENT_POLICY`, which `SetWindowCompositionAttribute` takes: the system's own windows have asked for their blur with it since 2018.
#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    gradient: u32,
    animation: u32,
}

/// `WINDOWCOMPOSITIONATTRIBDATA`.
#[repr(C)]
struct CompositionData {
    attribute: u32,
    data: *mut c_void,
    size: usize,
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

/// Asks for the blur behind the window (`ACCENT_ENABLE_ACRYLICBLURBEHIND`) with a tint of the window's own: red, green, blue and how much of the tint is laid over the blur, as
/// whole numbers to 255. GPUI asks for the same blur with an alpha of 1 (no tint); this is the call again with the look's own tint, so that the tint is part of what lies behind the
/// window and the window's cards over it still let the blur through (a tint that the window paints itself adds its alpha to the card's, and the card is then solid). The function
/// is not in the import library of the system, so it is looked up in `user32` as GPUI looks it up; false where it is not there.
pub fn tint_acrylic(window: isize, [red, green, blue, alpha]: [u8; 4]) -> bool {
    type SetWindowCompositionAttribute = unsafe extern "system" fn(isize, *mut CompositionData) -> i32;
    let module_name: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    // SAFETY: `module_name` is a zero-ended wide string; the module is loaded in every process that has a window and is not freed by this.
    let module = unsafe { GetModuleHandleW(module_name.as_ptr()) };
    if module.is_null() {
        return false;
    }
    // SAFETY: `module` is the handle just got, and the name is a zero-ended string.
    let found = unsafe { GetProcAddress(module, c"SetWindowCompositionAttribute".as_ptr().cast()) };
    if found.is_null() {
        return false;
    }
    // SAFETY: the address is that of `SetWindowCompositionAttribute`, which has this signature (the declaration GPUI has, and every program that asks for a blur).
    let call = unsafe { std::mem::transmute::<*const c_void, SetWindowCompositionAttribute>(found) };
    let policy = AccentPolicy {
        state: 4,
        flags: 0,
        gradient: u32::from(red) | u32::from(green) << 8 | u32::from(blue) << 16 | u32::from(alpha.max(1)) << 24,
        animation: 0,
    };
    let mut data = CompositionData { attribute: 0x13, data: std::ptr::from_ref(&policy).cast_mut().cast(), size: size_of::<AccentPolicy>() };
    // SAFETY: `data` and the policy it points to live through the call, which reads them and keeps no pointer; a window that is not this process's is refused with an answer.
    unsafe { call(window, &mut data) != 0 }
}

/// Reads a whole-number attribute of the window (`DwmGetWindowAttribute`): none when the system does not have the attribute (an older Windows) or refuses.
pub fn get(window: isize, attribute: u32) -> Option<u32> {
    let mut value = 0u32;
    // SAFETY: `value` is a 4-byte whole number that the call fills and does not keep.
    let answer = unsafe { DwmGetWindowAttribute(window, attribute, std::ptr::from_mut(&mut value).cast(), size_of::<u32>() as u32) };
    (answer == 0).then_some(value)
}

/// The window's style and extended style, as the system has them now (`GetWindowLongPtrW` with `GWL_STYLE` and `GWL_EXSTYLE`): what a window is made of, which is what decides
/// what DWM draws round it. Only the low 32 bits of each are styles.
pub fn styles(window: isize) -> (u32, u32) {
    // SAFETY: both calls only read two words of the window's own record; a window that is not this process's or is gone is answered with 0.
    unsafe { (GetWindowLongPtrW(window, -16) as u32, GetWindowLongPtrW(window, -20) as u32) }
}

/// Makes the window a popup in the system's sense: `WS_POPUP` added to its style and the raised edge (`WS_EX_WINDOWEDGE`) taken from its extended style, then the frame asked to
/// be drawn again with the window left where it is. A window that GPUI makes with neither style is an overlapped one to DWM, which gives such a window its line, its rounded corners and
/// its shadow; whether that is what ends them is what the word `CURSIO_POPUP_FRAME=popup` is for looking at (`backdrop::dress_popup`).
pub fn make_popup(window: isize) {
    const WS_POPUP: u32 = 0x8000_0000;
    const WS_EX_WINDOWEDGE: u32 = 0x0000_0100;
    // `SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED`.
    const KEEP_IN_PLACE_AND_REDRAW_FRAME: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0010 | 0x0020;
    let (style, extended) = styles(window);
    // SAFETY: the two calls write the styles of the window's own record from its own current ones, as every program that turns a window into a popup does; `SetWindowPos` is given no
    // size, place or order to change and no window to go after. A window that is not this process's or is gone is refused with an answer, not a crash.
    unsafe {
        SetWindowLongPtrW(window, -16, (style | WS_POPUP) as isize);
        SetWindowLongPtrW(window, -20, (extended & !WS_EX_WINDOWEDGE) as isize);
        SetWindowPos(window, 0, 0, 0, 0, 0, KEEP_IN_PLACE_AND_REDRAW_FRAME);
    }
}
