//! Whether the window of a test says and reads its keys as a PC's. A test of the window is a Mac's on every system (it presses `cmd-t` and pins what the table says of it); a test that
//! asks for a PC's words or keys says so for the while its body runs (`as_a_pc`), and `os_words::windows_keys` answers from here in a test build.

std::thread_local! {
    /// Whether the window of this test thread says and reads its keys as a PC's: no, until `as_a_pc` says so for the while that a body runs.
    static AS_A_PC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this test thread is saying its keys as a PC's right now.
pub fn says_pc() -> bool {
    AS_A_PC.with(std::cell::Cell::get)
}

/// Runs `body` as the window of a PC would: while it runs, `windows_keys` answers yes on this thread, so the hints, the tooltips, the lines of the settings and the keys that a
/// handler reads are the PC's on every system, and a test of the window can press a PC's key and read a PC's words. The window's other tests stay a Mac's: the flag is this
/// thread's and goes back to what it was when the body ends or fails.
pub fn as_a_pc<R>(body: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            AS_A_PC.with(|flag| flag.set(self.0));
        }
    }
    let _back = Back(AS_A_PC.with(|flag| flag.replace(true)));
    body()
}
