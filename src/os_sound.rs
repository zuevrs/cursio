//! A sound that the program holds in memory, played by the system's own sound service. On Windows that is `PlaySoundW` of `winmm`, which reads the
//! bytes of a WAV file from memory and plays them by itself while the program goes on: the tones of `notify::tone`, the same ones that the Mac plays
//! through `macos::play_tone`. They are heard at the system's own volume, so the person's mute and their volume mixer are the ones that rule them.
//! Nothing is written anywhere, and no file is read.

/// Plays `wav`, the bytes of a whole WAV file, and does not wait for it to end. A sound that is playing is cut off for it: the tones are short, and
/// the newest is the one that matters. The bytes are `'static` because the service reads them while it plays, long after this call has returned.
/// Whether the service took the sound.
#[cfg(all(windows, feature = "gui"))]
pub fn play(wav: &'static [u8]) -> bool {
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn PlaySoundW(sound: *const u8, module: isize, flags: u32) -> i32;
    }
    const SND_ASYNC: u32 = 0x0001;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_MEMORY: u32 = 0x0004;

    // SAFETY: with `SND_MEMORY` the first argument is the memory of the sound and the module is not used; `wav` lives for the whole run, which the
    // service needs, since it reads it at any time while the sound plays. `SND_NODEFAULT` keeps the system's own beep out of a sound it cannot play.
    unsafe { PlaySoundW(wav.as_ptr(), 0, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) != 0 }
}
