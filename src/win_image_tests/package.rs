//! `release/windows/package.ps1` makes the zip of the Windows build (t1): what it writes is what `win_install` reads, and it is a script that Windows
//! PowerShell 5.1 can read.

use super::{read, unix};
use crate::win_install::{CURRENT, EXE, LAUNCHER};

const SCRIPT: &str = "release/windows/package.ps1";

#[test]
fn the_script_is_plain_ascii_and_has_nothing_that_windows_powershell_5_1_does_not_read() {
    // 5.1 reads a file with no mark at its start in the code page of the system, so a letter that is not ASCII is read as two or three others.
    for file in [SCRIPT, "release/windows/cursio.cmd", "release/windows/Read me first.txt"] {
        let text = read(file);
        if let Some((at, ch)) = text.char_indices().find(|(_, ch)| !ch.is_ascii()) {
            panic!("{file} has {ch:?} at byte {at}: a file that Windows reads in its own code page is ASCII only");
        }
    }
    // The chain operators, the null operators and the ternary are of PowerShell 7; the script is for the one that every Windows has.
    for (number, line) in read(SCRIPT).lines().enumerate() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        for banned in [" && ", " || ", " ?? ", "?.", "??="] {
            assert!(!line.contains(banned), "{SCRIPT}:{}: `{banned}` is of PowerShell 7: {line}", number + 1);
        }
    }
}

#[test]
fn the_script_builds_as_a_release_is_built_and_stamps_the_build_with_the_commit() {
    let text = read(SCRIPT);
    for needle in [
        "cargo build --locked --release",
        "rev-parse --short=9 HEAD",
        "$env:CURSIO_BUILD = $Build",
        "$env:CURSIO_RELEASE_REPO = $ReleaseRepo",
        "target-feature=+crt-static",
        "--remap-path-prefix=$cargoHome=/cargo",
    ] {
        assert!(text.contains(needle), "{SCRIPT} has no `{needle}`");
    }
    // A release has the Browser's own pages in it (b2916): the build is asked for the feature that shows them, and the one way to leave it out is the word that bundle.sh has too. The build that
    // leaves it out is the plain one and the other is the one with the feature, so the build that a person gets by default is the one that has the page.
    let build = text.split("if ($env:CURSIO_NATIVE_BROWSER -eq '0') {").nth(1).expect("the script does not say how the feature of the Browser's pages is left out");
    let (without, with) = build.split_once("} else {").expect("the script does not build with the feature when nothing is said");
    assert!(without.contains("& cargo build --locked --release }") && !without.contains("--features"), "{SCRIPT}: the build that leaves the feature out has no feature");
    assert!(with.contains("& cargo build --locked --release --features native-browser }"), "{SCRIPT}: a release is built with the feature `native-browser`");
    assert!(text.contains("Say 'cargo build --locked --release --features native-browser'"), "{SCRIPT} does not say how it builds");
    // A build that anyone makes for themselves has no repository to ask, as with bundle.sh: with none given the variable is removed.
    assert!(text.contains("Remove-Item Env:\\CURSIO_RELEASE_REPO"), "{SCRIPT} must not let a variable of the person's give the program a repository");
    // A program that says another build than the commit's was made before it (a build that was not redone) and is refused.
    assert!(text.contains("& $Exe --build") && text.contains("and not '$Build'"), "{SCRIPT} must check the build that the program says");
}

#[test]
fn the_zip_and_its_checksum_have_the_names_that_a_release_page_lists() {
    let text = read(SCRIPT);
    assert!(text.contains("$ZipName = \"cursio-$Version-windows-x64.zip\""), "the zip is cursio-VERSION-windows-x64.zip");
    assert!(text.contains("\"$Zip.sha256\"") && text.contains("\"$zipHash  $ZipName`n\""), "the checksum file is the zip's name and .sha256, with `HEX  NAME` in it");
    // The version of the name is the one of Cargo.toml, and it can be the name of a folder of a build (that is what the zip's folder is).
    let version = read("Cargo.toml")
        .lines()
        .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"').map(str::to_string))
        .expect("Cargo.toml has a version");
    assert!(crate::win_install::is_version(&version), "{version:?} cannot be the folder of a build on Windows");
    assert!(text.contains("^version\\s*=\\s*\"([^\"]+)\""), "the script takes the version from the first `version =` line of Cargo.toml, as bundle.sh does");
}

#[test]
fn the_tree_that_is_zipped_is_the_install_that_win_install_reads() {
    let text = read(SCRIPT);
    // The launcher, the pointer and the program, by the names that the code of the install uses.
    for name in [LAUNCHER, CURRENT, EXE] {
        assert!(text.contains(&format!("'{name}'")), "{SCRIPT} does not write `{name}`, which win_install reads");
    }
    assert!(text.contains("(Join-Path $Stage 'current'), \"$Version`r`n\""), "the pointer is the version and a line end of Windows, as pointer_text writes it");
    assert_eq!(crate::win_install::pointer_text("0.1.0-alpha.2").as_deref(), Some("0.1.0-alpha.2\r\n"));
    // The program is in the folder of the version, beside the licences it goes with.
    assert!(text.contains("$Folder = Join-Path $Stage $Version") && text.contains("(Join-Path $Folder 'cursio.exe')"));
    for name in ["LICENSE-APACHE", "LICENSE-MIT", "NOTICES.md"] {
        assert!(text.contains(&format!("'{name}'")), "{SCRIPT} does not copy {name}");
        assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(name).is_file(), "{name} is not in the repository");
    }
    assert!(text.contains("THIRD-PARTY-LICENSES.txt") && text.contains("release\\gen_notices.py"));
    assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("release/gen_notices.py").is_file());
}

#[test]
fn the_launcher_file_is_the_launcher_that_win_install_writes_and_is_copied_with_the_line_ends_of_windows() {
    assert_eq!(unix(&read("release/windows/cursio.cmd")), unix(&crate::win_install::launcher_text()));
    // A batch file with line feeds only can lose the places that `goto` names, so the script writes it with the line ends of Windows.
    assert!(read(SCRIPT).contains("Write-Crlf (Join-Path $PSScriptRoot 'cursio.cmd') (Join-Path $Stage 'cursio.cmd')"));
}

#[test]
fn the_zip_is_named_as_the_update_check_of_the_program_looks_for_it() {
    // `update_check::download::zip_name(VERSION)` is the name the program picks from a release page (t3); the script writes the file under the same name.
    let named = crate::update_check::download::zip_name("$Version");
    assert!(read(SCRIPT).contains(&format!("$ZipName = \"{named}\"")), "{SCRIPT} does not name the zip {named}");
}