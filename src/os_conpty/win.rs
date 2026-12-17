//! The calls of the pseudo-console and of the job that holds a pane's programs, written out by hand (`windows-sys` is not a dependency of
//! Cursio, and this takes none): functions of `kernel32` that every program that makes a console of its own ends up with. Three of them
//! (`CreatePseudoConsole`, `ResizePseudoConsole`, `ClosePseudoConsole`) are not in a Windows older than 10 version 1809, so they are looked up
//! when first needed and the program can still start there; `probe` (and `cursio doctor`) says what is missing instead of the program failing
//! to load.

use super::launch::launch_line;
use super::{close_apart, console_size, environment_block, settle, wide, Output};
use std::ffi::{c_void, OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::ExitStatusExt as _;
use std::path::Path;
use std::process::ExitStatus;
use std::ptr;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

type Handle = *mut c_void;

/// `dwCreationFlags`: the process has a list of attributes (`STARTUPINFOEXW`), and its environment is given as 16-bit text.
const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
const CREATE_UNICODE_ENVIRONMENT: u32 = 0x0000_0400;
/// `dwCreationFlags`: the program is made but does not run until its thread is resumed, so that it can be put in its job before it has started
/// anything of its own.
const CREATE_SUSPENDED: u32 = 0x0000_0004;
/// `JOBOBJECTINFOCLASS`: the limits of a job, with the ones that are about the memory of its programs.
const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
/// `JOBOBJECTINFOCLASS`: what the job has counted, among it how many programs run in it.
const JOB_OBJECT_BASIC_ACCOUNTING_INFORMATION: i32 = 1;
/// `JOBOBJECTINFOCLASS`: the numbers of the programs that run in the job.
const JOB_OBJECT_BASIC_PROCESS_ID_LIST: i32 = 3;
/// `ERROR_MORE_DATA`: the room that was given for a list is less than what the list has.
const ERROR_MORE_DATA: i32 = 234;
/// `LimitFlags`: the programs of a job are ended when the last handle to the job is closed, by whatever means (Cursio's own end among them: the
/// system closes the handles of a program that has crashed).
const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;
/// What `ResumeThread` answers when it could not.
const RESUME_FAILED: u32 = u32::MAX;
/// `STARTUPINFOW::dwFlags`: the standard handles in the startup info are the program's own. They are left empty, and that is what keeps a
/// program from being given the ones that this program has (a file or a pipe that its output went to): the console gives it its own.
const STARTF_USESTDHANDLES: u32 = 0x0000_0100;
/// The attribute that makes a process's console the pseudo-console whose handle is its value.
const PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE: usize = 0x0002_0016;
const WAIT_OBJECT_0: u32 = 0;
#[cfg(test)]
const WAIT_TIMEOUT: u32 = 0x0000_0102;
const INFINITE: u32 = 0xFFFF_FFFF;
/// The code that a program is left with when it is ended from outside: the one a shell shows for a program that a Unix ended with SIGKILL
/// (128 + 9), so that the words of the windows are the same on both.
pub(crate) const KILLED: u32 = 137;

/// A position or size on a console, in cells (`COORD`): passed by value.
#[repr(C)]
#[derive(Clone, Copy)]
struct Coord {
    x: i16,
    y: i16,
}

#[repr(C)]
struct StartupInfoW {
    cb: u32,
    reserved: *mut u16,
    desktop: *mut u16,
    title: *mut u16,
    x: u32,
    y: u32,
    x_size: u32,
    y_size: u32,
    x_count_chars: u32,
    y_count_chars: u32,
    fill_attribute: u32,
    flags: u32,
    show_window: u16,
    reserved2_size: u16,
    reserved2: *mut u8,
    std_input: Handle,
    std_output: Handle,
    std_error: Handle,
}

#[repr(C)]
struct StartupInfoExW {
    startup: StartupInfoW,
    attributes: *mut c_void,
}

#[repr(C)]
struct ProcessInformation {
    process: Handle,
    thread: Handle,
    process_id: u32,
    thread_id: u32,
}

/// `JOBOBJECT_BASIC_LIMIT_INFORMATION`: only the flags are used.
#[repr(C)]
struct JobBasicLimits {
    per_process_user_time: i64,
    per_job_user_time: i64,
    flags: u32,
    minimum_working_set: usize,
    maximum_working_set: usize,
    active_process_limit: u32,
    affinity: usize,
    priority_class: u32,
    scheduling_class: u32,
}

/// `JOBOBJECT_BASIC_ACCOUNTING_INFORMATION`: only the number of programs that run is read.
#[repr(C)]
struct JobAccounting {
    /// The four `LARGE_INTEGER` times (user and kernel, in all and in this period).
    times: [i64; 4],
    page_faults: u32,
    total: u32,
    active: u32,
    terminated: u32,
}

/// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`.
#[repr(C)]
struct JobExtendedLimits {
    basic: JobBasicLimits,
    /// `IO_COUNTERS`: six counters of eight bytes.
    io: [u64; 6],
    process_memory_limit: usize,
    job_memory_limit: usize,
    peak_process_memory_used: usize,
    peak_job_memory_used: usize,
}

// The sizes that the system's own headers give, on a 64-bit Windows: a struct of the wrong shape would be read as garbage by the call that takes it.
#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(std::mem::size_of::<StartupInfoW>() == 104);
    assert!(std::mem::size_of::<StartupInfoExW>() == 112);
    assert!(std::mem::size_of::<ProcessInformation>() == 24);
    assert!(std::mem::size_of::<JobBasicLimits>() == 64);
    assert!(std::mem::size_of::<JobExtendedLimits>() == 144);
    assert!(std::mem::size_of::<JobAccounting>() == 48);
};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreatePipe(read: *mut Handle, write: *mut Handle, attributes: *const c_void, size: u32) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateProcessW(
        application: *const u16,
        command_line: *mut u16,
        process_attributes: *const c_void,
        thread_attributes: *const c_void,
        inherit_handles: i32,
        flags: u32,
        environment: *const c_void,
        current_directory: *const u16,
        startup: *const StartupInfoW,
        information: *mut ProcessInformation,
    ) -> i32;
    fn InitializeProcThreadAttributeList(list: *mut c_void, count: u32, flags: u32, size: *mut usize) -> i32;
    fn UpdateProcThreadAttribute(
        list: *mut c_void,
        flags: u32,
        attribute: usize,
        value: *const c_void,
        size: usize,
        previous: *mut c_void,
        return_size: *mut usize,
    ) -> i32;
    fn DeleteProcThreadAttributeList(list: *mut c_void);
    fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> Handle;
    fn SetInformationJobObject(job: Handle, class: i32, information: *const c_void, length: u32) -> i32;
    fn QueryInformationJobObject(job: Handle, class: i32, information: *mut c_void, length: u32, returned: *mut u32) -> i32;
    fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
    fn TerminateJobObject(job: Handle, code: u32) -> i32;
    fn ResumeThread(thread: Handle) -> u32;
    fn SetConsoleCtrlHandler(handler: *const c_void, add: i32) -> i32;
    fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
    fn GetExitCodeProcess(process: Handle, code: *mut u32) -> i32;
    fn TerminateProcess(process: Handle, code: u32) -> i32;
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn GetProcAddress(module: Handle, name: *const u8) -> *const c_void;
}

/// The handle of a pseudo-console (`HPCON`). It is a number that any thread may use; the calls on it are made one at a time
/// (`Shared::console` is a lock), and it is closed once.
#[derive(Clone, Copy)]
struct Hpc(Handle);

// SAFETY: a console handle is only a number to the threads that hold it; nothing is read or written through it from Rust.
unsafe impl Send for Hpc {}
// SAFETY: as above.
unsafe impl Sync for Hpc {}

/// The three functions of the pseudo-console, found in `kernel32` when the first console is made.
struct Api {
    create: unsafe extern "system" fn(Coord, Handle, Handle, u32, *mut Handle) -> i32,
    resize: unsafe extern "system" fn(Handle, Coord) -> i32,
    close: unsafe extern "system" fn(Handle),
}

fn api() -> io::Result<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(load_api)
        .as_ref()
        .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "a pseudo-console needs Windows 10 version 1809 or later"))
}

fn load_api() -> Option<Api> {
    let module: Vec<u16> = "kernel32.dll\0".encode_utf16().collect();
    // SAFETY: a NUL-terminated name; `kernel32` is in the address space of every process.
    let kernel = unsafe { GetModuleHandleW(module.as_ptr()) };
    if kernel.is_null() {
        return None;
    }
    // SAFETY: `name` is NUL-terminated and `kernel` is the module that was just found.
    let find = |name: &[u8]| unsafe { GetProcAddress(kernel, name.as_ptr()) };
    let (create, resize, close) = (find(b"CreatePseudoConsole\0"), find(b"ResizePseudoConsole\0"), find(b"ClosePseudoConsole\0"));
    if create.is_null() || resize.is_null() || close.is_null() {
        return None;
    }
    // SAFETY: these are the three documented signatures of those three names, which `Api` repeats.
    unsafe {
        Some(Api {
            create: std::mem::transmute::<*const c_void, unsafe extern "system" fn(Coord, Handle, Handle, u32, *mut Handle) -> i32>(create),
            resize: std::mem::transmute::<*const c_void, unsafe extern "system" fn(Handle, Coord) -> i32>(resize),
            close: std::mem::transmute::<*const c_void, unsafe extern "system" fn(Handle)>(close),
        })
    }
}

/// The error of a call that answers with an `HRESULT`: the system's own number when it is one that wraps a Windows error (`0x8007xxxx`).
fn hresult_error(code: i32) -> io::Error {
    let bits = code as u32;
    if bits >> 16 == 0x8007 {
        io::Error::from_raw_os_error((bits & 0xFFFF) as i32)
    } else {
        io::Error::other(format!("the system refused with 0x{bits:08x}"))
    }
}

/// An anonymous pipe: the end to read and the end to write. The system makes its handles not inheritable (no attributes are given), so no
/// program that is started later holds a copy of either.
fn pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
    let (mut read, mut write): (Handle, Handle) = (ptr::null_mut(), ptr::null_mut());
    // SAFETY: two out-pointers for the handles; no attributes, so they are not inherited.
    if unsafe { CreatePipe(&mut read, &mut write, ptr::null(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: both handles were just made, and nothing else owns them.
    Ok(unsafe { (OwnedHandle::from_raw_handle(read), OwnedHandle::from_raw_handle(write)) })
}

/// A console and the two ends of it that are Cursio's: the pipe that keys are written to, and the one that the screen is read from.
struct Raw {
    console: Hpc,
    input: File,
    output: File,
}

fn open_console(cols: u16, rows: u16) -> io::Result<Raw> {
    let api = api()?;
    let (cols, rows) = console_size(cols, rows);
    let (in_read, in_write) = pipe()?;
    let (out_read, out_write) = pipe()?;
    let mut console: Handle = ptr::null_mut();
    // No flags: what `os_conpty` says of the others (a resize quirk, the win32 input mode, passthrough) is what is known of them, and `resize_grid` counts on a resize that repaints from the top.
    // SAFETY: the two handles are open for the call, and the console keeps copies of its own; `console` is an out-pointer.
    let made = unsafe { (api.create)(Coord { x: cols, y: rows }, in_read.as_raw_handle(), out_write.as_raw_handle(), 0, &mut console) };
    if made < 0 {
        return Err(hresult_error(made));
    }
    // The console has its own copies of the two ends that are its: closing ours is what lets the pipes end when it does.
    drop(in_read);
    drop(out_write);
    Ok(Raw { console: Hpc(console), input: File::from(in_write), output: File::from(out_read) })
}

/// A list of one attribute for `CreateProcessW`: the console that the program is to have.
struct AttributeList {
    /// Eight bytes to an element, which is the alignment that the list needs.
    storage: Vec<u64>,
}

impl AttributeList {
    fn with_console(console: Hpc) -> io::Result<AttributeList> {
        let mut size = 0usize;
        // SAFETY: the first call only asks how big the list is; it fails, by design, with the size in `size`.
        unsafe { InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &mut size) };
        if size == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut list = AttributeList { storage: vec![0u64; size.div_ceil(8)] };
        // SAFETY: `storage` is at least `size` bytes and suitably aligned.
        if unsafe { InitializeProcThreadAttributeList(list.pointer(), 1, 0, &mut size) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the value of this attribute is the console handle itself, and its size is the size of a handle.
        let set = unsafe {
            UpdateProcThreadAttribute(
                list.pointer(),
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
                console.0 as *const c_void,
                std::mem::size_of::<Handle>(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if set == 0 {
            let error = io::Error::last_os_error();
            // SAFETY: the list was initialised above.
            unsafe { DeleteProcThreadAttributeList(list.pointer()) };
            list.storage.clear();
            return Err(error);
        }
        Ok(list)
    }

    fn pointer(&mut self) -> *mut c_void {
        self.storage.as_mut_ptr().cast()
    }
}

impl Drop for AttributeList {
    fn drop(&mut self) {
        if !self.storage.is_empty() {
            // SAFETY: the list was initialised and not deleted yet (`with_console` empties the storage when it deletes one itself).
            unsafe { DeleteProcThreadAttributeList(self.storage.as_mut_ptr().cast()) };
        }
    }
}

/// Reads what the console prints and hands it to the queue, as it comes, for as long as there is a console: a console that is closed while
/// nobody reads it must not hold up the one that closes it (see the top of `os_conpty`).
fn pump(mut screen: File, output: Arc<Output>) {
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        match screen.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => output.push(&buffer[..count]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    output.end();
}

/// Waits for the program to end and then, once the last of its output has come, closes the console: a console host does not end by itself
/// when its last program has, and the screen would never be read to its end (the pane would hang on a prompt that no program is at). It holds
/// the pane only weakly, so a pane that is dropped is not kept alive by it.
fn watch(process: OwnedHandle, shared: Weak<Shared>, output: Arc<Output>) {
    // SAFETY: a handle that this thread owns, waited on for as long as the program runs.
    unsafe { WaitForSingleObject(process.as_raw_handle(), INFINITE) };
    settle(&output, Duration::from_millis(80), Duration::from_millis(600));
    if let Some(shared) = shared.upgrade() {
        shared.end_console();
    }
}

/// What the handles of a pane share: the console, the pipe that keys go in at, the queue that the screen comes out of, the program, and the job
/// that the program and all it starts are in.
struct Shared {
    input: Option<File>,
    output: Arc<Output>,
    /// The console, until it is closed (once, by whoever comes first).
    console: Mutex<Option<Hpc>>,
    /// A second handle to the program, to end it by (the one that is waited on is the `Process`'s). It is put here once the program is made, which
    /// is after the console (a start that fails then lets go of the console and nothing else).
    process: OnceLock<OwnedHandle>,
    /// The job of the program, if one could be had: it ends what the program started, and it is closed with the pane (the last of its handles
    /// ends the programs that are left, `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`).
    job: OnceLock<OwnedHandle>,
}

impl Shared {
    fn new(raw: Raw) -> Arc<Shared> {
        let output = Arc::new(Output::new());
        let reader = Arc::clone(&output);
        let Raw { console, input, output: screen } = raw;
        let shared = Arc::new(Shared {
            input: Some(input),
            output,
            console: Mutex::new(Some(console)),
            process: OnceLock::new(),
            job: OnceLock::new(),
        });
        if std::thread::Builder::new().name("conpty reader".into()).spawn(move || pump(screen, reader)).is_err() {
            // Without the reader nothing can be said to have come; the queue says that the screen has ended.
            shared.output.end();
        }
        shared
    }

    /// Closes the console without ever waiting for it, if it is not closed yet.
    fn end_console(&self) {
        let taken = super::lock(&self.console).take();
        if let (Some(console), Ok(api)) = (taken, api()) {
            close_apart("conpty close", move || {
                // The whole of `console` is taken in, and not its field: the handle on its own is not `Send`.
                let console = console;
                // SAFETY: the handle was made by `CreatePseudoConsole` and is closed only here, once.
                unsafe { (api.close)(console.0) };
            });
        }
    }

    /// Ends the program and everything that it started that is still there: the job first, and then the program on its own, which is all there
    /// is to end where no job could be had.
    fn kill(&self) {
        if let Some(job) = self.job.get() {
            let _ = terminate_job(job, KILLED);
        }
        if let Some(process) = self.process.get() {
            // A program that has gone already refuses, which is what was wanted.
            let _ = terminate(process);
        }
    }
}

impl Drop for Shared {
    /// The last handle of a pane is gone: the program is ended, what is still on its way is thrown away, and the console is closed on a
    /// thread of its own, so that the one who lets go of a pane never waits for it.
    fn drop(&mut self) {
        self.output.discard();
        self.kill();
        self.end_console();
    }
}

fn terminate(process: &OwnedHandle) -> io::Result<()> {
    // SAFETY: a process handle that is open for the call.
    if unsafe { TerminateProcess(process.as_raw_handle(), KILLED) } == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// A job for the programs of one pane, or of a group that a caller holds to itself (`os_process::guard_group`): every program in it, and every one
/// that those start, is ended when the last handle to the job is closed. (`TerminateProcess` ends one program: what it started goes on, with no parent,
/// and a shell that is closed with a build in it would leave the build running.)
pub(crate) fn make_job() -> io::Result<OwnedHandle> {
    // SAFETY: no attributes and no name: a job of this program's own, that no other can open.
    let job = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
    if job.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just made and nothing else owns it.
    let job = unsafe { OwnedHandle::from_raw_handle(job) };
    // SAFETY: all-zero is a valid value of this struct of plain numbers (no limit but the one that is set next).
    let mut limits: JobExtendedLimits = unsafe { std::mem::zeroed() };
    limits.basic.flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: `limits` is a `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` of the size that is given; the job handle is open.
    let set = unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
            (&raw const limits).cast(),
            std::mem::size_of::<JobExtendedLimits>() as u32,
        )
    };
    if set == 0 { Err(io::Error::last_os_error()) } else { Ok(job) }
}

/// Puts a program in a job, with everything that it starts from then on. The program's handle is to have the rights to end it and to set its quota.
pub(crate) fn assign_to_job(job: &OwnedHandle, process: &OwnedHandle) -> io::Result<()> {
    // SAFETY: two handles that are open for the call.
    if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process.as_raw_handle()) } == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// Ends every program that is in a job, each with `code` for the way it ended. A job with none left refuses, which is what was wanted.
pub(crate) fn terminate_job(job: &OwnedHandle, code: u32) -> io::Result<()> {
    // SAFETY: a job handle that is open for the call.
    if unsafe { TerminateJobObject(job.as_raw_handle(), code) } == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// How many programs of a job still run (the ones that began in it, and every one that those started, and have not ended): none when the system cannot say.
pub(crate) fn job_runs(job: &OwnedHandle) -> Option<u32> {
    // SAFETY: all-zero is a valid value of this struct of plain numbers.
    let mut counts: JobAccounting = unsafe { std::mem::zeroed() };
    // SAFETY: `counts` is a `JOBOBJECT_BASIC_ACCOUNTING_INFORMATION` of the size that is given; the job handle is open; no length is asked back.
    let asked = unsafe {
        QueryInformationJobObject(
            job.as_raw_handle(),
            JOB_OBJECT_BASIC_ACCOUNTING_INFORMATION,
            (&raw mut counts).cast(),
            std::mem::size_of::<JobAccounting>() as u32,
            ptr::null_mut(),
        )
    };
    (asked != 0).then_some(counts.active)
}

/// The numbers of the programs that run in a job (the ones that began in it, and every one that those started, and have not ended), whatever became of the program that started each: none
/// where the system cannot say. The system gives `JOBOBJECT_BASIC_PROCESS_ID_LIST`: two counts of four bytes (the programs that are in the job, and how many of them are in the list) and then
/// the numbers, each of a pointer's size, in as much room as is given; a job that has more than there is room for is refused, with the count that it has, and is asked again with room for them.
pub(crate) fn job_pids(job: &OwnedHandle) -> Option<Vec<u32>> {
    // The two counts take eight bytes, which are one word of a pointer's size where that is eight bytes, and two where it is four.
    let header = 8 / std::mem::size_of::<usize>();
    let mut room = 64_usize;
    for _ in 0..4 {
        let mut words = vec![0_usize; header + room];
        // SAFETY: `words` is as long as the length that is given, and the call writes no more than that; the job handle is open; no length is asked back.
        let asked = unsafe {
            QueryInformationJobObject(
                job.as_raw_handle(),
                JOB_OBJECT_BASIC_PROCESS_ID_LIST,
                words.as_mut_ptr().cast(),
                (words.len() * std::mem::size_of::<usize>()) as u32,
                ptr::null_mut(),
            )
        };
        let failure = (asked == 0).then(io::Error::last_os_error);
        let counts = words.as_ptr().cast::<u32>();
        // SAFETY: the buffer begins with the two counts, four bytes each, and is aligned for them; it is never shorter than eight bytes.
        let (assigned, listed) = unsafe { (counts.read() as usize, counts.add(1).read() as usize) };
        match failure {
            None => return Some(words[header..].iter().take(listed.min(room)).filter_map(|number| u32::try_from(*number).ok()).collect()),
            Some(error) if error.raw_os_error() == Some(ERROR_MORE_DATA) => room = (room * 2).max(assigned + 16),
            Some(_) => return None,
        }
    }
    None
}

/// Takes off the one limit of a job that ends its programs when its last handle is closed: the programs that are in it go on when the job is let go of.
pub(crate) fn let_go_of_job(job: &OwnedHandle) -> io::Result<()> {
    // SAFETY: all-zero is a valid value of this struct of plain numbers: no limit at all.
    let limits: JobExtendedLimits = unsafe { std::mem::zeroed() };
    // SAFETY: `limits` is a `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` of the size that is given; the job handle is open.
    let set = unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
            (&raw const limits).cast(),
            std::mem::size_of::<JobExtendedLimits>() as u32,
        )
    };
    if set == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// The master end of a pane's pseudo-console, as the rest of the program holds it: what a `File` is on a Unix. It reads (the screen), writes
/// (the keys), and is cloned for the thread that reads and the one that types, and the console is closed and the program ended when the last
/// clone is gone.
pub struct WinPtyHandle {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for WinPtyHandle {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("WinPtyHandle").finish_non_exhaustive()
    }
}

impl WinPtyHandle {
    /// A handle with no console behind it, for the test that seats a pane without starting a program (`server::test_master`): a read ends at
    /// once and a write goes nowhere, as with `/dev/null`.
    #[cfg(test)]
    pub fn none() -> WinPtyHandle {
        let shared = Arc::new(Shared {
            input: None,
            output: Arc::new(Output::ended()),
            console: Mutex::new(None),
            process: OnceLock::new(),
            job: OnceLock::new(),
        });
        WinPtyHandle { shared }
    }

    /// A second handle to the same pane, which the server gives to the thread that reads and to the one that types, as it does with a `File`.
    pub fn try_clone(&self) -> io::Result<WinPtyHandle> {
        Ok(WinPtyHandle { shared: Arc::clone(&self.shared) })
    }

    /// Tells the console that the pane is now `cols` by `rows` cells, which the program on it is told in turn.
    pub fn resize(&self, cols: u16, rows: u16) -> io::Result<()> {
        let api = api()?;
        let (cols, rows) = console_size(cols, rows);
        let guard = super::lock(&self.shared.console);
        let Some(console) = *guard else {
            return Err(io::Error::new(io::ErrorKind::NotConnected, "the console is closed"));
        };
        // SAFETY: the handle is open: it is closed only by taking it out of the lock that is held here.
        let made = unsafe { (api.resize)(console.0, Coord { x: cols, y: rows }) };
        if made < 0 { Err(hresult_error(made)) } else { Ok(()) }
    }

    /// Hangs the pane up, as closing a terminal window does: the console is closed, which tells the programs on it that their window is gone,
    /// and what the screen still had is thrown away. It returns at once whatever the programs do with it.
    pub fn close(&self) {
        self.shared.output.discard();
        self.shared.end_console();
    }

    /// Ends the program of the pane, at once.
    pub fn kill(&self) {
        self.shared.kill();
    }

    /// Reads what the screen has given, waiting up to `timeout_ms` for it: `None` if nothing came, `Some(0)` if the screen has ended.
    pub fn read_timeout(&self, buffer: &mut [u8], timeout_ms: i32) -> Option<usize> {
        self.shared.output.read(buffer, Some(Duration::from_millis(timeout_ms.max(0) as u64)))
    }

    /// Waits until the program has begun to print and has stopped for a moment, which is when a shell is at its prompt, but at most `limit`.
    pub fn wait_for_output(&self, limit: Duration) {
        super::wait_for_first_output(&self.shared.output, Duration::from_millis(150), limit);
    }
}

impl Read for &WinPtyHandle {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        Ok(self.shared.output.read(buffer, None).unwrap_or(0))
    }
}

impl Read for WinPtyHandle {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        (&*self).read(buffer)
    }
}

impl Write for &WinPtyHandle {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match &self.shared.input {
            Some(input) => (&*input).write(bytes),
            None => Ok(bytes.len()),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Write for WinPtyHandle {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        (&*self).write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The program that a pane started, as the code that waits for it holds it: what `std::process::Child` is on a Unix, with the calls that
/// the server makes of one.
pub struct Process {
    handle: OwnedHandle,
    id: u32,
}

impl Process {
    pub fn id(&self) -> u32 {
        self.id
    }

    /// The exit status if the program has ended, without waiting. Only a test asks: the server waits (`wait`) and ends a pane through its console and job.
    #[cfg(test)]
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        // SAFETY: a process handle that is open for the call.
        match unsafe { WaitForSingleObject(self.handle.as_raw_handle(), 0) } {
            WAIT_OBJECT_0 => exit_status(&self.handle).map(Some),
            WAIT_TIMEOUT => Ok(None),
            _ => Err(io::Error::last_os_error()),
        }
    }

    /// Waits for the program to end, and says how.
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        // SAFETY: as above.
        match unsafe { WaitForSingleObject(self.handle.as_raw_handle(), INFINITE) } {
            WAIT_OBJECT_0 => exit_status(&self.handle),
            _ => Err(io::Error::last_os_error()),
        }
    }

    /// Ends the program (not what it started: that is the job of the pane). Only a test ends one alone.
    #[cfg(test)]
    pub fn kill(&mut self) -> io::Result<()> {
        if self.try_wait()?.is_some() { Ok(()) } else { terminate(&self.handle) }
    }
}

fn exit_status(process: &OwnedHandle) -> io::Result<ExitStatus> {
    let mut code = 0u32;
    // SAFETY: a process handle that is open for the call, and an out-pointer.
    if unsafe { GetExitCodeProcess(process.as_raw_handle(), &mut code) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(ExitStatus::from_raw(code))
}

/// Starts `program` with `arguments` on a pseudo-console of `cols` by `rows` cells, in `cwd` if given, with exactly `environment` (not the
/// environment of this program: the caller has made it). It gives the program and the master end of its console.
pub fn spawn(
    program: &str,
    arguments: &[String],
    cwd: Option<&Path>,
    environment: &[(OsString, OsString)],
    cols: u16,
    rows: u16,
) -> io::Result<(Process, WinPtyHandle)> {
    // The line comes first: a word that no line can hold is an error with no console made for it.
    let text = launch_line(program, arguments)?;
    let raw = open_console(cols, rows)?;
    let console = raw.console;
    // From here on the console belongs to `shared`: any way out of this function lets go of it, and that closes it without waiting.
    let shared = Shared::new(raw);
    let mut attributes = AttributeList::with_console(console)?;

    let mut line = wide(OsStr::new(&text));
    line.push(0);
    let pairs: Vec<(Vec<u16>, Vec<u16>)> = environment.iter().map(|(name, value)| (wide(name), wide(value))).collect();
    let block = environment_block(&pairs);
    let directory: Option<Vec<u16>> = cwd.map(|dir| {
        let mut text = wide(dir.as_os_str());
        text.push(0);
        text
    });

    // A program that was started with Ctrl-C ignored (a server is, by `CREATE_NEW_PROCESS_GROUP`) hands that on to every program that it starts, and
    // a pane that ignores the key that a person types to stop what runs in it is a pane that cannot be used: it is turned off for this program, which
    // has no console of its own to be sent the key by. (`CreateProcessW` takes the state from the one that calls it.)
    // SAFETY: a null handler with `FALSE` only restores the system's own handling of Ctrl-C for this program; no pointer is used.
    unsafe { SetConsoleCtrlHandler(ptr::null(), 0) };

    // SAFETY: all-zero is a valid `STARTUPINFOEXW` (null pointers, zero numbers); `cb` says which of the two sizes it is.
    let mut startup: StartupInfoExW = unsafe { std::mem::zeroed() };
    startup.startup.cb = std::mem::size_of::<StartupInfoExW>() as u32;
    // Without this a program whose parent has its output in a file or a pipe (a test run, the headless `doctor`) writes there, and not to
    // the console that it was made for; the three handles stay null, so the console gives it its own.
    startup.startup.flags = STARTF_USESTDHANDLES;
    startup.attributes = attributes.pointer();
    let mut information = ProcessInformation { process: ptr::null_mut(), thread: ptr::null_mut(), process_id: 0, thread_id: 0 };
    // SAFETY: the command line is a NUL-terminated buffer that this call may write to; the environment block ends with two NULs; the
    // directory is NUL-terminated or null; `startup` is a `STARTUPINFOEXW` whose list holds the console; no handle is inherited.
    let made = unsafe {
        CreateProcessW(
            ptr::null(),
            line.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED,
            block.as_ptr().cast(),
            directory.as_ref().map_or(ptr::null(), |text| text.as_ptr()),
            &startup.startup,
            &mut information,
        )
    };
    if made == 0 {
        return Err(io::Error::last_os_error());
    }
    drop(attributes);
    // SAFETY: both handles were just made and nothing else owns them.
    let (thread, process) = unsafe { (OwnedHandle::from_raw_handle(information.thread), OwnedHandle::from_raw_handle(information.process)) };

    // The program has not run a single instruction yet: it is put in its job before it does, so that nothing it starts is ever outside of it. A
    // job that cannot be had (an old Windows that does not nest them, a policy that forbids it) is no reason to refuse to start the program: it is
    // then ended alone, as `TerminateProcess` does.
    if let Ok(job) = make_job().and_then(|job| assign_to_job(&job, &process).map(|()| job)) {
        let _ = shared.job.set(job);
    }
    // From here on `shared` ends the program, which is what a failure to start it below needs: until then nothing else ever would, and it is held.
    let for_kill = process.try_clone().inspect_err(|_| {
        let _ = terminate(&process);
    })?;
    let _ = shared.process.set(for_kill);
    // SAFETY: the thread handle of the program that was just made, open.
    if unsafe { ResumeThread(thread.as_raw_handle()) } == RESUME_FAILED {
        // `shared` ends the program when it goes out of scope here.
        return Err(io::Error::last_os_error());
    }
    drop(thread);

    let for_watch = process.try_clone()?;
    let output = Arc::clone(&shared.output);
    let weak = Arc::downgrade(&shared);
    let watched = std::thread::Builder::new().name("conpty watch".into()).spawn(move || watch(for_watch, weak, output));
    if watched.is_err() {
        // Nothing would close the console when the program ends: close it at once instead of leaving a pane that never ends.
        let _ = terminate(&process);
        shared.end_console();
        return Err(io::Error::other("no thread to watch the program"));
    }
    Ok((Process { handle: process, id: information.process_id }, WinPtyHandle { shared }))
}

/// Whether a pseudo-console can be made here: one is made and closed at once, with no program in it. The words say what is wrong if it
/// cannot (`cursio doctor` prints them).
pub fn probe() -> Result<(), String> {
    match open_console(80, 24) {
        Ok(raw) => {
            drop(Shared::new(raw));
            Ok(())
        }
        Err(error) => Err(crate::io_words::why(&error)),
    }
}

/// Whether a job can be made to hold the programs of a pane: one is made and closed at once, with no program in it. The words say what is wrong
/// if it cannot (`cursio doctor` prints them).
pub fn probe_job() -> Result<(), String> {
    make_job().map(drop).map_err(|error| crate::io_words::why(&error))
}
