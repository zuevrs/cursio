//! What stands between a person and a recognizer on this computer that works: the first thing, and only that, in the order that a person does them.
//!
//! The answer is a value (`Readiness`) computed from what is known and nothing else, so that every case is shown by a test with no disk, no program and no window. `look_program` and `look_model` ask
//! the disk cheaply; the card in Settings and the start of a dictation both read the same answer, so that they cannot disagree.
//!
//! The rule that matters most is in `Look::wants_local`. A person who chose the recognizer on this computer gets it or gets the reason it is not there (`Needs`), and is never moved to the system's
//! recognizer by this: the system's may send the voice to a service, and a choice made for that reason is not undone for a missing file. The way back is a press in Settings (`Fix::UseSystem`).

use super::catalogue::{self, Held, Platform, System};
use super::fetch::MARGIN;
use super::pins::{self, Model, SystemVersion};
use super::store::Standing;
use super::verify;
use std::path::Path;

/// What is known of the program that runs the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramLook {
    /// No program is staged for this kind of computer, or the system here is older than the program was linked for, or its version could not be told: it is not in this build for this computer.
    NotStaged,
    /// It is staged and the file is not there.
    Missing,
    /// It is there and is not the size that was pinned (the digest is read before the first run, `engine::Host::check_program`).
    Wrong,
    Present,
}

/// What Windows or the system says of the microphone before it is opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Microphone {
    #[default]
    Unknown,
    Ready,
    /// The Privacy settings do not let desktop apps use it.
    Denied,
    NoDevice,
}

/// Everything that `readiness` is told.
pub struct Look<'a> {
    pub platform: Platform,
    /// The language that is dictated in, as it is chosen (`ru-RU`).
    pub language: &'a str,
    /// What the system's own recognizer has for it with no network.
    pub system: System,
    pub program: ProgramLook,
    pub model: &'a Model,
    pub standing: &'a Standing,
    /// The room at the place the model goes: none where it could not be told.
    pub free: Option<u64>,
    pub microphone: Microphone,
    /// The person chose the recognizer on this computer (`voice.recognizer`).
    pub wants_local: bool,
}

/// What is the case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Readiness {
    /// Not offered here, and not chosen: nothing is shown, and the system's recognizer is the one.
    Hidden(Held),
    /// Offered or chosen, and this stands in the way.
    Needs(Need),
    /// Everything is in place.
    Ready,
}

impl Readiness {
    /// Whether the recognizer on this computer may be opened now.
    pub fn is_ready(&self) -> bool {
        matches!(self, Readiness::Ready)
    }
}

/// The first thing that stands in the way, with what is needed to tell what to do about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Need {
    /// It was chosen, and there is no evidence that it works here: the table (`catalogue`) has no result for this kind of computer, or no program is staged.
    NotOffered(Held),
    /// The model does not take the language.
    LanguageNotTaken,
    ProgramMissing,
    ProgramWrong,
    /// The model is to be downloaded (or the download taken up from `have` bytes): `bytes` is the whole of it, `free` the room.
    Download { bytes: u64, have: u64, free: Option<u64> },
    /// There is not the room for what is still to come, with the margin that is kept.
    NoRoom { need: u64, free: u64 },
    /// A file stands where the model goes that Cursio did not put there: it is checked before it is used.
    Verify,
    /// The model on the disk is not the pinned one (short, or not a model).
    Damaged,
    /// The model or its folder cannot be read: the system's words.
    Unreadable(String),
    Microphone(Microphone),
}

/// Whether a reason to hold the offer back is one that a person's own choice does not override: nothing says the engine works here, or it is not in the build. That the system has the language, or
/// that this could not be told, are reasons not to push the recognizer on anybody, and not reasons to refuse one that was asked for.
fn stops_a_choice(held: Held) -> bool {
    matches!(held, Held::UnknownPlatform | Held::NoResult | Held::Unmeasured | Held::NotStaged)
}

/// The case, from what is known.
pub fn readiness(look: &Look) -> Readiness {
    let staged = look.program != ProgramLook::NotStaged;
    if let catalogue::Offer::Held(held) = catalogue::offer(look.platform, look.language, look.system, staged) {
        if !look.wants_local {
            return Readiness::Hidden(held);
        }
        // A language that the model cannot do at all is said so, which is more to the point than that nothing was measured for it.
        if !look.model.takes(look.language) {
            return Readiness::Needs(Need::LanguageNotTaken);
        }
        if stops_a_choice(held) {
            return Readiness::Needs(Need::NotOffered(held));
        }
    }
    if !look.model.takes(look.language) {
        return Readiness::Needs(Need::LanguageNotTaken);
    }
    match look.program {
        ProgramLook::Missing => return Readiness::Needs(Need::ProgramMissing),
        ProgramLook::Wrong => return Readiness::Needs(Need::ProgramWrong),
        ProgramLook::NotStaged | ProgramLook::Present => {}
    }
    match look.standing {
        Standing::Installed => {}
        Standing::Unverified => return Readiness::Needs(Need::Verify),
        Standing::Damaged(_) => return Readiness::Needs(Need::Damaged),
        Standing::Unreadable(why) => return Readiness::Needs(Need::Unreadable(why.clone())),
        Standing::Absent | Standing::Partial { .. } => {
            let have = if let Standing::Partial { have } = look.standing { *have } else { 0 };
            let need = look.model.bytes.saturating_sub(have);
            if let Some(free) = look.free
                && free < need.saturating_add(MARGIN)
            {
                return Readiness::Needs(Need::NoRoom { need, free });
            }
            return Readiness::Needs(Need::Download { bytes: look.model.bytes, have, free: look.free });
        }
    }
    match look.microphone {
        Microphone::Denied | Microphone::NoDevice => Readiness::Needs(Need::Microphone(look.microphone)),
        Microphone::Ready | Microphone::Unknown => Readiness::Ready,
    }
}

/// What is known of the program at `path`, asked of the disk cheaply (its size, which a program that was swapped or cut short does not keep), for the system that runs Cursio now.
pub fn look_program(platform: Platform, path: Option<&Path>) -> ProgramLook {
    look_program_on(platform, pins::this_system(), path)
}

/// `look_program` for a system of the version `system`, `None` where it could not be told. A program that was linked for a newer system is not staged on this one, and no program is where the system
/// is not known (`pins::program`): nothing is offered with it, and nothing is run.
pub fn look_program_on(platform: Platform, system: Option<SystemVersion>, path: Option<&Path>) -> ProgramLook {
    let Some(pin) = pins::program(platform, system) else { return ProgramLook::NotStaged };
    let Some(path) = path else { return ProgramLook::Missing };
    match verify::size_of(path) {
        Ok(bytes) if bytes == pin.bytes => ProgramLook::Present,
        Ok(_) | Err(verify::Wrong::NotAFile) => ProgramLook::Wrong,
        Err(_) if !path.exists() => ProgramLook::Missing,
        Err(_) => ProgramLook::Wrong,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::local::verify::Wrong;

    const MODEL: Model = pins::MODEL;

    /// A look at a Windows PC where the table has results, the system has no offline recognizer for the language, the program is staged and present, and the model is installed.
    fn look<'a>(standing: &'a Standing) -> Look<'a> {
        Look {
            platform: Platform::WindowsX64,
            language: "ru-RU",
            system: System::Nothing,
            program: ProgramLook::Present,
            model: &MODEL,
            standing,
            free: Some(100 * 1024 * 1024 * 1024),
            microphone: Microphone::Ready,
            wants_local: false,
        }
    }

    #[test]
    fn everything_in_place_is_ready() {
        assert_eq!(readiness(&look(&Standing::Installed)), Readiness::Ready);
        assert!(readiness(&look(&Standing::Installed)).is_ready());
    }

    #[test]
    fn where_it_is_not_offered_and_not_chosen_nothing_is_shown() {
        let installed = Standing::Installed;
        for (platform, why) in [(Platform::MacArm, Held::NoResult), (Platform::Other, Held::UnknownPlatform)] {
            let look = Look { platform, ..look(&installed) };
            assert_eq!(readiness(&look), Readiness::Hidden(why), "{platform:?}");
        }
        let has_it = Look { system: System::Offline, ..look(&installed) };
        assert_eq!(readiness(&has_it), Readiness::Hidden(Held::SystemHasIt), "the system has the language on this PC: nothing is pushed");
        let unknown = Look { system: System::Unknown, ..look(&installed) };
        assert_eq!(readiness(&unknown), Readiness::Hidden(Held::SystemUnknown));
        let unstaged = Look { program: ProgramLook::NotStaged, ..look(&installed) };
        assert_eq!(readiness(&unstaged), Readiness::Hidden(Held::NotStaged));
        let japanese = Look { language: "ja-JP", ..look(&installed) };
        assert!(matches!(readiness(&japanese), Readiness::Hidden(Held::Unmeasured)), "{:?}", readiness(&japanese));
    }

    #[test]
    fn a_person_who_chose_it_gets_it_or_the_reason_and_never_the_system() {
        let installed = Standing::Installed;
        fn chose(look: Look<'_>) -> Look<'_> {
            Look { wants_local: true, ..look }
        }
        // No evidence that it works here, or not in this build: the choice is refused, with the reason.
        assert_eq!(readiness(&chose(Look { platform: Platform::MacArm, ..look(&installed) })), Readiness::Needs(Need::NotOffered(Held::NoResult)));
        assert_eq!(readiness(&chose(Look { program: ProgramLook::NotStaged, ..look(&installed) })), Readiness::Needs(Need::NotOffered(Held::NotStaged)));
        assert_eq!(readiness(&chose(Look { language: "de-DE", ..look(&installed) })), Readiness::Needs(Need::NotOffered(Held::Unmeasured)), "the model takes German; nothing was measured");
        // The system has the language, or it could not be told: nothing was offered, but the choice that was made stands.
        assert_eq!(readiness(&chose(Look { system: System::Offline, ..look(&installed) })), Readiness::Ready);
        assert_eq!(readiness(&chose(Look { system: System::Unknown, ..look(&installed) })), Readiness::Ready);
    }

    #[test]
    fn a_language_the_model_does_not_take_is_told_before_anything_is_fetched() {
        let absent = Standing::Absent;
        let look = Look { language: "ja-JP", wants_local: true, system: System::Offline, platform: Platform::WindowsX64, ..look(&absent) };
        assert_eq!(readiness(&look), Readiness::Needs(Need::LanguageNotTaken));
    }

    #[test]
    fn the_program_comes_before_the_model() {
        let absent = Standing::Absent;
        assert_eq!(readiness(&Look { program: ProgramLook::Missing, ..look(&absent) }), Readiness::Needs(Need::ProgramMissing));
        assert_eq!(readiness(&Look { program: ProgramLook::Wrong, ..look(&absent) }), Readiness::Needs(Need::ProgramWrong));
    }

    #[test]
    fn a_model_that_is_not_there_is_to_be_downloaded_with_what_it_costs() {
        let bytes = MODEL.bytes;
        let free = Some(100 * 1024 * 1024 * 1024);
        assert_eq!(readiness(&look(&Standing::Absent)), Readiness::Needs(Need::Download { bytes, have: 0, free }));
        assert_eq!(readiness(&look(&Standing::Partial { have: 1000 })), Readiness::Needs(Need::Download { bytes, have: 1000, free }));
        let unknown_room = Look { free: None, ..look(&Standing::Absent) };
        assert_eq!(readiness(&unknown_room), Readiness::Needs(Need::Download { bytes, have: 0, free: None }), "room that cannot be told is not room that is lacking");
    }

    #[test]
    fn a_disk_without_the_room_is_told_the_need_and_the_room_before_any_byte_comes() {
        let tight = Look { free: Some(MODEL.bytes), ..look(&Standing::Absent) };
        assert_eq!(readiness(&tight), Readiness::Needs(Need::NoRoom { need: MODEL.bytes, free: MODEL.bytes }), "the margin is kept too");
        let enough = Look { free: Some(MODEL.bytes + MARGIN), ..look(&Standing::Absent) };
        assert!(matches!(readiness(&enough), Readiness::Needs(Need::Download { .. })));
        // A download that is part way needs only the rest.
        let rest = Look { free: Some(1000 + MARGIN), ..look(&Standing::Partial { have: MODEL.bytes - 1000 }) };
        assert!(matches!(readiness(&rest), Readiness::Needs(Need::Download { .. })));
    }

    #[test]
    fn a_file_that_is_not_what_it_should_be_is_told_by_what_is_the_matter_with_it() {
        let verify = readiness(&look(&Standing::Unverified));
        assert_eq!(verify, Readiness::Needs(Need::Verify));
        let damaged = readiness(&look(&Standing::Damaged(Wrong::Size { want: 5, got: 3 })));
        assert_eq!(damaged, Readiness::Needs(Need::Damaged));
        let unreadable = readiness(&look(&Standing::Unreadable("permission was denied".into())));
        assert_eq!(unreadable, Readiness::Needs(Need::Unreadable("permission was denied".into())));
    }

    #[test]
    fn a_microphone_that_is_not_there_or_not_allowed_is_told_last() {
        let installed = Standing::Installed;
        assert_eq!(readiness(&Look { microphone: Microphone::Denied, ..look(&installed) }), Readiness::Needs(Need::Microphone(Microphone::Denied)));
        assert_eq!(readiness(&Look { microphone: Microphone::NoDevice, ..look(&installed) }), Readiness::Needs(Need::Microphone(Microphone::NoDevice)));
        assert_eq!(readiness(&Look { microphone: Microphone::Unknown, ..look(&installed) }), Readiness::Ready, "what cannot be read is no claim; opening it says");
        // A model to be fetched still comes first: the person does that, and the microphone is told after.
        assert!(matches!(readiness(&Look { microphone: Microphone::NoDevice, ..look(&Standing::Absent) }), Readiness::Needs(Need::Download { .. })));
    }

    #[test]
    fn the_program_is_looked_at_by_its_size() {
        // No program is staged for any kind of computer yet, which is told as such whatever file there is.
        for platform in [Platform::WindowsX64, Platform::MacArm, Platform::Other] {
            assert_eq!(look_program(platform, Some(Path::new("/nonexistent/transcribe-cli"))), ProgramLook::NotStaged, "{platform:?}");
        }
    }

    /// The system is part of the look: a program is not looked at on a system that is older than it was linked for, or that did not say its version, whatever file there is and whether or not
    /// a row is written for the kind of computer.
    #[test]
    fn a_program_is_not_looked_at_on_a_system_that_it_was_not_made_for() {
        for system in [None, Some(SystemVersion::new(15, 0)), Some(SystemVersion::new(15, 6)), Some(SystemVersion::new(25, 9))] {
            assert_eq!(look_program_on(Platform::MacArm, system, Some(Path::new("/nonexistent/transcribe-cli"))), ProgramLook::NotStaged, "{system:?}");
        }
    }
}
