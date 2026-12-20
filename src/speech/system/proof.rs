//! `cursio --voice phrases` on this Mac: the recognizer hears two phrases that the voice of this Mac says into memory, through the same talk, the same requests and the same recognizer that dictation has.
//!
//! What it is for: to see on a real Mac, with no person and no microphone, what the recognizer does between two phrases where a person pauses: whether it ends a request there, when it says so, and whether the words
//! that begin the second phrase come out. The sound is made by the speech synthesizer into memory; nothing is played, written or kept. It is given to the talk 20 ms at a time at the pace of speech, as the tap of a
//! microphone gives it, and the talk is stopped at the end as a key that is let go of stops it. A run is made for each of a few silences between the phrases, because the moments in which a word is heard by no request
//! are those between the end of a request and its answer, and where they fall is the recognizer's own.
//!
//! It runs only where dictation could, and asks nobody: it must be Cursio.app, which may ask; speech recognition and the microphone must be allowed already (no dialog is ever shown); and the language must be one that
//! this Mac recognizes by itself, so that no sound goes to a server. Where any of that is not so it stops, and says what. What it finds is said to the terminal as it comes, as the rest of a command line says
//! what it does, and is no text of the window.

use super::super::phrases::{self, Run};
use super::*;
use core_foundation::runloop::{CFRunLoop, kCFRunLoopDefaultMode};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use objc2_avf_audio::{AVAudioBuffer, AVAudioCommonFormat, AVAudioFormat, AVSpeechSynthesisVoice, AVSpeechSynthesizer, AVSpeechUtterance};
use std::io::Write as _;

/// How long a block of the sound is that the talk is given: about what the tap of a microphone gives.
const BLOCK: Duration = Duration::from_millis(20);
/// The rate of the sound that is given: the one that the recognizer of this Mac takes.
const RATE: f64 = 16_000.0;
/// Silence before the first phrase and after the second, as a person leaves it who holds a key down to speak.
const LEAD: Duration = Duration::from_millis(300);
const TRAIL: Duration = Duration::from_millis(500);
/// The silences between the two phrases, one run for each: a recognizer that ends a request at a pause does it after a time of its own, and a word that begins between that and its answer is heard by no request,
/// unless the talk holds it for the next.
const PAUSES: [Duration; 4] =
    [Duration::from_millis(1200), Duration::from_millis(1800), Duration::from_millis(2400), Duration::from_millis(3000)];
/// How long the voice of this Mac is waited for, for each phrase.
const MAKING: Duration = Duration::from_secs(15);
/// How long the talk is waited for, once it is stopped, for its last words.
const LAST_WORDS: Duration = Duration::from_secs(8);
/// The longest that all the runs may take together; the one that is going is let finish.
const MOST: Duration = Duration::from_secs(180);

/// Why a run did not go on: said once, at the end of what was printed, and the exit status is 2.
enum Stop {
    /// In the system's own words, or in Cursio's: the program is not an app that may ask, the leave is refused, the language or the recognizer is not there, or a request could not begin.
    System(String),
    /// Speech recognition or the microphone was not asked for yet, and nobody is asked here.
    NotAsked,
    /// The language is heard through Apple's servers on this Mac, and no sound is sent there.
    Servers(String),
    /// The phrases are made in Russian and in English only.
    NoPhrases(String),
    /// The voice for the language is not installed.
    NoVoice(String),
    /// The voice gave no sound, or none in time.
    NoSound,
    /// The voice gave sound that is not floats or 16-bit numbers at one rate in channels of their own.
    NotRead,
    /// The system would not make the format or the buffer for the sound that the recognizer is given.
    NotMade,
}

impl From<String> for Stop {
    fn from(why: String) -> Stop {
        Stop::System(why)
    }
}

impl Stop {
    fn say(&self) {
        match self {
            Stop::System(why) => eprintln!("stopped: {why}"),
            Stop::NotAsked => eprintln!("stopped: speech recognition or the microphone was not asked for yet: this asks nobody, so ask in the window of Cursio first"),
            Stop::Servers(language) => eprintln!("stopped: `{language}` is heard through Apple's servers here, and this sends no sound there"),
            Stop::NoPhrases(language) => eprintln!("stopped: the phrases are made in Russian and in English, and not in `{language}`"),
            Stop::NoVoice(language) => eprintln!("stopped: there is no voice for `{language}` to make the phrases with"),
            Stop::NoSound => eprintln!("stopped: the voice gave no sound for a phrase"),
            Stop::NotRead => eprintln!("stopped: the voice gave sound in a form that is not read here"),
            Stop::NotMade => eprintln!("stopped: the sound for the recognizer could not be made"),
        }
    }
}

/// What a terminal that is a pipe is given of what has been said so far: a run takes a minute, and whoever reads it is not left without a line until it ends.
fn flush() {
    let _ = std::io::stdout().flush();
}

/// Runs the proof and says what it finds as it goes: 0 where both phrases came out whole in every run, 1 where some words did not, and 2 where nothing was run or a run could not go on (what stopped it is
/// the last thing said).
pub fn prove(language: &str) -> i32 {
    match prove_into(language) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(stop) => {
            flush();
            stop.say();
            2
        }
    }
}

/// Whether every run heard both phrases whole; or why it could not run.
fn prove_into(language: &str) -> Result<bool, Stop> {
    println!("two phrases that the voice says into memory, heard by the recognizer as a microphone would give them");
    println!("nothing is played, written or kept, no microphone is opened, and nobody is asked for anything");
    // Where dictation could not run, nor does this: an app that may ask, a leave that is given already, and a language that is heard on this Mac alone.
    if !may_ask() {
        return Err(Stop::System(not_bundled()));
    }
    match access() {
        Access::Ready => {}
        Access::Undecided => return Err(Stop::NotAsked),
        Access::Refused(why) => return Err(Stop::System(why)),
    }
    println!("speech recognition: {}; microphone: {}", speech_word(speech_status()), microphone_word(microphone_status()));
    match path(language, true) {
        Path::OnThisMac => {}
        Path::Unavailable(why) => return Err(Stop::System(why)),
        // The servers of Apple, or one of the ways that only Windows has: sound goes off this computer, or this is not a Mac.
        _ => return Err(Stop::Servers(language.to_string())),
    }
    let wanted = phrases::of(language).ok_or_else(|| Stop::NoPhrases(language.to_string()))?;
    let (voice, first) = make(language, wanted[0])?;
    let (_, second) = make(language, wanted[1])?;
    println!("language: {language}, heard on this computer alone");
    println!(
        "voice: {voice}; the phrases last {} s and {} s",
        phrases::secs(Duration::from_secs_f64(first.len() as f64 / RATE)),
        phrases::secs(Duration::from_secs_f64(second.len() as f64 / RATE))
    );
    println!("phrase 1: \"{}\"\nphrase 2: \"{}\"", wanted[0], wanted[1]);
    flush();

    let began = Instant::now();
    let mut every = true;
    for pause in PAUSES {
        if began.elapsed() > MOST {
            println!("cut short: the runs took longer than {} s together", MOST.as_secs());
            return Ok(false);
        }
        let run = hear(language, &first, &second, pause)?;
        phrases::print(&run, &wanted);
        flush();
        every &= run.whole(&wanted);
    }
    if every {
        println!("every run heard both phrases whole");
    } else {
        println!("some words of the phrases did not come out in some run: the lines above say which, and when the request that was begun again began");
    }
    Ok(every)
}

/// What the synthesizer has given of one phrase: the first channel of its sound as it came, up to the buffer with no frames that ends it.
#[derive(Default)]
struct Made {
    samples: Vec<f32>,
    rate: f64,
    done: bool,
    /// Sound that is not what this reads.
    unread: bool,
}

impl Made {
    /// Takes what one buffer of the synthesizer holds.
    fn take(&mut self, buffer: &AVAudioPCMBuffer) {
        // SAFETY: the buffer is live for the call, and `frameLength` samples are valid in each channel that it has, which are laid out apart where the format is not interleaved: that is checked first.
        unsafe {
            let frames = buffer.frameLength() as usize;
            if frames == 0 {
                self.done = true;
                return;
            }
            let format = buffer.format();
            let (rate, kind) = (format.sampleRate(), format.commonFormat());
            if rate <= 0.0 || format.isInterleaved() || (self.rate != 0.0 && self.rate != rate) {
                self.unread = true;
                return;
            }
            self.rate = rate;
            if kind == AVAudioCommonFormat::PCMFormatFloat32 {
                let channels = buffer.floatChannelData();
                if channels.is_null() {
                    self.unread = true;
                    return;
                }
                self.samples.extend_from_slice(std::slice::from_raw_parts(channels.read().as_ptr(), frames));
            } else if kind == AVAudioCommonFormat::PCMFormatInt16 {
                let channels = buffer.int16ChannelData();
                if channels.is_null() {
                    self.unread = true;
                    return;
                }
                let numbers = std::slice::from_raw_parts(channels.read().as_ptr(), frames);
                self.samples.extend(numbers.iter().map(|number| f32::from(*number) / 32768.0));
            } else {
                self.unread = true;
            }
        }
    }
}

/// The voice of this Mac says `text` in `language` into memory: the name of the voice, and the sound at the rate that the recognizer is given.
fn make(language: &str, text: &str) -> Result<(String, Vec<f32>), Stop> {
    // SAFETY: plain calls of the system's own classes. The buffers that the synthesizer gives are read for the length of the call only, and the block that it is given is kept until it is done with it.
    unsafe {
        let voice = AVSpeechSynthesisVoice::voiceWithLanguage(Some(&NSString::from_str(language))).ok_or_else(|| Stop::NoVoice(language.to_string()))?;
        let utterance = AVSpeechUtterance::speechUtteranceWithString(&NSString::from_str(text));
        utterance.setVoice(Some(&voice));
        let synthesizer = AVSpeechSynthesizer::new();
        let made = Arc::new(Mutex::new(Made::default()));
        let into = made.clone();
        let block = RcBlock::new(move |buffer: NonNull<AVAudioBuffer>| {
            let mut made = into.lock().unwrap_or_else(PoisonError::into_inner);
            match buffer.as_ref().downcast_ref::<AVAudioPCMBuffer>() {
                Some(sound) => made.take(sound),
                None => made.unread = true,
            }
        });
        let callback: *const DynBlock<dyn Fn(NonNull<AVAudioBuffer>)> = &*block;
        synthesizer.writeUtterance_toBufferCallback(&utterance, callback.cast_mut());
        let until = Instant::now() + MAKING;
        loop {
            {
                let made = made.lock().unwrap_or_else(PoisonError::into_inner);
                if made.done || made.unread {
                    break;
                }
            }
            if Instant::now() > until {
                return Err(Stop::NoSound);
            }
            serve(Instant::now() + Duration::from_millis(20), || {});
        }
        let made = made.lock().unwrap_or_else(PoisonError::into_inner);
        if made.unread {
            return Err(Stop::NotRead);
        }
        if made.samples.is_empty() {
            return Err(Stop::NoSound);
        }
        Ok((voice.name().to_string(), resampled(&made.samples, made.rate)))
    }
}

/// `samples` at `from` Hz, as they would be at the rate that the recognizer is given (`RATE`): by the straight line between each two.
fn resampled(samples: &[f32], from: f64) -> Vec<f32> {
    if (from - RATE).abs() < 1.0 {
        return samples.to_vec();
    }
    let count = (samples.len() as f64 * RATE / from) as usize;
    (0..count)
        .map(|at| {
            let place = at as f64 * from / RATE;
            let (before, along) = (place as usize, (place - place.floor()) as f32);
            let one = samples[before.min(samples.len() - 1)];
            let next = samples.get(before + 1).copied().unwrap_or(one);
            one + (next - one) * along
        })
        .collect()
}

/// Lets the callbacks that the system has for this thread run until `until`, and does `each` after each turn of them. The recognizer answers on the main queue, and the synthesizer may as well: whoever waits for
/// either has to serve it.
fn serve(until: Instant, mut each: impl FnMut()) {
    // SAFETY: a read of a constant of the system's.
    let mode = unsafe { kCFRunLoopDefaultMode };
    while Instant::now() < until {
        CFRunLoop::run_in_mode(mode, Duration::from_millis(2), true);
        // A loop with nothing to serve returns at once, and this must not spin.
        std::thread::sleep(Duration::from_millis(1));
        each();
    }
}

/// One block of the sound, as the tap of a microphone gives one: a buffer of its own that nobody else writes to.
fn block_of(part: &[f32], format: &AVAudioFormat) -> Option<Retained<AVAudioPCMBuffer>> {
    // SAFETY: the buffer has room for as many frames as `part` has, in one channel of floats, which is what the format is, and nobody has it until it is written here.
    unsafe {
        let frames = u32::try_from(part.len()).ok()?;
        let buffer = AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(AVAudioPCMBuffer::alloc(), format, frames)?;
        let to = buffer.floatChannelData();
        if to.is_null() {
            return None;
        }
        buffer.setFrameLength(frames);
        std::ptr::copy_nonoverlapping(part.as_ptr(), to.read().as_ptr(), part.len());
        Some(buffer)
    }
}

/// What a run looks at while it waits: the talk, the words that it tells, and the record of both.
struct Room<'a> {
    talk: &'a Talking,
    heard: UnboundedReceiver<Heard>,
    start: Instant,
    run: Run,
}

impl Room<'_> {
    /// Takes what the talk has told since it was last looked at, and notes the requests that it has begun since.
    fn look(&mut self) {
        let at = self.start.elapsed();
        while let Ok(news) = self.heard.try_recv() {
            if !matches!(news, Heard::Level(_)) {
                self.run.told.push((at, news));
            }
        }
        let begun = self.talk.with(|talk| talk.begun());
        while (self.run.began.len() as u64) < begun {
            self.run.began.push(at);
        }
    }

    /// Serves the callbacks of the system until `until`, looking after each turn of them.
    fn serve(&mut self, until: Instant) {
        serve(until, || self.look());
    }
}

/// One run: the talk is given the two phrases with `pause` between them, 20 ms at a time at the pace of speech, and is stopped at the end, as a key that is let go of stops it.
fn hear(language: &str, first: &[f32], second: &[f32], pause: Duration) -> Result<Run, Stop> {
    let (sink, heard) = unbounded::<Heard>();
    let settings = Settings { language: language.to_string(), on_device: true, keep: None };
    let talk = talking(&settings, sink)?;
    // The first request is begun before any sound is given, as dictation does.
    talk.with(|talk| talk.start(Instant::now()))?;
    let outcome = give(&talk, heard, first, second, pause);
    // A run that went wrong, or that was never answered, leaves no request going.
    talk.cancel();
    outcome
}

/// The sound of a run, given to the talk at the pace that it would be said at, and what the talk tells until its last words.
fn give(talk: &Talking, heard: UnboundedReceiver<Heard>, first: &[f32], second: &[f32], pause: Duration) -> Result<Run, Stop> {
    // SAFETY: plain calls that make a format of the system's own.
    let format = unsafe {
        AVAudioFormat::initWithCommonFormat_sampleRate_channels_interleaved(AVAudioFormat::alloc(), AVAudioCommonFormat::PCMFormatFloat32, RATE, 1, false)
    }
    .ok_or(Stop::NotMade)?;
    let samples = |span: Duration| (span.as_secs_f64() * RATE).round() as usize;
    let at = |count: usize| Duration::from_secs_f64(count as f64 / RATE);
    let mut sound = vec![0.0f32; samples(LEAD)];
    let one = (at(sound.len()), at(sound.len() + first.len()));
    sound.extend_from_slice(first);
    sound.extend(std::iter::repeat_n(0.0, samples(pause)));
    let two = (at(sound.len()), at(sound.len() + second.len()));
    sound.extend_from_slice(second);
    sound.extend(std::iter::repeat_n(0.0, samples(TRAIL)));

    let start = Instant::now();
    let record = Run { pause, first: one, second: two, began: vec![Duration::ZERO], told: Vec::new() };
    let mut room = Room { talk, heard, start, run: record };
    for (n, part) in sound.chunks(samples(BLOCK)).enumerate() {
        // A block is given once the sound in it has been made, as the tap of a microphone gives it.
        room.serve(start + BLOCK * (n as u32 + 1));
        let block = block_of(part, &format).ok_or(Stop::NotMade)?;
        talk.sound(block, at(part.len()));
    }
    // The key is let go of: what is waited for now is the talk's last words.
    talk.stop();
    let until = Instant::now() + LAST_WORDS;
    while Instant::now() < until && !room.run.ended() {
        room.serve(Instant::now() + Duration::from_millis(20));
    }
    room.look();
    Ok(room.run)
}
