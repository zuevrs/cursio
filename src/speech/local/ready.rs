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
        // The offer names the gap in the system's recognizer before the program, so where the system has the language or could not be told (the card in Settings reads it so), it is silent about a
        // program that is not in this build. Nothing can listen without it, and a person who chose this is told that, not offered a model to fetch for it.
        ProgramLook::NotStaged => return Readiness::Needs(Need::NotOffered(Held::NotStaged)),
        ProgramLook::Missing => return Readiness::Needs(Need::ProgramMissing),
        ProgramLook::Wrong => return Readiness::Needs(Need::ProgramWrong),
        ProgramLook::Present => {}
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
    use crate::speech::local::cancel::Cancel;
    use crate::speech::local::fake_tests::{model_bytes, model_of};
    use crate::speech::local::live::{self, Here};
    use crate::speech::local::store::Store;
    use crate::speech::local::verify::Wrong;
    use crate::testkit::scratch::Scratch;

    const MODEL: Model = pins::MODEL;

    /// Every thing that the system's own recognizer can be known to have for a language with no network, and that it could not be told (which is how the card in Settings reads it).
    const SYSTEMS: [System; 4] = [System::Offline, System::OnlineOnly, System::Nothing, System::Unknown];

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

    /// The offer names the gap in the system's recognizer before the program, so where the system has the language or could not be told, it says nothing of a program that is not in this build. A
    /// person who chose this is told it all the same, and is not offered a download of a model that has no program to run it.
    #[test]
    fn a_program_that_is_not_in_this_build_is_told_to_a_person_who_chose_it_whatever_the_system_has() {
        for standing in [Standing::Installed, Standing::Absent, Standing::Partial { have: 1000 }, Standing::Unverified] {
            for system in SYSTEMS {
                let chose = Look { wants_local: true, system, program: ProgramLook::NotStaged, ..look(&standing) };
                assert_eq!(readiness(&chose), Readiness::Needs(Need::NotOffered(Held::NotStaged)), "{system:?} {standing:?}");
                let not_chosen = Look { wants_local: false, ..chose };
                assert!(matches!(readiness(&not_chosen), Readiness::Hidden(_)), "{system:?} {standing:?}: not chosen, nothing is shown");
            }
        }
    }

    /// What was not shown to work, and the language that the model cannot do, are told before the program: the table of results is what a choice is held to, and the program is the last to say.
    #[test]
    fn what_was_not_shown_to_work_is_told_before_the_program_whatever_the_system_has() {
        let installed = Standing::Installed;
        let cases = [
            (Look { platform: Platform::MacArm, ..look(&installed) }, Need::NotOffered(Held::NoResult)),
            (Look { platform: Platform::Other, ..look(&installed) }, Need::NotOffered(Held::UnknownPlatform)),
            (Look { language: "de-DE", ..look(&installed) }, Need::NotOffered(Held::Unmeasured)),
            (Look { language: "ja-JP", ..look(&installed) }, Need::LanguageNotTaken),
        ];
        for (base, told) in cases {
            for system in SYSTEMS {
                let chose = Look { wants_local: true, system, program: ProgramLook::NotStaged, ..base };
                assert_eq!(readiness(&chose), Readiness::Needs(told.clone()), "{:?} {} {system:?}", base.platform, base.language);
            }
        }
    }

    /// A choice goes on as each thing that it lacks is put in place, one at a time and whatever the system has: the program, then the model, and then nothing stands in its way. The choice that
    /// was made stands all along: it is told what is lacking and is not moved to the system's recognizer.
    #[test]
    fn a_chosen_recognizer_goes_from_the_program_to_the_model_to_ready_as_each_is_put_in_place() {
        let bytes = MODEL.bytes;
        let free = Some(100 * 1024 * 1024 * 1024);
        for system in SYSTEMS {
            let chose = |program, standing: &Standing| readiness(&Look { wants_local: true, system, program, ..look(standing) });
            assert_eq!(chose(ProgramLook::NotStaged, &Standing::Absent), Readiness::Needs(Need::NotOffered(Held::NotStaged)), "{system:?}");
            assert_eq!(chose(ProgramLook::Missing, &Standing::Absent), Readiness::Needs(Need::ProgramMissing), "{system:?}");
            assert_eq!(chose(ProgramLook::Wrong, &Standing::Absent), Readiness::Needs(Need::ProgramWrong), "{system:?}");
            assert_eq!(chose(ProgramLook::Present, &Standing::Absent), Readiness::Needs(Need::Download { bytes, have: 0, free }), "{system:?}");
            assert_eq!(chose(ProgramLook::Present, &Standing::Partial { have: 1000 }), Readiness::Needs(Need::Download { bytes, have: 1000, free }), "{system:?}");
            assert_eq!(chose(ProgramLook::Present, &Standing::Unverified), Readiness::Needs(Need::Verify), "{system:?}");
            assert_eq!(chose(ProgramLook::Present, &Standing::Installed), Readiness::Ready, "{system:?}: the choice that was made stands");
            // The model is on the disk and the program is not in the build: that is what is told, and nothing is fetched.
            assert_eq!(chose(ProgramLook::NotStaged, &Standing::Installed), Readiness::Needs(Need::NotOffered(Held::NotStaged)), "{system:?}");
        }
    }

    /// The card in Settings and the start of a talk read one answer. `live::readiness` takes the system's recognizer as not known, which is how the card reads it, so that for a person who chose this
    /// the two say the same of every kind of computer, language, program, standing of the model and state of the microphone, and of every system that the card could be told of.
    #[test]
    fn the_card_and_the_start_of_a_talk_say_the_same_to_a_person_who_chose_this() {
        let scratch = Scratch::new("speech_ready_same");
        let root = scratch.create().to_path_buf();
        let bytes = model_bytes(4096);
        let model = model_of(&bytes);
        let empty = Store::new(root.join("empty"));
        let held = Store::new(root.join("held"));
        held.make_dir(&model).expect("a folder");
        std::fs::write(held.path(&model), &bytes).expect("the model");
        held.adopt(&model, 1_700_000_000, &mut |_| {}, &Cancel::new()).expect("it is checked and noted");
        assert!(matches!(empty.standing(&model), Standing::Absent));
        assert!(matches!(held.standing(&model), Standing::Installed));
        for store in [&empty, &held] {
            let standing = store.standing(&model);
            for platform in [Platform::WindowsX64, Platform::MacArm, Platform::Other] {
                for language in ["ru-RU", "en-US", "de-DE", "ja-JP", ""] {
                    for program in [ProgramLook::NotStaged, ProgramLook::Missing, ProgramLook::Wrong, ProgramLook::Present] {
                        let here = Here { platform, exe_dir: None, model, store: store.clone(), program: Some(program) };
                        for microphone in [Microphone::Unknown, Microphone::Ready, Microphone::Denied, Microphone::NoDevice] {
                            let start = live::readiness(&here, language, microphone);
                            for system in SYSTEMS {
                                let look = Look { platform, language, system, program, model: &model, standing: &standing, free: None, microphone, wants_local: true };
                                assert_eq!(start, readiness(&look), "{platform:?} {language:?} {program:?} {standing:?} {microphone:?} {system:?}");
                            }
                        }
                    }
                }
            }
        }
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
