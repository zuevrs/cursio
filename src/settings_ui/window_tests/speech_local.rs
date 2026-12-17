//! The recognizer that runs on this computer, on the Dictation page: nothing is drawn where it is not offered; where it is, the language, the size and the room are told before a press, and the
//! download, its failure, its stop and the removal of the model go through a road that the test makes up, so that nothing is fetched and no program is started.

use super::*;
use crate::settings_ui::speech_local as card;
use crate::speech::local::catalogue::{Platform, System};
use crate::speech::local::fake_tests::{Act, Fake, model_bytes, model_of};
use crate::speech::local::cancel::Cancel;
use crate::speech::local::fetch::{self, Fault};
use crate::speech::local::pins::Model;
use crate::speech::local::ready::ProgramLook;
use crate::speech::local::store::{Standing, Store};
use crate::testkit::scratch::Scratch;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The model of a test is this big: a few megabytes, so that the sizes that are told are round numbers of a made-up file.
const BYTES: usize = 5_000_000;

/// A computer for the page to ask, with a folder of its own for the model and a road that serves a made-up one.
struct Rig {
    scratch: Scratch,
    bytes: Vec<u8>,
    model: Model,
    env: card::Env,
    /// How many roads were made: one for each download that was started.
    roads: Arc<AtomicUsize>,
}

/// What each road that is made does, in turn; a road that has no script serves the whole model.
fn rig(name: &str, platform: Platform, system: System, scripts: Vec<Vec<Act>>) -> Rig {
    let scratch = Scratch::new(name);
    let bytes = model_bytes(BYTES);
    let model = model_of(&bytes);
    let roads = Arc::new(AtomicUsize::new(0));
    let queue = Arc::new(Mutex::new(scripts.into_iter().collect::<VecDeque<_>>()));
    let road = {
        let (bytes, roads) = (bytes.clone(), roads.clone());
        Arc::new(move || {
            roads.fetch_add(1, Ordering::SeqCst);
            let acts = queue.lock().expect("the script").pop_front().unwrap_or_default();
            Box::new(Fake::new(bytes.clone(), acts)) as Box<dyn crate::speech::local::fetch::Transport + Send>
        })
    };
    let env = card::Env {
        platform,
        system,
        store: Store::new(scratch.path().join("speech")),
        system_language: Some("ru-RU".into()),
        exe_dir: None,
        model,
        program: Some(ProgramLook::Present),
        free: Arc::new(|_| Some(128_000_000_000)),
        road,
    };
    Rig { scratch, bytes, model, env, roads }
}

/// A Windows PC of the kind that was measured, where the system has no recognizer of its own for Russian.
fn windows_pc(name: &str, scripts: Vec<Vec<Act>>) -> Rig {
    rig(name, Platform::WindowsX64, System::Nothing, scripts)
}

fn russian() -> Config {
    Config::parse("[voice]\nlanguage = \"ru-RU\"\n").expect("a config the test wrote")
}

fn chosen() -> Config {
    Config::parse("[voice]\nlanguage = \"ru-RU\"\nrecognizer = \"local\"\n").expect("a config the test wrote")
}

/// The page asks this computer and not the real one.
fn put(cx: &mut TestAppContext, view: &Entity<SettingsView>, env: &card::Env) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.local_speech = card::State::with(env.clone());
            cx.notify();
        })
    });
}

/// The page is drawn, what it asked for is in, and it is drawn again with it.
fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    drawn(cx, handle);
    cx.run_until_parked();
    drawn(cx, handle)
}

fn line(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).local_model_line())
}

fn names_with(open: &Drawn, prefix: &str) -> Vec<String> {
    open.0.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

fn titles(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update(|cx| view.read(cx).searchable_of(Page::Dictation).into_iter().map(|(title, ..)| title).collect())
}

#[gpui_kit::test]
fn where_nothing_is_offered_the_page_has_no_second_recognizer_and_the_system_rows_stay(cx: &mut TestAppContext) {
    // A Mac with Apple silicon: no paired result was supplied for it, so the system's recognizer is the one.
    let mac = rig("speech-local-mac", Platform::MacArm, System::Unknown, Vec::new());
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &russian());
    put(cx, &view, &mac.env);
    let open = settled(cx, handle);
    assert!(names_with(&open, "speech-model").is_empty() && names_with(&open, "voice-recognizer").is_empty(), "{:?}", open.0.keys().collect::<Vec<_>>());
    assert!(open.has("voice-speech-rate-fast"), "the rows of the system's recognizer stand where they stood");
    assert!(!cx.update(|cx| view.read(cx).local_speech_shown()));
    let found = titles(cx, &view);
    assert!(!found.contains(&"Speech model") && !found.contains(&"Recognizer"), "a search finds no row that is not drawn: {found:?}");
    assert!(!mac.scratch.path().exists(), "nothing was made on the disk by a page that is merely open");
    assert_eq!(mac.roads.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn a_computer_that_is_not_known_offers_nothing_even_for_a_language_that_was_measured(cx: &mut TestAppContext) {
    let other = rig("speech-local-other", Platform::Other, System::Nothing, Vec::new());
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &russian());
    put(cx, &view, &other.env);
    let open = settled(cx, handle);
    assert!(names_with(&open, "speech-model").is_empty() && names_with(&open, "voice-recognizer").is_empty());
}

#[gpui_kit::test]
fn where_it_is_offered_the_language_the_size_and_the_room_are_told_before_any_press(cx: &mut TestAppContext) {
    let pc = windows_pc("speech-local-offered", Vec::new());
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &russian());
    put(cx, &view, &pc.env);
    let open = settled(cx, handle);
    for name in ["speech-model-download", "voice-recognizer-system", "voice-recognizer-this-computer"] {
        assert!(open.has(name), "{name} stands on the page: {:?}", open.0.keys().filter(|name| name.contains("speech") || name.contains("recognizer")).collect::<Vec<_>>());
    }
    assert!(!open.has("speech-model-remove") && !open.has("speech-model-cancel"));
    let said = line(cx, &view);
    for fact in ["\u{420}\u{443}\u{441}\u{441}\u{43a}\u{438}\u{439}", "5 MB", "128 GB free"] {
        assert!(said.contains(fact), "{fact} is told before a press: {said}");
    }
    assert!(open.has("voice-speech-rate-fast"), "the system's rows are there beside it");
    let found = titles(cx, &view);
    assert!(found.contains(&"Speech model") && found.contains(&"Recognizer"), "the search finds the rows that are drawn: {found:?}");
    // Opening the page, drawing it and waiting asked nothing of the network and made nothing on the disk.
    cx.run_until_parked();
    assert_eq!(pc.roads.load(Ordering::SeqCst), 0, "no road was made by a page that was only opened");
    assert!(!pc.scratch.path().exists());
}

#[gpui_kit::test]
fn the_language_of_the_system_is_what_a_setting_of_none_or_auto_goes_by(cx: &mut TestAppContext) {
    let pc = windows_pc("speech-local-auto", Vec::new());
    for setting in ["", "auto"] {
        let config = Config::parse(&format!("[voice]\nlanguage = \"{setting}\"\n")).expect("a config the test wrote");
        let (_guard, handle, view) = settings_window(cx, Page::Dictation, &config);
        put(cx, &view, &pc.env);
        assert!(settled(cx, handle).has("speech-model-download"), "language {setting:?} goes by the system's, which is Russian here");
    }
    // The system does not say its language: nothing is claimed and nothing is offered.
    let silent = card::Env { system_language: None, ..pc.env.clone() };
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    put(cx, &view, &silent);
    assert!(names_with(&settled(cx, handle), "speech-model").is_empty());
}

#[gpui_kit::test]
fn a_language_that_was_not_measured_is_not_offered(cx: &mut TestAppContext) {
    let pc = windows_pc("speech-local-japanese", Vec::new());
    let config = Config::parse("[voice]\nlanguage = \"ja-JP\"\n").expect("a config the test wrote");
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &config);
    put(cx, &view, &pc.env);
    assert!(names_with(&settled(cx, handle), "speech-model").is_empty());
}

#[gpui_kit::test]
fn a_press_on_download_fetches_checks_and_installs_and_a_press_on_remove_takes_only_it_away(cx: &mut TestAppContext) {
    let pc = windows_pc("speech-local-flow", Vec::new());
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &russian());
    put(cx, &view, &pc.env);
    settled(cx, handle);
    click(cx, handle, "speech-model-download");
    let going = drawn(cx, handle);
    assert!(going.has("speech-model-cancel") && !going.has("speech-model-download"), "the one button while it goes is the one that stops it");
    cx.run_until_parked();
    let done = drawn(cx, handle);
    assert!(done.has("speech-model-remove") && !done.has("speech-model-download"), "{:?}", done.0.keys().collect::<Vec<_>>());
    assert_eq!(pc.env.store.standing(&pc.model), Standing::Installed);
    assert_eq!(std::fs::read(pc.env.store.path(&pc.model)).expect("the model is in its place"), pc.bytes);
    assert!(line(cx, &view).contains("Installed"), "{}", line(cx, &view));
    assert_eq!(pc.roads.load(Ordering::SeqCst), 1);
    // A file of someone else's, beside the model and in the folder of another model, is not Cursio's to take.
    let beside = pc.env.store.dir(&pc.model).join("notes.txt");
    let elsewhere = pc.env.store.root().join("models").join("another-model").join("file.bin");
    std::fs::create_dir_all(elsewhere.parent().expect("a folder")).expect("a folder of another model");
    std::fs::write(&beside, b"keep").expect("a neighbour file");
    std::fs::write(&elsewhere, b"keep").expect("a neighbour file");
    click(cx, handle, "speech-model-remove");
    cx.run_until_parked();
    let removed = drawn(cx, handle);
    assert!(removed.has("speech-model-download") && !removed.has("speech-model-remove"));
    assert_eq!(pc.env.store.standing(&pc.model), Standing::Absent);
    assert_eq!(std::fs::read(&beside).expect("the neighbour is still there"), b"keep");
    assert_eq!(std::fs::read(&elsewhere).expect("the other model is still there"), b"keep");
}

#[gpui_kit::test]
fn a_download_that_fails_says_why_is_not_tried_again_by_itself_and_retry_goes_on_from_the_part(cx: &mut TestAppContext) {
    let pc = windows_pc("speech-local-fail", vec![vec![Act::Cut(1_000_000, Fault::Road("no network".into()))]]);
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &russian());
    put(cx, &view, &pc.env);
    settled(cx, handle);
    click(cx, handle, "speech-model-download");
    cx.run_until_parked();
    let failed = drawn(cx, handle);
    assert!(failed.has("speech-model-retry"), "{:?}", failed.0.keys().collect::<Vec<_>>());
    assert!(line(cx, &view).contains("no network"), "the reason is the one that the road gave: {}", line(cx, &view));
    assert_eq!(pc.env.store.standing(&pc.model), Standing::Partial { have: 1_000_000 }, "what was fetched is kept");
    // Waiting, and drawing again, does not start another try.
    cx.run_until_parked();
    drawn(cx, handle);
    cx.run_until_parked();
    assert_eq!(pc.roads.load(Ordering::SeqCst), 1, "a failure is never tried again by itself");
    click(cx, handle, "speech-model-retry");
    cx.run_until_parked();
    assert!(drawn(cx, handle).has("speech-model-remove"));
    assert_eq!(pc.env.store.standing(&pc.model), Standing::Installed);
    assert_eq!(pc.roads.load(Ordering::SeqCst), 2);
}

#[gpui_kit::test]
fn a_stop_before_the_work_begins_fetches_nothing_and_leaves_the_press_to_make_again(cx: &mut TestAppContext) {
    let pc = windows_pc("speech-local-stop", Vec::new());
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &russian());
    put(cx, &view, &pc.env);
    settled(cx, handle);
    click(cx, handle, "speech-model-download");
    drawn(cx, handle);
    click(cx, handle, "speech-model-cancel");
    cx.run_until_parked();
    let back = drawn(cx, handle);
    assert!(back.has("speech-model-download") && !back.has("speech-model-cancel"), "{:?}", back.0.keys().collect::<Vec<_>>());
    assert_ne!(pc.env.store.standing(&pc.model), Standing::Installed);
    assert!(!pc.env.store.path(&pc.model).exists(), "nothing was put in the place of the model");
}

#[gpui_kit::test]
fn a_page_that_is_closed_stops_a_download_that_goes_on(cx: &mut TestAppContext) {
    let pc = windows_pc("speech-local-close", Vec::new());
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &russian());
    put(cx, &view, &pc.env);
    settled(cx, handle);
    click(cx, handle, "speech-model-download");
    // The state of the page is let go of before the work ran: the job's stop is set when it is dropped.
    cx.update(|cx| view.update(cx, |view, _| view.local_speech = card::State::default()));
    cx.run_until_parked();
    assert_ne!(pc.env.store.standing(&pc.model), Standing::Installed, "what was let go of did not finish");
}

#[gpui_kit::test]
fn a_choice_of_the_recognizer_is_written_and_the_other_choice_goes_back_to_the_system(cx: &mut TestAppContext) {
    let pc = windows_pc("speech-local-pick", Vec::new());
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &russian());
    let (picked, _listening) = listen(cx, &view);
    put(cx, &view, &pc.env);
    settled(cx, handle);
    click(cx, handle, "voice-recognizer-this-computer");
    click(cx, handle, "voice-recognizer-system");
    assert_eq!(*picked.borrow(), [Pick::DictationRecognizer(config::VoiceRecognizer::Local), Pick::DictationRecognizer(config::VoiceRecognizer::System)]);
    assert_eq!(pc.roads.load(Ordering::SeqCst), 0, "a choice is not a download");
}

#[gpui_kit::test]
fn a_choice_that_cannot_be_kept_says_why_and_offers_no_download_and_the_way_back_stays(cx: &mut TestAppContext) {
    // Chosen in the file, on a computer that no result covers: the reason is told, nothing is fetched, and the system's recognizer can be chosen again.
    let other = rig("speech-local-unknown", Platform::Other, System::Nothing, Vec::new());
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &chosen());
    put(cx, &view, &other.env);
    let open = settled(cx, handle);
    assert!(!open.has("speech-model-download") && !open.has("speech-model-resume"), "{:?}", open.0.keys().collect::<Vec<_>>());
    assert!(open.has("voice-recognizer-system"), "the way back to the system's recognizer is there");
    assert!(line(cx, &view).contains("Not available"), "{}", line(cx, &view));
    assert_eq!(other.roads.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn a_model_that_is_on_the_disk_can_be_taken_away_where_nothing_is_offered(cx: &mut TestAppContext) {
    let mac = rig("speech-local-leftover", Platform::MacArm, System::Unknown, Vec::new());
    // A model that an earlier run of the program put in its place, on a computer where nothing is offered now.
    let mut road = Fake::new(mac.bytes.clone(), []);
    let outcome = fetch::run(&mac.env.store, &mac.model, &mut road, &|_| None, 0, &mut |_| {}, &Cancel::new());
    assert_eq!(outcome, fetch::Outcome::Installed);
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    put(cx, &view, &mac.env);
    let open = settled(cx, handle);
    assert!(open.has("speech-model-remove"), "{:?}", open.0.keys().collect::<Vec<_>>());
    assert!(names_with(&open, "voice-recognizer").is_empty(), "no second recognizer is offered for it");
    click(cx, handle, "speech-model-remove");
    cx.run_until_parked();
    assert!(names_with(&drawn(cx, handle), "speech-model").is_empty(), "the group is gone with the model");
    assert_eq!(mac.env.store.standing(&mac.model), Standing::Absent);
}
