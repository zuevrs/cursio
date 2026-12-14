//! What the person chose about a scene's sound and the show of fireworks, kept between runs.
//!
//! Sound is OFF until the person turns it on with the speaker in the head of a Thread, and the app keeps that choice, with the volume and whether the ambience plays or only the cues, for every Thread
//! and every project. So does the one flag of the fireworks: whether a show goes off by itself when the agent says "merged" or a pull request is merged (on until the person says `/fireworks auto off`). They are a few words in a
//! small file of the app's own state folder (`scene-prefs.json`, beside `state.json`), written whole or not at all (`atomic_file`), and not keys of the person's own `config.toml`: they are made by a
//! press on a button and a word typed in a Thread, not by hand. A file that is not there, is not readable or says something else is the choice of nobody: sound off, the middle volume, the
//! ambience on, the show on.

use crate::config::SoundVolume;
use std::cell::RefCell;
use std::path::PathBuf;

/// The name of the file in the state folder.
const FILE: &str = "scene-prefs.json";

/// What is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefs {
    /// Whether a scene that has a sound makes it. Off until the speaker is pressed.
    pub on: bool,
    pub volume: SoundVolume,
    /// Whether the steady sound under the work plays; off keeps the short cues and nothing else.
    pub ambience: bool,
    /// Whether a show of fireworks goes off by itself when the agent says "merged" or a pull request is merged.
    pub fireworks_auto: bool,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { on: false, volume: SoundVolume::Normal, ambience: true, fireworks_auto: true }
    }
}

impl Prefs {
    /// The choices that a file's text says; what it does not say, or says in words that are none, is what nobody chose.
    pub fn read(text: &str) -> Prefs {
        let mut prefs = Prefs::default();
        let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(text) else { return prefs };
        if let Some(on) = map.get("sound").and_then(serde_json::Value::as_bool) {
            prefs.on = on;
        }
        if let Some(volume) = map.get("volume").and_then(serde_json::Value::as_str).and_then(volume_of) {
            prefs.volume = volume;
        }
        if let Some(ambience) = map.get("ambience").and_then(serde_json::Value::as_bool) {
            prefs.ambience = ambience;
        }
        if let Some(auto) = map.get("fireworks_auto").and_then(serde_json::Value::as_bool) {
            prefs.fireworks_auto = auto;
        }
        prefs
    }

    /// The text of the file for these choices.
    pub fn text(&self) -> String {
        let value = serde_json::json!({ "sound": self.on, "volume": self.volume.word(), "ambience": self.ambience, "fireworks_auto": self.fireworks_auto });
        let mut text = serde_json::to_string_pretty(&value).unwrap_or_default();
        text.push('\n');
        text
    }
}

fn volume_of(word: &str) -> Option<SoundVolume> {
    match word {
        "quiet" => Some(SoundVolume::Quiet),
        "normal" => Some(SoundVolume::Normal),
        "loud" => Some(SoundVolume::Loud),
        _ => None,
    }
}

std::thread_local! {
    /// What was read from the file or chosen since, on the window's thread, which is the one that asks and the one that changes it. Only what the file answered is here (`known`): what was chosen while
    /// it had not is `UNHEARD`, so that a press never takes it for what the file says.
    static HELD: RefCell<Option<Prefs>> = const { RefCell::new(None) };
    /// What was chosen while the file had not answered: it stands for this run and is never written, for the file may say more than the defaults that it was chosen from. It is let go of when the
    /// file answers, and what the file says is the person's.
    static UNHEARD: RefCell<Option<Prefs>> = const { RefCell::new(None) };
    /// Where a test says the file is: none by default, so that tests run side by side never share a file (the state folder of a test process is one for all its tests).
    #[cfg(test)]
    static TEST_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// The folder the file is in: the app's state folder, and in a test only the folder that the test gave.
fn folder() -> Option<PathBuf> {
    #[cfg(not(test))]
    {
        Some(crate::config::data_dir())
    }
    #[cfg(test)]
    {
        TEST_DIR.with(|dir| dir.borrow().clone())
    }
}

/// What the file says is chosen, read the first time it is asked and kept after that; none while the state folder has not answered. The first look is asked in a frame (the speaker in the head of a Thread, the
/// paint of a scene), so it is made on a thread of its own and waited for a blink at the most (`stuck_disk::looked_in`): a folder on a disk that does not answer would hold that frame for half a minute. A look
/// that was not answered holds nothing, so that the next look asks again.
fn known() -> Option<Prefs> {
    if let Some(prefs) = HELD.with(|held| *held.borrow()) {
        return Some(prefs);
    }
    let read = match folder() {
        // No state folder: nothing was ever chosen.
        None => Some(Prefs::default()),
        Some(folder) => {
            let file = folder.join(FILE);
            let asked = file.clone();
            crate::stuck_disk::looked_in("scene_sound", &file, move || std::fs::read_to_string(asked).ok().map(|text| Prefs::read(&text)).unwrap_or_default())
        }
    };
    if let Some(prefs) = read {
        HELD.with(|held| *held.borrow_mut() = Some(prefs));
        UNHEARD.with(|chosen| *chosen.borrow_mut() = None);
    }
    read
}

/// What was chosen while the file had not answered, if anything was.
fn unheard() -> Option<Prefs> {
    UNHEARD.with(|chosen| *chosen.borrow())
}

/// What is chosen now: what the file says, and what was chosen for this run (or else nobody chose) while the folder it is in has not answered.
pub fn get() -> Prefs {
    known().or_else(unheard).unwrap_or_default()
}

/// Changes what is chosen and keeps it: the file is written whole, at once, and not waited for (it is the window's thread that writes, once for a press). A file that cannot be written leaves the choice
/// for this run all the same, and so does one that has not been heard (`known`): nothing is written over what could not be read, by this press or by the ones that follow it.
pub fn change(edit: impl FnOnce(&mut Prefs)) -> Prefs {
    let heard = known();
    let mut prefs = heard.or_else(unheard).unwrap_or_default();
    edit(&mut prefs);
    if heard.is_none() {
        UNHEARD.with(|chosen| *chosen.borrow_mut() = Some(prefs));
        return prefs;
    }
    HELD.with(|held| *held.borrow_mut() = Some(prefs));
    if let Some(folder) = folder() {
        let _ = crate::atomic_file::write_quick(&folder.join(FILE), prefs.text().as_bytes(), crate::atomic_file::PRIVATE);
    }
    prefs
}

/// Forgets what was held, so that the next ask reads the file again (a test that sets the folder, or one that wants the defaults).
#[cfg(test)]
pub fn forget() {
    HELD.with(|held| *held.borrow_mut() = None);
    UNHEARD.with(|chosen| *chosen.borrow_mut() = None);
}

/// Sets the folder the file is in for this test, and forgets what was held; none puts the file away again.
#[cfg(test)]
pub fn use_folder(folder: Option<PathBuf>) {
    TEST_DIR.with(|dir| *dir.borrow_mut() = folder);
    forget();
}

#[cfg(test)]
#[path = "scene_sound_prefs_tests.rs"]
mod tests;
