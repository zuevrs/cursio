//! What Windows says of transparency, read and never written: the Transparency effects switch of Settings (a value of the person's own registry key that Windows keeps for it),
//! Battery saver (the power status) and high contrast (the system's parameter). The raw calls are declared here, as `os_time` and `os_identity` declare theirs, so that no crate
//! is added for three reads.

use super::{Display, windows_says};
use std::ffi::c_void;
use std::mem::size_of;

/// The person's own key of the colours and transparency of Windows.
const PERSONALIZE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
/// The value under it that the Transparency effects switch writes: 1 is on, 0 is off.
const ENABLE_TRANSPARENCY: &str = "EnableTransparency";

/// `HKEY_CURRENT_USER`, the predefined key that is the person's own (the constant is a sign-extended 32-bit number).
const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
/// `RRF_RT_REG_DWORD`: only a value that is a 32-bit number is read.
const RRF_RT_REG_DWORD: u32 = 0x10;
/// `SPI_GETHIGHCONTRAST`.
const SPI_GETHIGHCONTRAST: u32 = 0x42;
/// `HCF_HIGHCONTRASTON`: high contrast is on.
const HCF_HIGHCONTRASTON: u32 = 0x1;

/// `SYSTEM_POWER_STATUS`.
#[repr(C)]
#[derive(Default)]
struct PowerStatus {
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
    /// 1 while Battery saver is on.
    system_status_flag: u8,
    battery_life_time: u32,
    battery_full_life_time: u32,
}

/// `HIGHCONTRASTW`.
#[repr(C)]
struct HighContrast {
    size: u32,
    flags: u32,
    default_scheme: *mut u16,
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(key: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemPowerStatus(status: *mut PowerStatus) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SystemParametersInfoW(action: u32, size: u32, data: *mut c_void, update: u32) -> i32;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// The Transparency effects value as Windows keeps it, or `None` where there is none (Windows writes it only once the switch has been turned, so no value is on).
fn transparency_effects() -> Option<u32> {
    let (sub_key, value) = (wide(PERSONALIZE), wide(ENABLE_TRANSPARENCY));
    let mut data = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: both names are NUL-ended and outlive the call; `data` and `size` are valid for the four bytes that a 32-bit value is, and the call writes no more than `size` says;
    // the type is not asked for (null); the call only reads the registry.
    let status = unsafe { RegGetValueW(HKEY_CURRENT_USER, sub_key.as_ptr(), value.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), std::ptr::from_mut(&mut data).cast(), &mut size) };
    (status == 0).then_some(data)
}

/// Whether Battery saver is on.
fn battery_saver() -> bool {
    let mut status = PowerStatus::default();
    // SAFETY: `status` is a `SYSTEM_POWER_STATUS` as the call wants, valid for its whole size, and the call only fills it in.
    let read = unsafe { GetSystemPowerStatus(&mut status) };
    read != 0 && status.system_status_flag == 1
}

/// Whether high contrast is on.
fn high_contrast() -> bool {
    let mut contrast = HighContrast { size: size_of::<HighContrast>() as u32, flags: 0, default_scheme: std::ptr::null_mut() };
    // SAFETY: `contrast` is a `HIGHCONTRASTW` with its size set, as the action wants; the call fills in the flags and leaves the name of the scheme null where none is asked for,
    // and takes nothing from the caller (the update flags are 0: nothing is written).
    let read = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, contrast.size, std::ptr::from_mut(&mut contrast).cast(), 0) };
    read != 0 && contrast.flags & HCF_HIGHCONTRASTON != 0
}

/// What the system says now. A file named by `CURSIO_ACCESS_FILE` is what a look-only run is told instead: its words are the ones of `CURSIO_ACCESS` and it is read at every look (a
/// file that is not there says nothing is asked), so that the window's fall to solid and its way back can be seen without turning a switch of Windows.
pub(super) fn display() -> Display {
    if let Some(path) = std::env::var_os("CURSIO_ACCESS_FILE") {
        return super::display_of_words(&crate::os_fs::read_text(std::path::Path::new(&path)).unwrap_or_default());
    }
    windows_says(transparency_effects(), battery_saver(), high_contrast())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_a_file_that_a_windows_editor_saved_are_read_past_its_mark() {
        // A Windows editor, and PowerShell 5.1 told `-Encoding UTF8`, put the mark of the encoding in front of the first word: it is no part of the word (`os_fs::read_text`).
        let folder = crate::testkit::scratch::fresh("access-file-mark");
        let file = folder.join("access.txt");
        std::fs::write(&file, "\u{feff}reduce-transparency\r\nincrease-contrast\r\n").unwrap();
        // SAFETY: nothing else of this program's tests reads the name (the window asks for the file only outside a test), and it is taken off again before the test ends.
        unsafe { std::env::set_var("CURSIO_ACCESS_FILE", &file) };
        let said = display();
        // SAFETY: the same as in `set_var` above.
        unsafe { std::env::remove_var("CURSIO_ACCESS_FILE") };
        assert_eq!(said, Display { increase_contrast: true, reduce_transparency: true });
    }
}
