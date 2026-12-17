//! What the system will and will not do with the person's voice, so that a window can say it before anyone speaks: where the recognizer runs, whether it
//! can be reached just now, and which microphone the system would listen to. It asks the system what dictation asks it, and nothing is sent anywhere:
//! recognition is on this Mac where the language has a model for it, and Apple's own (as for dictation) where it has not.

/// What the system says of recognizing one language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The language as a person names it, in its own letters (`English (United States)`), and as the system's identifier of it (`ru_RU`) where the system has no name for it; empty
    /// where it does not know the one that was asked for.
    pub language: String,
    /// The system has a recognizer for the language.
    pub known: bool,
    /// The recognizer can take audio just now: it may not, with Dictation turned off in the system's settings or where a language needs a connection.
    pub available: bool,
    /// The language has a model that runs on this Mac.
    pub on_device: bool,
    /// The microphone that the system would listen to, by its name; none where the Mac has none.
    pub input: Option<String>,
}

/// Where what the person says is recognized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On this Mac: the sound does not leave it.
    OnThisMac,
    /// By Apple's servers, as the system's own dictation does it for a language that has no model on this Mac, or where it was not asked to stay.
    AppleServers,
    /// It cannot be done now: the language is not one the system recognizes, or its recognizer is not available.
    Nowhere,
}

impl Limits {
    /// Where the words are recognized when the person asked to stay on this Mac (`Config::on_device`) or did not. A language without a model here goes
    /// to Apple's servers whatever was asked: that is the system's own way, and the window can say so before the first word.
    pub fn place(&self, on_device: bool) -> Place {
        if !self.known || !self.available {
            Place::Nowhere
        } else if on_device && self.on_device {
            Place::OnThisMac
        } else {
            Place::AppleServers
        }
    }
}

/// What the system says of `language` (empty is the system's own). Reads settings of the system and opens nothing, so it asks the person nothing.
#[cfg(target_os = "macos")]
pub fn recognition(language: &str) -> Limits {
    use objc2::AllocAnyThread as _;
    use objc2_av_foundation::{AVCaptureDevice, AVMediaTypeAudio};
    use objc2_foundation::{NSLocale, NSString};
    use objc2_speech::SFSpeechRecognizer;

    let language = language.trim();
    // SAFETY: plain initialisers of the system's own classes, and reads of their properties; nothing is kept.
    unsafe {
        let recognizer = if language.is_empty() {
            SFSpeechRecognizer::init(SFSpeechRecognizer::alloc())
        } else {
            let locale = NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &NSString::from_str(language));
            SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale)
        };
        let input = AVMediaTypeAudio
            .and_then(|audio| AVCaptureDevice::defaultDeviceWithMediaType(audio))
            .map(|device| device.localizedName().to_string());
        match recognizer {
            Some(recognizer) => {
                let locale = recognizer.locale();
                let identifier = locale.localeIdentifier();
                let name = locale.localizedStringForLocaleIdentifier(&identifier).to_string();
                Limits {
                    language: if name.trim().is_empty() { identifier.to_string() } else { name },
                    known: true,
                    available: recognizer.isAvailable(),
                    on_device: recognizer.supportsOnDeviceRecognition(),
                    input,
                }
            }
            None => Limits { language: String::new(), known: false, available: false, on_device: false, input },
        }
    }
}

/// Only a Mac has a recognizer to ask.
#[cfg(not(target_os = "macos"))]
pub fn recognition(_language: &str) -> Limits {
    Limits { language: String::new(), known: false, available: false, on_device: false, input: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(known: bool, available: bool, on_device: bool) -> Limits {
        Limits { language: "en_US".into(), known, available, on_device, input: Some("Built-in Microphone".into()) }
    }

    #[test]
    fn a_language_with_a_model_here_stays_here_when_asked_to() {
        assert_eq!(limits(true, true, true).place(true), Place::OnThisMac);
    }

    #[test]
    fn a_language_without_a_model_here_goes_to_apple_whatever_was_asked() {
        assert_eq!(limits(true, true, false).place(true), Place::AppleServers);
        assert_eq!(limits(true, true, false).place(false), Place::AppleServers);
    }

    #[test]
    fn not_asking_to_stay_leaves_it_to_the_system() {
        assert_eq!(limits(true, true, true).place(false), Place::AppleServers);
    }

    #[test]
    fn a_recognizer_that_is_not_there_or_not_available_recognizes_nowhere() {
        assert_eq!(limits(false, false, false).place(true), Place::Nowhere);
        assert_eq!(limits(true, false, true).place(true), Place::Nowhere);
    }
}
