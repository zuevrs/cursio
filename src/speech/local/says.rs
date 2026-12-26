//! The words for everything that can stand in a person's way to the recognizer on this computer, each with what to do about it.
//!
//! A line says what is the matter in at most the length that a line under a name in Settings holds (`HINT_MOST`), and, where there is something to do, the thing is a `Fix`, which the card turns into
//! a button and the strip over a Thread's field into a word. Nothing here blames the person, none of it is the engine's own English where the cause is known, and where the cause is not known the
//! engine's words are given after a colon, cut to a line. A stop that was meant (`Trouble::Cancelled`) has no words.

use super::catalogue::Held;
use super::ear::Fault as EarFault;
use super::engine::Trouble;
use super::fetch::{Fault as FetchFault, Outcome};
use super::ready::{Microphone, Need};
use super::store::NotRemoved;

/// The most characters of a line that is meant for a row of Settings, in English: the limit of a hint there. A cause that the system or the engine words (`why`) can run past it, and is cut by the row.
pub const HINT_MOST: usize = 90;

/// What is to be done about it, which the card turns into a button (or a line that names the place).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    /// A press on `Download`: it goes on from what is there.
    Download,
    /// A press on `Retry`, which goes on from the part that was kept.
    Retry,
    /// Take the file away and fetch it again.
    RemoveAndDownload,
    /// Check the file that is there.
    Verify,
    /// Make room on the disk; the line says how much.
    FreeSpace,
    /// Choose a language that the model takes.
    ChooseLanguage,
    /// Go back to the system's recognizer.
    UseSystem,
    /// Install Cursio again: a file that belongs to it is missing or is not the one that came.
    Reinstall,
    AllowMicrophone,
    ConnectMicrophone,
    /// Try once more: it may pass.
    TryAgain,
    /// Nothing that a person can do (an address that has gone, another window that is downloading).
    Nothing,
}

/// A line for the person, and the way out of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub line: String,
    pub fix: Fix,
}

fn said(line: impl Into<String>, fix: Fix) -> Said {
    Said { line: line.into(), fix }
}

/// A size as a person reads it: megabytes under a gigabyte, gigabytes above, whole numbers.
pub fn size(bytes: u64) -> String {
    const MB: u64 = 1_000_000;
    const GB: u64 = 1_000_000_000;
    if bytes >= GB { tr_f!("{n} GB", n = (bytes + GB / 2) / GB) } else { tr_f!("{n} MB", n = (bytes + MB / 2) / MB) }
}

/// What a person is told before the model is fetched, and again while the button is there: the language it is for, what it weighs, and the room on the disk where it goes (left out where the disk
/// could not be asked).
pub fn facts(language: &str, bytes: u64, free: Option<u64>) -> String {
    match free {
        Some(free) => tr_f!("{language}: {size} to download, {free} free on the disk", language = language, size = size(bytes), free = size(free)),
        None => tr_f!("{language}: {size} to download", language = language, size = size(bytes)),
    }
}

/// What stands in the way (`ready::readiness`), for `language` as the person chose it.
pub fn need(need: &Need, language: &str) -> Said {
    match need {
        Need::NotOffered(held) => said(not_offered(*held, language), Fix::UseSystem),
        Need::LanguageNotTaken => said(tr_f!("It does not take {language}: choose another language or the system's recognizer", language = language), Fix::ChooseLanguage),
        Need::ProgramMissing => said(tr!("The speech program is missing: install Cursio again"), Fix::Reinstall),
        Need::ProgramWrong => said(tr!("The speech program is not the one that came with Cursio"), Fix::Reinstall),
        Need::Download { bytes, have, .. } if *have > 0 => {
            said(tr_f!("Stopped at {have} of {size}: it goes on from there", have = size(*have), size = size(*bytes)), Fix::Download)
        }
        Need::Download { .. } => said(tr!("The speech model is not downloaded yet"), Fix::Download),
        Need::NoRoom { need, free } => said(tr_f!("Not enough room: {need} more are needed and {free} are free", need = size(*need), free = size(*free)), Fix::FreeSpace),
        Need::Verify => said(tr!("A model file is there that Cursio did not download: check it first"), Fix::Verify),
        Need::Damaged => said(tr!("The model file is damaged: remove it and download it again"), Fix::RemoveAndDownload),
        Need::Unreadable(why) => said(tr_f!("The model file cannot be read: {why}", why = why), Fix::TryAgain),
        Need::Microphone(Microphone::Denied) => {
            said(tr!("The microphone is off for desktop apps: allow it in the privacy settings"), Fix::AllowMicrophone)
        }
        Need::Microphone(Microphone::NoDevice) => said(tr!("No microphone was found: connect one"), Fix::ConnectMicrophone),
        Need::Microphone(_) => said(tr!("The microphone cannot be used right now: try again"), Fix::TryAgain),
    }
}

/// Why the recognizer on this computer is not available where it was chosen.
fn not_offered(held: Held, language: &str) -> String {
    match held {
        Held::UnknownPlatform => tr!("Not available on this kind of computer").to_string(),
        Held::NoResult | Held::Unmeasured => tr_f!("Not shown to work for {language} here", language = language),
        Held::NotStaged => tr!("Not part of this build of Cursio").to_string(),
        Held::SystemHasIt | Held::SystemUnknown => tr!("The system's recognizer is used here").to_string(),
    }
}

/// A failure of the engine while it was asked for words, or none where it was a stop that was meant.
pub fn trouble(trouble: &Trouble, language: &str) -> Option<Said> {
    Some(match trouble {
        Trouble::Cancelled | Trouble::Superseded => return None,
        Trouble::TimedOut => said(tr!("The speech model took too long: try again"), Fix::TryAgain),
        Trouble::TooLong => said(tr!("Too long to recognize at once: say less before you stop"), Fix::TryAgain),
        Trouble::Language => need(&Need::LanguageNotTaken, language),
        Trouble::ProgramMissing => need(&Need::ProgramMissing, language),
        Trouble::ProgramWrong => need(&Need::ProgramWrong, language),
        Trouble::NotStarted(why) => said(tr_f!("The speech program could not be started: {why}", why = why), Fix::Reinstall),
        Trouble::ModelMissing => said(tr!("The speech model is gone from the disk: download it again"), Fix::Download),
        Trouble::ModelDamaged => need(&Need::Damaged, language),
        Trouble::ModelUnreadable(why) => need(&Need::Unreadable(why.clone()), language),
        Trouble::ModelRefused(_) => said(tr!("The speech program cannot read the model: remove it and download it again"), Fix::RemoveAndDownload),
        Trouble::Backend(_) => said(tr!("The speech model could not run: try again"), Fix::TryAgain),
        Trouble::OutOfMemory => said(tr!("Not enough memory for the speech model: close other programs"), Fix::UseSystem),
        Trouble::Disk(why) => said(tr_f!("The sound could not be put on the disk: {why}", why = why), Fix::FreeSpace),
        Trouble::Crashed(how) => said(tr_f!("The speech program stopped ({how}): try again", how = how), Fix::TryAgain),
        Trouble::NoAnswer => said(tr!("The speech program gave no answer: try again"), Fix::TryAgain),
        Trouble::Engine(words) => said(tr_f!("The speech program failed: {words}", words = words), Fix::TryAgain),
    })
}

/// A failure of a capture (`ear::Fault`), which is what the window is told when the microphone or the engine gives out while it listens.
pub fn fault(fault: &EarFault, language: &str) -> Option<Said> {
    match fault {
        EarFault::Source(why) => Some(said(tr_f!("The microphone stopped: {why}", why = why), Fix::TryAgain)),
        EarFault::Engine(inner) => trouble(inner, language),
        EarFault::TooSlow => Some(said(tr!("This computer is too slow for the recognizer on it"), Fix::UseSystem)),
        EarFault::Threads(why) => Some(said(tr_f!("The recognizer could not be started: {why}", why = why), Fix::TryAgain)),
    }
}

/// What a download that did not end in the model comes to, or none where it did (or was stopped by the person).
pub fn download(outcome: &Outcome) -> Option<Said> {
    match outcome {
        Outcome::Changed | Outcome::Installed | Outcome::Already | Outcome::Stopped { .. } => None,
        Outcome::NoRoom { need, free } => Some(said(tr_f!("Not enough room: {need} more are needed and {free} are free", need = size(*need), free = size(*free)), Fix::FreeSpace)),
        Outcome::Failed { fault, .. } => Some(road(fault)),
        Outcome::Damaged(_) => Some(said(tr!("What came is not the speech model, so it was not installed: try again"), Fix::Retry)),
        Outcome::Busy => Some(said(tr!("Another window is downloading the speech model"), Fix::Nothing)),
        Outcome::Blocked(why) => Some(said(tr_f!("The folder for the model cannot be used: {why}", why = why), Fix::TryAgain)),
    }
}

fn road(fault: &FetchFault) -> Said {
    match fault {
        FetchFault::Stopped => said(tr!("The download was stopped"), Fix::Retry),
        FetchFault::Road(why) => said(tr_f!("The download stopped: {why}", why = why), Fix::Retry),
        FetchFault::Gone => said(tr!("The model is no longer at its address: update Cursio"), Fix::Nothing),
        FetchFault::Foreign => said(tr!("The model's address leads to a host that Cursio does not follow"), Fix::Nothing),
        FetchFault::Disk(why) => said(tr_f!("The disk refused the download: {why}", why = why), Fix::FreeSpace),
        FetchFault::TooBig => said(tr!("More came than the model is: try the download again"), Fix::Retry),
        FetchFault::NotStarted(why) => said(tr_f!("The download program could not be started: {why}", why = why), Fix::TryAgain),
        FetchFault::Incomplete => said(tr!("The download ended early: it goes on from there"), Fix::Retry),
    }
}

/// Why the model was not taken away.
pub fn not_removed(why: &NotRemoved) -> Said {
    match why {
        NotRemoved::InUse => said(tr!("The model is in use: remove it when the recognition is over"), Fix::TryAgain),
        NotRemoved::Downloading => said(tr!("The model is being downloaded: stop that first"), Fix::Nothing),
        NotRemoved::Failed(why) => said(tr_f!("The model could not be removed: {why}", why = why), Fix::TryAgain),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::local::verify::Wrong;

    fn every_need() -> Vec<Need> {
        vec![
            Need::NotOffered(Held::NoResult),
            Need::NotOffered(Held::UnknownPlatform),
            Need::NotOffered(Held::NotStaged),
            Need::NotOffered(Held::SystemHasIt),
            Need::LanguageNotTaken,
            Need::ProgramMissing,
            Need::ProgramWrong,
            Need::Download { bytes: 739_508_576, have: 0, free: Some(5_000_000_000) },
            Need::Download { bytes: 739_508_576, have: 300_000_000, free: None },
            Need::NoRoom { need: 739_508_576, free: 100_000_000 },
            Need::Verify,
            Need::Damaged,
            Need::Unreadable("permission was denied".into()),
            Need::Microphone(Microphone::Denied),
            Need::Microphone(Microphone::NoDevice),
            Need::Microphone(Microphone::Unknown),
        ]
    }

    fn every_trouble() -> Vec<Trouble> {
        vec![
            Trouble::TimedOut,
            Trouble::TooLong,
            Trouble::Language,
            Trouble::ProgramMissing,
            Trouble::ProgramWrong,
            Trouble::NotStarted("it is not there".into()),
            Trouble::ModelMissing,
            Trouble::ModelDamaged,
            Trouble::ModelUnreadable("permission was denied".into()),
            Trouble::ModelRefused("gguf load error".into()),
            Trouble::Backend("backend error".into()),
            Trouble::OutOfMemory,
            Trouble::Disk("the disk is full".into()),
            Trouble::Crashed("exit 3".into()),
            Trouble::NoAnswer,
            Trouble::Engine("something".into()),
        ]
    }

    #[test]
    fn every_case_has_a_line_and_a_way_out() {
        for case in every_need() {
            let said = need(&case, "ru-RU");
            assert!(!said.line.trim().is_empty(), "{case:?}");
            assert!(!said.line.contains('{') && !said.line.contains('}'), "a hole was left in {case:?}: {}", said.line);
        }
        for case in every_trouble() {
            let said = trouble(&case, "ru-RU").unwrap_or_else(|| panic!("{case:?} has words"));
            assert!(!said.line.trim().is_empty() && !said.line.contains('{'), "{case:?}: {}", said.line);
        }
    }

    #[test]
    fn a_line_for_a_row_of_settings_is_no_longer_than_a_hint_may_be() {
        // The causes that the system and the engine word are as long as they are; the rest are ours, and are held to the line.
        for case in every_need() {
            let said = need(&case, "ru-RU");
            assert!(said.line.chars().count() <= HINT_MOST, "{case:?} runs past a hint: {} ({})", said.line, said.line.chars().count());
        }
        for case in every_trouble() {
            let said = trouble(&case, "ru-RU").expect("words");
            assert!(said.line.chars().count() <= HINT_MOST, "{case:?} runs past a hint: {} ({})", said.line, said.line.chars().count());
        }
    }

    #[test]
    fn a_stop_that_was_meant_has_no_words() {
        assert_eq!(trouble(&Trouble::Cancelled, "en"), None);
        assert_eq!(trouble(&Trouble::Superseded, "en"), None);
        assert_eq!(download(&Outcome::Stopped { kept: 10 }), None);
        assert_eq!(download(&Outcome::Installed), None);
        assert_eq!(download(&Outcome::Already), None);
    }

    #[test]
    fn each_thing_in_the_way_points_at_the_one_thing_to_do() {
        let fix = |case: Need| need(&case, "ru-RU").fix;
        assert_eq!(fix(Need::Download { bytes: 1, have: 0, free: None }), Fix::Download);
        assert_eq!(fix(Need::NoRoom { need: 1, free: 0 }), Fix::FreeSpace);
        assert_eq!(fix(Need::Damaged), Fix::RemoveAndDownload);
        assert_eq!(fix(Need::Verify), Fix::Verify);
        assert_eq!(fix(Need::LanguageNotTaken), Fix::ChooseLanguage);
        assert_eq!(fix(Need::ProgramMissing), Fix::Reinstall);
        assert_eq!(fix(Need::ProgramWrong), Fix::Reinstall);
        assert_eq!(fix(Need::NotOffered(Held::Unmeasured)), Fix::UseSystem);
        assert_eq!(fix(Need::Microphone(Microphone::Denied)), Fix::AllowMicrophone);
        assert_eq!(fix(Need::Microphone(Microphone::NoDevice)), Fix::ConnectMicrophone);
    }

    #[test]
    fn what_comes_before_a_download_is_the_language_the_size_and_the_room() {
        let line = facts("Russian", 739_508_576, Some(128_000_000_000));
        for fact in ["Russian", "740 MB", "128 GB free"] {
            assert!(line.contains(fact), "{fact} is told before anything is fetched: {line}");
        }
        let unknown = facts("Russian", 739_508_576, None);
        assert!(unknown.contains("Russian") && unknown.contains("740 MB") && !unknown.contains("free"), "room that cannot be told is not told: {unknown}");
        assert!(line.chars().count() <= HINT_MOST && unknown.chars().count() <= HINT_MOST, "{line}");
    }

    #[test]
    fn a_model_that_is_missing_or_partly_there_says_where_it_stands() {
        let first = need(&Need::Download { bytes: 739_508_576, have: 0, free: None }, "ru-RU");
        assert_eq!(first.fix, Fix::Download);
        let part = need(&Need::Download { bytes: 739_508_576, have: 300_000_000, free: None }, "ru-RU").line;
        assert!(part.contains("300 MB") && part.contains("740 MB"), "{part}");
        let tight = need(&Need::NoRoom { need: 739_508_576, free: 1_234_000_000 }, "ru-RU").line;
        assert!(tight.contains("740 MB") && tight.contains("1 GB"), "{tight}");
    }

    #[test]
    fn what_the_engine_said_is_given_only_where_the_cause_is_not_known() {
        let refused = trouble(&Trouble::ModelRefused("C:\\Users\\me\\model.gguf: gguf load error".into()), "en").expect("words");
        assert!(!refused.line.contains("Users"), "a cause that is known is told in our words: {}", refused.line);
        let other = trouble(&Trouble::Engine("something new".into()), "en").expect("words");
        assert!(other.line.contains("something new"), "{}", other.line);
    }

    #[test]
    fn a_capture_that_failed_is_told_by_what_failed() {
        assert!(fault(&EarFault::Source("the device was unplugged".into()), "en").expect("words").line.contains("the device was unplugged"));
        assert_eq!(fault(&EarFault::TooSlow, "en").expect("words").fix, Fix::UseSystem);
        assert_eq!(fault(&EarFault::Engine(Trouble::OutOfMemory), "en"), trouble(&Trouble::OutOfMemory, "en"));
        assert_eq!(fault(&EarFault::Engine(Trouble::Cancelled), "en"), None);
    }

    #[test]
    fn a_download_that_failed_goes_on_from_the_part_by_a_press_on_retry() {
        for fault in [FetchFault::Road("no network".into()), FetchFault::TooBig, FetchFault::Incomplete, FetchFault::Stopped] {
            let said = download(&Outcome::Failed { fault: fault.clone(), kept: 5 }).expect("words");
            assert_eq!(said.fix, Fix::Retry, "{fault:?}");
        }
        let said = download(&Outcome::Failed { fault: FetchFault::Road("no network".into()), kept: 5 }).expect("words");
        assert!(said.line.contains("no network"), "{}", said.line);
        assert_eq!(download(&Outcome::Damaged(Wrong::Size { want: 2, got: 1 })).expect("words").fix, Fix::Retry);
        assert_eq!(download(&Outcome::Busy).expect("words").fix, Fix::Nothing);
        assert_eq!(download(&Outcome::NoRoom { need: 5, free: 1 }).expect("words").fix, Fix::FreeSpace);
        assert_eq!(download(&Outcome::Blocked("the folder is closed".into())).expect("words").fix, Fix::TryAgain);
    }

    #[test]
    fn a_model_that_cannot_be_removed_says_why() {
        assert_eq!(not_removed(&NotRemoved::InUse).fix, Fix::TryAgain);
        assert_eq!(not_removed(&NotRemoved::Downloading).fix, Fix::Nothing);
        assert!(not_removed(&NotRemoved::Failed("permission was denied".into())).line.contains("permission was denied"));
    }

    #[test]
    fn sizes_are_whole_numbers_of_megabytes_or_gigabytes() {
        assert_eq!(size(739_508_576), "740 MB");
        assert_eq!(size(999_999), "1 MB");
        assert_eq!(size(1_500_000_000), "2 GB");
        assert_eq!(size(0), "0 MB");
    }
}
