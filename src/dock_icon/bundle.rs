//! The artwork that `app_icon_art` chose, put on the app's own file as well where nothing holds that file to its seal. The Dock tile that `dock_icon.rs` sets belongs to the running app and is gone when the
//! app is closed; a picture on the app's file stays, so Finder, Launchpad and a tile that is pinned to the Dock show it too.
//!
//! The picture goes on through the system's own call (`NSWorkspace setIcon:forFile:`), which writes a file named `Icon` and a carriage return into the app's folder and marks the folder. A strict check of the
//! app's seal (`codesign --verify --strict`) then refuses the folder for that mark, and passes again when the picture is taken off. So it is done only for an app that is not signed with a Developer ID: an alpha
//! is signed ad hoc or not at all, nothing checks it against a seal, and a person who chose a picture wants to see it. An app with a Developer ID keeps the Dock tile alone, and Settings says so (`reaches`).
//! Nothing of the app is written but through that one call.
//!
//! The program keeps a note of what it put (the artwork and the app's place, in its own folder), so that Automatic takes away only a picture that the program put and never one that a person gave the app by hand,
//! and so that a start with nothing to change asks the system for nothing. An update puts a new app, with no picture of its own, in the place of the old one: that app's first start finds the note and no
//! picture, and puts it again (`plan`).

use super::{carried, carried_file, icon_file};
use crate::config::AppIconArt;
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_app_kit::{NSImage, NSWorkspace, NSWorkspaceIconCreationOptions};
use objc2_foundation::{NSBundle, NSString, ns_string};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How long `codesign` is given to say what an app is signed with. It reads one file, so a start that takes longer than this is stuck, and the app is then left as it is.
const SIGNATURE_WITHIN: Duration = Duration::from_secs(3);

/// Whether the artwork may go on the file of an app, from what `codesign -dvv` printed of it: not when the app is signed with a Developer ID (an `Authority` line of its certificate says so), which is the
/// signature of a copy that others check against its seal. An app signed ad hoc, signed with a development certificate, not signed at all, or of which nothing was printed takes it.
fn icon_on_bundle(codesign_text: &str) -> bool {
    !codesign_text.lines().any(|line| line.trim_start().starts_with("Authority=Developer ID Application"))
}

/// `icon_on_bundle` for the app at `bundle`, with the printing of `codesign` done by `ask` (a test gives its own). `None` when it could not be asked, which is not an app that is not signed: nothing is known
/// then, and nothing is touched.
fn allowed(bundle: &Path, ask: impl FnOnce(&Path) -> Option<String>) -> Option<bool> {
    ask(bundle).map(|text| icon_on_bundle(&text))
}

/// What the system's `codesign -dvv` printed of the app at `bundle`: it writes to its error output, so both are joined. `None` when it could not be started or did not end within `SIGNATURE_WITHIN`.
fn ask_codesign(bundle: &Path) -> Option<String> {
    let (tell, hear) = std::sync::mpsc::channel();
    let bundle = bundle.to_path_buf();
    std::thread::Builder::new()
        .name("signature".into())
        .spawn(move || {
            let _ = tell.send(crate::os_exec::command("/usr/bin/codesign").arg("-dvv").arg(&bundle).output());
        })
        .ok()?;
    let printed = hear.recv_timeout(SIGNATURE_WITHIN).ok()?.ok()?;
    Some(format!("{}{}", String::from_utf8_lossy(&printed.stderr), String::from_utf8_lossy(&printed.stdout)))
}

/// The app that runs, when it is an app whose folder this person can write: the place the picture goes to. A build that is run from its folder of builds has none, and neither has an app on a disk image or in
/// the read-only place that the system runs a downloaded app from.
fn bundle() -> Option<PathBuf> {
    static BUNDLE: OnceLock<Option<PathBuf>> = OnceLock::new();
    BUNDLE
        .get_or_init(|| {
            let place = PathBuf::from(NSBundle::mainBundle().bundlePath().to_string());
            let is_an_app = place.extension().is_some_and(|ending| ending == "app");
            (is_an_app && crate::os_fs::can_write_into(&place, true)).then_some(place)
        })
        .clone()
}

/// What the signature of the app that runs allows. Asked of `codesign` the first time and remembered, as it cannot change while the app runs.
fn allowed_here() -> Option<bool> {
    *ALLOWED.get_or_init(|| bundle().and_then(|bundle| allowed(&bundle, ask_codesign)))
}

/// The answer of `allowed_here`, once there is one; `reaches` reads it without asking.
static ALLOWED: OnceLock<Option<bool>> = OnceLock::new();

/// Starts asking for the signature in the background, once, so that the line under the row in Settings can say what a choice would do even when the choice is Automatic and `keep` has nothing to put, and the
/// main thread never waits for `codesign` on that account. Nothing is asked where there is no app.
fn prewarm() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if bundle().is_none() || STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let _ = std::thread::Builder::new().name("signature".into()).spawn(|| {
        allowed_here();
    });
}

/// Whether the system refused the last picture that was put on or taken off the app's file, so that Settings does not say what is not so.
static REFUSED: AtomicBool = AtomicBool::new(false);

/// Whether the choice reaches the app's own file, for the line under the row in Settings: the app may take a picture, and the system did not refuse the last one. It never waits for `codesign`: the answer is what
/// `keep` has found out by now, and before that it is the Dock alone.
pub(super) fn reaches() -> bool {
    reaches_file(ALLOWED.get().copied().flatten(), REFUSED.load(Ordering::Relaxed))
}

fn reaches_file(allowed: Option<bool>, refused: bool) -> bool {
    allowed == Some(true) && !refused
}

/// What `keep` finds when it looks, for `plan` to decide on.
struct Standing<'a> {
    /// Whether the app may take a picture; `None` when that is not known, which is treated as no.
    allowed: Option<bool>,
    /// The word of the artwork that the program put on this very app, when its note says so.
    ours: Option<&'a str>,
    /// Whether the app's folder has a picture on it now, of the program's or of anybody's.
    has_icon: bool,
}

/// What `keep` does with the app's file.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    Leave,
    Put,
    Clear,
    Forget,
}

/// The decision, from what is chosen and what stands. An app that is not known to take a picture is left as it is, whatever is chosen. Automatic takes away a picture that the program put and nothing else: with
/// no note, a picture on the file is a person's own. A choice puts its picture when the file does not have it: a first time, another artwork, or a new app that an update put in the place of the old one (the note
/// stays, the picture does not).
fn plan(art: AppIconArt, now: &Standing<'_>) -> Step {
    if now.allowed != Some(true) {
        return Step::Leave;
    }
    if art == AppIconArt::Auto {
        return match (now.ours.is_some(), now.has_icon) {
            (true, true) => Step::Clear,
            (true, false) => Step::Forget,
            (false, _) => Step::Leave,
        };
    }
    if now.ours == Some(art.word()) && now.has_icon { Step::Leave } else { Step::Put }
}

/// The note of what the program put on an app's file: the word of the artwork, then the app's place, a line each.
fn note_file() -> PathBuf {
    crate::config::data_dir().join("app-icons").join("on-file")
}

fn note_text(art: AppIconArt, bundle: &Path) -> String {
    format!("{}\n{}\n", art.word(), bundle.display())
}

/// What a note says: the artwork's word and the app's place. `None` for text that does not have both.
fn note_of(text: &str) -> Option<(String, PathBuf)> {
    let mut lines = text.lines();
    let (word, place) = (lines.next()?, lines.next()?);
    (!word.is_empty() && !place.is_empty()).then(|| (word.to_string(), PathBuf::from(place)))
}

fn read_note() -> Option<(String, PathBuf)> {
    note_of(&crate::os_fs::read_text_up_to(&note_file(), 4096)?)
}

fn write_note(art: AppIconArt, bundle: &Path) -> bool {
    let file = note_file();
    let Some(folder) = file.parent() else {
        return false;
    };
    std::fs::create_dir_all(folder).is_ok() && crate::atomic_file::write(&file, note_text(art, bundle).as_bytes(), crate::atomic_file::Mode::Usual).is_ok()
}

fn drop_note() {
    let _ = std::fs::remove_file(note_file());
}

/// The picture of an artwork as the system's image: a colourway's picture, which the program carries and writes once into its own folder, or the `.icns` of the bundle for Light and Dark. `None` for Automatic, which is
/// the app's own icon, and when the file cannot be found or read.
fn picture_of(art: AppIconArt) -> Option<Retained<NSImage>> {
    if art == AppIconArt::Auto {
        return None;
    }
    let path = match carried(art) {
        Some(bytes) => NSString::from_str(carried_file(art, bytes)?.to_str()?),
        None => NSBundle::mainBundle().pathForResource_ofType(Some(&NSString::from_str(icon_file(art, false))), Some(ns_string!("icns")))?,
    };
    NSImage::initWithContentsOfFile(NSImage::alloc(), &path)
}

/// The system's call that puts `image` on the file of the app at `bundle`, or takes the picture off it for none: true when it did. The one place where anything of the app is written.
fn set_file_icon(image: Option<&NSImage>, bundle: &Path) -> bool {
    let Some(place) = bundle.to_str() else {
        return false;
    };
    NSWorkspace::sharedWorkspace().setIcon_forFile_options(image, &NSString::from_str(place), NSWorkspaceIconCreationOptions(0))
}

/// Puts the artwork on the app's file: the note first, so that a picture that was put is always known to the program, then the system's call. False when either did not work.
fn put(art: AppIconArt, bundle: &Path) -> bool {
    write_note(art, bundle) && picture_of(art).is_some_and(|image| set_file_icon(Some(&*image), bundle))
}

/// Brings the app's own file to the artwork that is chosen (`plan` says what that takes). `choose` calls it on the main thread, at the start and at each change of the choice; it does nothing where there is no
/// app to put a picture on, or the app may not take one, and a start with Automatic and no note of the program's writes nothing to the app and asks the system for nothing but the signature, in the background.
pub(super) fn keep(art: AppIconArt) {
    let Some(bundle) = bundle() else {
        return;
    };
    let note = read_note().filter(|(_, place)| *place == bundle);
    if art == AppIconArt::Auto && note.is_none() {
        prewarm();
        return;
    }
    let now = Standing { allowed: allowed_here(), ours: note.as_ref().map(|(word, _)| word.as_str()), has_icon: bundle.join("Icon\r").exists() };
    match plan(art, &now) {
        Step::Leave => {}
        Step::Forget => drop_note(),
        Step::Put => REFUSED.store(!put(art, &bundle), Ordering::Relaxed),
        Step::Clear => {
            let cleared = set_file_icon(None, &bundle);
            if cleared {
                drop_note();
            }
            REFUSED.store(!cleared, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEVELOPER_ID: &str = "Executable=/Applications/Cursio.app/Contents/MacOS/cursio\n\
        Identifier=dev.cursio.terminal\n\
        Format=app bundle with Mach-O thin (arm64)\n\
        CodeDirectory v=20500 size=1534 flags=0x10000(runtime) hashes=38+7 location=embedded\n\
        Signature size=9012\n\
        Authority=Developer ID Application: Example Person (ABCDE12345)\n\
        Authority=Developer ID Certification Authority\n\
        Authority=Apple Root CA\n\
        TeamIdentifier=ABCDE12345\n";
    const AD_HOC: &str = "Executable=/Applications/Cursio.app/Contents/MacOS/cursio\n\
        Identifier=dev.cursio.terminal\n\
        Format=app bundle with Mach-O thin (arm64)\n\
        CodeDirectory v=20400 size=1210 flags=0x20002(adhoc,linker-signed) hashes=36+7 location=embedded\n\
        Signature=adhoc\n\
        TeamIdentifier=not set\n";
    const UNSIGNED: &str = "/Applications/Cursio.app: code object is not signed at all\n";
    const DEVELOPMENT: &str = "Authority=Apple Development: Example Person (ABCDE12345)\nAuthority=Apple Worldwide Developer Relations Certification Authority\n";

    fn standing(allowed: Option<bool>, ours: Option<&str>, has_icon: bool) -> Standing<'_> {
        Standing { allowed, ours, has_icon }
    }

    #[test]
    fn an_app_signed_with_a_developer_id_keeps_its_seal_and_every_other_app_takes_the_picture() {
        assert!(!icon_on_bundle(DEVELOPER_ID));
        assert!(!icon_on_bundle("  Authority=Developer ID Application: Example Person (ABCDE12345)\n"));
        for text in [AD_HOC, UNSIGNED, DEVELOPMENT, "", "\n"] {
            assert!(icon_on_bundle(text), "{text:?}");
        }
        // The installer certificate of a Developer ID is not the one an app is signed with.
        assert!(icon_on_bundle("Authority=Developer ID Installer: Example Person (ABCDE12345)\n"));
    }

    #[test]
    fn the_signature_is_asked_of_the_app_that_runs_and_what_cannot_be_asked_is_not_taken_for_unsigned() {
        let bundle = Path::new("/Applications/Cursio.app");
        let asked = |text: Option<&str>| {
            allowed(bundle, |place| {
                assert_eq!(place, bundle);
                text.map(str::to_string)
            })
        };
        assert_eq!(asked(Some(DEVELOPER_ID)), Some(false));
        assert_eq!(asked(Some(AD_HOC)), Some(true));
        assert_eq!(asked(Some(UNSIGNED)), Some(true));
        assert_eq!(asked(Some("")), Some(true), "a program that printed nothing holds the app to no seal");
        assert_eq!(asked(None), None, "the program could not be started or did not end: nothing is known, so nothing is touched");
    }

    #[test]
    fn the_app_file_is_left_alone_where_it_is_not_known_to_take_a_picture() {
        for allowed in [Some(false), None] {
            for art in AppIconArt::ALL {
                for ours in [None, Some("ember")] {
                    for has_icon in [false, true] {
                        assert_eq!(plan(art, &standing(allowed, ours, has_icon)), Step::Leave, "{art:?} {allowed:?} {ours:?} {has_icon}");
                    }
                }
            }
        }
    }

    #[test]
    fn automatic_takes_away_what_the_program_put_and_nothing_else() {
        let auto = AppIconArt::Auto;
        assert_eq!(plan(auto, &standing(Some(true), Some("ember"), true)), Step::Clear);
        assert_eq!(plan(auto, &standing(Some(true), None, true)), Step::Leave, "a picture that a person gave the app is not the program's to take away");
        assert_eq!(plan(auto, &standing(Some(true), None, false)), Step::Leave);
        assert_eq!(plan(auto, &standing(Some(true), Some("moss"), false)), Step::Forget, "a new app after an update has no picture to take away; only the note goes");
    }

    #[test]
    fn a_choice_puts_its_picture_when_the_file_does_not_have_it_and_asks_nothing_when_it_does() {
        for art in AppIconArt::ALL.into_iter().filter(|art| *art != AppIconArt::Auto) {
            let word = art.word();
            assert_eq!(plan(art, &standing(Some(true), None, false)), Step::Put, "a first time: {word}");
            assert_eq!(plan(art, &standing(Some(true), None, true)), Step::Put, "a picture that is not the program's: {word}");
            assert_eq!(plan(art, &standing(Some(true), Some(word), false)), Step::Put, "an update put a new app in the place: {word}");
            assert_eq!(plan(art, &standing(Some(true), Some(word), true)), Step::Leave, "the file has it already: {word}");
            assert_eq!(plan(art, &standing(Some(true), Some("some other word"), true)), Step::Put, "another artwork was put before: {word}");
        }
    }

    #[test]
    fn the_note_of_what_was_put_reads_back_as_written_and_text_that_is_not_a_note_says_nothing() {
        let place = Path::new("/Applications/Cursio.app");
        for art in AppIconArt::ALL {
            assert_eq!(note_of(&note_text(art, place)), Some((art.word().to_string(), place.to_path_buf())));
        }
        for text in ["", "ember", "ember\n", "\n/Applications/Cursio.app\n", "ember\n\n"] {
            assert_eq!(note_of(text), None, "{text:?}");
        }
    }

    #[test]
    fn settings_names_the_app_file_only_when_the_app_took_the_picture_and_the_system_did_not_refuse_it() {
        assert!(reaches_file(Some(true), false));
        assert!(!reaches_file(Some(true), true), "the system refused the last picture");
        assert!(!reaches_file(Some(false), false), "an app with a Developer ID keeps the Dock alone");
        assert!(!reaches_file(None, false), "not known yet, or not an app");
    }

    #[test]
    fn a_test_run_is_not_an_app_so_nothing_asks_the_system_or_starts_codesign() {
        // The program of the tests is not in a folder that ends in `.app`: no app, no signature to ask, no picture to put.
        assert_eq!(bundle(), None);
        keep(AppIconArt::Ember);
        assert!(!reaches());
    }
}
