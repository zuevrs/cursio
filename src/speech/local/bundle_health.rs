//! Read-only diagnostics. Hashing the program and downloaded voices belongs on a worker.
use super::{cancel::Cancel, catalogue::Platform, engine::Backend, live, pins, store::{Standing, Store}, verify};
use crate::speech::providers::packs;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
pub struct BundleHealth {
    pub program: ProgramHealth,
    pub notices: std::collections::BTreeMap<String, ProgramHealth>,
    pub model: ModelHealth,
    pub piper: PiperPackHealth,
    pub runtime: BackendHealth,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub enum ProgramHealth {
    Unsupported, SystemUnknown, SystemTooOld, Missing, Unreadable, WrongSize, WrongHash, Ready,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub enum ModelHealth {
    Missing, Partial { have: u64 }, Installed, Damaged, Unverified, Unreadable,
}

#[derive(Debug, Default, Serialize)]
pub struct PiperPackHealth {
    pub installed: usize,
    pub verified: Vec<String>,
    pub tampered: Vec<String>,
    pub incomplete: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct BackendHealth {
    #[serde(with = "BackendDef")]
    pub backend: Backend,
    pub prewarming: bool,
    pub warm: bool,
    pub idle_unloaded: bool,
}

#[derive(Serialize)]
#[serde(remote = "Backend")]
enum BackendDef { Auto, Cpu }

fn check(path: &Path, bytes: u64, hash: &str) -> ProgramHealth {
    use ProgramHealth::*;
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Missing,
        Err(_) => Unreadable,
        Ok(meta) if !meta.is_file() => Unreadable,
        Ok(meta) if meta.len() != bytes => WrongSize,
        Ok(_) => match verify::sha256_of(path, &mut |_| {}, &Cancel::new()) {
            Ok(actual) if actual == hash => Ready,
            Ok(_) => WrongHash,
            Err(_) => Unreadable,
        },
    }
}

fn program(exe_dir: &Path, pin: pins::Program) -> ProgramHealth {
    check(&pins::program_dir(exe_dir).join(pin.file), pin.bytes, pin.sha256)
}

fn notices(resources: &Path) -> std::collections::BTreeMap<String, ProgramHealth> {
    #[derive(serde::Deserialize)]
    struct Notice { name: String, bytes: u64, sha256: String }
    #[derive(serde::Deserialize)]
    struct Notices { files: [Notice; 4] }
    #[derive(serde::Deserialize)]
    struct Engine { notices: Notices }
    #[derive(serde::Deserialize)]
    struct Manifest { engine: Engine }
    let manifest: Manifest = serde_json::from_str(include_str!("../../../tools/speech_compare/pins.json"))
        .expect("invalid speech pins");
    manifest.engine.notices.files.into_iter().map(|notice| {
        let health = check(&resources.join(&notice.name), notice.bytes, &notice.sha256);
        (notice.name, health)
    }).collect()
}

fn model(store: &Store, pin: &pins::Model) -> ModelHealth {
    match store.standing(pin) {
        Standing::Absent => ModelHealth::Missing,
        Standing::Partial { have } => ModelHealth::Partial { have },
        Standing::Installed => ModelHealth::Installed,
        Standing::Damaged(_) => ModelHealth::Damaged,
        Standing::Unverified => ModelHealth::Unverified,
        Standing::Unreadable(_) => ModelHealth::Unreadable,
    }
}

fn piper(data_dir: &Path, voices: &[packs::Pack<'_>]) -> PiperPackHealth {
    let mut health = PiperPackHealth::default();
    for voice in voices {
        let dir = data_dir.join("piper-packs").join(voice.hashes.join("-"));
        if matches!(dir.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound) { continue }
        let files = ["voice.onnx", "voice.onnx.json"];
        let status = [0, 1].map(|i| check(&dir.join(files[i]), voice.sizes[i], voice.hashes[i]));
        if status.contains(&ProgramHealth::Missing) {
            health.incomplete.push(voice.id.to_owned());
        } else if status.iter().all(|s| *s == ProgramHealth::Ready) {
            health.verified.push(voice.id.to_owned());
        } else {
            health.tampered.push(voice.id.to_owned());
        }
    }
    health.installed = health.verified.len();
    health
}

impl BundleHealth {
    pub fn inspect(exe_dir: &Path, data_dir: &Path, platform: Platform, system: Option<pins::SystemVersion>) -> Self {
        let resources = match platform {
            Platform::MacArm => exe_dir.join("..").join("Resources").join("speech"),
            _ => pins::program_dir(exe_dir).join("licences"),
        };
        let program = match pins::program(platform, system) {
            Some(pin) => program(exe_dir, pin),
            None if pins::system_allows(platform, system) => ProgramHealth::Unsupported,
            None if system.is_none() => ProgramHealth::SystemUnknown,
            None => ProgramHealth::SystemTooOld,
        };
        Self {
            program,
            notices: notices(&resources),
            model: model(&Store::new(data_dir.join("speech")), &pins::MODEL),
            piper: piper(data_dir, packs::voices(platform)),
            runtime: live::health_snapshot(),
        }
    }

    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{atomic_file, speech::local::fake_tests::{digest, model_bytes, model_of}, testkit::scratch::Scratch};

    fn write(path: &Path, bytes: &[u8]) {
        atomic_file::write(path, bytes, atomic_file::PRIVATE).unwrap();
    }

    #[test]
    fn missing_and_unsupported_programs_are_distinct_in_diagnostics() {
        let scratch = Scratch::new("speech-health");
        let root = scratch.create();
        let inspect = |version| BundleHealth::inspect(root, root, Platform::MacArm, version);
        let health = inspect(pins::program_minimum_system(Platform::MacArm));
        assert_eq!(health.program, ProgramHealth::Missing);
        assert!(health.notices.values().all(|value| *value == ProgramHealth::Missing));
        assert_eq!(inspect(None).program, ProgramHealth::SystemUnknown);
        assert_eq!(inspect(Some(pins::SystemVersion::new(15, 0))).program, ProgramHealth::SystemTooOld);
        assert_eq!(BundleHealth::inspect(root, root, Platform::WindowsX64, None).program, ProgramHealth::Unsupported);
        let json: serde_json::Value = serde_json::from_str(&health.to_json().unwrap()).unwrap();
        assert_eq!(json["program"], "Missing");
        assert_eq!(json["model"], "Missing");
        assert_eq!(json["piper"]["installed"], 0);
        assert!(json["runtime"]["warm"].is_boolean());
        assert!(json["runtime"]["backend"].is_string());
    }

    #[test]
    fn staged_program_and_each_packaged_notice_are_checked_by_size_and_digest() {
        let scratch = Scratch::new("speech-stage");
        let root = scratch.create();
        let exe = root.join("MacOS");
        let resources = root.join("Resources").join("speech");
        std::fs::create_dir_all(pins::program_dir(&exe)).unwrap();
        std::fs::create_dir_all(&resources).unwrap();
        let bytes = b"stand-in";
        let fake = model_of(bytes);
        let pin = pins::Program { file: "transcribe-cli", bytes: fake.bytes, sha256: fake.sha256 };
        let file = pins::program_dir(&exe).join(pin.file);
        write(&file, bytes);
        assert_eq!(program(&exe, pin), ProgramHealth::Ready);
        write(&file, b"stand-it");
        assert_eq!(program(&exe, pin), ProgramHealth::WrongHash);
        write(&file, b"");
        assert_eq!(program(&exe, pin), ProgramHealth::WrongSize);
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("release").join("speech_licences");
        for name in notices(&resources).keys() {
            write(&resources.join(name), &std::fs::read(source.join(name)).unwrap());
        }
        let inspect = || BundleHealth::inspect(&exe, root, Platform::MacArm, pins::program_minimum_system(Platform::MacArm));
        assert!(inspect().notices.values().all(|value| *value == ProgramHealth::Ready));
        let licence = resources.join("LICENSE");
        let mut bytes = std::fs::read(&licence).unwrap();
        bytes[0] ^= 1;
        write(&licence, &bytes);
        assert_eq!(inspect().notices["LICENSE"], ProgramHealth::WrongHash);
    }

    #[test]
    fn model_standing_tracks_partial_install_and_damage() {
        let scratch = Scratch::new("speech-standing");
        let store = Store::new(scratch.create());
        let bytes = model_bytes(2048);
        let pin = model_of(&bytes);
        store.make_dir(&pin).unwrap();
        assert_eq!(model(&store, &pin), ModelHealth::Missing);
        write(&store.part(&pin), &bytes[..100]);
        assert_eq!(model(&store, &pin), ModelHealth::Partial { have: 100 });
        write(&store.part(&pin), &bytes);
        store.install(&pin, 1).unwrap();
        assert_eq!(model(&store, &pin), ModelHealth::Installed);
        write(&store.path(&pin), b"bad");
        assert_eq!(model(&store, &pin), ModelHealth::Damaged);
    }

    #[test]
    fn only_a_complete_matching_voice_counts_as_installed() {
        let scratch = Scratch::new("speech-voice");
        let root = scratch.create();
        let hashes = [digest(b"abc"), digest(b"{}")];
        let voices = [packs::Pack { id: "voice", hashes: [&hashes[0], &hashes[1]], sizes: [3, 2] }];
        let dir = root.join("piper-packs").join(hashes.join("-"));
        std::fs::create_dir_all(&dir).unwrap();
        write(&dir.join("voice.onnx"), b"abc");
        assert_eq!(piper(root, &voices).incomplete, ["voice"]);
        write(&dir.join("voice.onnx.json"), b"{}");
        assert_eq!(piper(root, &voices).installed, 1);
        write(&dir.join("voice.onnx.json"), b"[]");
        let health = piper(root, &voices);
        assert_eq!(health.installed, 0);
        assert_eq!(health.tampered, ["voice"]);
    }
}
