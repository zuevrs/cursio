//! The sample of a voice that Settings plays: one short sentence said with what the person chose (the installed voice and the pace), so that a choice can be heard before it is trusted in a
//! conversation or a reading.
//!
//! It is its own thing and goes nowhere: no agent is asked, nothing is sent, typed or kept, no microphone is opened, and the words are the ones below and nobody's. The voice is the process's one
//! (`reader::floor`): a conversation that is on keeps it and the sample is refused with a word that says so, and a reading that begins (or another sample) takes it and silences the sample.

pub(crate) mod catalog;
pub(crate) mod engine;

use crate::voice::reader::floor::{self, Ticket};
use crate::voice::turns::{Call, NoVoice, Pace, Prefs, SpeechId, Voice, preferences, set_preferences};

/// The sentence of the sample for a voice of each language that the sample has words for, a language code and the sentence on a line (`sample.tsv`): it is said, never shown, and each is in
/// the language of the voice that says it.
const SENTENCES: &str = include_str!("sample.tsv");

/// The primary language of a tag, in lower case: `pt_BR` is `pt`.
fn primary(tag: &str) -> String {
    tag.trim().split(['-', '_']).next().unwrap_or_default().trim().to_ascii_lowercase()
}

/// The sentence of the sample for a language (a tag such as `ru-RU`), or none where the sample has no words of that language.
pub(crate) fn sentence(language: &str) -> Option<&'static str> {
    let language = primary(language);
    SENTENCES.lines().filter_map(|line| line.split_once('\t')).find(|(code, _)| *code == language).map(|(_, words)| words)
}

/// Why a sample could not be played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Wrong {
    /// A spoken conversation is on: it has the voice, and is not talked over.
    Busy,
    /// No installed voice could say it.
    Voice(NoVoice),
}

/// A sample that is being said. Dropping it lets go of the voice and silences what is left of it.
pub(crate) struct Sample {
    ticket: Ticket,
    id: SpeechId,
    selection: Option<Selection>,
}

impl Sample {
    /// Whether it is over: said to its end, cut by a reading that took the voice, or never the voice's to say.
    pub(crate) fn is_over(&self) -> bool {
        !matches!(self.poll(), Ok(false))
    }

    pub(crate) fn matches_config(&self, config: &crate::config::VoiceConfig) -> bool {
        self.selection.as_ref().is_none_or(|selection| *selection == selection_for(config, cfg!(target_os = "macos")))
    }

    pub(crate) fn poll(&self) -> Result<bool, Wrong> {
        floor::with(|floor| {
            if !floor.holds(self.ticket) {
                return Ok(true);
            }
            let result = match floor.voice(self.ticket) {
                Some(voice) => outcome(self.id, voice.poll()),
                None => Ok(true),
            };
            // A terminal event is delivered only once. Retire this ticket
            // now so a second poll cannot leave the preview running forever.
            if !matches!(result, Ok(false)) {
                floor.release(self.ticket);
            }
            result
        })
    }
}

fn outcome(current: SpeechId, events: Vec<(SpeechId, crate::voice::turns::Spoke)>) -> Result<bool, Wrong> {
    match events.into_iter().find(|(id, _)| *id == current) {
        Some((_, crate::voice::turns::Spoke::Failed(why))) => Err(Wrong::Voice(why)),
        Some((_, crate::voice::turns::Spoke::Cut)) => Err(Wrong::Voice(NoVoice::Failed(
            tr!("Preview interrupted. Check the audio output and try again").to_string()
        ))),
        Some((_, crate::voice::turns::Spoke::Finished)) => Ok(true),
        None => Ok(false),
    }
}

impl Drop for Sample {
    fn drop(&mut self) {
        floor::let_go(self.ticket);
    }
}

/// The sentence that the sample says for what the person chose: the sentence of the language of the voice they named, where the sample has one (a voice is heard in its own language, and an English
/// sentence in a Russian voice is no sample of it), else the person's own language, else English. `language` is the person's own (such as `en-US`, or nothing).
pub(crate) fn words_for(chosen: &Prefs, language: &str, voice_language: Option<&str>) -> &'static str {
    voice_language.filter(|_| !chosen.voice.is_empty()).and_then(sentence).or_else(|| sentence(language)).or_else(|| sentence("en")).unwrap_or_default()
}

/// Says the sample with what the person chose. `language` is what is spoken to the voice for the text's language to be told from (the person's own, such as `en-US`, or nothing), and `voice_language`
/// the language of the voice they named, whose own sentence is said where the sample has one (`words_for`). The chosen voice says it whatever the language, and the pace is the chosen one.
pub(crate) fn play(chosen: &Prefs, language: &str, voice_language: Option<&str>) -> Result<Sample, Wrong> {
    start(chosen, language, voice_language, None, None)
}

/// Resolve a named token against a fresh inventory without holding the
/// speaker while the OS enumerates devices on a background thread.
pub(crate) struct Lookup {
    request: Ticket,
    selection: Selection,
    candidate: Option<String>,
    language: String,
}

impl Lookup {
    pub(crate) fn begin(config: &crate::config::VoiceConfig, language: String) -> Result<Self, Wrong> {
        let selection = selection_for(config, cfg!(target_os = "macos"));
        selection.validate().map_err(Wrong::Voice)?;
        let request = floor::with(|floor| floor.request_preview()).map_err(|_| Wrong::Busy)?;
        Ok(Self { request, selection, candidate: None, language })
    }

    /// The menu can audition a device token without changing the saved
    /// selection. The original profile still guards the asynchronous scan.
    pub(crate) fn audition(config: &crate::config::VoiceConfig, language: String, candidate: String) -> Result<Self, Wrong> {
        if !candidate.is_empty() && !catalog::valid_id(&candidate) {
            return Err(Wrong::Voice(NoVoice::Unavailable));
        }
        let mut lookup = Self::begin(config, language)?;
        if lookup.selection.engine != engine::Engine::System {
            return Err(Wrong::Voice(NoVoice::Unavailable));
        }
        lookup.candidate = Some(candidate);
        Ok(lookup)
    }

    pub(crate) fn finish(
        self,
        config: &crate::config::VoiceConfig,
        language: &str,
        voices: &[Voice],
    ) -> Option<Result<Sample, Wrong>> {
        if self.language != language || self.selection != selection_for(config, cfg!(target_os = "macos"))
            || !floor::with(|floor| floor.latest(self.request))
        {
            return None;
        }
        let mut prefs = self.selection.prefs.clone();
        if let Some(candidate) = self.candidate {
            prefs.voice = candidate;
        }
        let installed = catalog::selected(voices, &prefs.voice);
        Some(preview(self.selection, &prefs, language, installed.map(|voice| voice.language.as_str()), Some(voices)))
    }
}

pub(crate) fn play_config(config: &crate::config::VoiceConfig, language: &str, voice_language: Option<&str>) -> Result<Sample, Wrong> {
    let selection = selection_for(config, cfg!(target_os = "macos"));
    selection.validate().map_err(Wrong::Voice)?;
    let prefs = selection.prefs.clone();
    preview(selection, &prefs, language, voice_language, None)
}

fn preview(
    baseline: Selection,
    prefs: &Prefs,
    language: &str,
    voice_language: Option<&str>,
    inventory: Option<&[Voice]>,
) -> Result<Sample, Wrong> {
    let local = baseline.model.is_some();
    let mut sample = start(prefs, language, voice_language.filter(|_| !local), local.then_some(&baseline), inventory)?;
    sample.selection = Some(baseline);
    Ok(sample)
}

// Keep unavailable sources distinct from an explicit System choice.
#[derive(PartialEq, Eq)]
pub(crate) struct Selection {
    engine: engine::Engine,
    prefs: Prefs,
    model: Option<(String, String)>,
    language: String,
}

impl Selection {
    pub(crate) fn validate(&self) -> Result<(), NoVoice> {
        match self.engine {
            engine::Engine::Unsupported => Err(NoVoice::Failed(
                tr!("Piper requires macOS. Select System to use installed voices").to_string()
            )),
            engine::Engine::Incomplete => Err(NoVoice::Failed(
                tr!("Check both absolute Piper paths and the .onnx model, or select System").to_string()
            )),
            engine::Engine::System | engine::Engine::Piper => Ok(()),
        }
    }

    #[cfg(any(target_os = "macos", windows))]
    /// Only the two synthesis paths belong to a reading or preview.
    pub(crate) fn apply_model(&self, voice: &mut dyn crate::voice::turns::Speaker) {
        if let Some((binary, model)) = &self.model {
            voice.call_voice(&crate::config::VoiceConfig {
                piper_binary: binary.clone(),
                piper_model: model.clone(),
                piper_disabled: false,
                ..Default::default()
            });
        }
    }
}

pub(crate) fn selection_for(config: &crate::config::VoiceConfig, mac: bool) -> Selection {
    let model = crate::speech::providers::packs::selected(&config.piper_model);
    let engine = engine::engine(mac, config.piper_disabled, &config.piper_binary, &model);
    let local = matches!(engine, engine::Engine::Piper | engine::Engine::Incomplete);
    Selection {
        engine,
        prefs: preview_for(&chosen_in(config), local),
        model: local.then(|| (config.piper_binary.clone(), model.into_owned())),
        language: config.language.clone(),
    }
}

fn preview_for(chosen: &Prefs, local: bool) -> Prefs {
    if local { Prefs { pace: chosen.pace, ..Prefs::default() } } else { chosen.clone() }
}

fn start(
    chosen: &Prefs,
    language: &str,
    voice_language: Option<&str>,
    local: Option<&Selection>,
    inventory: Option<&[Voice]>,
) -> Result<Sample, Wrong> {
    // A named preview must never borrow another narrator, even if the
    // inventory changes between opening the menu and pressing Try.
    if local.is_none() && !chosen.voice.is_empty() && voice_language.is_none() {
        return Err(Wrong::Voice(NoVoice::Unavailable));
    }
    let voice_language = voice_language.filter(|tag| !tag.trim().is_empty());
    let words = words_for(chosen, language, voice_language);
    let ticket = floor::with(|floor| floor.claim_clean()).map_err(|_| Wrong::Busy)?;
    let id = SpeechId::in_reading(Call::next(), 0);
    let said = floor::with(|floor| {
        // The sample is said with this choice and no other, and what the process was set to is put back as it was.
        let before = preferences();
        set_preferences(Prefs { anywhere: true, ..chosen.clone() });
        let said = floor.voice(ticket).map(|voice| {
            if let Some(_selection) = local {
                #[cfg(any(target_os = "macos", windows))]
                _selection.apply_model(voice);
                voice.speak(id, words, language)
            } else {
                if let Some(voices) = inventory {
                    voice.prepare_preview(voices);
                } else {
                    voice.prepare();
                }
                voice.speak(id, words, voice_language.unwrap_or(language))
            }
        });
        set_preferences(before);
        said
    });
    match said {
        Some(Ok(())) => Ok(Sample { ticket, id, selection: None }),
        Some(Err(why)) => {
            floor::let_go(ticket);
            Err(Wrong::Voice(why))
        }
        None => {
            floor::let_go(ticket);
            Err(Wrong::Busy)
        }
    }
}

/// The pace that the file's word asks for.
pub(crate) fn pace_of(rate: crate::config::SpeechRate) -> Pace {
    match rate {
        crate::config::SpeechRate::Slow => Pace::Slow,
        crate::config::SpeechRate::Normal => Pace::Normal,
        crate::config::SpeechRate::Fast => Pace::Fast,
    }
}

/// What the person chose in the settings, as the voice takes it.
pub(crate) fn chosen_in(voice: &crate::config::VoiceConfig) -> Prefs {
    Prefs { voice: voice.speech_voice.trim().to_string(), pace: pace_of(voice.speech_rate), anywhere: false }
}

#[cfg(test)]
mod tests;
