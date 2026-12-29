//! What the Dictation page reads of a Windows PC, and what its test opens: the microphone and the recognizers that a spoken conversation hears with (`speech::windows`), put where the page asks the
//! system (`permissions_page::System`). The page asks the Mac for its answers; on a PC this gives them, in the words of a PC, from what that PC can really do.
//!
//! Nothing is opened or asked until the person presses Start in the test. What the page shows is read: whether the Privacy settings of Windows let a desktop app listen (read at once, it is cheap),
//! and where the words of the language that is set would be heard (the recognizers that Windows lists, which takes a moment: it is read on a thread of its own and waited for no longer than
//! `PATIENCE`; what it found after that is kept for the next look). A language that has no recognizer on this PC, or that would have to leave it where the person asked that it stay, is told as
//! exactly that, with what to do about it, and a test that is started anyway is refused in the same words: nothing is heard in another way than the one that was chosen.
//!
//! Typed dictation is not part of this. No recognizer of Windows is given to `speech::listen`, so a PC types nothing in a pane; the turns of a spoken conversation are talked by the button of its strip,
//! for a PC holds no key for them (`hotkey::holds_the_talk_key`).

use super::permissions_page::{Door, System, open_address};
use crate::screen::{Access as ScreenAccess, Need};
use crate::speech::windows::{Facts, Missing, Policy, Provider, Tag, Trial, Way, decide};
use crate::speech::{self, Access, Ear, Grant, Heard, Path, Settings, Sink, Standing};
use crate::voice::call::{WINDOWS_LANGUAGE_PANE, WINDOWS_MICROPHONE_PANE, WINDOWS_SOUND_PANE, WINDOWS_SPEECH_PANE};
use crate::voice::turns::{Fix, lack_of};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// How long the page waits for Windows to list what this PC can recognize before it says that it is still looking.
const PATIENCE: Duration = Duration::from_millis(400);

/// How long a list of what this PC can recognize is trusted, so that the frames of one look do not each ask Windows again.
const FRESH: Duration = Duration::from_secs(2);

/// The PC, as the page asks it.
pub(super) struct Pc {
    provider: Arc<dyn Provider>,
    /// What Windows listed last, and when.
    listed: Arc<Mutex<Option<(Instant, Facts)>>>,
    patience: Duration,
    /// How many microphones of this program are open now (`speech::listening`): the test opens no second one.
    counted: fn() -> usize,
    /// The panes that the page asked to be opened, for a test: nothing of the PC that runs it is opened (`open_address`).
    #[cfg(test)]
    pub(super) opened: Arc<Mutex<Vec<String>>>,
    /// What the thread of a capture says, for a test, is kept here and given to the page by the test itself (`hand_on`): a window that is drawn for a test is woken by its own thread only.
    #[cfg(test)]
    pub(super) relay: Relay,
}

/// What a capture says and the page that it is for, one pair for each capture that a test opened.
#[cfg(test)]
pub(super) type Relay = Arc<Mutex<Vec<(futures::channel::mpsc::UnboundedReceiver<Heard>, Sink)>>>;

/// Gives the page what the threads of the captures have said since it was last given, on the thread that asks.
#[cfg(test)]
pub(super) fn hand_on(relay: &Relay) {
    let Ok(mut held) = relay.lock() else { return };
    for (heard, page) in held.iter_mut() {
        while let Ok(one) = heard.try_recv() {
            let _ = page.unbounded_send(one);
        }
    }
}

impl Pc {
    /// The PC behind `provider`: Windows' own (`system`), or a test's.
    pub(super) fn with(provider: Arc<dyn Provider>) -> Pc {
        Pc {
            provider,
            listed: Arc::new(Mutex::new(None)),
            patience: PATIENCE,
            counted: speech::listening,
            #[cfg(test)]
            opened: Arc::new(Mutex::new(Vec::new())),
            #[cfg(test)]
            relay: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// This PC's own Windows. What it can recognize is read at once on a thread of its own, so that the answer is there by the time a person opens the page; nothing is opened or asked of the person.
    #[cfg(windows)]
    pub(super) fn system() -> Pc {
        let pc = Pc::with(speech::windows::system_provider());
        drop(pc.read_in_background());
        pc
    }

    /// The same PC that counts the open microphones another way, for a test of a run where others have some open.
    #[cfg(test)]
    pub(super) fn counting(mut self, counted: fn() -> usize) -> Pc {
        self.counted = counted;
        self
    }

    /// The same PC with a shorter patience, for a test that cannot wait for the real one.
    #[cfg(test)]
    pub(super) fn patient_for(mut self, patience: Duration) -> Pc {
        self.patience = patience;
        self
    }

    /// What this PC can do: the list that is fresh, or one that Windows is asked for on a thread of its own and is waited for no longer than the patience. Where it did not answer in time, the older
    /// list stands, and none where there is none: what the thread finds later is kept for the next look.
    fn facts(&self) -> Option<Facts> {
        let held = self.listed.lock().ok().and_then(|slot| slot.clone());
        if let Some((at, facts)) = &held
            && at.elapsed() < FRESH
        {
            return Some(facts.clone());
        }
        let older = held.map(|(_, facts)| facts);
        match self.read_in_background() {
            Some(answer) => answer.recv_timeout(self.patience).ok().or(older),
            None => older,
        }
    }

    /// Asks Windows what this PC can recognize, on a thread of its own: what it finds is kept for the next look, and comes to the one that is given back. None where no thread could be made.
    fn read_in_background(&self) -> Option<mpsc::Receiver<Facts>> {
        let (told, answer) = mpsc::channel();
        let (provider, kept) = (self.provider.clone(), self.listed.clone());
        let begun = std::thread::Builder::new().name("settings-windows-facts".to_string()).spawn(move || {
            let facts = provider.facts();
            if let Ok(mut slot) = kept.lock() {
                *slot = Some((Instant::now(), facts.clone()));
            }
            let _ = told.send(facts);
        });
        begun.ok().map(|_| answer)
    }
}

impl System for Pc {
    fn screen(&self) -> ScreenAccess {
        crate::screen::access()
    }

    /// What the Privacy settings of Windows say of the microphone for desktop apps, in the words of `Trouble`: a read of settings, which asks nobody.
    fn microphone(&self) -> Access {
        match self.provider.refusal() {
            Some(trouble) => Access::Refused(trouble.say()),
            None => Access::Ready,
        }
    }

    /// The microphone, by itself: speech recognition has no switch of Windows that is a program's to ask for, so it stands as given, and a language that cannot be heard is told by `path`.
    fn voice(&self) -> Standing {
        match self.provider.refusal() {
            Some(_) => Standing { microphone: Grant::Refused, ..Standing::GIVEN },
            None => Standing::GIVEN,
        }
    }

    /// Where the words of `language` would be heard when the test is started, from what this PC lists and what the person asked for (`on_device`): on this PC, or exactly what is missing. The online
    /// dictation of Windows is never a way here: it needs a yes that is given in a spoken conversation, and a test has none.
    fn path(&self, language: &str, on_device: bool) -> Path {
        let Some(facts) = self.facts() else {
            return Path::Unavailable(tr!("Windows has not finished listing what this PC can recognize: look again in a moment").to_string());
        };
        match decide(&facts, Tag::parse(language).as_ref(), &Policy { local_only: on_device, consent: None }) {
            Ok(Way::OnThisPc { .. }) => Path::OnThisPc,
            Ok(Way::Online { .. }) => Path::Microsoft,
            Err(missing @ Missing::Consent { .. }) => Path::Unavailable(tr_f!("{why}. A call with an agent asks for your yes first", why = missing.say())),
            Err(missing) => Path::Unavailable(lack_of(&missing).words),
        }
    }

    /// Read the same capture endpoint and both playback roles as the call.
    fn input_name(&self) -> Option<String> {
        #[cfg(windows)]
        if self.provider.native_input() && !crate::flavour::offscreen() {
            use crate::speech::mic_priority::{WindowsEndpoint, endpoint};
            use crate::voice::turns::Route;
            let selected = WindowsEndpoint::saved()?;
            let mic = WindowsEndpoint::devices().into_iter().find(|mic| mic.id == selected.id)?;
            let status = match endpoint::read() {
                Route::Headset | Route::Headphones => tr!("Interrupt by voice when local recognition is listening"),
                _ => tr!("Interrupt manually. Echo cancellation is unavailable"),
            };
            return Some(format!("{} · {} · {}", mic.name, status, tr!("No verified Codex Live host. Use Windows speech")))
        }
        None
    }

    fn mic_busy(&self) -> bool {
        (self.counted)() > 0
    }

    /// Windows asks nobody for a desktop app's microphone, so there is no question to put: the answer is what its settings say now.
    fn ask_voice(&mut self, sink: Sink) {
        let _ = sink.unbounded_send(Heard::Access(match self.microphone() {
            Access::Refused(why) => Err(why),
            _ => Ok(()),
        }));
    }

    /// Opens the microphone for the test, by the way that `path` told: what it hears comes to `sink`, and a way that is not there is the first and last thing that it says.
    fn listen(&mut self, settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
        // A test hears the capture through the relay, and not by the thread of the capture waking the window.
        #[cfg(test)]
        let sink = {
            let (told, heard) = futures::channel::mpsc::unbounded();
            if let Ok(mut held) = self.relay.lock() {
                held.push((heard, sink));
            }
            told
        };
        let trial = Trial::open(self.provider.clone(), &settings.language, settings.on_device, sink)?;
        Ok(speech::counted_open(Box::new(trial)))
    }

    fn banners(&mut self) -> Option<isize> {
        None
    }

    fn ask(&mut self, _need: Need) {}

    fn open(&mut self, address: &str, cx: &gpui_kit::App) -> bool {
        // A test never opens the Settings of the PC that runs it: it notes what it was asked to open.
        #[cfg(test)]
        if let Ok(mut asked) = self.opened.lock() {
            asked.push(address.to_string());
        }
        open_address(address, cx)
    }

    /// Where what is missing for language is mended, from the same reading that path says it from: the pane of Windows that the lack names, and none where what to do is in the words alone
    /// (a switch of this very page, or a yes that only a spoken conversation can ask).
    fn door(&self, language: &str, on_device: bool) -> Option<Door> {
        let facts = self.facts()?;
        let Err(missing) = decide(&facts, Tag::parse(language).as_ref(), &Policy { local_only: on_device, consent: None }) else { return None };
        match lack_of(&missing).fix {
            Fix::Microphone => Some(Door { label: tr_const!("Open microphone settings"), pane: WINDOWS_MICROPHONE_PANE }),
            Fix::Sound => Some(Door { label: tr_const!("Open sound settings"), pane: WINDOWS_SOUND_PANE }),
            Fix::OnlineSwitch => Some(Door { label: tr_const!("Open speech settings"), pane: WINDOWS_SPEECH_PANE }),
            Fix::Languages => Some(Door { label: tr_const!("Open language settings"), pane: WINDOWS_LANGUAGE_PANE }),
            Fix::Words | Fix::OwnSettings | Fix::Consent => None,
        }
    }
}

#[cfg(test)]
mod tests;
