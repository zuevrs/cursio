//! Where a scene's sound reaches the computer's speaker.
//!
//! On a Mac it is the system's own sound service (`NSSound`: no framework to link and no crate, the class is in AppKit), given the bytes of a WAV file that was made in memory, as the tones of the
//! notifications are (`macos::play_tone`); a sound that is let go of the moment it starts is cut short, so the ones that play are held until they have ended. Where the machine has no such service nothing
//! is played and the window does not show the speaker. The offscreen build that scripts and pictures run has the speaker's button (a picture of the head shows it) and plays nothing; a window test reads
//! a record of what would have played in place of a speaker (`Recorder`).

use std::sync::Arc;

/// Where sound goes out. Every call is made on the window's thread.
pub trait Out {
    /// A short sound, once, at `volume` (0 to 1).
    fn play(&mut self, wav: &Arc<Vec<u8>>, volume: f32);
    /// A sound that goes round until it is ended, at `volume`; the handle to change or end it, or none where it could not be started.
    fn begin_loop(&mut self, wav: &Arc<Vec<u8>>, volume: f32) -> Option<u64>;
    fn set_volume(&mut self, handle: u64, volume: f32);
    fn end_loop(&mut self, handle: u64);
}

/// Whether this build shows the speaker at all: a Mac's window does, and so do a window test (with a record in place of a speaker, so what the button does can be read) and the offscreen build (which plays nothing).
pub fn available() -> bool {
    cfg!(any(target_os = "macos", test, feature = "offscreen"))
}

/// The way out that the machine has.
pub fn system() -> Box<dyn Out> {
    #[cfg(all(target_os = "macos", not(feature = "offscreen"), not(test)))]
    {
        Box::new(mac::Speaker::default())
    }
    #[cfg(not(all(target_os = "macos", not(feature = "offscreen"), not(test))))]
    {
        Box::new(Silent)
    }
}

/// A way out that plays nothing; a Mac's own window has the speaker instead, so it is not built there.
#[cfg(not(all(target_os = "macos", not(feature = "offscreen"), not(test))))]
#[derive(Default)]
pub struct Silent;

#[cfg(not(all(target_os = "macos", not(feature = "offscreen"), not(test))))]
impl Out for Silent {
    fn play(&mut self, _wav: &Arc<Vec<u8>>, _volume: f32) {}
    fn begin_loop(&mut self, _wav: &Arc<Vec<u8>>, _volume: f32) -> Option<u64> {
        None
    }
    fn set_volume(&mut self, _handle: u64, _volume: f32) {}
    fn end_loop(&mut self, _handle: u64) {}
}

#[cfg(all(target_os = "macos", not(feature = "offscreen"), not(test)))]
mod mac {
    use super::Out;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{msg_send, MainThreadMarker};
    use std::collections::{HashMap, VecDeque};
    use std::sync::Arc;

    /// How many short sounds are held while they play: they overlap, and a sound that is let go of is cut.
    const HELD: usize = 16;

    #[derive(Default)]
    pub struct Speaker {
        loops: HashMap<u64, Retained<AnyObject>>,
        once: VecDeque<Retained<AnyObject>>,
        next: u64,
    }

    /// A sound made of the bytes of a WAV file, playing at `volume` (and round and round where `looped`), or none where the system would not take the bytes (both classes are AppKit's and Foundation's own, and a window has them).
    fn started(wav: &[u8], volume: f32, looped: bool) -> Option<Retained<AnyObject>> {
        MainThreadMarker::new()?;
        if wav.is_empty() {
            return None;
        }
        let data_class = objc2::class!(NSData);
        let sound_class = objc2::class!(NSSound);
        // SAFETY: `+[NSData dataWithBytes:length:]` copies the bytes, so the slice is not kept; `-[NSSound initWithData:]` returns a retained sound or nil; `-setVolume:` takes a float and
        // `-setLoops:` a BOOL and both return nothing; `-play` returns a BOOL. All are called on the main thread, as AppKit wants, and the sound is kept by the caller while it plays.
        unsafe {
            let data: *mut AnyObject = msg_send![data_class, dataWithBytes: wav.as_ptr().cast::<std::ffi::c_void>(), length: wav.len()];
            if data.is_null() {
                return None;
            }
            let blank: objc2::rc::Allocated<AnyObject> = msg_send![sound_class, alloc];
            let sound: Option<Retained<AnyObject>> = msg_send![blank, initWithData: data];
            let sound = sound?;
            let _: () = msg_send![&*sound, setVolume: volume.clamp(0.0, 1.0)];
            if looped {
                let _: () = msg_send![&*sound, setLoops: Bool::new(true)];
            }
            let _: Bool = msg_send![&*sound, play];
            Some(sound)
        }
    }

    impl Out for Speaker {
        fn play(&mut self, wav: &Arc<Vec<u8>>, volume: f32) {
            if let Some(sound) = started(wav, volume, false) {
                self.once.push_back(sound);
                while self.once.len() > HELD {
                    self.once.pop_front();
                }
            }
        }

        fn begin_loop(&mut self, wav: &Arc<Vec<u8>>, volume: f32) -> Option<u64> {
            let sound = started(wav, volume, true)?;
            self.next += 1;
            self.loops.insert(self.next, sound);
            Some(self.next)
        }

        fn set_volume(&mut self, handle: u64, volume: f32) {
            if let Some(sound) = self.loops.get(&handle) {
                // SAFETY: `-[NSSound setVolume:]` takes a float and returns nothing; it is called on the main thread with a sound that this holds.
                unsafe {
                    let _: () = msg_send![&**sound, setVolume: volume.clamp(0.0, 1.0)];
                }
            }
        }

        fn end_loop(&mut self, handle: u64) {
            if let Some(sound) = self.loops.remove(&handle) {
                // SAFETY: `-[NSSound stop]` returns a BOOL; it is called on the main thread with a sound that this held, which is let go of after.
                unsafe {
                    let _: Bool = msg_send![&*sound, stop];
                }
            }
        }
    }

    impl Drop for Speaker {
        fn drop(&mut self) {
            let handles: Vec<u64> = self.loops.keys().copied().collect();
            for handle in handles {
                self.end_loop(handle);
            }
        }
    }
}

/// What a test's record of the speaker holds: each thing that was asked of it, in the order it was asked.
#[cfg(test)]
#[derive(Clone, Debug)]
pub enum Played {
    Once { wav: Arc<Vec<u8>>, volume: f32 },
    Begun { handle: u64, wav: Arc<Vec<u8>>, volume: f32 },
    Volume { handle: u64, volume: f32 },
    Ended { handle: u64 },
}

/// A way out that keeps a record in place of a speaker, which the test holds the other end of.
#[cfg(test)]
#[derive(Clone, Default)]
pub struct Recorder {
    pub played: std::rc::Rc<std::cell::RefCell<Vec<Played>>>,
    next: std::rc::Rc<std::cell::Cell<u64>>,
}

#[cfg(test)]
impl Out for Recorder {
    fn play(&mut self, wav: &Arc<Vec<u8>>, volume: f32) {
        self.played.borrow_mut().push(Played::Once { wav: wav.clone(), volume });
    }
    fn begin_loop(&mut self, wav: &Arc<Vec<u8>>, volume: f32) -> Option<u64> {
        self.next.set(self.next.get() + 1);
        let handle = self.next.get();
        self.played.borrow_mut().push(Played::Begun { handle, wav: wav.clone(), volume });
        Some(handle)
    }
    fn set_volume(&mut self, handle: u64, volume: f32) {
        self.played.borrow_mut().push(Played::Volume { handle, volume });
    }
    fn end_loop(&mut self, handle: u64) {
        self.played.borrow_mut().push(Played::Ended { handle });
    }
}
