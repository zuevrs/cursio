//! The folder that a program of Windows works in, and the line that it was started with, as the block of its own process keeps them: the process environment block (`PEB`) says where the
//! parameters that the program was started with are, and they hold its current directory, which the program moves when it changes folder, and its command line. `cmd` and the bash of Git for Windows
//! move the directory with a `cd`, so a pane of a shell that says no folder of its own (a `cmd` with no `PROMPT` of ours, a bash that reads no script of ours, a program that a pane was started
//! with) is followed by it. PowerShell does not move it (the location of PowerShell is a place of its own provider's, and `Set-Location` leaves the folder of the process where it was), which is why
//! the server asks only of a shell that has said no folder (`watch_panes`). The command line is what Windows keeps in place of the list of words that a Unix gives: one text, as it was handed to
//! the program, which is what `adapters_prune` reads to know which folder of an adapter a program runs from.
//!
//! The block is read as the system lays it out, by the calls that are meant for it: `NtQueryInformationProcess` for where it is and `ReadProcessMemory` for what is in it, of a
//! program that this one may read (one of the same user that is not protected). Any call that is refused is no folder and no line.

use std::ffi::c_void;
use std::mem::MaybeUninit;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;

/// `PROCESS_QUERY_LIMITED_INFORMATION` and `PROCESS_VM_READ`: the rights to ask where the block is and to read it.
const READ_THE_BLOCK: u32 = 0x0000_1000 | 0x0000_0010;

/// `ProcessBasicInformation`, what `NtQueryInformationProcess` is asked for: it has the address of the block.
const BASIC_INFORMATION: u32 = 0;

/// Where in the block (`PEB`) the address of the parameters is, and where in the parameters (`RTL_USER_PROCESS_PARAMETERS`) the current directory and the command line are: the places in a
/// program of 64 bits, and in one of 32. The command line stands after the current directory (and the handle that is kept with it), the search path for libraries and the name of the program's file.
const PARAMETERS_AT: usize = if size_of::<usize>() == 8 { 0x20 } else { 0x10 };
const DIRECTORY_AT: usize = if size_of::<usize>() == 8 { 0x38 } else { 0x24 };
const COMMAND_LINE_AT: usize = if size_of::<usize>() == 8 { 0x70 } else { 0x40 };

/// The most letters of 16 bits that a folder or a command line is read with: a path of Windows has 32767 at most, and so has a command line.
const MOST_LETTERS: usize = 32_768;

/// `PROCESS_BASIC_INFORMATION`.
#[repr(C)]
struct Basic {
    status: i32,
    block: *mut c_void,
    affinity: usize,
    priority: i32,
    id: usize,
    parent: usize,
}

/// `UNICODE_STRING`: the length in bytes, the room in bytes, and where the letters are.
#[repr(C)]
#[derive(Clone, Copy)]
struct Letters {
    length: u16,
    room: u16,
    at: *mut u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, id: u32) -> *mut c_void;
    fn ReadProcessMemory(process: *mut c_void, at: *const c_void, into: *mut c_void, size: usize, got: *mut usize) -> i32;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationProcess(process: *mut c_void, what: u32, into: *mut c_void, size: u32, returned: *mut u32) -> i32;
}

/// A plain value of the program `process` at the address `at` of it: none where the system will not let it be read.
fn read<T: Copy>(process: *mut c_void, at: usize) -> Option<T> {
    let mut value = MaybeUninit::<T>::uninit();
    let mut got = 0_usize;
    // SAFETY: `value` has the room that the size says, the handle is open for the call, and an address that is not the program's is refused by the system and is no read.
    let read = unsafe { ReadProcessMemory(process, at as *const c_void, value.as_mut_ptr().cast(), size_of::<T>(), &mut got) };
    // SAFETY: the call wrote all the bytes of the value, which is a number or numbers (the types read here have no other kind of bit).
    (read != 0 && got == size_of::<T>()).then(|| unsafe { value.assume_init() })
}

/// The folder that the letters of a current directory spell, as the folder is written everywhere else: the block keeps a `\` at the end of it (`C:\Users\me\`), which a root keeps and no
/// other folder has. None for letters that are no path of a drive or of a share.
pub(super) fn folder_of(letters: &[u16]) -> Option<PathBuf> {
    let text = String::from_utf16(letters).ok()?;
    let bytes = text.as_bytes();
    let on_a_drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\';
    if !on_a_drive && !text.starts_with("\\\\") {
        return None;
    }
    let trimmed = text.trim_end_matches('\\');
    let folder = if on_a_drive && trimmed.len() == 2 { &text[..3] } else { trimmed };
    (!folder.is_empty()).then(|| PathBuf::from(folder))
}

/// The letters of the text that the parameters of the program `pid` keep `at` bytes from their start (a current directory, a command line): none for a program that is gone, one that this one
/// may not read (another user's, or a protected one), a block that is not laid out as it is here, and a text of no letters.
fn parameter_letters(pid: u32, at: usize) -> Option<Vec<u16>> {
    if pid == 0 {
        return None;
    }
    // SAFETY: a number and the rights to read; the system refuses what this one may not.
    let handle = unsafe { OpenProcess(READ_THE_BLOCK, 0, pid) };
    if handle.is_null() {
        return None;
    }
    // SAFETY: the handle was just opened and nothing else owns it.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    let process = handle.as_raw_handle();
    // SAFETY: all-zero is a valid `Basic`.
    let mut basic: Basic = unsafe { std::mem::zeroed() };
    let mut returned = 0_u32;
    // SAFETY: the handle is open for the call and `basic` has the size that is said.
    let status = unsafe { NtQueryInformationProcess(process, BASIC_INFORMATION, (&raw mut basic).cast(), size_of::<Basic>() as u32, &mut returned) };
    if status < 0 || basic.block.is_null() {
        return None;
    }
    let parameters: usize = read(process, basic.block as usize + PARAMETERS_AT)?;
    if parameters == 0 {
        return None;
    }
    let text: Letters = read(process, parameters + at)?;
    let count = usize::from(text.length) / 2;
    if count == 0 || count > MOST_LETTERS || text.at.is_null() {
        return None;
    }
    let mut letters = vec![0_u16; count];
    let mut got = 0_usize;
    // SAFETY: `letters` has the room for what is asked, the handle is open for the call, and an address that is not the program's is refused.
    let read = unsafe { ReadProcessMemory(process, text.at as *const c_void, letters.as_mut_ptr().cast(), count * 2, &mut got) };
    (read != 0 && got == count * 2).then_some(letters)
}

/// The folder that the program `pid` works in now, as its own block says it: none for a program that is gone, one that this one may not read (another user's, or a protected one), and a block
/// that is not laid out as it is here.
pub(super) fn of(pid: u32) -> Option<PathBuf> {
    folder_of(&parameter_letters(pid, DIRECTORY_AT)?)
}

/// The command line that the program `pid` was started with, as its own block keeps it: ONE text, as it was handed to the program (the name of the program as it was typed, then the rest, with
/// the quotes that a path with a space in it needs), where a Unix keeps a list of words. None where `of` says none, and for a program that was started with no line at all.
pub(super) fn command_line_of(pid: u32) -> Option<String> {
    Some(String::from_utf16_lossy(&parameter_letters(pid, COMMAND_LINE_AT)?))
}
