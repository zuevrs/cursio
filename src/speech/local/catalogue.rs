//! Where the optional local recognizer is offered, and on what evidence.
//!
//! The system's own recognizer is the way to dictate everywhere and stays so: it is the default, it is what a person who never opens this page has, and nothing here changes it. The local
//! engine is only OFFERED, for one language on one kind of computer, where the evidence shows a gain that a person would feel: a capability that the system lacks on that computer, or a measured
//! gain over what the system has, in a run on that kind of computer that paired the two. What counts as evidence is the table `MEASURED` and nothing else. A note that says a result exists is not
//! a result, and a result on one kind of computer says nothing about another.
//!
//! What the table holds, as the order that supplied it quoted it (the files of the run itself were not on the computer that this was written on, so the numbers are read from the order and not
//! from them):
//! - Windows on an x86-64 processor: the PC that was measured has no recognizer of its own that takes free Russian speech without a network. The engine heard nine held-out clips of Russian
//!   with 5.7 in a hundred words wrong, nine of English with 4.8, and nine of speech that mixes the two with 15.9. It kept exact commands in none of the clips that held them (0 of 2 in English, 0 of 3
//!   in mixed speech): it is for dictation, and a person is told so. Its own call to stop did not stop it in any of twelve tries, so it is stopped as a program and an answer that comes late is thrown
//!   away (`engine`).
//! - A Mac with Apple silicon: no paired result was supplied, so nothing is offered there. The system's recognizer is the one, until a run on a Mac shows a gain.
//! - Any other system or processor: nothing was looked at, so nothing is offered.
//!
//! Even where a result exists, the engine is offered for a language only while the system has no recognizer of its own for it on that computer without a network (`System`), and only while the
//! program that does the work is staged for that kind of computer (`pins`): both are read where the offer is made, never assumed.

/// The kinds of computer that a result was measured on. Anything else is `Other`, and nothing is offered on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Platform {
    /// A Mac with Apple silicon.
    MacArm,
    /// A PC with Windows on an x86-64 processor: the kind of PC that the paired run was made on.
    WindowsX64,
    /// Any other system or processor (Linux, Windows on Arm, a Mac with an Intel processor).
    Other,
}

impl Platform {
    /// The kind of computer this program runs on.
    pub const fn this() -> Platform {
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            Platform::MacArm
        } else if cfg!(all(windows, target_arch = "x86_64")) {
            Platform::WindowsX64
        } else {
            Platform::Other
        }
    }

    /// The word for it in a file, a log and a test.
    pub const fn word(self) -> &'static str {
        match self {
            Platform::MacArm => "mac-arm64",
            Platform::WindowsX64 => "windows-x64",
            Platform::Other => "other",
        }
    }
}

/// What the system's own recognizer has for a language on this computer, as whoever reads the system says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    /// It takes free speech in the language with no network.
    Offline,
    /// It has the language only through a service on the network.
    OnlineOnly,
    /// It has the language in no way.
    Nothing,
    /// It was not asked, or it could not be read: no claim either way.
    Unknown,
}

/// What a run on one kind of computer found for one language: how many clips the engine heard, and how many words in a thousand it got wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measured {
    pub platform: Platform,
    /// The language by itself, in lower case: `ru`.
    pub language: &'static str,
    /// The clips of it that were held out and heard.
    pub clips: u8,
    /// Words wrong in a thousand over those clips (57 is 5.7 in a hundred).
    pub wrong_per_mille: u16,
}

/// Every result that was supplied, and nothing that was only said to exist. A row is added with the run that made it, never before; a language that no row has is not offered.
pub const MEASURED: [Measured; 2] = [
    Measured { platform: Platform::WindowsX64, language: "ru", clips: 9, wrong_per_mille: 57 },
    Measured { platform: Platform::WindowsX64, language: "en", clips: 9, wrong_per_mille: 48 },
];

/// The same run on speech that mixes Russian and English: worse than either, and said where the engine is offered.
pub const MIXED: Measured = Measured { platform: Platform::WindowsX64, language: "ru+en", clips: 9, wrong_per_mille: 159 };

/// Whether the engine is offered for a language on this computer, and why it is not when it is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    Offered,
    Held(Held),
}

impl Offer {
    pub fn is_offered(self) -> bool {
        self == Offer::Offered
    }
}

/// Why nothing is offered. These are for the log, the tests and the report, and are never drawn: a person is shown an offer or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// The system or the processor is not one that the engine was looked at on.
    UnknownPlatform,
    /// The kind of computer is known, and no paired result for it was supplied.
    NoResult,
    /// The language is none, or is not one that a result covers.
    Unmeasured,
    /// The system's own recognizer takes the language with no network here: no gain is shown.
    SystemHasIt,
    /// What the system has is not known: nothing is claimed.
    SystemUnknown,
    /// The program that does the work has no pinned digest for this kind of computer yet: it is not staged.
    NotStaged,
}

/// The language by itself, in lower case, of what the settings or the system call it (`ru-RU`, `ru_RU.UTF-8`, `RU`): none for what names no language (`auto`, the empty text, the system's own).
pub fn base_language(text: &str) -> Option<String> {
    let first = text.trim().split(['-', '_', '.', '@']).next()?;
    ((2..=3).contains(&first.len()) && first.bytes().all(|byte| byte.is_ascii_alphabetic()) && !first.eq_ignore_ascii_case("auto")).then(|| first.to_ascii_lowercase())
}

/// The language that the recognizer on this computer is asked for, from `setting` (what a person chose, or what a talk was begun in) and, only where it is wanted, what the system is set to. A setting
/// that names no language (none, or `auto`, which has no keyboard to go by here) is the system's, and the model takes a language by its name: "the system's" is none, so it is turned into the system's
/// own. The card in Settings and the second try at a kept sound both ask this, so that they cannot say different things of one setting.
pub fn asked_language(setting: &str, system: impl FnOnce() -> Option<String>) -> String {
    let setting = setting.trim();
    if setting.is_empty() || setting.eq_ignore_ascii_case("auto") {
        return system().unwrap_or_default();
    }
    setting.to_string()
}

/// Whether the engine is offered for `language` on `platform`, where the system has `system` for it and the program is `staged` (it has a pinned digest) for that kind of computer. The reasons come in
/// the order of what is most basic: the computer, the evidence, the language, the gap, and last the program.
pub fn offer(platform: Platform, language: &str, system: System, staged: bool) -> Offer {
    if platform == Platform::Other {
        return Offer::Held(Held::UnknownPlatform);
    }
    if !MEASURED.iter().any(|row| row.platform == platform) {
        return Offer::Held(Held::NoResult);
    }
    let Some(language) = base_language(language) else { return Offer::Held(Held::Unmeasured) };
    if !MEASURED.iter().any(|row| row.platform == platform && row.language == language) {
        return Offer::Held(Held::Unmeasured);
    }
    match system {
        System::Offline => return Offer::Held(Held::SystemHasIt),
        System::Unknown => return Offer::Held(Held::SystemUnknown),
        System::OnlineOnly | System::Nothing => {}
    }
    if !staged {
        return Offer::Held(Held::NotStaged);
    }
    Offer::Offered
}

/// The languages that the engine is offered for on `platform`, in the order of the table, where `system` says what the system has for each and the program is `staged`.
pub fn offered_languages(platform: Platform, system: impl Fn(&str) -> System, staged: bool) -> Vec<&'static str> {
    MEASURED
        .iter()
        .filter(|row| row.platform == platform && offer(platform, row.language, system(row.language), staged).is_offered())
        .map(|row| row.language)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYSTEMS: [System; 4] = [System::Offline, System::OnlineOnly, System::Nothing, System::Unknown];
    const PLATFORMS: [Platform; 3] = [Platform::MacArm, Platform::WindowsX64, Platform::Other];
    const MODEL_LANGUAGES: [&str; 12] = ["ru", "en", "de", "fr", "es", "it", "pl", "uk", "cs", "nl", "pt", "sv"];

    #[test]
    fn a_missing_capability_on_the_measured_computer_is_an_offer() {
        for system in [System::Nothing, System::OnlineOnly] {
            assert_eq!(offer(Platform::WindowsX64, "ru-RU", system, true), Offer::Offered, "Russian where the system has no recognizer of its own: {system:?}");
            assert_eq!(offer(Platform::WindowsX64, "en-US", system, true), Offer::Offered, "English where the PC lacks one: {system:?}");
        }
    }

    #[test]
    fn a_recognizer_of_the_system_that_works_without_a_network_is_never_replaced() {
        for language in ["ru", "en", "ru-RU", "en-GB"] {
            assert_eq!(offer(Platform::WindowsX64, language, System::Offline, true), Offer::Held(Held::SystemHasIt), "{language}");
        }
    }

    #[test]
    fn what_the_system_has_is_asked_and_not_assumed() {
        assert_eq!(offer(Platform::WindowsX64, "ru", System::Unknown, true), Offer::Held(Held::SystemUnknown));
    }

    #[test]
    fn a_mac_is_offered_nothing_because_no_paired_result_was_supplied() {
        for language in MODEL_LANGUAGES {
            for system in SYSTEMS {
                for staged in [true, false] {
                    assert_eq!(offer(Platform::MacArm, language, system, staged), Offer::Held(Held::NoResult), "{language} {system:?} staged {staged}");
                }
            }
        }
    }

    #[test]
    fn an_unknown_computer_is_offered_nothing() {
        for language in MODEL_LANGUAGES {
            for system in SYSTEMS {
                assert_eq!(offer(Platform::Other, language, system, true), Offer::Held(Held::UnknownPlatform), "{language} {system:?}");
            }
        }
    }

    #[test]
    fn a_language_that_no_result_covers_is_not_offered_though_the_model_lists_it() {
        for language in MODEL_LANGUAGES.iter().filter(|language| !["ru", "en"].contains(language)) {
            assert_eq!(offer(Platform::WindowsX64, language, System::Nothing, true), Offer::Held(Held::Unmeasured), "{language}");
        }
        for none in ["", "auto", "AUTO", "  ", "x", "1234", "r1"] {
            assert_eq!(offer(Platform::WindowsX64, none, System::Nothing, true), Offer::Held(Held::Unmeasured), "{none:?}");
        }
    }

    #[test]
    fn the_program_must_be_staged_and_that_is_the_last_thing_asked() {
        assert_eq!(offer(Platform::WindowsX64, "ru", System::Nothing, false), Offer::Held(Held::NotStaged));
        assert_eq!(offer(Platform::WindowsX64, "ru", System::Offline, false), Offer::Held(Held::SystemHasIt), "the gap is asked before the program");
        assert_eq!(offer(Platform::MacArm, "ru", System::Nothing, false), Offer::Held(Held::NoResult), "the evidence is asked before the program");
    }

    #[test]
    fn exactly_the_measured_languages_of_the_measured_computer_with_a_gap_are_offered() {
        let mut offered = Vec::new();
        for platform in PLATFORMS {
            for language in MODEL_LANGUAGES {
                for system in SYSTEMS {
                    if offer(platform, language, system, true).is_offered() {
                        offered.push((platform, language, system));
                    }
                }
            }
        }
        assert_eq!(
            offered,
            [
                (Platform::WindowsX64, "ru", System::OnlineOnly),
                (Platform::WindowsX64, "ru", System::Nothing),
                (Platform::WindowsX64, "en", System::OnlineOnly),
                (Platform::WindowsX64, "en", System::Nothing)
            ]
        );
    }

    #[test]
    fn the_list_of_offered_languages_follows_each_languages_own_gap() {
        let only_english_is_there = |language: &str| if language == "en" { System::Offline } else { System::Nothing };
        assert_eq!(offered_languages(Platform::WindowsX64, only_english_is_there, true), ["ru"]);
        assert_eq!(offered_languages(Platform::WindowsX64, |_| System::Nothing, true), ["ru", "en"]);
        assert!(offered_languages(Platform::WindowsX64, |_| System::Nothing, false).is_empty());
        assert!(offered_languages(Platform::MacArm, |_| System::Nothing, true).is_empty());
    }

    #[test]
    fn a_row_of_the_table_is_a_result_and_not_a_marker() {
        for row in MEASURED.iter().chain([&MIXED]) {
            assert!(row.clips > 0, "{row:?} was heard on no clip");
            assert!(row.wrong_per_mille > 0 && row.wrong_per_mille < 1000, "{row:?} has no measure");
            assert_ne!(row.platform, Platform::Other, "{row:?}: a result is of a kind of computer that is known");
        }
        let languages: Vec<_> = MEASURED.iter().map(|row| (row.platform, row.language)).collect();
        for (at, one) in languages.iter().enumerate() {
            assert!(!languages[at + 1..].contains(one), "{one:?} has two rows");
        }
    }

    #[test]
    fn a_language_is_read_by_itself_whatever_way_it_is_written() {
        assert_eq!(base_language("ru-RU").as_deref(), Some("ru"));
        assert_eq!(base_language("ru_RU.UTF-8").as_deref(), Some("ru"));
        assert_eq!(base_language("EN").as_deref(), Some("en"));
        assert_eq!(base_language(" en-US ").as_deref(), Some("en"));
        assert_eq!(base_language("auto"), None);
        assert_eq!(base_language(""), None);
        assert_eq!(base_language("-"), None);
    }

    /// The model takes a language by the name that `base_language` reads, so a setting that names none (the default one is empty) must become the system's own name before the engine is asked, or
    /// the second try at a kept sound could only ever end in "does not take the language" while the card in Settings has already said that it does.
    #[test]
    fn a_setting_that_names_no_language_is_the_systems_and_a_named_one_is_kept_as_it_is() {
        let system = || Some("ru-RU".to_string());
        for none in ["", "  ", "auto", "AUTO", " Auto "] {
            assert_eq!(base_language(none), None, "{none:?} names no language to the model");
            assert_eq!(asked_language(none, system), "ru-RU", "{none:?}");
            assert_eq!(base_language(&asked_language(none, system)).as_deref(), Some("ru"), "{none:?}: what is asked is a language that the model can be asked for");
        }
        assert_eq!(asked_language(" en-US ", || panic!("a language that was named does not ask the system")), "en-US");
        assert_eq!(asked_language("ru", || panic!("nor does a bare one")), "ru");
        assert_eq!(asked_language("", || None), "", "where the system says none, none is asked and the engine says that it does not take it");
        assert_eq!(asked_language("auto", || None), "");
    }

    #[test]
    fn this_computer_is_one_kind_and_the_words_of_the_kinds_differ() {
        let this = Platform::this();
        assert!(PLATFORMS.contains(&this));
        let words: Vec<_> = PLATFORMS.iter().map(|platform| platform.word()).collect();
        for (at, word) in words.iter().enumerate() {
            assert!(!words[at + 1..].contains(word), "{word}");
        }
    }
}
