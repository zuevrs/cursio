//! The calls of Windows that make a key work from any program: `RegisterHotKey`, asked on a thread of its own. The system posts the press (`WM_HOTKEY`) to the queue of the thread that
//! registered the key, and the window's thread is GPUI's, which has no say in what is put on its queue; so this thread has a queue of its own and does nothing else. The rules (which
//! number is the key, what a refusal says, which callback a press calls) are `pc.rs`'s and are tried there with a recorder; this file is the system. The calls are declared here,
//! as `access/win32.rs` declares its own, so that no crate is added for them.

use super::pc::{Keys, Os};
use super::{Hotkey, Slot};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// `WM_USER`, and the message that tells the thread that a request is waiting.
const WM_USER: u32 = 0x0400;
const WM_APP: u32 = 0x8000;
/// What the system posts when a key that was registered is pressed: the number of the key is in `wparam`.
const WM_HOTKEY: u32 = 0x0312;
/// `PM_NOREMOVE`: look for a message without taking it.
const PM_NOREMOVE: u32 = 0;
/// How long a person's change of key waits for the thread: it answers at once, and a thread that is gone would never.
const ANSWER: Duration = Duration::from_secs(5);

#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}

/// `MSG`.
#[repr(C)]
#[derive(Default)]
struct Msg {
    hwnd: isize,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterHotKey(hwnd: isize, id: i32, modifiers: u32, key: u32) -> i32;
    fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
    fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
    fn PostThreadMessageW(thread: u32, message: u32, wparam: usize, lparam: isize) -> i32;
    fn GetKeyboardState(state: *mut u8) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn GetLastError() -> u32;
}

/// The system, as the rules of `pc.rs` ask it: the keys are tied to the queue of the thread that calls, which is why the calls are made on the thread of `run` and no other.
struct System;

impl Os for System {
    fn register(&mut self, id: i32, modifiers: u32, key: u32) -> Result<(), u32> {
        // SAFETY: the call takes numbers only; no window (0) ties the key to the queue of this thread.
        if unsafe { RegisterHotKey(0, id, modifiers, key) } != 0 {
            return Ok(());
        }
        // SAFETY: reads the error of the call just made, on this thread.
        Err(unsafe { GetLastError() })
    }

    fn unregister(&mut self, id: i32) {
        // SAFETY: the call takes numbers only; it is asked of the thread that registered the key.
        unsafe { UnregisterHotKey(0, id) };
    }
}

/// What the thread is asked, one at a time and in the order it is asked.
enum Request {
    Register { slot: Slot, hotkey: Hotkey, on_key: fn(bool), reply: Sender<Result<u64, String>> },
    Release { slot: Slot, which: u64 },
}

/// The thread that listens for keys: where to ask it, and what its queue is called.
struct Worker {
    thread: u32,
    requests: Mutex<Sender<Request>>,
}

impl Worker {
    /// Puts a request in the line and wakes the thread to take it.
    fn ask(&self, request: Request) -> Result<(), String> {
        let gone = || "the thread that listens for keys is gone".to_string();
        self.requests.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).send(request).map_err(|_| gone())?;
        // SAFETY: the call takes numbers only; the thread is the one that `run` made, and its queue is there (`run` makes it before it says its number).
        if unsafe { PostThreadMessageW(self.thread, WM_APP, 0, 0) } == 0 {
            return Err(gone());
        }
        Ok(())
    }
}

/// The one thread, made when the first key is asked for.
static WORKER: OnceLock<Result<Worker, String>> = OnceLock::new();

fn worker() -> Result<&'static Worker, String> {
    WORKER.get_or_init(start).as_ref().map_err(Clone::clone)
}

fn start() -> Result<Worker, String> {
    let (requests, line) = mpsc::channel();
    let (ready, started) = mpsc::channel();
    std::thread::Builder::new()
        .name("cursio-keys".to_string())
        .spawn(move || run(line, ready))
        .map_err(|error| tr_f!("the system would not listen for keys ({})", crate::io_words::why(&error)))?;
    let thread = started.recv_timeout(ANSWER).map_err(|_| tr!("the system would not listen for keys").to_string())?;
    Ok(Worker { thread, requests: Mutex::new(requests) })
}

/// The thread: makes its queue, says its number, and then does what it is asked and calls what a pressed key was registered with, until the program ends.
fn run(line: Receiver<Request>, ready: Sender<u32>) {
    let mut msg = Msg::default();
    // The queue of a thread is made by asking it for a message that is not there; only then can another thread post to it.
    // SAFETY: `msg` is a `MSG` as the call wants, valid for its whole size; nothing is taken from the queue.
    unsafe { PeekMessageW(&mut msg, 0, WM_USER, WM_USER, PM_NOREMOVE) };
    // SAFETY: the call takes nothing and gives the number of this thread.
    let _ = ready.send(unsafe { GetCurrentThreadId() });
    let mut keys = Keys::new(System);
    loop {
        // SAFETY: `msg` is a `MSG` as the call wants, valid for its whole size, and the call fills it in; no window (0) asks for what this thread is posted.
        let got = unsafe { GetMessageW(&mut msg, 0, 0, 0) };
        if got <= 0 {
            break;
        }
        match msg.message {
            WM_HOTKEY => {
                keys.pressed(msg.wparam);
            }
            WM_APP => {
                while let Ok(request) = line.try_recv() {
                    match request {
                        Request::Register { slot, hotkey, on_key, reply } => {
                            let _ = reply.send(keys.register(slot, hotkey, on_key));
                        }
                        Request::Release { slot, which } => keys.release(slot, which),
                    }
                }
            }
            _ => {}
        }
    }
}

/// A shortcut that is registered, until this is dropped.
pub struct Registration {
    slot: Slot,
    which: u64,
}

impl Drop for Registration {
    fn drop(&mut self) {
        if let Ok(worker) = worker() {
            let _ = worker.ask(Request::Release { slot: self.slot, which: self.which });
        }
    }
}

/// Asks the system to call `on_key` (on the thread that listens for keys, with `true`) whenever the combination is pressed, whoever has the keyboard. Windows says nothing of the key
/// coming up, so `on_key` is never called with `false`. The keys that a person is told of are in words: a key that another program holds is one.
pub fn register(slot: Slot, hotkey: Hotkey, on_key: fn(bool)) -> Result<Registration, String> {
    let worker = worker()?;
    let (reply, answer) = mpsc::channel();
    worker.ask(Request::Register { slot, hotkey, on_key, reply })?;
    match answer.recv_timeout(ANSWER) {
        Ok(Ok(which)) => Ok(Registration { slot, which }),
        Ok(Err(refused)) => Err(refused),
        Err(_) => Err(tr!("Windows did not answer").to_string()),
    }
}

/// The numbers of the keys that are down in the input state of the thread that asks (`GetKeyboardState`: the state that the messages it has taken so far set, which is the key that its window
/// is handling now and the keys held with it). Nothing is listened for and nothing of the keyboard of the person is kept: a call only reads.
#[cfg(not(test))]
pub(super) fn keys_down() -> Vec<u32> {
    keys_now()
}

/// A test does not go by the keyboard of the person who runs it: it says which keys are down (`key_place_tests::with_down`), and the call to the system is tried by a test of its own.
#[cfg(test)]
pub(super) fn keys_down() -> Vec<u32> {
    super::key_place_tests::pretended()
}

/// What the system says of the keys, as `keys_down` gives it.
pub(super) fn keys_now() -> Vec<u32> {
    let mut state = [0_u8; 256];
    // SAFETY: the state is 256 bytes, which is all that the call fills in.
    if unsafe { GetKeyboardState(state.as_mut_ptr()) } == 0 {
        return Vec::new();
    }
    (0..256_u32).filter(|key| state[*key as usize] & 0x80 != 0).collect()
}

/// The part that asks the system for keys, tried on the system for a moment (it needs no window and no permission, and what it holds ends with the test program).
#[cfg(test)]
mod system {
    use super::*;
    use crate::hotkey::parse;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    static PRESSES: AtomicUsize = AtomicUsize::new(0);

    fn counted(down: bool) {
        if down {
            PRESSES.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn nothing(_: bool) {}

    /// The system is told that the key with this number was pressed, as it tells the thread when a person presses it, and the call is waited for.
    fn press(slot: Slot) -> bool {
        let before = PRESSES.load(Ordering::SeqCst);
        let thread = worker().expect("the thread is there once a key was registered").thread;
        // SAFETY: the call takes numbers only; the thread has its queue.
        assert_ne!(unsafe { PostThreadMessageW(thread, WM_HOTKEY, slot as usize, 0) }, 0);
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
        while Instant::now() < until {
            if PRESSES.load(Ordering::SeqCst) > before {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn a_key_is_the_systems_until_it_is_let_go_of_and_another_program_holding_it_is_told_in_words() {
        // F19 with three modifiers is a combination nobody has.
        let key = parse("ctrl-alt-shift-f19").unwrap();
        let first = register(Slot::Window, key, counted).expect("the key is free");
        // The system tells a second ask for the same keys, from this same program, as it tells one from another program: the keys are held.
        assert_eq!(register(Slot::Rail, key, nothing).err(), Some("another program already uses that shortcut".to_string()));
        assert!(press(Slot::Window), "a press that the system posts calls what the key was registered with");
        drop(first);
        // Let go of, the keys are free again for whoever asks.
        let again = register(Slot::Rail, key, nothing).expect("it is free again once it was let go of");
        // Another key is had at the same time.
        let other = parse("ctrl-alt-shift-f18").unwrap();
        let second = register(Slot::NextWaiting, other, nothing).expect("another key is free");
        drop((again, second));
    }
}
