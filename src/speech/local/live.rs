//! The recognizer on this computer, as a dictation has it: whether it can be had now (`access`), the engine that the app holds (`app_host`), and the ear that a press of the key opens (`open`).
//!
//! The sound of the microphone goes into a `Stream`, which hands it on at 16 kHz. An `ear::LocalEar` reads that, cuts it at the pauses of speech and has the engine program answer each piece while
//! the person is still speaking, and its words come through the same `Sink` as the system's, so that nothing that takes the system's takes anything new. What an ear is given to end is its own: a
//! stop closes the microphone and has the last piece answered before the end is told (the words that were being said when the key was let go are not cut short), a cancel closes it and ends the
//! program that is running, and an ear that is let go of closes it.
//!
//! Where this is chosen it is all there is: whatever stands in the way is told as it is (`says`), and the system's recognizer, which may send the voice to a server, is not asked in its place.
//! Nothing is fetched here and nothing is decided that the table of results (`catalogue`) and the pins (`pins`) do not say, so a computer that nothing was shown to work on has no way to listen
//! with it, and says so.

pub mod prewarm;

use super::audio::Cut;
use super::bundle_health::{BackendHealth, TranscriptTimes};
use super::catalogue::{Held, Platform, System};
use super::ear::{Fault, Listen, LocalEar};
use super::engine::{Host, Setup};
use super::pins::{self, Model};
use super::ready::{self, Look, Microphone, Need, ProgramLook, Readiness};
use super::says;
use super::store::{Standing, Store};
use super::stream::{self, Stream};
use crate::speech::{Access, Ear, Grant, Sink};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// What is asked of this computer to know whether the recognizer on it can be had: the same things that the card in Settings reads.
pub struct Here {
    pub platform: Platform,
    /// The folder of Cursio's own program, where the engine program is looked for.
    pub exe_dir: Option<PathBuf>,
    pub model: Model,
    pub store: Store,
    /// What a look at the program says, where a test is to say it itself; none looks at the disk.
    pub program: Option<ProgramLook>,
}

impl Here {
    /// This computer.
    pub fn real() -> Here {
        Here {
            platform: Platform::this(),
            exe_dir: std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)),
            model: pins::MODEL,
            store: Store::new(crate::config::data_dir().join("speech")),
            program: None,
        }
    }

    fn program(&self) -> ProgramLook {
        self.program.unwrap_or_else(|| {
            let path = self.exe_dir.as_deref().and_then(|dir| pins::program_path(dir, self.platform));
            ready::look_program(self.platform, path.as_deref())
        })
    }

    fn ask(&self, language: &str, standing: &Standing, microphone: Microphone) -> Readiness {
        ready::readiness(&Look {
            platform: self.platform,
            language,
            system: System::Unknown,
            program: self.program(),
            model: &self.model,
            standing,
            free: None,
            microphone,
            wants_local: true,
        })
    }
}

/// What stands between a person who chose the recognizer on this computer and a talk in `language`, the first thing and only that. The model's file is looked at last, and only where nothing before
/// it stands in the way: a computer that nothing was shown to work on, or that has no program for it, is told so with no look at what the person has on the disk.
pub fn readiness(here: &Here, language: &str, microphone: Microphone) -> Readiness {
    match here.ask(language, &Standing::Installed, microphone) {
        Readiness::Ready | Readiness::Needs(Need::Microphone(_)) => {}
        in_the_way => return in_the_way,
    }
    here.ask(language, &here.store.standing(&here.model), microphone)
}

/// Whether a talk in `language` can begin, as the system's recognizer says it: `Undecided` while the person has not been asked for the microphone (the only question that this asks of them: the
/// speech recognition of the system is not used, so it is not asked for), and where it cannot, the reason in words, which says what to do about it.
pub fn access(here: &Here, language: &str, microphone: Grant) -> Access {
    let heard = match microphone {
        Grant::Given | Grant::NotAsked => Microphone::Ready,
        Grant::Refused | Grant::Restricted => Microphone::Denied,
    };
    match readiness(here, language, heard) {
        Readiness::Ready if microphone == Grant::NotAsked => Access::Undecided,
        Readiness::Ready => Access::Ready,
        Readiness::Needs(need) => Access::Refused(says::need(&need, language).line),
        // It was chosen, so nothing is hidden: were it so, the reason is the one that the offer gives.
        Readiness::Hidden(held) => Access::Refused(says::need(&Need::NotOffered(held), language).line),
    }
}

use std::time::{Duration, Instant};

#[derive(Default)]
struct Cache {
    generation: u64,
    #[cfg(target_os = "macos")]
    device: Option<crate::speech::mic_priority::MacInput>,
    host: Option<Arc<Host>>,
    timeout: Option<Duration>,
    runtime: prewarm::RuntimeState,
    watching: bool,
    times: TranscriptTimes,
}

impl Cache {
    fn take_expired(&mut self, now: Instant) -> Option<Arc<Host>> {
        let timeout = self.timeout?;
        let host = self.host.as_ref()?;
        if host.backend() == super::engine::Backend::Cpu { self.runtime.record_gpu_failure(); }
        let active = Arc::strong_count(host) != 1 || host.busy();
        self.runtime.set_active(active, now);
        if !self.runtime.check_idle(now, timeout) { return None }
        self.times = self.times();
        self.host.take()
    }

    #[cfg(test)]
    fn expire(&mut self, now: Instant) -> bool {
        let Some(host) = self.take_expired(now) else { return false };
        host.shutdown();
        true
    }

    fn times(&self) -> TranscriptTimes {
        let Some(host) = &self.host else { return self.times };
        let latest = host.times();
        TranscriptTimes { cold_ms: latest.cold_ms.or(self.times.cold_ms), warm_ms: latest.warm_ms.or(self.times.warm_ms) }
    }

    #[cfg(target_os = "macos")]
    fn select_device(&mut self, device: crate::speech::mic_priority::MacInput) {
        if self.device.as_ref().is_some_and(|old| *old != device) { self.invalidate(); }
        self.device = Some(device);
    }

    fn invalidate(&mut self) {
        #[cfg(target_os = "macos")]
        { self.device = None; }
        self.generation = self.generation.wrapping_add(1);
        if let Some(host) = self.host.take() { host.retire(); }
        self.runtime.invalidate();
        self.times = TranscriptTimes::default();
    }

    fn watch(&mut self) {
        if self.watching || self.timeout.is_none() || self.host.is_none() { return }
        self.watching = std::thread::Builder::new().name("speech-idle".into()).spawn(|| loop {
            std::thread::sleep(Duration::from_millis(250));
            let mut cache = HOST.lock().unwrap_or_else(PoisonError::into_inner);
            let expired = cache.take_expired(Instant::now());
            if cache.timeout.is_none() || cache.host.is_none() {
                cache.watching = false;
                drop(cache);
                if let Some(host) = expired { host.shutdown(); }
                break
            }
        }).is_ok();
    }

    fn acquire(&mut self) -> Option<Arc<Host>> {
        self.runtime.set_active(self.host.is_some(), Instant::now());
        self.host.clone()
    }
}

static HOST: std::sync::LazyLock<Mutex<Cache>> = std::sync::LazyLock::new(Default::default);

pub fn set_idle(seconds: Option<u32>) {
    let mut cache = HOST.lock().unwrap_or_else(PoisonError::into_inner);
    cache.timeout = seconds.map(|s| Duration::from_secs(s.into()));
    cache.watch();
}

/// Check installed files and load only a resident-capable engine. No microphone or download.
pub fn prewarm(seconds: Option<u32>) {
    set_idle(seconds);
    if seconds == Some(0) || cfg!(feature = "offscreen") || !pins::staged(Platform::this(), pins::this_system()) { return }
    let generation = HOST.lock().unwrap_or_else(PoisonError::into_inner).generation;
    let _ = std::thread::Builder::new().name("speech-prewarm".into()).spawn(move || {
        let host = {
            let mut cache = HOST.lock().unwrap_or_else(PoisonError::into_inner);
            if cache.generation != generation { return }
            let Ok(host) = get_host(&mut cache) else { return };
            host
        };
        if host.prewarm().is_err() && host.state().is_none() {
            let mut cache = HOST.lock().unwrap_or_else(PoisonError::into_inner);
            if cache.host.as_ref().is_some_and(|h| Arc::ptr_eq(h, &host)) { cache.invalidate(); }
        }
    });
}

/// Read without acquiring the host or extending its idle lifetime.
pub fn health_snapshot() -> BackendHealth { diagnostics().0 }

pub(super) fn diagnostics() -> (BackendHealth, TranscriptTimes) {
    let mut cache = HOST.lock().unwrap_or_else(PoisonError::into_inner);
    if cache.host.as_ref().is_some_and(|host| host.backend() == super::engine::Backend::Cpu) {
        cache.runtime.record_gpu_failure();
    }
    let state = cache.host.as_ref().and_then(|host| host.state());
    (cache.runtime.snapshot(state), cache.times())
}

/// Replacing files for an unrelated store must not interrupt this capture.
pub(super) fn model_changed(path: &Path) {
    let mut cache = HOST.lock().unwrap_or_else(PoisonError::into_inner);
    if cache.host.as_ref().is_some_and(|host| host.setup().store.path(&host.setup().model) == path) {
        cache.invalidate();
    }
}

/// Forget the removed device or model, including outstanding requests.
pub fn invalidate() {
    HOST.lock().unwrap_or_else(PoisonError::into_inner).invalidate();
}

pub fn app_host() -> Result<Arc<Host>, String> {
    let mut held = HOST.lock().unwrap_or_else(PoisonError::into_inner);
    get_host(&mut held)
}

fn get_host(held: &mut Cache) -> Result<Arc<Host>, String> {
    if let Some(host) = held.acquire() { return Ok(host) }
    let exe_dir = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
    let data = crate::config::data_dir();
    let mut setup = exe_dir
        .and_then(|dir| Setup::staged(Platform::this(), &dir, Store::new(data.join("speech")), data.join("speech_work")))
        .ok_or_else(|| says::need(&Need::NotOffered(Held::NotStaged), "").line)?;
    setup.backend = held.runtime.backend();
    let host = Arc::new(Host::new(setup));
    held.runtime.set_active(true, Instant::now());
    held.host = Some(Arc::clone(&host));
    held.watch();
    Ok(host)
}

/// The engine of this app if one was built: what ends a second try that is going on, without building one for it.
pub fn held_host() -> Option<Arc<Host>> {
    HOST.lock().unwrap_or_else(PoisonError::into_inner).acquire()
}

/// An open microphone, as the system's glue gives it. It feeds the `Stream` that it was opened with until it is closed.
pub trait Mic {
    /// Closes it: nothing more comes from it. Closing it again is no harm.
    fn close(&self);
    /// The device stopped while the capture was still open.
    fn lost(&self) -> Option<String> {
        None
    }
}

/// The words for a fault of the ear, or for a stop that nobody is waiting for.
fn told(fault: &Fault, language: &str) -> String {
    says::fault(fault, language).map_or_else(|| tr!("It was stopped").to_string(), |said| said.line)
}

// SenseMic checks Ear::lost on each active ear after draining its events.
// Its driver then delivers Tick on this same thread. A different poll or a
// new capture must never inherit the old microphone's sample clock.
thread_local! {
    static POLLED: std::cell::Cell<Option<(Instant, std::sync::Weak<super::ear::SampleClock>)>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn take_clock(since: Instant, tick: Instant) -> Option<Arc<super::ear::SampleClock>> {
    let (polled, weak) = POLLED.take()?;
    let clock = weak.upgrade()?;
    (polled >= tick && clock.opened >= since).then_some(clock)
}

/// Opens the recognizer on this computer for a talk in `language`: `open_mic` opens the microphone and is given the stream that it feeds, and the ear reads that and has `host` answer each piece.
/// The microphone is opened first, so that where it will not open there is no capture to begin, and none that was running at the engine is ended for it.
pub fn open(host: Arc<Host>, language: &str, sink: Sink, open_mic: impl FnOnce(Stream) -> Result<Box<dyn Mic>, String>) -> Result<Box<dyn Ear>, String> {
    #[cfg(all(target_os = "macos", not(test)))]
    let host = {
        let input = crate::speech::mic_priority::MacInput::current(&crate::config::Config::load().0.voice.mic_priority);
        let mut cache = HOST.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(device) = input && cache.host.as_ref().is_some_and(|held| Arc::ptr_eq(held, &host)) {
            cache.select_device(device);
            get_host(&mut cache)?
        } else { host }
    };
    let (stream, reader) = stream::stream();
    let mic = open_mic(stream.clone())?;
    let spoken = language.to_string();
    let listen = Listen { language: language.to_string(), cut: Cut::default(), say: Box::new(move |fault| told(fault, &spoken)) };
    let owner = Arc::downgrade(&host);
    match LocalEar::start(host, Box::new(reader), listen, sink) {
        Ok(ear) => Ok(Box::new(Live { ear, mic, stream, owner })),
        Err(fault) => {
            mic.close();
            stream.close();
            Err(told(&fault, language))
        }
    }
}

/// A talk that is going on: the microphone, the stream that carries its sound, and the ear that reads it.
struct Live {
    owner: std::sync::Weak<Host>,
    ear: LocalEar,
    mic: Box<dyn Mic>,
    stream: Stream,
}

impl Live {
    /// The microphone is closed, and the ear is told that what the stream holds is the last of the sound.
    fn close_the_microphone(&self) {
        self.mic.close();
        self.stream.close();
    }
}

impl Ear for Live {
    fn lost(&self) -> Option<String> {
        let Some(why) = self.mic.lost() else {
            POLLED.set(Some((Instant::now(), self.ear.clock())));
            return None;
        };
        // A delayed device loss must not invalidate a newer capture's host.
        {
            let mut cache = HOST.lock().unwrap_or_else(PoisonError::into_inner);
            if cache.host.as_ref().is_some_and(|host| std::ptr::eq(Arc::as_ptr(host), self.owner.as_ptr())) {
                cache.invalidate();
            }
        }
        self.stream.lose(&why);
        self.mic.close();
        Some(why)
    }

    /// The microphone is closed and the ear reads what is left, has the last piece answered and says the words: they are not cut short by the key being let go.
    fn stop(&self) {
        self.close_the_microphone();
        self.ear.stop();
    }

    /// The microphone is closed, the program that is running is ended, and nothing is said after it.
    fn cancel(&self) {
        self.close_the_microphone();
        self.ear.cancel();
    }
}

impl Drop for Live {
    /// A talk that is let go of with its microphone open closes it (the ear cancels, unless it was told to stop and has its last words to say).
    fn drop(&mut self) {
        self.close_the_microphone();
    }
}

#[cfg(test)]
mod download_tests {
    use super::*;
    use crate::speech::local::{cancel::Cancel, fake_tests::{Act, Fake, model_bytes, model_of}, fetch::{self, Fault, Outcome}};
    use crate::testkit::scratch::Scratch;

    #[test]
    fn only_a_verified_download_requests_prewarm_after_resuming() {
        let scratch = Scratch::new("speech-resume-prewarm");
        let bytes = model_bytes(4096);
        let here = Here {
            platform: Platform::MacArm, exe_dir: None, model: model_of(&bytes),
            store: Store::new(scratch.path().join("speech")), program: Some(ProgramLook::Present),
        };
        let state = || readiness(&here, "ru-RU", Microphone::Ready);
        assert!(state().needs_download());
        let mut road = Fake::new(bytes, [Act::Cut(512, Fault::Incomplete), Act::Whole]);
        let mut run = || fetch::run(&here.store, &here.model, &mut road, &|_| None, 1_700_000_000, &mut |_| {}, &Cancel::new());
        let mut warmed = Vec::new();
        let interrupted = run();
        interrupted.prewarm_if_verified(Some(60), |idle| warmed.push(idle));
        assert!(warmed.is_empty());
        assert!(matches!(state(), Readiness::Needs(Need::Download { have: 512, .. })));
        let completed = run();
        assert_eq!(completed, Outcome::Installed);
        completed.prewarm_if_verified(Some(60), |idle| {
            assert_eq!(state(), Readiness::Ready);
            warmed.push(idle);
        });
        assert_eq!(warmed, [Some(60)]);
        assert_eq!(road.calls, [(false, 0), (true, 512)]);
    }

    #[test]
    fn a_cancelled_or_rejected_model_never_starts_prewarm() {
        for outcome in [Outcome::Stopped { kept: 512 }, Outcome::Changed, Outcome::Busy,
            Outcome::Damaged(crate::speech::local::verify::Wrong::Size { want: 512, got: 1 })]
        {
            outcome.prewarm_if_verified(None, |_| panic!("unexpected prewarm for {outcome:?}"));
        }
    }
}

#[cfg(test)]
mod tests {
    #![cfg(unix)]
    use super::*;
    use crate::speech::Heard;
    use crate::speech::local::engine::Trouble;
    use crate::speech::local::fake_tests::{model_bytes, model_of, quiet, tone};
    use crate::testkit::{scratch::Scratch, slack_for};
    use futures::channel::mpsc::{UnboundedReceiver, TryRecvError, unbounded};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    /// The counter of pieces is in a file, and each run of the stand-in engine says `piece N`.
    const COUNTS_PIECES: &str = r#"
while [ $# -gt 0 ]; do
  case "$1" in
    --batch) list="$2"; shift ;;
  esac
  shift
done
wav=$(head -n 1 "$list")
root="$(dirname "$list")/../.."
n=$(cat "$root/count.txt" 2>/dev/null || echo 0)
n=$((n + 1))
echo $n > "$root/count.txt"
"#;

    fn pieces() -> &'static str {
        "printf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"piece $n\\\"}\"\n"
    }

    /// A made-up engine over a made-up model: nothing real is run, and no microphone is touched.
    struct Rig {
        scratch: Scratch,
        host: Arc<Host>,
    }

    fn rig(engine: &str) -> Rig {
        let scratch = Scratch::new("speech_live");
        let root = scratch.create().to_path_buf();
        let bytes = model_bytes(4096);
        let model = model_of(&bytes);
        let store = Store::new(root.join("store"));
        store.make_dir(&model).expect("a folder");
        std::fs::write(store.path(&model), &bytes).expect("the model");
        std::fs::write(root.join("engine.sh"), format!("{COUNTS_PIECES}\n{engine}")).expect("the script");
        let host = Arc::new(Host::new(Setup::standing_in(&root.join("engine.sh"), model, store, root.join("work"))));
        Rig { scratch, host }
    }

    impl Rig {
        fn count(&self) -> usize {
            std::fs::read_to_string(self.scratch.path().join("count.txt")).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0)
        }

        fn open(&self) -> Talk {
            let (sink, heard) = unbounded();
            let closes = Arc::new(AtomicUsize::new(0));
            let (given, taken) = std::sync::mpsc::channel();
            let held = Arc::clone(&closes);
            let ear = open(Arc::clone(&self.host), "ru-RU", sink, move |stream| {
                given.send(stream).expect("the test holds the other end");
                Ok(Box::new(Closing(held)) as Box<dyn Mic>)
            })
            .expect("an ear");
            Talk { ear: Some(ear), heard, stream: taken.recv().expect("the stream that the microphone feeds"), closes }
        }
    }

    /// A microphone that counts how often it was closed.
    struct Closing(Arc<AtomicUsize>);

    impl Mic for Closing {
        fn close(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct Talk {
        ear: Option<Box<dyn Ear>>,
        heard: UnboundedReceiver<Heard>,
        stream: Stream,
        closes: Arc<AtomicUsize>,
    }

    impl Talk {
        /// What the microphone gives, in the blocks that it gives it in.
        fn give(&self, parts: &[Vec<i16>]) {
            for sound in parts {
                for block in sound.chunks(1600) {
                    let block: Vec<f32> = block.iter().map(|sample| f32::from(*sample) / 32768.0).collect();
                    assert!(self.stream.push(16_000.0, &block), "the stream takes the sound");
                }
            }
        }

        fn closed(&self) -> usize {
            self.closes.load(Ordering::SeqCst)
        }

        fn stop(&self) {
            self.ear.as_ref().expect("the talk is going on").stop();
        }

        fn cancel(&self) {
            self.ear.as_ref().expect("the talk is going on").cancel();
        }

        /// The window lets go of the talk, as it does when the talk is over.
        fn let_go(&mut self) {
            self.ear = None;
        }

        /// Everything that is told, until `done` says that it is enough or the time is up; the levels are not counted.
        fn told(&mut self, done: impl Fn(&Heard) -> bool) -> Vec<Heard> {
            let mut all = Vec::new();
            let until = Instant::now() + slack_for(Duration::from_secs(10));
            while Instant::now() < until {
                match self.heard.try_recv() {
                    Ok(Heard::Level(_)) => {}
                    Ok(one) => {
                        let finished = done(&one);
                        all.push(one);
                        if finished {
                            break;
                        }
                    }
                    Err(TryRecvError::Closed) => break,
                    Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
            all
        }

        /// What is told in the next little while, which must be nothing.
        fn late(&mut self) -> Vec<Heard> {
            std::thread::sleep(Duration::from_millis(150));
            std::iter::from_fn(|| self.heard.try_recv().ok()).filter(|one| !matches!(one, Heard::Level(_))).collect()
        }
    }

    fn is_end(heard: &Heard) -> bool {
        matches!(heard, Heard::Said(_) | Heard::Failed(_))
    }

    /// The number that the stand-in engine wrote down for itself, once it has: the shell makes the file before it puts the number in it, so a file that is there may still be empty.
    fn pid_in(file: &Path) -> i32 {
        let until = Instant::now() + slack_for(Duration::from_secs(10));
        loop {
            if let Some(pid) = std::fs::read_to_string(file).ok().and_then(|text| text.trim().parse().ok()) {
                return pid;
            }
            assert!(Instant::now() < until, "the program is running on the first piece");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn only_the_current_poll_can_supply_a_local_partial_clock() {
        let rig = rig(pieces());
        let since = Instant::now();
        let mut talk = rig.open();
        talk.give(&[tone(800, 3000.), quiet(1800)]);
        assert_eq!(talk.told(|one| matches!(one, Heard::Words(_))), [Heard::Words("piece 1".into())]);
        let tick = Instant::now();
        let ear = talk.ear.as_ref().unwrap();
        assert!(ear.lost().is_none());
        let clock = take_clock(since, tick).unwrap();
        assert!(clock.quiet("piece 1").unwrap() >= Duration::from_millis(1600));
        assert!(take_clock(since, tick).is_none());
        assert!(ear.lost().is_none());
        assert!(take_clock(since, tick + Duration::from_secs(30)).is_none());
        assert!(ear.lost().is_none());
        assert!(take_clock(tick, tick).is_none());
    }

    #[test]
    fn what_is_said_is_heard_as_it_goes_and_the_last_of_it_is_not_cut_short_when_the_key_is_let_go() {
        let rig = rig(pieces());
        let mut talk = rig.open();
        // A phrase and the pause that ends it: its words come while the person is still talking.
        talk.give(&[tone(800, 3000.0), quiet(1800)]);
        assert_eq!(talk.told(|one| matches!(one, Heard::Words(_))), [Heard::Words("piece 1".into())]);
        assert_eq!(talk.closed(), 0, "the microphone is open while the person talks");
        // The key is let go in the middle of the next phrase: what is of it is in the stream, and it is heard.
        talk.give(&[tone(600, 3000.0)]);
        talk.stop();
        assert_eq!(talk.closed(), 1, "the microphone is closed by the stop, before the last words are said");
        assert_eq!(talk.told(is_end), [Heard::Words("piece 1 piece 2".into()), Heard::Said("piece 1 piece 2".into())]);
        assert_eq!(rig.count(), 2, "one answer for each piece, and none for what was not said");
        assert!(talk.late().is_empty(), "and nothing after the last words");
    }

    #[test]
    fn a_stop_with_nothing_said_says_nothing_and_does_not_run_the_engine() {
        let rig = rig(pieces());
        let mut talk = rig.open();
        talk.give(&[quiet(2000)]);
        talk.stop();
        assert_eq!(talk.told(is_end), [Heard::Said(String::new())]);
        assert_eq!(rig.count(), 0);
    }

    #[test]
    fn a_cancel_closes_the_microphone_ends_the_program_and_says_nothing() {
        let rig = rig("echo $$ > \"$root/pid.txt\"\nexec sleep 30\n");
        let mut talk = rig.open();
        talk.give(&[tone(800, 3000.0), quiet(1800)]);
        let pid = pid_in(&rig.scratch.path().join("pid.txt"));
        talk.cancel();
        assert_eq!(talk.closed(), 1, "the microphone is closed on the spot");
        let until = Instant::now() + slack_for(Duration::from_secs(5));
        while crate::os_process::exists(pid) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!crate::os_process::exists(pid), "the program is gone");
        assert!(talk.late().is_empty(), "a cancelled talk says nothing");
        assert!(!rig.host.busy());
    }

    #[test]
    fn a_microphone_that_goes_away_is_told_after_the_words_that_came_before_it() {
        let rig = rig(pieces());
        let mut talk = rig.open();
        talk.give(&[tone(800, 3000.0), quiet(1800)]);
        assert_eq!(talk.told(|one| matches!(one, Heard::Words(_))), [Heard::Words("piece 1".into())]);
        talk.stream.lose("the device was unplugged");
        let all = talk.told(is_end);
        assert_eq!(all, [Heard::Failed(told(&Fault::Source("the device was unplugged".into()), "ru-RU"))]);
        let Some(Heard::Failed(why)) = all.first() else { panic!("a failure") };
        assert!(why.contains("the device was unplugged"), "{why}");
        // The window lets go of the talk that failed, and its microphone is closed with it.
        talk.let_go();
        assert_eq!(talk.closed(), 1);
    }

    #[test]
    fn a_failure_of_the_engine_is_told_once_after_the_words_so_far_and_a_next_talk_begins_clean() {
        let rig = rig("if [ \"$n\" -ge 2 ]; then echo 'out of memory' >&2; exit 1; fi\nprintf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"piece $n\\\"}\"\n");
        let mut talk = rig.open();
        talk.give(&[tone(800, 3000.0), quiet(1800), tone(800, 3000.0), quiet(1800)]);
        let all = talk.told(is_end);
        assert_eq!(all, [Heard::Words("piece 1".into()), Heard::Failed(told(&Fault::Engine(Trouble::OutOfMemory), "ru-RU"))]);
        assert!(talk.late().is_empty(), "told once");
        talk.let_go();
        assert_eq!(talk.closed(), 1, "the microphone is closed when the talk is let go of");
        // The next talk is a talk of its own: nothing of the one that failed is in it.
        std::fs::write(rig.scratch.path().join("count.txt"), "0").expect("count");
        let mut next = rig.open();
        next.give(&[tone(800, 3000.0), quiet(1800)]);
        assert_eq!(next.told(|one| matches!(one, Heard::Words(_))), [Heard::Words("piece 1".into())]);
        next.cancel();
    }

    #[test]
    fn a_microphone_that_will_not_open_begins_nothing_and_is_told_as_it_said_it() {
        let rig = rig(pieces());
        let (sink, mut heard) = unbounded();
        let refused = open(Arc::clone(&rig.host), "ru-RU", sink, |_| Err("The microphone would not open: it is busy".to_string()));
        assert_eq!(refused.err().as_deref(), Some("The microphone would not open: it is busy"));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(rig.count(), 0, "the program was not run");
        assert!(!rig.host.busy(), "and nothing was begun at the engine");
        assert_eq!(heard.try_recv(), Err(TryRecvError::Closed), "nothing was told, and nothing holds the sink");
    }

    #[test]
    fn a_talk_that_is_let_go_of_closes_the_microphone_and_ends_what_it_had_begun() {
        let rig = rig("echo $$ > \"$root/pid.txt\"\nexec sleep 30\n");
        let mut talk = rig.open();
        talk.give(&[tone(800, 3000.0), quiet(1800)]);
        let pid = pid_in(&rig.scratch.path().join("pid.txt"));
        talk.let_go();
        assert_eq!(talk.closed(), 1);
        let until = Instant::now() + slack_for(Duration::from_secs(5));
        while crate::os_process::exists(pid) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!crate::os_process::exists(pid), "the program that was running is ended with the talk");
        assert!(talk.late().is_empty());
    }

    /// Where the table of results has nothing for a kind of computer, a choice of the recognizer on it is refused in words, whatever the rest is, and the person's disk is not looked at.
    #[test]
    fn explicit_selection_reports_the_missing_component_without_creating_a_store() {
        let missing = std::env::temp_dir().join("cursio-live-no-such-folder").join("speech");
        for program in [ProgramLook::NotStaged, ProgramLook::Present, ProgramLook::Missing] {
            let here = Here { platform: Platform::MacArm, exe_dir: None, model: pins::MODEL, store: Store::new(missing.clone()), program: Some(program) };
            for microphone in [Grant::Given, Grant::NotAsked, Grant::Refused, Grant::Restricted] {
                // Manual selection on Mac checks runtime and model independently of benchmarks.
                let need = match program {
                    ProgramLook::NotStaged => Need::NotOffered(Held::NotStaged),
                    ProgramLook::Present => Need::Download { bytes: pins::MODEL.bytes, have: 0, free: None },
                    _ => Need::ProgramMissing,
                };
                assert_eq!(access(&here, "ru-RU", microphone), Access::Refused(says::need(&need, "ru-RU").line));
            }
        }
        assert!(!missing.exists(), "the folder of the model was not made, and none was read for it");
        // A kind of computer that is not known is refused in its own words.
        let other = Here { platform: Platform::Other, exe_dir: None, model: pins::MODEL, store: Store::new(missing), program: Some(ProgramLook::Present) };
        assert_eq!(access(&other, "ru-RU", Grant::Given), Access::Refused(says::need(&Need::NotOffered(Held::UnknownPlatform), "ru-RU").line));
    }

    /// Where a result is in the table and a program is in place, what stands in the way is told one thing at a time, in the order a person does them, and the system's own questions are not among them.
    #[test]
    fn where_it_is_shown_to_work_what_stands_in_the_way_is_told_in_order_and_only_the_microphone_is_asked_for() {
        let scratch = Scratch::new("speech_live_access");
        let root = scratch.create().to_path_buf();
        let bytes = model_bytes(4096);
        let model = model_of(&bytes);
        let store = Store::new(root.join("store"));
        let here = |program| Here { platform: Platform::WindowsX64, exe_dir: None, model, store: store.clone(), program: Some(program) };
        let need = |need: Need| Access::Refused(says::need(&need, "ru-RU").line);
        let model_is_not_downloaded = need(Need::Download { bytes: bytes.len() as u64, have: 0, free: None });
        // Nothing is in place but the offer: the program first, then the model. A program that is not staged for this kind of computer cannot listen, though the offer is there.
        assert_eq!(access(&here(ProgramLook::NotStaged), "ru-RU", Grant::Given), need(Need::NotOffered(Held::NotStaged)));
        assert_eq!(access(&here(ProgramLook::Missing), "ru-RU", Grant::Given), need(Need::ProgramMissing));
        assert_eq!(access(&here(ProgramLook::Wrong), "ru-RU", Grant::Given), need(Need::ProgramWrong));
        assert_eq!(access(&here(ProgramLook::Present), "ru-RU", Grant::Given), model_is_not_downloaded);
        // A language that the model does not take is told before the files, in the words for that language.
        assert_eq!(access(&here(ProgramLook::Present), "ja-JP", Grant::Given), Access::Refused(says::need(&Need::LanguageNotTaken, "ja-JP").line));
        // The model is on the disk.
        store.make_dir(&model).expect("a folder");
        std::fs::write(store.path(&model), &bytes).expect("the model");
        store.adopt(&model, 1_700_000_000, &mut |_| {}, &crate::speech::local::cancel::Cancel::new()).expect("it is checked and noted");
        assert_eq!(access(&here(ProgramLook::Present), "ru-RU", Grant::Given), Access::Ready);
        assert_eq!(access(&here(ProgramLook::Present), "ru-RU", Grant::NotAsked), Access::Undecided, "the microphone is asked for, and that is all");
        assert_eq!(access(&here(ProgramLook::Present), "ru-RU", Grant::Refused), need(Need::Microphone(Microphone::Denied)));
        assert_eq!(access(&here(ProgramLook::Present), "ru-RU", Grant::Restricted), need(Need::Microphone(Microphone::Denied)));
        // A person who is not asked for the microphone yet is not asked for it for a recognizer that cannot run.
        assert_eq!(access(&here(ProgramLook::Missing), "ru-RU", Grant::NotAsked), need(Need::ProgramMissing));
    }
}

#[cfg(all(test, unix))]
#[test]
fn idle_eviction_reaps_the_resident_and_releases_the_model() {
    use crate::{atomic_file, speech::local::{bundle_health::RecognizerState, fake_tests::{model_bytes, model_of}}, testkit::scratch::Scratch};
    let scratch = Scratch::new("resident-idle");
    let root = scratch.create();
    let script = root.join("resident.sh");
    let bytes = model_bytes(2048);
    let model = model_of(&bytes);
    let store = Store::new(root.join("store"));
    store.make_dir(&model).unwrap();
    atomic_file::write(&store.path(&model), &bytes, atomic_file::PRIVATE).unwrap();
    atomic_file::write(&script, br#"
[ "$1" = --resident-stdio-v1 ] || exit 2
echo $$ > "$(dirname "$0")/pid"
echo '{"type":"ready","version":1}'
while read -r line; do :; done
echo released > "$(dirname "$0")/released"
"#, atomic_file::PRIVATE).unwrap();
    let host = Arc::new(Host::new(Setup::standing_in(&script, model, store.clone(), root.join("work"))));
    let timeout = Duration::from_secs(3);
    let mut cache = Cache { host: Some(host.clone()), timeout: Some(timeout), ..Cache::default() };
    host.prewarm().unwrap();
    // Idle eviction must also reap a worker which has only sent its greeting.
    assert_eq!(host.state(), Some(RecognizerState::Verified));
    let pid = std::fs::read_to_string(root.join("pid")).unwrap().trim().parse().unwrap();
    let now = Instant::now();
    assert!(!cache.expire(now));
    drop(host);
    assert!(!cache.expire(now + timeout));
    assert_eq!(store.users(), 1);
    assert!(cache.expire(now + timeout + timeout));
    assert!(!crate::os_process::exists(pid));
    assert!(root.join("released").is_file());
    assert_eq!(store.users(), 0);
    assert!(!cache.runtime.snapshot(None).warm);
}

#[cfg(test)]
mod idle_tests;
