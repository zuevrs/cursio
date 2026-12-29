//! What the program holds, from the system's own count: how many files (handles, on Windows) it has open and how many threads it runs. A test that opens and closes
//! a thing many times asks it before and after, in a process of its own (the test runs itself again with `--exact`; `measure::alone` does that for a measurement that is
//! asked for, and a test is not `#[ignore]`d for it, because the number of tests that are ignored only goes down): nothing else runs there, so the counts are the work's. It
//! says numbers and no more: what holds them is not listed. (The tests of a thousand sessions of a window, and of the consoles of a pane, ask it.)

/// How many files the program has open and how many threads it runs, from the system's own count.
#[cfg(unix)]
pub fn counts() -> (usize, usize) {
    // SAFETY: only reads the program's own number.
    counts_of(unsafe { libc::getpid() } as u32)
}

/// The same for the program that has the number `number`, which a test that runs a program of its own (the session server) asks of it from outside: where the
/// system will not say (the program is gone, or is not the person's) a count is 0.
#[cfg(target_os = "macos")]
pub fn counts_of(number: u32) -> (usize, usize) {
    // SAFETY: plain system calls on a program's number, with buffers of the size that is said; a count that cannot be had is 0.
    unsafe {
        let pid = number as libc::pid_t;
        let size = std::mem::size_of::<libc::proc_fdinfo>();
        let wanted = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0);
        let room = (wanted.max(0) as usize) / size + 16;
        let mut files: Vec<libc::proc_fdinfo> = vec![std::mem::zeroed(); room];
        let got = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, files.as_mut_ptr().cast(), (room * size) as libc::c_int);
        let mut task: libc::proc_taskinfo = std::mem::zeroed();
        let task_size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
        let had = libc::proc_pidinfo(pid, libc::PROC_PIDTASKINFO, 0, (&raw mut task).cast(), task_size);
        ((got.max(0) as usize) / size, if had == task_size { task.pti_threadnum.max(0) as usize } else { 0 })
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn counts_of(number: u32) -> (usize, usize) {
    let files = std::fs::read_dir(format!("/proc/{number}/fd")).map(|dir| dir.count()).unwrap_or(0);
    let threads = std::fs::read_dir(format!("/proc/{number}/task")).map(|dir| dir.count()).unwrap_or(0);
    (files, threads)
}

/// How many bytes of memory the program that has the number `number` holds in the machine's memory now, from the system's own count: what a test that makes a program of its own
/// (the session server) read a great deal looks at, to see that it does not keep it. 0 where the system will not say.
#[cfg(target_os = "macos")]
pub fn resident_of(number: u32) -> u64 {
    // SAFETY: a plain system call on a program's number, with a buffer of the size that is said.
    unsafe {
        let mut task: libc::proc_taskinfo = std::mem::zeroed();
        let task_size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
        let had = libc::proc_pidinfo(number as libc::pid_t, libc::PROC_PIDTASKINFO, 0, (&raw mut task).cast(), task_size);
        if had == task_size { task.pti_resident_size } else { 0 }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn resident_of(number: u32) -> u64 {
    // SAFETY: only asks for the size of a page.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(0) as u64;
    let pages = std::fs::read_to_string(format!("/proc/{number}/statm")).ok().and_then(|text| text.split_whitespace().nth(1).and_then(|word| word.parse::<u64>().ok()));
    pages.unwrap_or(0) * page
}

/// The same on Windows: the handles the program holds (a socket is one, as a file is) from the system's count, and the threads of the program
/// from the snapshot that the system takes of every thread there is.
#[cfg(windows)]
pub fn counts() -> (usize, usize) {
    counts_of(std::process::id())
}

/// The same for the program that has the number `number`, which a test that runs a program of its own (the session server) asks of it from outside: where the
/// system will not say (the program is gone, or is not the person's) a count is 0.
#[cfg(windows)]
pub fn counts_of(number: u32) -> (usize, usize) {
    use std::ffi::c_void;
    #[repr(C)]
    struct ThreadEntry {
        size: u32,
        usage: u32,
        thread: u32,
        owner: u32,
        base_priority: i32,
        delta_priority: i32,
        flags: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn OpenProcess(access: u32, inherit: i32, number: u32) -> *mut c_void;
        fn GetProcessHandleCount(process: *mut c_void, count: *mut u32) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> *mut c_void;
        fn Thread32First(snapshot: *mut c_void, entry: *mut ThreadEntry) -> i32;
        fn Thread32Next(snapshot: *mut c_void, entry: *mut ThreadEntry) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    const SNAPSHOT_OF_THREADS: u32 = 0x4;
    const QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    // SAFETY: plain system calls on a program's number, with an entry of the size that is said; a count that cannot be had is 0, and what is opened is closed.
    unsafe {
        let mut handles = 0_u32;
        let mut files = 0;
        if number == std::process::id() {
            if GetProcessHandleCount(GetCurrentProcess(), &mut handles) != 0 {
                files = handles as usize;
            }
        } else {
            let process = OpenProcess(QUERY_LIMITED_INFORMATION, 0, number);
            if !process.is_null() {
                if GetProcessHandleCount(process, &mut handles) != 0 {
                    files = handles as usize;
                }
                CloseHandle(process);
            }
        }
        let mut threads = 0;
        let snapshot = CreateToolhelp32Snapshot(SNAPSHOT_OF_THREADS, 0);
        if snapshot as usize != usize::MAX {
            let size = size_of::<ThreadEntry>() as u32;
            let mut entry = ThreadEntry { size, usage: 0, thread: 0, owner: 0, base_priority: 0, delta_priority: 0, flags: 0 };
            let mut more = Thread32First(snapshot, &mut entry) != 0;
            while more {
                if entry.owner == number {
                    threads += 1;
                }
                entry.size = size;
                more = Thread32Next(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
        }
        (files, threads)
    }
}
