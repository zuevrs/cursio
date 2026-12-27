//! SAPI queues a single stream per output with purge-before-speak. A purge can
//! leave an end event behind, and an asynchronous failure can leave no event.
//! Only the stream returned by the latest successful Speak can finish here.

#[cfg(windows)]
use windows::Win32::Media::Speech::{ISpObjectToken, ISpObjectTokenCategory};

/// Open the installed category without creating missing keys.
///
/// # Safety
/// The caller must have entered COM on this thread.
#[cfg(windows)]
pub(crate) unsafe fn installed_category() -> windows::core::Result<ISpObjectTokenCategory> {
    use windows::Win32::Media::Speech::{SPCAT_VOICES, SpObjectTokenCategory};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::core::IUnknown;

    // SAFETY: the caller has entered COM. SPCAT_VOICES is a static string.
    unsafe {
        let category: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None::<&IUnknown>, CLSCTX_INPROC_SERVER)?;
        category.SetId(SPCAT_VOICES, false)?;
        Ok(category)
    }
}

/// A saved preference may identify an enumerated token. It cannot supply
/// a registry path for SAPI to open.
///
/// # Safety
/// The caller must have entered COM on this thread. The adapter must copy
/// and release each SAPI string with the COM allocator.
#[cfg(windows)]
pub(crate) unsafe fn token_of(id: &str, take: fn(windows::core::PWSTR) -> Option<String>) -> windows::core::Result<Option<ISpObjectToken>> {
    use windows::core::PCWSTR;

    // SAFETY: the caller has entered COM. The adapter copies and frees
    // each allocated token id on this same thread.
    unsafe {
        let category = installed_category()?;
        let tokens = category.EnumTokens(PCWSTR::null(), PCWSTR::null())?;
        let mut count = 0;
        tokens.GetCount(&mut count)?;
        for index in 0..count {
            let Ok(token) = tokens.Item(index) else { continue };
            if token.GetId().ok().and_then(take).as_deref() == Some(id) {
                return Ok(Some(token));
            }
        }
        Ok(None)
    }
}

#[derive(Default)]
pub(crate) struct Playback {
    active: Option<u32>,
    discard: bool,
}

struct Progress<E> {
    end: bool,
    last: u32,
    done: bool,
    result: Result<(), E>,
}

impl Playback {
    pub(crate) fn start(&mut self, stream: u32) {
        self.active = Some(stream);
    }

    pub(crate) fn purge(&mut self, success: bool) {
        self.active = None;
        self.discard |= !success;
    }

    pub(crate) fn discard(&self) -> bool {
        self.discard
    }

    /// The event and the status are separate COM reads. A previous result
    /// cannot certify completion of a replacement that is still running.
    fn poll<E>(&mut self, read: impl FnOnce(u32) -> Result<Progress<E>, E>) -> Option<(u32, Result<(), E>)> {
        let stream = self.active?;
        let result = match read(stream) {
            Err(error) => Err(error),
            Ok(status) if status.done && status.last == stream => status.result,
            Ok(status) if status.end => Ok(()),
            Ok(_) => return None,
        };
        self.active = None;
        Some((stream, result))
    }

    #[cfg(windows)]
    pub(crate) fn ended(&mut self, voice: &windows::Win32::Media::Speech::ISpVoice) -> Option<(u32, windows::core::Result<()>)> {
        use windows::Win32::Media::Speech::{SPEI_END_INPUT_STREAM, SPEVENT, SPRS_DONE, SPVOICESTATUS};

        self.poll(|stream| {
            let mut end = false;
            let mut events = [SPEVENT::default(); 8];
            loop {
                let mut count = 0;
                // SAFETY: only end events are subscribed, with no owned payload.
                // The caller owns the voice on this COM thread.
                unsafe { voice.GetEvents(events.len() as u32, events.as_mut_ptr(), &mut count)? };
                let batch = &events[..(count as usize).min(events.len())];
                end |= batch.iter().any(|event| event._bitfield & 0xffff == SPEI_END_INPUT_STREAM.0 && event.ulStreamNum == stream);
                if batch.len() < events.len() {
                    break;
                }
            }
            let mut status = SPVOICESTATUS::default();
            // SAFETY: the status lives through this call. No bookmark string is requested.
            unsafe { voice.GetStatus(&mut status, std::ptr::null_mut())? };
            Ok(Progress {
                end,
                last: status.ulLastStreamQueued,
                done: status.dwRunningState == SPRS_DONE.0 as u32,
                result: status.hrLastResult.ok(),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(last: u32) -> Result<Progress<()>, ()> {
        Ok(Progress { end: false, last, done: true, result: Ok(()) })
    }

    #[test]
    fn purge_and_late_poll_cannot_complete_a_replacement() {
        let mut output = Playback::default();
        output.start(u32::MAX);
        output.purge(true);
        assert_eq!(output.poll::<()>(|_| panic!("idle")), None);
        output.start(0);
        assert_eq!(output.poll(|_| done(u32::MAX)), None);
        assert_eq!(output.poll::<()>(|_| Err(())), Some((0, Err(()))));
        assert_eq!(output.poll(done), None);
        output.start(1);
        assert_eq!(output.poll(done), Some((1, Ok(()))));
    }

    #[test]
    fn failed_result_without_an_end_event_is_terminal_only_for_its_stream() {
        let mut output = Playback::default();
        output.start(81);
        let mut status = done(80).unwrap();
        status.result = Err(());
        assert_eq!(output.poll(|_| Ok(status)), None);
        let mut status = done(81).unwrap();
        status.result = Err(());
        assert_eq!(output.poll(|_| Ok(status)), Some((81, Err(()))));
        output.start(82);
        let mut running = done(82).unwrap();
        running.done = false;
        running.result = Err(());
        assert!(output.poll(|_| Ok(running)).is_none());
        assert_eq!(output.poll(done), Some((82, Ok(()))));
    }

    #[test]
    fn failed_purge_retires_only_its_output() {
        let mut left = Playback::default();
        let mut right = Playback::default();
        left.start(3);
        right.start(3);
        left.purge(false);
        assert!(left.discard());
        assert!(!right.discard());
        assert_eq!(right.poll(done), Some((3, Ok(()))));
    }
}
