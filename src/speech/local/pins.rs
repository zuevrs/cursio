//! What the local engine is made of, pinned: the program, the model, their sizes and digests, and the terms each may be had under.
//!
//! The model is the one big thing, and Cursio never carries it: it is downloaded on a person's own press into a folder of Cursio's own (`store`), and it is checked against the size and the SHA-256
//! below before it is used, and again before it is put in its place (`fetch`). The program is a small command line that the engine's authors publish; it is run as a program of its own and stopped as
//! one (`engine`), which is how a call to stop is made to hold (the engine's own does not stop it). No new crate is built for either: the app, the headless server and a baseline install carry no
//! model and no engine code, and a build with no model on the disk asks nothing of the network.
//!
//! The program is staged for a kind of computer when `program` gives its row: the file's name, size and SHA-256. Nothing is staged yet. A row is made from the build that is shipped, by the person
//! who stages it:
//! 1. build `transcribe-cli` at `RUNTIME.commit` by the recipe of that kind of computer in `tools/speech_compare/pins.json` (`engine.build`);
//! 2. put the file in the folder `speech` beside the program of Cursio (`program_path`), with the licence texts of the engine, of ggml, of miniz and of Silero VAD in the resources (`NOTICES.md` names them);
//!    for a Mac, `release/speech_package.sh` does this step for an app that a person builds for themselves (`CURSIO_SPEECH_PROGRAM`), and only for the program that `pins.json` approves;
//! 3. write its size and SHA-256 in the row, and nothing else changes: the offer turns on for the languages of `catalogue::MEASURED` where the system has a gap.
//!
//! A test reads `tools/speech_compare/pins.json` and fails when the model or the commit here is not the one that the comparison tools measured.

use super::catalogue::Platform;
use std::path::{Path, PathBuf};

/// The model that is downloaded: one file, in GGUF, quantized to eight bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    /// The name of its folder in the store.
    pub id: &'static str,
    /// The name a person is told.
    pub name: &'static str,
    /// The file as it is stored.
    pub file: &'static str,
    /// The address of that file at a revision that cannot change.
    pub url: &'static str,
    /// The revision of the repository the address names.
    pub revision: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    /// The licence of the weights, and who has to be named where they are passed on.
    pub licence: &'static str,
    pub credit: &'static str,
    /// The model it was made from.
    pub source: &'static str,
    /// The languages that the model takes, by themselves: a language outside this list is not asked of it.
    pub languages: &'static [&'static str],
}

pub const MODEL: Model = Model {
    id: "parakeet-tdt-0.6b-v3-q8_0",
    name: tr_const!("Parakeet TDT 0.6B v3"),
    file: "parakeet-tdt-0.6b-v3-q8_0.gguf",
    url: "https://huggingface.co/handy-computer/parakeet-tdt-0.6b-v3-gguf/resolve/85ac09ea12fc4b1112fa76810059364bc6adc9de/parakeet-tdt-0.6b-v3-Q8_0.gguf",
    revision: "85ac09ea12fc4b1112fa76810059364bc6adc9de",
    bytes: 739_508_576,
    sha256: "5859f77944efcd8eafa23a6350731960b2b55b2203df51f319665c807d802cc7",
    licence: tr_const!("CC BY 4.0"),
    credit: tr_const!("NVIDIA"),
    source: "nvidia/parakeet-tdt-0.6b-v3",
    languages: &[
        "bg", "hr", "cs", "da", "nl", "en", "et", "fi", "fr", "de", "el", "hu", "it", "lv", "lt", "mt", "pl", "pt", "ro", "ru", "sk", "sl", "es", "sv", "uk",
    ],
};

impl Model {
    /// Whether the model takes `language` (any way it is written: `ru`, `ru-RU`).
    pub fn takes(&self, language: &str) -> bool {
        super::catalogue::base_language(language).is_some_and(|language| self.languages.contains(&language.as_str()))
    }
}

/// The program that runs the model: where it comes from, at which commit, under which licence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Runtime {
    pub name: &'static str,
    pub repository: &'static str,
    pub commit: &'static str,
    pub release: &'static str,
    pub licence: &'static str,
}

pub const RUNTIME: Runtime = Runtime {
    name: "transcribe.cpp",
    repository: "https://github.com/handy-computer/transcribe.cpp",
    commit: "fcdf11ce393741db1bf7a84c9d3b6d74c6684866",
    release: "0.6.0",
    licence: tr_const!("MIT"),
};

/// The program built for one kind of computer, as it stands once it is staged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Program {
    /// Its file name, in the folder `speech` beside the program of Cursio.
    pub file: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

/// The program staged for `platform`: none where nobody has built it from `RUNTIME.commit` for that kind of computer and written down what came out. Nothing is staged yet; see the top of the file.
pub const fn program(platform: Platform) -> Option<Program> {
    match platform {
        Platform::WindowsX64 | Platform::MacArm | Platform::Other => None,
    }
}

/// What the program is called on a kind of computer, staged or not: where it is looked for, and what the hand-over names.
pub const fn program_file(platform: Platform) -> Option<&'static str> {
    match platform {
        Platform::WindowsX64 => Some("transcribe-cli.exe"),
        Platform::MacArm => Some("transcribe-cli"),
        Platform::Other => None,
    }
}

/// The folder, beside the program of Cursio (`exe_dir`), where the engine program is kept.
pub fn program_dir(exe_dir: &Path) -> PathBuf {
    exe_dir.join("speech")
}

/// Where the program of `platform` is looked for, given the folder of Cursio's own program.
pub fn program_path(exe_dir: &Path, platform: Platform) -> Option<PathBuf> {
    program_file(platform).map(|file| program_dir(exe_dir).join(file))
}

/// Whether `text` is a SHA-256 as `shasum -a 256` writes it: 64 hexadecimal digits in lower case.
pub fn is_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether the program is staged for `platform`.
pub fn staged(platform: Platform) -> bool {
    program(platform).is_some()
}

/// The hosts that the model's address may lead to, exactly or by a subdomain: the repository's own host and the hosts that it hands its files to. An address on any other host is not followed, and
/// the file that comes is checked against the digest above whatever the host was.
pub fn host_is_allowed(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    ["huggingface.co", "hf.co"].iter().any(|allowed| host == *allowed || host.strip_suffix(allowed).is_some_and(|rest| rest.ends_with('.')))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::Digest as _;

    /// What the comparison tools measured, which is what these pins have to be.
    fn tools() -> serde_json::Value {
        serde_json::from_str(include_str!("../../../tools/speech_compare/pins.json")).expect("pins.json is JSON")
    }

    #[test]
    fn the_model_and_the_program_are_the_ones_that_the_comparison_measured() {
        let tools = tools();
        let model = &tools["model"];
        assert_eq!(model["file"].as_str().map(str::to_lowercase).as_deref(), Some(MODEL.file), "the name on the disk is the repository's file name in lower case");
        assert_eq!(model["url"], MODEL.url);
        assert_eq!(model["revision"], MODEL.revision);
        assert_eq!(model["size"], MODEL.bytes);
        assert_eq!(model["sha256"], MODEL.sha256);
        assert_eq!(model["source_model"], MODEL.source);
        let languages: Vec<&str> = model["languages"].as_array().unwrap().iter().map(|language| language.as_str().unwrap()).collect();
        let mut ours = MODEL.languages.to_vec();
        let mut theirs = languages;
        ours.sort_unstable();
        theirs.sort_unstable();
        assert_eq!(ours, theirs);
        let engine = &tools["engine"];
        assert_eq!(engine["commit"], RUNTIME.commit);
        assert_eq!(engine["repository"], RUNTIME.repository);
        assert_eq!(engine["release"], RUNTIME.release);
    }

    #[test]
    fn the_model_is_named_by_a_revision_that_cannot_move_and_a_digest_that_can_be_checked() {
        assert!(is_digest(MODEL.sha256));
        assert!(MODEL.url.starts_with("https://huggingface.co/"));
        assert!(MODEL.url.contains(MODEL.revision), "the address is of one revision, not of a branch that moves");
        assert!(MODEL.url.to_lowercase().ends_with(MODEL.file), "the address is of the file that is kept under this name");
        assert!(!MODEL.url.contains("/main/"));
        assert_eq!(MODEL.revision.len(), 40);
        assert!(MODEL.bytes > 100_000_000 && MODEL.bytes < 2_000_000_000);
        assert!(MODEL.file.ends_with(".gguf") && !MODEL.file.contains(['/', '\\']));
        assert!(!MODEL.id.contains(['/', '\\', ' ']));
    }

    #[test]
    fn the_terms_of_the_model_are_told_where_it_is_offered() {
        assert_eq!(MODEL.licence, "CC BY 4.0");
        assert_eq!(MODEL.credit, "NVIDIA");
        assert_eq!(RUNTIME.licence, "MIT");
        let notices = include_str!("../../../NOTICES.md");
        for needle in [MODEL.name, MODEL.licence, MODEL.credit, RUNTIME.name, RUNTIME.commit] {
            assert!(notices.contains(needle), "NOTICES.md does not name {needle}");
        }
    }

    #[test]
    fn a_staged_program_has_a_real_digest_and_a_name_that_its_kind_of_computer_runs() {
        for platform in [Platform::MacArm, Platform::WindowsX64, Platform::Other] {
            match (program(platform), program_file(platform)) {
                (Some(staged), Some(file)) => {
                    assert!(is_digest(staged.sha256), "{platform:?}");
                    assert!(staged.bytes > 100_000, "{platform:?}: a program that small is not the engine");
                    assert_eq!(staged.file, file);
                }
                (Some(_), None) => panic!("{platform:?} is staged and has no file name"),
                (None, _) => {}
            }
        }
        assert!(program_file(Platform::WindowsX64).unwrap().ends_with(".exe"));
        assert_eq!(program_file(Platform::Other), None, "a computer that was not looked at is given no program");
    }

    #[test]
    fn nothing_is_staged_for_a_kind_of_computer_that_nobody_built_for() {
        assert!(!staged(Platform::Other));
        assert_eq!(program(Platform::Other), None);
    }

    #[test]
    fn the_program_stands_in_a_folder_of_its_own_beside_cursio() {
        let exe = Path::new("exe-folder");
        assert_eq!(program_path(exe, Platform::WindowsX64), Some(exe.join("speech").join("transcribe-cli.exe")));
        assert_eq!(program_path(exe, Platform::MacArm), Some(exe.join("speech").join("transcribe-cli")));
        assert_eq!(program_path(exe, Platform::Other), None);
    }

    /// `release/speech_package.sh` puts the program of a Mac where `program_path` looks for it, under the name that `program_file` gives: one fact, written in two places.
    #[test]
    fn the_package_script_puts_the_program_where_the_app_looks_for_it() {
        let script = include_str!("../../../release/speech_package.sh");
        let folder = program_dir(Path::new("exe")).file_name().expect("a folder name").to_string_lossy().into_owned();
        let file = program_file(Platform::MacArm).expect("a Mac has a program name");
        assert!(script.contains(&format!("\nprogram_name={file}\n")), "the script does not name the program {file}");
        assert!(script.contains(&format!("\nfolder_name={folder}\n")), "the script does not name the folder {folder}");
        assert!(script.contains("\"$app/Contents/MacOS/$folder_name\""), "the script does not put the folder beside the program of the app (the folder of `current_exe`)");
    }

    /// The program that `release/speech_package.sh` approves for a Mac is written in `pins.json` with a real digest, and a row of `program` for the Mac, once someone writes one, is that very
    /// program: the offer would otherwise be turned on for a program that the package never carries.
    #[test]
    fn a_row_for_the_mac_is_the_program_that_the_package_script_approves() {
        let tools = tools();
        let approved = &tools["engine"]["checked_on_macos"];
        assert!(is_digest(approved["binary_sha256"].as_str().expect("a digest")));
        assert!(approved["binary_bytes"].as_u64().expect("a size") > 100_000);
        if let Some(row) = program(Platform::MacArm) {
            assert_eq!(approved["binary_bytes"].as_u64(), Some(row.bytes));
            assert_eq!(approved["binary_sha256"].as_str(), Some(row.sha256));
        }
    }

    /// The licence text of the engine's package that is called `name`, as `release/speech_licences` has it.
    fn licence_text(name: &str) -> &'static [u8] {
        match name {
            "LICENSE" => &include_bytes!("../../../release/speech_licences/LICENSE")[..],
            "LICENSE-ggml" => &include_bytes!("../../../release/speech_licences/LICENSE-ggml")[..],
            "LICENSE-miniz" => &include_bytes!("../../../release/speech_licences/LICENSE-miniz")[..],
            "LICENSE-silero_vad" => &include_bytes!("../../../release/speech_licences/LICENSE-silero_vad")[..],
            other => panic!("pins.json names a licence text, {other}, that this test has not got"),
        }
    }

    #[test]
    fn the_licence_texts_that_a_package_carries_are_the_ones_that_are_pinned() {
        let tools = tools();
        let files = tools["engine"]["notices"]["files"].as_array().expect("pins.json lists the licence texts");
        let names: Vec<&str> = files.iter().map(|file| file["name"].as_str().expect("a name")).collect();
        assert_eq!(names, ["LICENSE", "LICENSE-ggml", "LICENSE-miniz", "LICENSE-silero_vad"], "the engine, ggml, miniz and Silero VAD: the four that NOTICES.md names");
        for file in files {
            let name = file["name"].as_str().expect("a name");
            let text = licence_text(name);
            assert_eq!(file["bytes"].as_u64(), Some(text.len() as u64), "{name}: its size");
            let digest: String = sha2::Sha256::digest(text).iter().map(|byte| format!("{byte:02x}")).collect();
            assert_eq!(file["sha256"].as_str(), Some(digest.as_str()), "{name}: its SHA-256");
        }
    }

    #[test]
    fn only_the_repositorys_own_hosts_are_followed() {
        for host in ["huggingface.co", "HuggingFace.co", "cdn-lfs.huggingface.co", "cas-bridge.xethub.hf.co", "hf.co"] {
            assert!(host_is_allowed(host), "{host}");
        }
        for host in ["", "evilhuggingface.co", "huggingface.co.evil.example", "hf.co.example", "nothf.co", "example.com", "github.com", "localhost", "127.0.0.1"] {
            assert!(!host_is_allowed(host), "{host}");
        }
    }

    #[test]
    fn the_model_takes_the_languages_that_it_lists_and_no_others() {
        for language in ["ru", "ru-RU", "en-US", "EN", "uk_UA"] {
            assert!(MODEL.takes(language), "{language}");
        }
        for language in ["", "auto", "ja", "zh-CN", "ko", "ar", "x"] {
            assert!(!MODEL.takes(language), "{language}");
        }
    }

    #[test]
    fn a_digest_is_sixty_four_lower_case_hex_digits() {
        assert!(is_digest(&"a".repeat(64)));
        assert!(!is_digest(&"A".repeat(64)));
        assert!(!is_digest(&"a".repeat(63)));
        assert!(!is_digest(&"g".repeat(64)));
        assert!(!is_digest(""));
    }
}
