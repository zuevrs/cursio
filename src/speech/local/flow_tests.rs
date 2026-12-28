//! The road of the optional recognizer from end to end with nothing real in it: a press on `Download` over a road that a test makes, the model checked and put in its place, a capture from a file of
//! sound answered by a program that stands in for the engine, and the ways it goes wrong on the way. What the parts do alone is shown in their own files; this is that they fit.
//!
//! The real engine and the real model are tried by `a_real_engine_reads_a_real_file`, which runs only where the files that it needs are named (and says `SKIPPED` where they are not), so that
//! no model, no program and no person's recording is ever part of the repository or of a run on a machine that has none.

use super::cancel::Cancel;
use super::catalogue::{self, Held, Platform, System};
use super::engine::Setup;
use super::fake_tests::{model_bytes, model_of, Act, Fake};
use super::fetch::{self, Fault as RoadFault, Outcome};
use super::pins::{self, Model};
use super::ready::{readiness, Look, Microphone, Need, ProgramLook, Readiness};
use super::store::{Standing, Store};
use crate::testkit::scratch::Scratch;

/// What is known when the person has chosen the recognizer on this computer, in Russian, on a PC that was measured and whose system has nothing for the language, with the program in place.
fn look_of<'a>(model: &'a Model, standing: &'a Standing) -> Look<'a> {
    Look {
        platform: Platform::WindowsX64,
        language: "ru-RU",
        system: System::Nothing,
        program: ProgramLook::Present,
        model,
        standing,
        free: Some(1 << 40),
        microphone: Microphone::Ready,
        wants_local: true,
    }
}

/// One press on `Download` over `road`, with room enough.
fn press(store: &Store, model: &Model, road: &mut Fake) -> Outcome {
    fetch::run(store, model, road, &|_| Some(1 << 40), 1_700_000_000, &mut |_| {}, &Cancel::new())
}

#[test]
fn nothing_is_ready_before_the_press_and_the_press_that_installs_the_model_makes_it_so() {
    let scratch = Scratch::new("speech_flow_install");
    let bytes = model_bytes(8192);
    let model = model_of(&bytes);
    let store = Store::new(scratch.create().join("store"));
    let before = store.standing(&model);
    assert!(matches!(readiness(&look_of(&model, &before)), Readiness::Needs(Need::Download { have: 0, .. })), "{before:?}");
    let mut road = Fake::new(bytes, []);
    assert_eq!(press(&store, &model, &mut road), Outcome::Installed);
    assert_eq!(road.calls.len(), 1, "one request for the press, and none that nobody pressed for");
    let after = store.standing(&model);
    assert_eq!(after, Standing::Installed);
    assert_eq!(readiness(&look_of(&model, &after)), Readiness::Ready);
}

#[test]
fn a_cut_road_waits_for_a_press_and_the_press_goes_on_from_the_part_that_was_kept() {
    let scratch = Scratch::new("speech_flow_cut");
    let bytes = model_bytes(8192);
    let model = model_of(&bytes);
    let store = Store::new(scratch.create().join("store"));
    let mut road = Fake::new(bytes, [Act::Cut(3000, RoadFault::Road("the line dropped".into()))]);
    assert!(matches!(press(&store, &model, &mut road), Outcome::Failed { kept: 3000, .. }));
    assert_eq!(road.calls, vec![(false, 0)], "it asked once and did not ask again by itself");
    let halfway = store.standing(&model);
    assert_eq!(halfway, Standing::Partial { have: 3000 });
    assert!(matches!(readiness(&look_of(&model, &halfway)), Readiness::Needs(Need::Download { have: 3000, .. })), "{halfway:?}");
    assert_eq!(press(&store, &model, &mut road), Outcome::Installed);
    assert_eq!(road.calls, vec![(false, 0), (true, 3000)], "the second press asked for the rest, and only the rest");
    assert_eq!(readiness(&look_of(&model, &store.standing(&model))), Readiness::Ready);
}

#[test]
fn an_optional_runtime_is_never_an_automatic_recommendation() {
    let scratch = Scratch::new("speech_flow_platforms");
    let root = scratch.create().to_path_buf();
    let bytes = model_bytes(1024);
    let model = model_of(&bytes);
    let standing = Standing::Absent;
    let unmeasured = [Platform::MacArm, Platform::WindowsX64, Platform::Other].into_iter().filter(|platform| !catalogue::MEASURED.iter().any(|row| row.platform == *platform));
    for platform in unmeasured {
        let held = if platform == Platform::Other { Held::UnknownPlatform } else { Held::NoResult };
        assert!(catalogue::offered_languages(platform, |_| System::Nothing, true).is_empty(), "{platform:?} has no result to stand on");
        // macOS 26 has a pinned executable even without a paired benchmark.
        let setup = Setup::staged_on(platform, Some(pins::SystemVersion::new(26, 0)), &root, Store::new(root.join("store")), root.join("work"));
        assert_eq!(setup.is_some(), platform == Platform::MacArm);
        let look = Look { platform, wants_local: false, ..look_of(&model, &standing) };
        assert_eq!(readiness(&look), Readiness::Hidden(held), "nothing is shown where it was not measured");
        // A simulated staged runtime permits a manual download on supported hardware.
        let chosen = Look { wants_local: true, ..look };
        if platform == Platform::MacArm {
            assert!(matches!(readiness(&chosen), Readiness::Needs(Need::Download { .. })));
        } else {
            assert_eq!(readiness(&chosen), Readiness::Needs(Need::NotOffered(held)));
        }
    }
    assert!(!root.join("store").exists(), "nothing was made on the disk for it");
}

#[test]
fn a_program_that_is_not_staged_keeps_a_chosen_recognizer_from_being_ready_on_any_computer() {
    let bytes = model_bytes(1024);
    let model = model_of(&bytes);
    let standing = Standing::Installed;
    for platform in [Platform::WindowsX64, Platform::MacArm, Platform::Other] {
        let look = Look { platform, program: ProgramLook::NotStaged, ..look_of(&model, &standing) };
        assert!(!readiness(&look).is_ready(), "{platform:?}");
    }
}

#[cfg(unix)]
mod with_a_stand_in_engine {
    use super::*;
    use crate::speech::local::audio::{wav, Cut};
    use crate::speech::local::ear::{Fault, Flow, Listen, LocalEar, Lost, Pcm};
    use crate::speech::local::engine::{Host, Trouble};
    use crate::speech::local::fake_tests::{quiet, tone};
    use crate::speech::local::says::{self, Fix};
    use crate::speech::Heard;
    use crate::testkit::slack_for;
    use futures::channel::mpsc::{unbounded, TryRecvError, UnboundedReceiver};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    /// The part of the stand-in engine that finds the file it was asked about, counts its runs in a file, and says which run it is.
    const COUNTS: &str = r#"
while [ $# -gt 0 ]; do
  case "$1" in
    --batch) list="$2"; shift ;;
  esac
  shift
done
wav=$(head -n 1 "$list")
root="$(dirname "$list")/../.."
n=$(cat "$root/count.txt" 2>/dev/null || echo 0)
n=$((n + 1))
echo $n > "$root/count.txt"
"#;

    /// An engine that says `piece N` for the Nth piece that it is given.
    const PIECES: &str = "printf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"piece $n\\\"}\"\n";

    /// A file of sound as a source: its samples a little at a time, and then its end.
    struct FilePcm {
        samples: Vec<i16>,
        at: usize,
    }

    impl Pcm for FilePcm {
        fn read(&mut self, into: &mut Vec<i16>, _wait: Duration) -> Result<Flow, Lost> {
            let end = (self.at + 1600).min(self.samples.len());
            into.extend_from_slice(&self.samples[self.at..end]);
            self.at = end;
            Ok(if end == self.samples.len() { Flow::End } else { Flow::More })
        }
    }

    struct Rig {
        scratch: Scratch,
        host: Arc<Host>,
        model: Model,
        store: Store,
    }

    /// The model is put in its place by a press over a fake road (not written by hand), and the engine is a script.
    fn installed(engine: &str) -> Rig {
        let scratch = Scratch::new("speech_flow_engine");
        let root = scratch.create().to_path_buf();
        let bytes = model_bytes(8192);
        let model = model_of(&bytes);
        let store = Store::new(root.join("store"));
        assert_eq!(press(&store, &model, &mut Fake::new(bytes, [])), Outcome::Installed);
        let script = root.join("engine.sh");
        std::fs::write(&script, format!("{COUNTS}\n{engine}")).expect("the script");
        let host = Arc::new(Host::new(Setup::standing_in(&script, model, store.clone(), root.join("work"))));
        Rig { scratch, host, model, store }
    }

    impl Rig {
        /// Listens to `sound`, and says everything that was told until the end.
        fn hear(&self, sound: Vec<i16>) -> Vec<Heard> {
            let (sink, mut heard) = unbounded();
            let listen = Listen { language: "ru-RU".into(), cut: Cut::default(), say: Box::new(|fault: &Fault| format!("{fault:?}")) };
            let _ear = LocalEar::start(Arc::clone(&self.host), Box::new(FilePcm { samples: sound, at: 0 }), listen, sink).expect("an ear");
            told(&mut heard)
        }

        fn runs(&self) -> usize {
            std::fs::read_to_string(self.scratch.path().join("count.txt")).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0)
        }
    }

    /// Everything that is told, until the capture ends with words or a failure, or the time is up.
    fn told(heard: &mut UnboundedReceiver<Heard>) -> Vec<Heard> {
        let mut all = Vec::new();
        let until = Instant::now() + slack_for(Duration::from_secs(10));
        while Instant::now() < until {
            match heard.try_recv() {
                Ok(one) => {
                    let ended = matches!(one, Heard::Said(_) | Heard::Failed(_));
                    all.push(one);
                    if ended {
                        break;
                    }
                }
                Err(TryRecvError::Closed) => break,
                Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        all
    }

    fn speech() -> Vec<i16> {
        [tone(800, 3000.0), quiet(1000), tone(800, 3000.0), quiet(1000)].concat()
    }

    #[test]
    fn a_file_of_speech_goes_through_the_install_the_cut_and_the_engine_to_words() {
        let rig = installed(PIECES);
        // The sound is a file on the disk, read back as the capture of a person's voice would be given.
        let file = rig.scratch.path().join("speech.wav");
        std::fs::write(&file, wav::encode(&speech())).expect("a file of sound");
        let sound = wav::decode(&std::fs::read(&file).expect("the file")).expect("a file of the kind that a capture makes");
        let all = rig.hear(sound);
        assert_eq!(all.iter().rev().find(|one| !matches!(one, Heard::Level(_))), Some(&Heard::Said("piece 1 piece 2".into())), "{all:?}");
        assert_eq!(rig.runs(), 2, "one run of the program for each phrase");
        assert!(!rig.host.busy(), "nothing is left running");
        assert_eq!(std::fs::read_dir(rig.scratch.path().join("work")).map(|entries| entries.count()).unwrap_or(0), 0, "no sound is kept");
        assert_eq!(rig.store.standing(&rig.model), Standing::Installed, "the model was only read");
    }

    #[test]
    fn a_model_that_went_bad_on_the_disk_is_found_before_a_program_is_run_and_says_what_to_do() {
        let rig = installed(PIECES);
        // The file is cut short, as a disk that filled up or an interrupted copy leaves it.
        let cut = std::fs::OpenOptions::new().write(true).open(rig.store.path(&rig.model)).expect("the model");
        cut.set_len(100).expect("cut it");
        drop(cut);
        assert!(matches!(rig.store.standing(&rig.model), Standing::Damaged(_)));
        assert_eq!(rig.host.check_model(), Err(Trouble::ModelDamaged));
        let all = rig.hear(speech());
        assert!(all.iter().any(|one| matches!(one, Heard::Failed(_))), "the capture says that it cannot go on: {all:?}");
        assert!(!all.iter().any(|one| matches!(one, Heard::Said(_))), "no words come from a model that is not one: {all:?}");
        assert_eq!(rig.runs(), 0, "no program was started for it");
        assert_eq!(says::trouble(&Trouble::ModelDamaged, "ru").map(|said| said.fix), Some(Fix::RemoveAndDownload));
        let standing = rig.store.standing(&rig.model);
        assert_eq!(readiness(&look_of(&rig.model, &standing)), Readiness::Needs(Need::Damaged));
    }

    #[test]
    fn a_model_that_was_taken_away_is_found_the_same_way_and_a_press_brings_it_back() {
        let rig = installed(PIECES);
        assert!(rig.store.remove(&rig.model).is_ok());
        assert_eq!(rig.host.check_model(), Err(Trouble::ModelMissing));
        let all = rig.hear(speech());
        assert!(all.iter().any(|one| matches!(one, Heard::Failed(_))), "{all:?}");
        assert_eq!(rig.runs(), 0, "no program was started for it");
        assert_eq!(says::trouble(&Trouble::ModelMissing, "ru").map(|said| said.fix), Some(Fix::Download));
        let bytes = model_bytes(8192);
        assert_eq!(press(&rig.store, &rig.model, &mut Fake::new(bytes, [])), Outcome::Installed);
        let again = rig.hear(speech());
        assert_eq!(again.iter().rev().find(|one| !matches!(one, Heard::Level(_))), Some(&Heard::Said("piece 1 piece 2".into())), "{again:?}");
    }

    #[test]
    fn a_language_the_model_does_not_take_is_refused_before_a_program_is_run() {
        let rig = installed(PIECES);
        let (sink, mut heard) = unbounded();
        let listen = Listen { language: "ja-JP".into(), cut: Cut::default(), say: Box::new(|fault: &Fault| format!("{fault:?}")) };
        let _ear = LocalEar::start(Arc::clone(&rig.host), Box::new(FilePcm { samples: speech(), at: 0 }), listen, sink).expect("an ear");
        let all = told(&mut heard);
        assert!(all.iter().any(|one| matches!(one, Heard::Failed(words) if words.contains("Language"))), "{all:?}");
        assert_eq!(rig.runs(), 0);
        assert_eq!(says::trouble(&Trouble::Language, "ja-JP").map(|said| said.fix), Some(Fix::ChooseLanguage));
    }
}

/// The real engine over a real file, for whoever has them: the program that the package carries (`CURSIO_SPEECH_ENGINE`), the pinned model (`CURSIO_SPEECH_MODEL`) and a clip of speech that is the
/// tester's own, as a 16 kHz mono 16-bit WAV (`CURSIO_SPEECH_WAV`) in the language `CURSIO_SPEECH_LANGUAGE` (`en` when it is not named). `CURSIO_SPEECH_EXPECT`, when set, is a word that the
/// answer has to hold. It copies nothing out of the folder that holds them but the model, and it keeps nothing.
#[test]
fn a_real_engine_reads_a_real_file() {
    let named = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(std::path::PathBuf::from);
    let (Some(program), Some(model_file), Some(clip)) = (named("CURSIO_SPEECH_ENGINE"), named("CURSIO_SPEECH_MODEL"), named("CURSIO_SPEECH_WAV")) else {
        eprintln!("SKIPPED: set CURSIO_SPEECH_ENGINE, CURSIO_SPEECH_MODEL and CURSIO_SPEECH_WAV to try the real engine on a real file");
        return;
    };
    use super::audio::wav;
    use super::engine::Host;
    let scratch = Scratch::new("speech_flow_real");
    let root = scratch.create().to_path_buf();
    let store = Store::new(root.join("store"));
    let model = pins::MODEL;
    store.make_dir(&model).expect("a folder for the model");
    std::fs::copy(&model_file, store.part(&model)).expect("a copy of the model");
    store.install(&model, 1_700_000_000).expect("the model in its place");
    assert_eq!(store.standing(&model), Standing::Installed, "CURSIO_SPEECH_MODEL is the pinned model");
    let host = Host::new(Setup::running(&program, model, store, root.join("work")));
    let samples = wav::decode(&std::fs::read(&clip).expect("the clip")).expect("a 16 kHz mono 16-bit WAV");
    let language = std::env::var("CURSIO_SPEECH_LANGUAGE").unwrap_or_else(|_| "en".into());
    let heard = host.recognize(&host.begin(), &samples, &language).expect("words from the engine");
    eprintln!("the real engine heard {} samples and gave {} characters after loading in {:?} ms", samples.len(), heard.text.chars().count(), heard.load_ms);
    assert!(!heard.text.is_empty(), "the engine gave no words");
    if let Ok(word) = std::env::var("CURSIO_SPEECH_EXPECT") {
        assert!(heard.text.to_lowercase().contains(&word.to_lowercase()), "the answer holds {word:?}");
    }
}
