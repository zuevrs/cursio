//! What the local engine is made of, pinned: the program, the model, their sizes and digests, and the terms each may be had under.
//!
//! The model is the one big thing, and Cursio never carries it: it is downloaded on a person's own press into a folder of Cursio's own (`store`), and it is checked against the size and the SHA-256
//! below before it is used, and again before it is put in its place (`fetch`). The program is a small command line that the engine's authors publish; it is run as a program of its own and stopped as
//! one (`engine`), which is how a call to stop is made to hold (the engine's own does not stop it). No new crate is built for either: the app, the headless server and a baseline install carry no
//! model and no engine code, and a build with no model on the disk asks nothing of the network.
//!
//! The program is staged for a kind of computer when `row` has its row: the file's name, size and SHA-256. A row is made from the build that is shipped, by the person
//! who stages it:
//! 1. build `transcribe-cli` at `RUNTIME.commit` by the recipe of that kind of computer in `tools/speech_compare/pins.json` (`engine.build`);
//! 2. put the file in the folder `speech` beside the program of Cursio (`program_path`), with the licence texts of the engine, of ggml, of miniz and of Silero VAD in the resources (`NOTICES.md` names them);
//!    for a Mac, `release/speech_package.sh` does this step for an app that a person builds for themselves (`CURSIO_SPEECH_PROGRAM`), and only for the program that `pins.json` approves;
//! 3. write its size and SHA-256 in the row (`row`), and nothing else changes: the offer turns on for the languages of `catalogue::MEASURED` where the system has a gap.
//!
//! A row is never read by itself. `program` gives it for a system, and for no system that is older than the program was linked for or whose version is not known (`program_minimum_system`; `pins.json`
//! says it as `engine.checked_on_macos.minimum_system`, and `release/speech_package.sh` holds it to the program itself). A system does not refuse a program for being too new for it, so this is the
//! only thing that keeps the program of a Mac from being started on macOS 15, and a row that is written for a Mac is out of reach there with nothing else to remember.
//!
//! A test reads `tools/speech_compare/pins.json` and fails when the model or the commit here is not the one that the comparison tools measured.

use super::catalogue::Platform;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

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
        language.trim().eq_ignore_ascii_case("auto") || super::catalogue::base_language(language).is_some_and(|language| self.languages.contains(&language.as_str()))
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

/// A version of the system, the first two numbers of `26.5.1`: what a program can be started on does not change with the patch number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SystemVersion {
    pub major: u32,
    pub minor: u32,
}

impl SystemVersion {
    pub const fn new(major: u32, minor: u32) -> SystemVersion {
        SystemVersion { major, minor }
    }

    /// The version that a system says of itself (`15.6`, `26.5.1`): two or three numbers with dots between them, and nothing else. A text that is anything but that (empty, `26`, `26.x`, one with a
    /// space or a sign in it, four numbers) is not a version, and a system that says it is a system that is not known.
    pub fn parse(text: &str) -> Option<SystemVersion> {
        let mut parts = text.split('.');
        let major = number(parts.next()?)?;
        let minor = number(parts.next()?)?;
        let patch_is_a_number = parts.next().is_none_or(|patch| number(patch).is_some());
        (patch_is_a_number && parts.next().is_none()).then_some(SystemVersion::new(major, minor))
    }
}

/// A number of a version: ascii digits only, so that no sign, space or digit of another script passes, and nine at most, so that none overflows.
fn number(part: &str) -> Option<u32> {
    if part.is_empty() || part.len() > 9 || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

/// The oldest system that the program of `platform` may be started on: the one it was linked for (the `minos` of the program), which `pins.json` has as `engine.checked_on_macos.minimum_system` and the
/// packaging script holds to the program itself. A Mac does not refuse a program whose `minos` is newer than itself (a stand-in that said `minos 99.0` ran on macOS 26), and the program of a Mac was
/// tried on macOS 26.5.1 only, so this is what keeps it from being started on macOS 15. None where no limit is pinned: the program of a Windows PC is not asked for its system.
pub const fn program_minimum_system(platform: Platform) -> Option<SystemVersion> {
    match platform {
        Platform::MacArm => Some(SystemVersion::new(26, 0)),
        Platform::WindowsX64 | Platform::Other => None,
    }
}

/// Whether the program of `platform` may be started on a system of this version, `None` where the system did not say. Where a limit is pinned, an older system and a system that is not known both say
/// no; where none is, any system says yes.
pub fn system_allows(platform: Platform, system: Option<SystemVersion>) -> bool {
    program_minimum_system(platform).is_none_or(|minimum| system.is_some_and(|version| version >= minimum))
}

/// The version of the system that runs Cursio, asked of the kernel once: none where it cannot be read, and on a computer that is not a Mac.
pub fn this_system() -> Option<SystemVersion> {
    static HERE: OnceLock<Option<SystemVersion>> = OnceLock::new();
    *HERE.get_or_init(|| crate::version_info::system_version().and_then(|text| SystemVersion::parse(&text)))
}

/// The rows: the program built for one kind of computer, as it stands once it is staged. None where nobody has built it from `RUNTIME.commit` for that kind of computer and written down what came out.
/// This is private so that no look at the program can leave the system out: `program` is what the rest of the app asks.
fn row(platform: Platform) -> Option<Program> {
    match platform {
        // The optional executable approved by release/speech_package.sh.
        // Presence and digest are still checked on the actual machine.
        Platform::MacArm => Some(Program {
            file: "transcribe-cli", bytes: 10_379_760,
            sha256: "0c366f7b5d4eb33cfad402d2dbc2ad7fb2df6687c7577b106f0feac5ca9cd04a",
        }),
        // The optional Windows package pins the exact accompanying CLI at build time.
        Platform::WindowsX64 => Some(Program {
            file: program_file(platform)?,
            bytes: option_env!(stringify!(CURSIO_SPEECH_WINDOWS_BYTES))?.parse().ok()?,
            sha256: option_env!(stringify!(CURSIO_SPEECH_WINDOWS_SHA256))?,
        }),
        Platform::Other => None,
    }
}

/// The program staged for `platform` that may be used on `system` (`None` where the version of the system could not be told): the row, unless the system is older than the program was linked for or is
/// not known. The looks at the program (`ready::look_program`, `engine::Setup::staged`) ask it with the system that runs Cursio, `this_system`.
pub fn program(platform: Platform, system: Option<SystemVersion>) -> Option<Program> {
    gate(platform, system, row(platform))
}

/// A row, given to the system that asks: the row where `system_allows`, and nothing where it does not.
fn gate(platform: Platform, system: Option<SystemVersion>, staged_row: Option<Program>) -> Option<Program> {
    staged_row.filter(|_| system_allows(platform, system))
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

pub const fn resident_file(platform: Platform) -> Option<&'static str> {
    match platform {
        Platform::MacArm => Some("transcribe-resident"),
        Platform::WindowsX64 => Some("transcribe-resident.exe"),
        Platform::Other => None,
    }
}

/// In an app the signed helper lives with the speech resources. Loose builds stage both programs together.
pub fn resident_path(exe_dir: &Path, platform: Platform) -> Option<PathBuf> {
    let file = resident_file(platform)?;
    if platform == Platform::MacArm && exe_dir.ends_with("MacOS") {
        return Some(exe_dir.parent()?.join("Resources").join("speech").join(file));
    }
    Some(program_dir(exe_dir).join(file))
}

/// Whether `text` is a SHA-256 as `shasum -a 256` writes it: 64 hexadecimal digits in lower case.
pub fn is_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether the program is staged for `platform` and may be used on `system`.
pub fn staged(platform: Platform, system: Option<SystemVersion>) -> bool {
    program(platform, system).is_some()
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
            match (row(platform), program_file(platform)) {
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
        for system in [None, Some(SystemVersion::new(15, 6)), Some(SystemVersion::new(26, 5))] {
            assert!(!staged(Platform::Other, system), "{system:?}");
            assert_eq!(program(Platform::Other, system), None, "{system:?}");
        }
    }

    #[test]
    fn the_program_stands_in_a_folder_of_its_own_beside_cursio() {
        let exe = Path::new("exe-folder");
        assert_eq!(program_path(exe, Platform::WindowsX64), Some(exe.join("speech").join("transcribe-cli.exe")));
        assert_eq!(program_path(exe, Platform::MacArm), Some(exe.join("speech").join("transcribe-cli")));
        assert_eq!(program_path(exe, Platform::Other), None);
    }

    #[test]
    fn resident_programs_follow_their_package_layouts() {
        let engine = &tools()["engine"]["resident"];
        let exe = Path::new("Contents/MacOS");
        assert_eq!(resident_file(Platform::MacArm), engine["macos_arm64"].as_str());
        assert_eq!(resident_file(Platform::WindowsX64), engine["windows_x64"].as_str());
        assert_eq!(resident_path(exe, Platform::MacArm), Some(PathBuf::from("Contents/Resources/speech/transcribe-resident")));
        let loose = Path::new("build");
        assert_eq!(resident_path(loose, Platform::MacArm), Some(loose.join("speech/transcribe-resident")));
        assert_eq!(resident_path(loose, Platform::WindowsX64), Some(loose.join("speech/transcribe-resident.exe")));
        assert_eq!(resident_path(loose, Platform::Other), None);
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

    /// The program that `release/speech_package.sh` approves for a Mac is written in `pins.json` with a real digest, and the row of the Mac, once someone writes one, is that very
    /// program: the offer would otherwise be turned on for a program that the package never carries.
    #[test]
    fn a_row_for_the_mac_is_the_program_that_the_package_script_approves() {
        let tools = tools();
        let approved = &tools["engine"]["checked_on_macos"];
        assert!(is_digest(approved["binary_sha256"].as_str().expect("a digest")));
        assert!(approved["binary_bytes"].as_u64().expect("a size") > 100_000);
        if let Some(staged_row) = row(Platform::MacArm) {
            assert_eq!(approved["binary_bytes"].as_u64(), Some(staged_row.bytes));
            assert_eq!(approved["binary_sha256"].as_str(), Some(staged_row.sha256));
        }
    }

    #[test]
    fn a_version_of_the_system_is_two_or_three_numbers_and_nothing_else() {
        assert_eq!(SystemVersion::parse("26.5.1"), Some(SystemVersion::new(26, 5)));
        assert_eq!(SystemVersion::parse("15.6"), Some(SystemVersion::new(15, 6)));
        assert_eq!(SystemVersion::parse("26.0"), Some(SystemVersion::new(26, 0)));
        assert_eq!(SystemVersion::parse("10.16"), Some(SystemVersion::new(10, 16)), "what a Mac says in its compatibility mode is a version, and an old one");
        // "\u{662}\u{666}.\u{660}" is 26.0 in the digits of another script, which is no version either.
        for text in ["", "26", "26.", ".0", "26.x", "v26.0", " 26.0", "26.0 ", "26.0\n", "26.0.1.2", "-26.0", "+26.0", "26..0", "26.0.", "26,0", "\u{662}\u{666}.\u{660}", "99999999999.0", "26.0.x"] {
            assert_eq!(SystemVersion::parse(text), None, "{text:?}");
        }
    }

    /// macOS 15, the minimum, and newer, by the version a system would say: the program of a Mac is for macOS 26.0 and newer, and an older system, or one that did not say, never gets it.
    #[test]
    fn the_program_of_a_mac_is_for_macos_26_and_newer_and_for_no_system_that_is_not_known() {
        let may = |text: &str| system_allows(Platform::MacArm, SystemVersion::parse(text));
        for older in ["15.0", "15.6", "15.6.1", "15.99", "14.7.2", "10.16", "25.9"] {
            assert!(!may(older), "macOS {older} is older than the program was linked for");
        }
        for fine in ["26.0", "26.0.1", "26.5.1", "27.0", "40.1"] {
            assert!(may(fine), "macOS {fine} is the minimum or newer");
        }
        for unknown in ["", "26", "26.x", "macOS 26.0", "26.0 beta"] {
            assert!(!may(unknown), "{unknown:?} is no version, so the system is not known");
        }
        assert!(!system_allows(Platform::MacArm, None), "a system that did not say is not known");
    }

    #[test]
    fn a_program_that_has_no_pinned_limit_is_not_asked_for_the_system() {
        for platform in [Platform::WindowsX64, Platform::Other] {
            assert_eq!(program_minimum_system(platform), None, "{platform:?}");
            for system in [None, Some(SystemVersion::new(10, 0)), Some(SystemVersion::new(15, 6)), Some(SystemVersion::new(26, 5))] {
                assert!(system_allows(platform, system), "{platform:?} {system:?}: a PC is decided on its own facts, not on the version of a Mac");
            }
        }
    }

    /// A row that is written for a Mac is given to a system that the program was made for and to no other, whatever the row says: the gate is the same for every row that will ever be written.
    #[test]
    fn a_row_is_given_to_a_system_that_the_program_was_made_for_and_to_no_other() {
        const STAGED: Program = Program { file: "transcribe-cli", bytes: 1_000_000, sha256: "0000000000000000000000000000000000000000000000000000000000000000" };
        let at = |major, minor| Some(SystemVersion::new(major, minor));
        for (system, given) in [(at(15, 0), false), (at(15, 6), false), (at(25, 9), false), (at(26, 0), true), (at(26, 5), true), (at(27, 0), true), (None, false)] {
            assert_eq!(gate(Platform::MacArm, system, Some(STAGED)), given.then_some(STAGED), "the row of a Mac on {system:?}");
            assert_eq!(gate(Platform::WindowsX64, system, Some(STAGED)), Some(STAGED), "the row of a PC on {system:?}: it is not asked");
            assert_eq!(gate(Platform::MacArm, system, None), None, "no row, no program, whatever the system is");
        }
    }

    /// The minimum that the app holds the program to is the one that the comparison verified (the `minos` of the approved program), and the packaging script holds the program to the same number.
    #[test]
    fn the_minimum_system_that_is_asked_for_is_the_one_that_pins_json_verified() {
        let tools = tools();
        let macos = &tools["engine"]["checked_on_macos"];
        let said = macos["minimum_system"].as_str().expect("pins.json says the minimum system of the program of a Mac");
        assert_eq!(SystemVersion::parse(said), program_minimum_system(Platform::MacArm), "pins.json says {said}");
        let linked_for = macos["linked_for"].as_str().expect("pins.json says what the program was linked for");
        assert!(linked_for.contains(&format!("minos {said}")), "the number and the words say the same: {linked_for}");
        let script = include_str!("../../../release/speech_package.sh");
        assert!(script.contains("engine.checked_on_macos.minimum_system"), "the packaging script holds the program to the minimum that pins.json says");
    }

    #[test]
    fn this_system_is_a_version_on_a_mac_and_none_elsewhere() {
        if cfg!(target_os = "macos") {
            assert!(this_system().is_some_and(|version| version.major >= 10), "{:?}", this_system());
        } else {
            assert_eq!(this_system(), None);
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
        // Auto omits the hint and is independent of the named languages.
        assert!(MODEL.takes("Auto"));
        for language in ["", "ja", "zh-CN", "ko", "ar", "x"] {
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
