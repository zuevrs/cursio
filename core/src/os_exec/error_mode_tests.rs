//! What Windows is asked to do with a failure that no program answers for (`fail_with_a_code_and_no_window`): it is added to what the process
//! was given by the one that started it, and does not take its place.

#[cfg(windows)]
#[test]
fn the_mode_of_failure_is_added_to_the_mode_that_the_process_has_and_does_not_replace_it() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetErrorMode() -> u32;
        fn SetErrorMode(mode: u32) -> u32;
    }
    /// What a program that starts another asks for a crash of it: no window of the system's error reporting (`SEM_NOGPFAULTERRORBOX`).
    const SEM_NOGPFAULTERRORBOX: u32 = 0x0002;
    /// The two that `fail_with_a_code_and_no_window` asks (`SEM_FAILCRITICALERRORS` and `SEM_NOOPENFILEERRORBOX`).
    const ASKED: u32 = 0x0001 | 0x8000;

    // SAFETY: `GetErrorMode` takes nothing and gives the flags of this process; `SetErrorMode` takes flags by value and keeps no pointer.
    let before = unsafe { GetErrorMode() };
    // SAFETY: as above.
    unsafe { SetErrorMode(before | SEM_NOGPFAULTERRORBOX) };
    super::fail_with_a_code_and_no_window();
    // SAFETY: as above.
    let after = unsafe { GetErrorMode() };
    // The mode of the process that runs the tests is what it was.
    // SAFETY: as above.
    unsafe { SetErrorMode(before) };

    assert_eq!(after & ASKED, ASKED, "the two that were asked for are set");
    assert_eq!(after & SEM_NOGPFAULTERRORBOX, SEM_NOGPFAULTERRORBOX, "what the program that started this one had asked for is still asked");
}
