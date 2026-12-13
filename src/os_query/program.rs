//! Which program a number is, when it began, and the end of it by that.

use super::{FileTime, Handle};
use std::io;
use std::os::windows::ffi::OsStringExt as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::PathBuf;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn GetProcessTimes(process: Handle, created: *mut FileTime, exited: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn QueryFullProcessImageNameW(process: Handle, flags: u32, name: *mut u16, size: *mut u32) -> i32;
    fn WaitForSingleObject(object: Handle, milliseconds: u32) -> u32;
    fn TerminateProcess(process: Handle, code: u32) -> i32;
}

/// `PROCESS_TERMINATE`: the right to end a program.
const TERMINATE: u32 = 0x0000_0001;
/// `PROCESS_QUERY_LIMITED_INFORMATION`: the right to ask when a program began and which file it runs, which the system gives for a program of another user too.
const QUERY_LIMITED: u32 = 0x0000_1000;
/// `SYNCHRONIZE`: the right to wait for a program, which is how it is told whether the program has ended.
const SYNCHRONIZE: u32 = 0x0010_0000;
/// What `WaitForSingleObject` says of a program that has not ended, when it is given no time to wait.
const WAIT_TIMEOUT: u32 = 0x0000_0102;
/// `ERROR_INVALID_PARAMETER`: what `OpenProcess` says of a number that no program has.
const INVALID_PARAMETER: i32 = 87;
/// The exit code of a program that is ended here: the one that `Child::kill` gives.
const ENDED_WITH: u32 = 1;

/// A program that runs: when it began, in the ticks of 100 nanoseconds that Windows counts from 1601 (what `FILETIME` is), and the file that it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub began: u64,
    pub file: PathBuf,
}

/// The program that has the number `pid` now, none where there is none or the system will not say.
pub fn program_of(pid: u32) -> Option<Program> {
    let process = open(pid, QUERY_LIMITED).ok()?;
    Some(Program { began: began_of(&process)?, file: file_of(&process)? })
}

/// Whether the program that has the number `pid` is the one that began at `began` and has not ended: a number is given to another program once the one that had it is gone.
pub fn runs_since(pid: u32, began: u64) -> bool {
    open(pid, QUERY_LIMITED | SYNCHRONIZE).is_ok_and(|process| began_of(&process) == Some(began) && still_runs(&process))
}

/// Ends the program `pid` if it is the one that began at `began` (`Program::began`), by the handle that was checked and not by the number, which another program may have been given in the meantime. `Ok(true)` says that it was
/// told to end; `Ok(false)` that no program of that number began then or it has ended, and nothing was touched; the error is the system's refusal.
pub fn end_program_since(pid: u32, began: u64) -> io::Result<bool> {
    let process = match open(pid, TERMINATE | QUERY_LIMITED | SYNCHRONIZE) {
        Ok(process) => process,
        Err(error) if error.raw_os_error() == Some(INVALID_PARAMETER) => return Ok(false),
        Err(error) => return Err(error),
    };
    if began_of(&process) != Some(began) || !still_runs(&process) {
        return Ok(false);
    }
    // SAFETY: the handle is open, and it was opened with the right to end the program.
    if unsafe { TerminateProcess(process.as_raw_handle(), ENDED_WITH) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(true)
}

/// The program `pid` opened with `access`, closed when it is dropped.
fn open(pid: u32, access: u32) -> io::Result<OwnedHandle> {
    // SAFETY: a plain call that is given numbers and no memory of ours.
    let handle = unsafe { OpenProcess(access, 0, pid) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just opened, is ours alone, and is closed once, by the `OwnedHandle`.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// When the program that `process` is open on began, in ticks of 100 ns since 1601.
fn began_of(process: &OwnedHandle) -> Option<u64> {
    let (mut created, mut exited, mut kernel, mut user) = (FileTime::default(), FileTime::default(), FileTime::default(), FileTime::default());
    // SAFETY: the handle is open for the call, and the four times are memory of ours that the call fills in.
    let read = unsafe { GetProcessTimes(process.as_raw_handle(), &mut created, &mut exited, &mut kernel, &mut user) };
    (read != 0).then(|| created.ticks())
}

/// The file that the program that `process` is open on runs.
fn file_of(process: &OwnedHandle) -> Option<PathBuf> {
    let mut name = vec![0_u16; 32_768];
    let mut size = name.len() as u32;
    // SAFETY: the handle is open for the call, `name` has the room that `size` says, and the call writes the length of what it put there into `size`.
    let said = unsafe { QueryFullProcessImageNameW(process.as_raw_handle(), 0, name.as_mut_ptr(), &mut size) };
    (said != 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&name[..(size as usize).min(name.len())])))
}

/// Whether the program that `process` is open on has not ended. One that has ended and that someone holds open is still there to be asked after, and says so here.
fn still_runs(process: &OwnedHandle) -> bool {
    // SAFETY: the handle is open for the call.
    let waited = unsafe { WaitForSingleObject(process.as_raw_handle(), 0) };
    waited == WAIT_TIMEOUT
}

#[cfg(test)]
mod tests;
