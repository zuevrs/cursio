//! A release that carries a file for each system (build183, t3, and build270 for the Intel Mac): what GitHub says of the latest one, and which of its files is this
//! system's. The release has the dmg that `release.yml` makes (`arm64`, and `x86_64` when someone asked for it and put it there by hand) and the zip that
//! `release/windows/package.ps1` makes, each with its `.sha256`; the program takes the file whose NAME is its system's, and a PC only tells (its notice opens the page
//! of the release). No program is started and no network is reached: the head is the text that GitHub sends.

use super::download::{Failure, System, asset_name, dmg_name, file_url, intel_dmg_name, read_sum, tag_for, zip_name};
use super::{Answer, latest_url, read_head, release_url};

const REPO: &str = "cursio-dev/cursio";

/// What `https://github.com/cursio-dev/cursio/releases/latest` answers: a redirect to the page of the newest full release, and no body.
const LATEST: &str = "HTTP/2 302 \r\nserver: GitHub.com\r\nlocation: https://github.com/cursio-dev/cursio/releases/tag/v0.1.0-alpha.3\r\ncontent-length: 0\r\n\r\n";

/// The files of that release as its page lists them: the Mac's (Apple silicon, and Intel when one was put there), the Windows ones, and those that are for every system.
const ASSETS: &[&str] = &[
    "Cursio-0.1.0-alpha.3-arm64.dmg",
    "Cursio-0.1.0-alpha.3-arm64.dmg.sha256",
    "Cursio-0.1.0-alpha.3-x86_64.dmg",
    "Cursio-0.1.0-alpha.3-x86_64.dmg.sha256",
    "SHA256SUMS",
    "THIRD-PARTY-LICENSES.txt",
    "cursio-0.1.0-alpha.3-windows-x64.zip",
    "cursio-0.1.0-alpha.3-windows-x64.zip.sha256",
];

/// The SHA-256 of `abc`, a number that everybody knows, so that no sum in here is made by the code under test.
const SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn a_release_that_has_every_file_gives_each_system_the_one_that_is_named_for_it() {
    let Answer::Newest(version) = read_head(LATEST, REPO) else { panic!("{LATEST:?} names no version") };
    assert_eq!(version, "0.1.0-alpha.3");
    let tag = tag_for(&version).expect("the version of a release has a tag");
    let systems = [
        (System::Mac, "Cursio-0.1.0-alpha.3-arm64.dmg"),
        (System::MacIntel, "Cursio-0.1.0-alpha.3-x86_64.dmg"),
        (System::Windows, "cursio-0.1.0-alpha.3-windows-x64.zip"),
    ];
    for (system, name) in systems {
        assert_eq!(system.file_name(&version), name);
        assert!(ASSETS.contains(&name), "the release does not list {name}");
        let sum = format!("{name}.sha256");
        assert!(ASSETS.contains(&sum.as_str()), "the release does not list {sum}");
        // The file of one system is never taken for another's.
        for (other, other_name) in systems.into_iter().filter(|(other, _)| *other != system) {
            assert_ne!(other.file_name(&version), name, "{other:?} would take the file of {system:?}");
            assert_ne!(other_name, name);
        }
    }
    assert_eq!(
        file_url("https://github.com", REPO, &tag, &System::Windows.file_name(&version)),
        "https://github.com/cursio-dev/cursio/releases/download/v0.1.0-alpha.3/cursio-0.1.0-alpha.3-windows-x64.zip"
    );
    // The page that a notice opens is the page of the latest release, which lists every file: a PC does not need to know which of them is its own to open it.
    assert_eq!(latest_url(REPO), "https://github.com/cursio-dev/cursio/releases/latest");
    assert_eq!(release_url(REPO, &version), "https://github.com/cursio-dev/cursio/releases/tag/v0.1.0-alpha.3");
}

#[test]
fn a_release_with_the_files_of_one_system_alone_has_none_for_another() {
    let version = "0.1.0-alpha.3";
    let systems = [System::Mac, System::MacIntel, System::Windows];
    // What every release has, and then the file of one system and its checksum.
    for held in systems {
        let name = held.file_name(version);
        let list: Vec<String> = ["SHA256SUMS", "THIRD-PARTY-LICENSES.txt"].iter().map(|file| file.to_string()).chain([name.clone(), format!("{name}.sha256")]).collect();
        for asked in systems {
            assert_eq!(list.contains(&asked.file_name(version)), asked == held, "{asked:?} asks a release that has the files of {held:?} alone");
        }
    }
}

#[test]
fn a_mac_with_apple_silicon_never_takes_the_intel_file_and_an_intel_mac_never_the_arm64_one() {
    let version = "0.1.0-alpha.3";
    let (arm, intel) = (System::Mac.file_name(version), System::MacIntel.file_name(version));
    assert_eq!((arm.as_str(), intel.as_str()), (dmg_name(version).as_str(), intel_dmg_name(version).as_str()));
    assert!(arm.ends_with("-arm64.dmg") && intel.ends_with("-x86_64.dmg"), "{arm} {intel}");
    // A release that carries both: each takes the one file that is its own, which is in the list once, and not the other's.
    for (system, own, other) in [(System::Mac, &arm, &intel), (System::MacIntel, &intel, &arm)] {
        let wanted = system.file_name(version);
        assert_eq!(ASSETS.iter().filter(|name| **name == wanted).count(), 1, "{wanted} is in the list of the release once");
        assert_eq!((&wanted, wanted == *other), (own, false), "{system:?}");
        // The checksum line of the other file is not the sum of this one.
        assert_eq!(read_sum(&format!("{SUM}  {other}\n"), own), None, "{system:?} would take the sum of the other CPU's file");
        assert_eq!(read_sum(&format!("{SUM}  {own}\n"), own).as_deref(), Some(SUM));
    }
    let (arm_url, intel_url) = (file_url("https://github.com", REPO, "v0.1.0-alpha.3", &arm), file_url("https://github.com", REPO, "v0.1.0-alpha.3", &intel));
    assert_eq!(intel_url, "https://github.com/cursio-dev/cursio/releases/download/v0.1.0-alpha.3/Cursio-0.1.0-alpha.3-x86_64.dmg");
    assert_ne!(arm_url, intel_url);
}

#[test]
fn the_system_that_runs_the_program_is_the_one_it_was_built_for_and_the_name_follows_it() {
    let here = if cfg!(all(windows, target_arch = "x86_64")) {
        Some(System::Windows)
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some(System::Mac)
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some(System::MacIntel)
    } else {
        None
    };
    assert_eq!(System::this(), here);
    // Where none is known (a Linux build is never asked) the name is the one it always was.
    let name = if cfg!(windows) {
        zip_name("1.2.3")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        intel_dmg_name("1.2.3")
    } else {
        dmg_name("1.2.3")
    };
    assert_eq!(asset_name("1.2.3"), name);
    assert_eq!(zip_name("1.2.3"), "cursio-1.2.3-windows-x64.zip");
    assert_eq!(dmg_name("1.2.3"), "Cursio-1.2.3-arm64.dmg");
    assert_eq!(intel_dmg_name("1.2.3"), "Cursio-1.2.3-x86_64.dmg");
}

/// A release carries its dmg and its zip once more under a name with no version in it (`release/stable_names.sh` makes the copies), because GitHub sends
/// `releases/latest/download/NAME` to the file called NAME in the newest release, and so a Download button of the site can start the download by itself. A person's browser asks
/// for those names and no program does: the update check asks a release for the file of its own version, by that name, and takes the sum from the `.sha256` beside it. A name
/// function that gave a stable name would fetch whatever the newest release holds and not the version that the notice named, and check it against a sum written for another file.
/// The script, the draft job of `release.yml` and the page for whoever makes a release name the same two files, so that none of the three is renamed alone.
#[test]
fn no_name_function_of_the_update_check_gives_a_name_that_never_changes_and_what_makes_the_copies_names_the_same_files() {
    type NameOf = fn(&str) -> String;
    const STABLE: [(&str, NameOf); 2] = [("Cursio-arm64.dmg", dmg_name), ("cursio-windows-x64.zip", zip_name)];
    // A version that is a part of a stable name, an empty one and one that is only a hyphen are in the list too: no way of putting a version into a name makes a stable one.
    let versions = ["0.1.0-alpha.8", "1.2.3", "0.0.0", "10.20.30-rc.1+build.5", "", "-", "arm64", "windows-x64", "latest", "x86_64", "Cursio", "dmg"];
    for version in versions {
        let given = [
            ("dmg_name", dmg_name(version)),
            ("intel_dmg_name", intel_dmg_name(version)),
            ("zip_name", zip_name(version)),
            ("System::Mac", System::Mac.file_name(version)),
            ("System::MacIntel", System::MacIntel.file_name(version)),
            ("System::Windows", System::Windows.file_name(version)),
            ("asset_name", asset_name(version)),
        ];
        for (which, name) in &given {
            // The sum is asked for as `NAME.sha256` (`download.rs` makes that name where it fetches), so the name of a sum counts as well.
            for asked in [name.clone(), format!("{name}.sha256")] {
                for (stable, _) in STABLE {
                    assert_ne!(asked, stable, "{which}({version:?}) gives {asked}, a name that never changes");
                    assert_ne!(asked, format!("{stable}.sha256"), "{which}({version:?}) gives {asked}, the sum of a name that never changes");
                }
            }
            assert!(name.contains(&format!("-{version}-")), "{which}({version:?}) = {name}: a name that the program asks for has its version in it");
        }
    }
    // A stable name is the versioned one with its version taken out, so a change of the pattern of the one is a change of the other.
    for (stable, versioned) in STABLE {
        for version in versions {
            assert_eq!(versioned(version).replacen(&format!("-{version}"), "", 1), stable, "{} with the version taken out is not {stable}", versioned(version));
        }
    }
    // What makes the copies, what uploads them and what says so name the same two files, and the script's versioned names are the program's own: a rename on one side only would
    // make a button of the site answer 404 or copy a file that the program does not ask for.
    let (script, page) = (read("release/stable_names.sh"), read("docs/RELEASE.md"));
    for (stable, versioned) in STABLE {
        let make = format!("make_copy \"{}\" \"{stable}\"", versioned("$version"));
        assert!(script.contains(&make), "release/stable_names.sh has no line `{make}`");
        assert!(page.contains(&format!("`{stable}`")), "docs/RELEASE.md does not name `{stable}`");
    }
    assert!(page.contains("never renamed") && page.contains("release/stable_names.sh"), "docs/RELEASE.md does not say that the names are never renamed and who makes them");
    let workflow = read(RELEASE_YML).replace("\r\n", "\n");
    let (dmg_job, draft_job) = workflow.split_once("\n  draft:\n").expect("the draft job follows the dmg job");
    let (dmg_code, draft_code) = (code_of(dmg_job), code_of(draft_job));
    assert_eq!(dmg_code.matches(r#"sh release/stable_names.sh dist "$VERSION""#).count(), 1, "the dmg job calls release/stable_names.sh once");
    let (sums, call) = (dmg_code.find("> SHA256SUMS").expect("the dmg job makes SHA256SUMS"), dmg_code.find("release/stable_names.sh").expect("the dmg job calls the script"));
    assert!(sums < call, "the copies are made after SHA256SUMS, which the script adds to");
    assert!(dmg_code.contains("shasum -a 256 --ignore-missing -c SHA256SUMS"), "the notes no longer say the check line that passes for a person who has only one of the two names");
    let needed = draft_code.lines().find(|line| line.contains("for f in ")).expect("the draft job lists the files it needs");
    let upload = draft_code.lines().find(|line| line.contains("gh release create")).expect("the draft job makes the release");
    for (what, line) in [("needs", needed), ("uploads", upload)] {
        assert!(line.contains(&format!(" {}", STABLE[0].0)), "the draft job does not {what} `{}`: {line}", STABLE[0].0);
    }
    // Nothing of the program asks for them: no line of code of the update check writes a stable name or the address of "the latest download".
    for file in ["core/src/update_check.rs", "core/src/update_check/download.rs"] {
        let code = read(file).lines().filter(|line| !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        for needle in ["latest/download", STABLE[0].0, STABLE[1].0] {
            assert!(!code.contains(needle), "{file} has `{needle}` in its code: the program reads no name that never changes");
        }
    }
}

#[test]
fn a_pc_is_told_there_is_no_file_for_it_in_the_words_of_a_pc() {
    assert_eq!(System::Mac.computer(), "Mac");
    assert_eq!(System::MacIntel.computer(), "Mac", "a Mac with an Intel processor is a Mac to the person who reads the sentence");
    assert_eq!(System::Windows.computer(), "PC");
    let words = Failure::Gone.words();
    // MENDED to the new fact (b904): the sentence of a missing file is the short one, `No download for this Mac`, so that it takes one line of the About page;
    // the name of the computer still ends it, which is what this test is for.
    assert!(words.starts_with("No download for this "), "{words}");
    assert!(words.ends_with(if cfg!(windows) { "this PC" } else { "this Mac" }), "{words}");
}

#[test]
fn the_checksum_line_of_the_zip_is_read_as_the_checksum_line_of_the_dmg_is() {
    // `package.ps1` writes `HEX`, two spaces, the name of the zip and a line feed: the line that `shasum -a 256` writes, which `read_sum` takes.
    let name = zip_name("0.1.0-alpha.3");
    assert_eq!(read_sum(&format!("{SUM}  {name}\n"), &name).as_deref(), Some(SUM));
    assert_eq!(read_sum(&format!("{SUM}  {}\n", dmg_name("0.1.0-alpha.3")), &name), None, "the sum of the dmg is not the sum of the zip");
}

// ---- The dmg of each CPU (build270): how `release.yml` asks for it, makes it, names it and looks at the program inside ----
//
// The workflow is read as text (no YAML crate is a dependency), and the few lines of it that decide something are cut out and RUN with `bash`, with a
// stand-in `lipo` that says what the test says it says, so that the rule is tried and not only read. The program that `bundle.sh` bundles for each CPU is
// tried in `release/bundle_arch_test.sh`, which needs `clang` and `lipo` and is run by hand like the other `release/*_test.sh`.

const RELEASE_YML: &str = ".github/workflows/release.yml";

fn read(relative: &str) -> String {
    std::fs::read_to_string(crate::testkit::tree::root().join(relative)).unwrap_or_else(|why| panic!("{relative} was not read: {why}"))
}

/// The lines of a file that are not only a comment.
fn code_of(text: &str) -> String {
    text.lines().filter(|line| !line.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n")
}

/// The lines of `release.yml` from the first that has `from` in it to the first line from there on that ends with `last`, each trimmed.
/// Only the tests that run a step with `bash` take its lines (`run_step_lines`), and those are for a Unix.
#[cfg(unix)]
fn lines_between(text: &str, from: &str, last: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|line| line.contains(from)).unwrap_or_else(|| panic!("release.yml has no line with {from:?}"));
    let end = lines[start..].iter().position(|line| line.trim().ends_with(last)).map(|at| start + at).unwrap_or_else(|| panic!("no line ends with {last:?} after {from:?}"));
    lines[start..=end].iter().map(|line| line.trim().to_string()).collect()
}

/// Runs lines of a step of `release.yml` with `bash -c` as the step does (`set -euo pipefail`), with the variables `env` and a `lipo` that prints `lipo_says`;
/// whether they ended well.
#[cfg(unix)]
fn run_step_lines(lines: &[String], env: &[(&str, &str)], lipo_says: &str) -> bool {
    use crate::testkit::{scratch, stage};
    let dir = scratch::fresh("release-cpu");
    stage::executable(&dir.join("lipo"), format!("#!/bin/sh\necho '{lipo_says}'\n"));
    let script = format!("set -euo pipefail\nexe=target/Cursio.app/Contents/MacOS/cursio\n{}\n", lines.join("\n"));
    let mut command = std::process::Command::new("bash");
    command.arg("-c").arg(script).env_clear().env("PATH", format!("{}:/usr/bin:/bin", dir.display()));
    for (name, value) in env {
        command.env(name, value);
    }
    command.output().expect("bash starts").status.success()
}

#[cfg(unix)]
#[test]
fn the_program_in_the_app_must_be_for_the_cpu_that_the_run_is_for_and_an_arm64_run_still_takes_nothing_else() {
    let text = read(RELEASE_YML);
    let check = lines_between(&text, r#"arch="${CURSIO_MAC_ARCH:-arm64}""#, r#"exit 1; }"#);
    assert_eq!(check.len(), 2, "the check is the line that says the CPU and the line that compares: {check:?}");
    // (the CPU the run is for, what lipo says of the program, whether the step goes on)
    let table: &[(Option<&str>, &str, bool)] = &[
        (None, "arm64", true),
        (None, "x86_64", false),
        (None, "x86_64 arm64", false),
        (Some("arm64"), "arm64", true),
        (Some("arm64"), "x86_64", false),
        (Some("arm64"), "x86_64 arm64", false),
        (Some("x86_64"), "x86_64", true),
        (Some("x86_64"), "arm64", false),
        (Some("x86_64"), "x86_64 arm64", false),
        (Some("x86_64"), "", false),
    ];
    for &(arch, says, goes_on) in table {
        let env: Vec<(&str, &str)> = arch.map(|arch| ("CURSIO_MAC_ARCH", arch)).into_iter().collect();
        assert_eq!(run_step_lines(&check, &env, says), goes_on, "the run is for {arch:?} and lipo says {says:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_run_is_for_arm64_or_x86_64_and_an_intel_build_is_never_a_draft() {
    let text = read(RELEASE_YML);
    let rule = lines_between(&text, r#"case "$CURSIO_MAC_ARCH" in"#, "fi");
    assert!(rule.len() >= 6, "the rule is a `case` and an `if`: {rule:?}");
    // (the CPU, the mode, whether the run goes on)
    for (arch, mode, goes_on) in [
        ("arm64", "draft", true),
        ("arm64", "trial", true),
        ("x86_64", "trial", true),
        ("x86_64", "draft", false),
        ("riscv64", "trial", false),
        ("arm", "trial", false),
        ("", "trial", false),
        ("ARM64", "trial", false),
    ] {
        assert_eq!(run_step_lines(&rule, &[("CURSIO_MAC_ARCH", arch), ("MODE", mode)], "arm64"), goes_on, "CPU {arch:?}, mode {mode:?}");
    }
}

#[test]
fn the_form_of_run_workflow_asks_for_the_cpu_and_a_tag_a_pull_request_and_a_run_that_says_nothing_are_arm64() {
    let text = read(RELEASE_YML);
    let form = text.split("  workflow_dispatch:\n").nth(1).and_then(|rest| rest.split("  pull_request:\n").next()).expect("the form of Run workflow");
    assert!(form.contains("      arch:\n"), "the form has no `arch`: {form}");
    assert!(form.contains("        options: [arm64, x86_64]\n"), "the choices of `arch` are arm64 and x86_64: {form}");
    assert!(form.contains("        default: arm64\n"), "what the form says when nobody chooses is arm64 (`mode` says trial the same way): {form}");
    // The one place that turns the form into the CPU: any other event, and an older form that has no `arch`, are arm64.
    let env = "      CURSIO_MAC_ARCH: ${{ (github.event_name == 'workflow_dispatch' && inputs.arch) || 'arm64' }}";
    assert!(text.lines().any(|line| line == env), "the job has no line `{env}`");
}

#[test]
fn the_dmg_job_names_its_files_for_the_cpu_and_the_draft_takes_the_arm64_ones_alone() {
    let text = read(RELEASE_YML);
    let (dmg_job, draft_job) = text.split_once("\n  draft:\n").expect("the draft job follows the dmg job");
    let dmg = code_of(dmg_job);
    assert!(!dmg.contains("-arm64.dmg") && !dmg.contains("version }}-arm64"), "the job that builds names the CPU in a file, and the Intel build would have the arm64 name:\n{dmg}");
    assert_eq!(dmg.matches("Cursio-$VERSION-$CURSIO_MAC_ARCH.dmg").count(), 4, "the dmg is made, checked, notarized and listed under the one name that the CPU gives it");
    assert!(dmg.contains("name: cursio-${{ steps.ver.outputs.version }}-${{ env.CURSIO_MAC_ARCH }}"), "the files of a run are kept under a name that has the CPU in it");
    let draft = code_of(draft_job);
    assert!(draft.contains("name: cursio-${{ needs.dmg.outputs.version }}-arm64") && draft.contains(r#"dmg="Cursio-$VERSION-arm64.dmg""#), "the draft is made from the arm64 files, and says so in their names");
}

#[test]
fn the_build_the_bundle_and_the_notices_follow_the_cpu_and_the_arm64_ones_are_as_they_were() {
    let text = read(RELEASE_YML);
    let code = code_of(&text);
    // One `cargo build` line with the lock, as the supply chain test wants it, and it takes the target only for Intel.
    assert_eq!(code.matches("cargo build").count(), 1, "release.yml builds with cargo once");
    // The build is the one that ships, the browser included (as `bundle.sh` builds it): a build without it is made again whole when the bundle asks for the other.
    assert!(code.contains("cargo build --locked --release --features native-browser $target_flag"), "the build takes the flag that the CPU gives it");
    assert!(code.contains(r#"target_flag="--target x86_64-apple-darwin""#), "the Intel build is cargo's cross build");
    assert!(code.contains("target/x86_64-apple-darwin/release/cursio"), "the bundle step looks at the program where a build with --target puts it");
    assert!(code.contains(r#"python3 release/gen_notices.py --target "$triple" --out dist/THIRD-PARTY-LICENSES.txt"#), "the notices are made for the CPU: the two lists differ");
    assert!(code.contains("targets: ${{ env.CURSIO_MAC_ARCH == 'x86_64' && 'x86_64-apple-darwin,x86_64-unknown-linux-musl,aarch64-unknown-linux-musl' || 'x86_64-unknown-linux-musl,aarch64-unknown-linux-musl' }}"), "the Intel target is fetched for the Intel build only");
    // The cache of the arm64 builds keeps its key (a new one would make the next release build from nothing); Intel has its own.
    assert!(code.contains("shared-key: ${{ env.CURSIO_MAC_ARCH == 'x86_64' && 'release-x86_64' || 'release' }}"), "the Intel build has a cache of its own and the arm64 one keeps `release`");
}

// ---- The pages that name the dmg of each CPU ----

#[test]
fn the_pages_name_the_dmg_of_each_cpu_as_the_program_asks_for_it_and_say_which_release_has_which() {
    let (arm, intel) = (dmg_name("<version>"), intel_dmg_name("<version>"));
    let readme = read("README.md");
    // The Download paragraph is the Apple silicon one still: every release is arm64, and the line that says so keeps its words.
    assert!(readme.contains(&format!("Take `{arm}` from the")), "the README no longer sends a Mac with Apple silicon to `{arm}`");
    assert!(readme.contains("You need a Mac with Apple silicon (M1 or newer)"), "the README no longer says who the release is for");
    // The sentence for a Mac with an Intel processor stands under its marker once, names the file that the program asks a release for, and says that a release has it
    // only when it is on the page: the alphas that are made have none, and a page that said every release does would be wrong the day it was read.
    assert_eq!(readme.matches("<!-- intel-dmg -->").count(), 1, "the README has the marker of the Intel sentence once");
    let after = &readme[readme.find("<!-- intel-dmg -->").unwrap()..];
    let sentence = after.split("\n\n").next().unwrap();
    assert!(sentence.contains(&format!("`{intel}`")), "the sentence under the marker does not name `{intel}`: {sentence}");
    assert!(sentence.contains("only when") && sentence.contains("on its page"), "the sentence under the marker does not say that a release has the Intel dmg only when it is on its page: {sentence}");
    // Mended to the new fact (A881): the calm README keeps the sentence above and no build line; how a person builds the Intel app is in `CONTRIBUTING.md`, in
    // its part `Build it` (the README's old line was the same words).
    assert!(read("CONTRIBUTING.md").contains("CURSIO_MAC_ARCH=x86_64 ./bundle.sh"), "CONTRIBUTING.md does not say how a person builds the Intel app");
    let release = read("docs/RELEASE.md");
    let (arm_page, intel_page) = (dmg_name("X.Y.Z"), intel_dmg_name("X.Y.Z"));
    assert!(release.contains(&format!("`{arm_page}`")) && release.contains(&format!("`{intel_page}`")), "RELEASE.md names the dmg of each CPU as `{arm_page}` and `{intel_page}`");
    for word in ["`arch`", "`x86_64`", "Run workflow", "by hand", "`lipo -archs`"] {
        assert!(release.contains(word), "RELEASE.md does not say {word} in its section about the Intel dmg");
    }
    // The four files of every release are the arm64 ones: the page says the Intel dmg is no part of them. Mended to the new fact: no page of instructions goes with a
    // release, so the five files became four.
    assert!(release.contains("always these four files: the dmg, its `.sha256`, `SHA256SUMS` and `THIRD-PARTY-LICENSES.txt`"), "RELEASE.md changed the four files of a release");
}
