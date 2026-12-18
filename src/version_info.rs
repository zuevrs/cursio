//! Which Cursio this is, said in ONE place (build104, t4). `cursio --version`, `cursio --build` and Copy Version Info (the Help menu and the
//! palette) all take their words from here, so the line that a person pastes into an issue and the lines that a script reads can never say
//! different things. The bytes of the two old lines are kept: `cursio --version` is `cursio X.Y.Z-alpha.N` and `cursio --build` is the id of
//! the commit (the scenes' `version_stand.sh`, four scripts of the suite and the update of a Computer read them).
//!
//! The line to copy has the version, the build, the system and the kind of chip, and nothing else: no path, no name, no account, no
//! folder, no setting.

/// The line of `cursio --version`: `cursio 0.1.0-alpha.2`.
pub fn version_line() -> String {
    format!("cursio {}", env!("CARGO_PKG_VERSION"))
}

/// The line of `cursio --build`: the commit this program was made from, and `+` with a short hash when the tree had changes that were not
/// committed (`build.rs`). `unknown` where there was no git to ask.
pub fn build_line() -> &'static str {
    crate::BUILD
}

/// The line of `cursio --wire`: the number of the language that a window and a session server speak to each other, and nothing else. The engine says it (`build_stamp::wire_line`),
/// and it is named here with the other lines of the flags.
pub use crate::build_stamp::wire_line;

/// What Copy Version Info puts on the clipboard, one line: `Cursio 0.1.0-alpha.2 (build abcdef012), macOS 15.6, arm64`.
pub fn copy_line() -> String {
    line_of(env!("CARGO_PKG_VERSION"), build_line(), &system_name(), arch_name())
}

/// The system and the chip, as the line to copy says them (`macOS 15.6, arm64`): the About page shows them beside the version, so that what Copy Version Info puts on the clipboard is what the page says.
pub fn platform_line() -> String {
    format!("{}, {}", plain(&system_name()), plain(arch_name()))
}

/// The line from its four facts. A word that is empty or that has a character a line should not carry (a new line, a control character)
/// is said as `unknown`, so the line is one line and has no hole in it, whatever a pipeline put into the build's id.
fn line_of(version: &str, build: &str, system: &str, arch: &str) -> String {
    format!("Cursio {} (build {}), {}, {}", plain(version), plain(build), plain(system), plain(arch))
}

/// A word as it is, or `unknown` when it is empty or has a control character; the ends are trimmed.
fn plain(word: &str) -> &str {
    let word = word.trim();
    if word.is_empty() || word.chars().any(char::is_control) { "unknown" } else { word }
}

/// The system and its version as a Mac names it (`macOS 15.6`), and as the system's own name where it is not a Mac (`linux`).
fn system_name() -> String {
    if cfg!(target_os = "macos") {
        match system_version() {
            Some(version) => format!("macOS {version}"),
            None => "macOS".to_string(),
        }
    } else {
        std::env::consts::OS.to_string()
    }
}

/// The kind of chip, as the system names it: a Mac says `arm64` where Rust says `aarch64`.
fn arch_name() -> &'static str {
    arch_of(std::env::consts::ARCH, cfg!(target_os = "macos"))
}

fn arch_of(arch: &'static str, mac: bool) -> &'static str {
    match arch {
        "aarch64" if mac => "arm64",
        other => other,
    }
}

/// The system's product version (`15.6`, `15.6.1`) from the kernel, or `None` where it cannot be read or is not a version. The program that recognizes speech on this computer asks it too
/// (`speech::local::pins::this_system`), which is why it is not private.
#[cfg(target_os = "macos")]
pub(crate) fn system_version() -> Option<String> {
    let mut text = [0u8; 32];
    let mut size = text.len();
    // SAFETY: `kern.osproductversion` writes a NUL-terminated string of at most `size` bytes into `text`, and `size` is its length.
    let failed = unsafe {
        libc::sysctlbyname(c"kern.osproductversion".as_ptr(), text.as_mut_ptr().cast::<libc::c_void>(), &mut size, std::ptr::null_mut(), 0)
    } != 0;
    if failed {
        return None;
    }
    let text = std::str::from_utf8(text.get(..size)?).ok()?.trim_end_matches('\0').trim();
    is_version(text).then(|| text.to_string())
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn system_version() -> Option<String> {
    None
}

/// Numbers and dots, no more than a few: what a system's version looks like, and nothing a stray byte could pass for.
#[cfg(any(target_os = "macos", test))]
fn is_version(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 16
        && text.split('.').all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_has_the_version_the_build_the_system_and_the_chip() {
        assert_eq!(line_of("0.1.0-alpha.2", "abcdef012", "macOS 15.6", "arm64"), "Cursio 0.1.0-alpha.2 (build abcdef012), macOS 15.6, arm64");
        assert_eq!(
            line_of("0.1.0-alpha.2", "abcdef012+1a2b3c4", "macOS 26.5.1", "x86_64"),
            "Cursio 0.1.0-alpha.2 (build abcdef012+1a2b3c4), macOS 26.5.1, x86_64",
            "a build with changes that were not committed says so, as `--build` does"
        );
    }

    #[test]
    fn the_old_lines_keep_their_bytes_and_the_line_to_copy_is_made_of_the_same_facts() {
        assert_eq!(version_line(), format!("cursio {}", env!("CARGO_PKG_VERSION")), "`cursio --version`: the scenes and the suite read this shape");
        assert_eq!(build_line(), crate::BUILD, "`cursio --build`: a Computer's update compares this");
        let line = copy_line();
        assert!(line.starts_with(&format!("Cursio {} (build {}), ", env!("CARGO_PKG_VERSION"), crate::BUILD)), "{line}");
        assert!(line.contains(&version_line()["cursio ".len()..]) && line.contains(build_line()), "the two old lines are in it: {line}");
    }

    #[test]
    fn the_line_to_copy_is_one_line_with_no_path_no_name_and_no_secret() {
        let line = copy_line();
        assert!(line.ends_with(&platform_line()), "the system and the chip that the page shows are the end of the line that is copied: {line}");
        assert!(!line.contains('\n') && !line.contains('\r') && !line.chars().any(char::is_control), "{line:?}");
        assert!(!line.contains('/') && !line.contains('~') && !line.contains('@') && !line.contains('='), "no path, no home, no address, no assignment: {line}");
        assert_eq!(line.split(", ").count(), 3, "three parts: the program and its build, the system, the chip: {line}");
    }

    #[test]
    fn a_word_with_a_new_line_or_nothing_in_it_is_said_as_unknown_and_the_line_stays_one_line() {
        assert_eq!(line_of("0.1.0", "", "macOS", "arm64"), "Cursio 0.1.0 (build unknown), macOS, arm64");
        assert_eq!(line_of("0.1.0", "  ", "macOS", "arm64"), "Cursio 0.1.0 (build unknown), macOS, arm64");
        assert_eq!(line_of("0.1.0", "abc\ndef", "macOS", "arm64"), "Cursio 0.1.0 (build unknown), macOS, arm64");
        assert_eq!(line_of("0.1.0", "abc\u{1b}[31m", "macOS 15.6", "\r\n"), "Cursio 0.1.0 (build unknown), macOS 15.6, unknown");
        assert_eq!(line_of("", "abc", "", ""), "Cursio unknown (build abc), unknown, unknown");
        assert_eq!(line_of(" 0.1.0 ", " abc ", " macOS ", " arm64 "), "Cursio 0.1.0 (build abc), macOS, arm64", "the ends are trimmed");
        // A word of any length and any writing (an emoji, a flag, an accent, a right-to-left word) goes in whole: it is a word, not a place.
        let long = "x".repeat(10_000);
        assert!(line_of("0.1.0", &long, "macOS", "arm64").contains(&long));
        assert_eq!(line_of("0.1.0", "b\u{e9}ta \u{1f1e8}\u{1f1ed} \u{5e9}\u{5dc}\u{5d5}\u{5dd}", "macOS", "arm64"), "Cursio 0.1.0 (build b\u{e9}ta \u{1f1e8}\u{1f1ed} \u{5e9}\u{5dc}\u{5d5}\u{5dd}), macOS, arm64");
    }

    #[test]
    fn a_mac_says_arm64_and_other_systems_say_what_rust_does() {
        assert_eq!(arch_of("aarch64", true), "arm64");
        assert_eq!(arch_of("x86_64", true), "x86_64");
        assert_eq!(arch_of("aarch64", false), "aarch64");
        assert_eq!(arch_of("x86_64", false), "x86_64");
    }

    #[test]
    fn only_numbers_and_dots_are_a_system_version() {
        for good in ["15", "15.6", "15.6.1", "26.5.1"] {
            assert!(is_version(good), "{good}");
        }
        for bad in ["", ".", "15.", ".6", "15..6", "15.6 beta", "15.6\n", "a.b", "15.6\u{0}", "\u{661}\u{662}.\u{663}", "1.2.3.4.5.6.7.8.9.10.11.12"] {
            assert!(!is_version(bad), "{bad:?}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn this_mac_names_its_version_and_the_line_says_it() {
        let version = system_version().expect("a Mac has a product version");
        assert!(is_version(&version), "{version}");
        assert_eq!(system_name(), format!("macOS {version}"));
        assert!(copy_line().contains(&format!(", macOS {version}, ")), "{}", copy_line());
    }
}
