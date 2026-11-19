//! The key that takes a picture of the window in front, as the shell runs it (`window_capture.rs`). The picture is made off the window's thread, and when it is
//! there it goes on the line of the Thread that has the focus, as a card in its draft: nothing is sent. What is said of it is said on the pill of Dictation and
//! of the frame, which is over every app: the key is pressed from another app, and the person is not looking at Cursio.

use super::*;
use crate::window_capture::{self, Eyes, Refusal, Shot};
use std::sync::Arc;

/// What the shell keeps of the capture from one press of the key to the next.
pub(super) struct Keeping {
    /// What the system is asked: the Mac, or a screen that is not there (a scripted run and a test).
    pub(super) eyes: Arc<dyn Eyes>,
    /// What plays the tone of a capture at a volume (`notifications.sound_volume`: the tone is one of Cursio's own sounds): the system's sound service, or nothing where nothing may be heard (a scripted run, a test).
    chime: fn(crate::config::SoundVolume),
    /// The capture that is being made: it ends when this is dropped, which is when the next one takes its place.
    _task: Option<Task<()>>,
    /// When the last capture began: the key pressed again in the seconds after is left alone, as the frame's is.
    taking: Option<Instant>,
    /// The last capture, and the words last said of it on the pill, for a test to look at.
    #[cfg(test)]
    pub(super) last: Option<PathBuf>,
    #[cfg(test)]
    pub(super) said: Option<String>,
    /// How many times the tone was asked for, for a test to look at.
    #[cfg(test)]
    pub(super) chimes: usize,
}

/// The tone of a run that may not be heard.
fn silent(_: crate::config::SoundVolume) {}

impl Keeping {
    pub(super) fn new(scripted: bool) -> Keeping {
        Keeping {
            eyes: window_capture::eyes(scripted),
            chime: if scripted || cfg!(test) { silent } else { crate::notify::system_capture_tone },
            _task: None,
            taking: None,
            #[cfg(test)]
            last: None,
            #[cfg(test)]
            said: None,
            #[cfg(test)]
            chimes: 0,
        }
    }
}

/// The key that the config asks the system for: none while the capture is off or has no key, and why not where the key is not one. The system is asked for it
/// only while the person has switched the capture on, so that a key nobody wants is not taken from another program.
#[cfg(any(target_os = "macos", test))]
pub(super) fn wanted(config: &Config) -> Result<Option<Hotkey>, String> {
    if !config.capture.enabled || config.capture.key.trim().is_empty() {
        return Ok(None);
    }
    hotkey::parse(&config.capture.key).map(Some).map_err(|error| error.to_string())
}

impl Shell {
    /// The key: a picture of the window in front, on the line of the Thread that has the focus. It does nothing until the person has switched the capture on.
    pub(super) fn capture_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.config.capture.enabled {
            return;
        }
        // The key pressed again while a picture is being made is the same press, not a second picture. (A scripted run takes none of a screen.)
        if !self.scripted && self.capture.taking.is_some_and(|since| since.elapsed() < Duration::from_secs(5)) {
            return;
        }
        if !cfg!(target_os = "macos") && !self.scripted {
            self.capture_says(tr!("Window capture is for the Mac").to_string(), true, window, cx);
            return;
        }
        // The picture is a file on this Mac: a pane on another computer cannot read it.
        if self.list.get(self.active).is_some_and(|machine| machine.spec.is_some()) {
            self.capture_says(tr!("That pane is on another computer: it cannot read a picture from this Mac").to_string(), true, window, cx);
            return;
        }
        if self.workspace().is_none() {
            self.capture_says(tr!("There is no pane to put the picture in").to_string(), true, window, cx);
            return;
        }
        self.capture.taking = Some(Instant::now());
        let into = window_capture::next_path();
        let eyes = self.capture.eyes.clone();
        let with_text = self.config.capture.text;
        self.capture._task = Some(cx.spawn_in(window, async move |this, cx| {
            let made = cx.background_executor().spawn(async move { window_capture::capture_front(&*eyes, &into, with_text) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.captured(made, window, cx));
        }));
    }

    /// Words on the pill, which is over every app: a trouble in the colour of one, or a notice.
    fn capture_says(&mut self, words: String, trouble: bool, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(test)]
        {
            self.capture.said = Some(words.clone());
        }
        if trouble {
            self.voice.trouble(words, Instant::now());
        } else {
            self.voice.notice(words, Instant::now());
        }
        self.voice_moved(None, window, cx);
    }

    /// The picture is made, or could not be: it is put on the line of an agent (the one the keyboard is in, or the first of them: a list to pick from would be in a
    /// window that nobody is looking at), and what happened is said. A picture that found no pane stays where it is, and the pill says that it is there.
    fn captured(&mut self, made: Result<Shot, Refusal>, window: &mut Window, cx: &mut Context<Self>) {
        self.capture.taking = None;
        let shot = match made {
            Ok(shot) => shot,
            Err(why) => {
                self.capture_says(why.words(), true, window, cx);
                return;
            }
        };
        // A short tone says that the picture is made, for a person who is looking at another app: only where a sound of the Notifications is on.
        if window_capture::sound_wanted(&self.config) {
            (self.capture.chime)(self.config.notifications.sound_volume);
            #[cfg(test)]
            {
                self.capture.chimes += 1;
            }
        }
        let typed = region::typed(&shot.path);
        let at = self
            .workspace()
            .map(|workspace| workspace.update(cx, |workspace, cx| workspace.show_agent_with(&typed, &shot.path, Some(shot.about.clone()), false, window, cx)))
            .unwrap_or(Shown::Nowhere);
        #[cfg(test)]
        {
            self.capture.last = Some(shot.path.clone());
        }
        let (words, trouble) = match &at {
            Shown::Nowhere => (window_capture::kept_at(&shot), true),
            Shown::Pane => (window_capture::on_the_line(&shot.about.app), false),
            Shown::Agent(name) => (window_capture::added_to(name, &shot.about.app), false),
            Shown::Asking => (window_capture::to_pick(&shot.about.app), false),
        };
        // Where the words of the window were asked for and are not there, the pill says why.
        let words = match window_capture::text_note(&shot) {
            Some(note) if !trouble => tr_f!("{said}; {note}", said = words, note = note),
            _ => words,
        };
        self.capture_says(words, trouble, window, cx);
    }
}
