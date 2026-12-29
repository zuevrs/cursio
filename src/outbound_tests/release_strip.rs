//! What a release takes out of its program, and what stays as it is for everyone else. The default `[profile.release]`, which the gate and every
//! person's own build use, is given no `strip` and no flag; `bundle.sh` always strips releases and optionally strips trials (the script is run
//! with stand-in programs by `release/bundle_arch_test.sh`: the flag, the strip, a `RUSTFLAGS` of the caller's, a bundle that is no release); and the
//! page that says how to look at a built program says it. Nothing here builds or signs: the files are read as text.


fn read(rel: &str) -> String {
    std::fs::read_to_string(crate::testkit::tree::root().join(rel)).unwrap_or_else(|why| panic!("{rel} was not read: {why}"))
}

/// The lines of a script that are not only a comment, trimmed.
fn code(text: &str) -> Vec<&str> {
    text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect()
}

/// The keys that a manifest sets in `[profile.release]`, and the names of its other profiles.
fn profiles(manifest: &str) -> (Vec<String>, Vec<String>) {
    let table: toml::Table = toml::from_str(manifest).expect("a manifest that is TOML");
    let profile = table.get("profile").and_then(toml::Value::as_table).expect("a [profile] table");
    let release = profile.get("release").and_then(toml::Value::as_table).expect("[profile.release]");
    (release.keys().cloned().collect(), profile.keys().filter(|name| *name != "release").cloned().collect())
}

/// The profile that the gate and every person's own build use is the one table of the manifest, and it says one thing: a `strip`, a `trim-paths`, a `debug`
/// or a second profile that a release is built with would change what every `cargo build --release` makes (and what the cache holds).
#[test]
fn the_release_profile_of_the_manifest_is_what_the_gate_and_every_own_build_use() {
    let text = read("Cargo.toml");
    let (keys, others) = profiles(&text);
    assert_eq!(keys, ["incremental"], "[profile.release] of Cargo.toml says more than `incremental` now: a release is made by bundle.sh, not by the profile everyone builds with");
    assert!(others.is_empty(), "Cargo.toml has a profile besides release ({others:?}): a release is not built by `--profile`, the workflow looks at target/release");
    let table: toml::Table = toml::from_str(&text).expect("Cargo.toml");
    assert_eq!(table["profile"]["release"]["incremental"].as_bool(), Some(true), "`incremental = true` is what makes a rebuild fast");
}

/// The reader of the manifest does see what it is here to keep out.
#[test]
fn a_manifest_that_strips_or_adds_a_profile_is_seen() {
    let (keys, others) = profiles("[profile.release]\nincremental = true\nstrip = \"symbols\"\n");
    assert_eq!(keys, ["incremental", "strip"]);
    assert!(others.is_empty());
    let (keys, others) = profiles("[profile.release]\nincremental = true\n\n[profile.dist]\ninherits = \"release\"\nstrip = true\n");
    assert_eq!(keys, ["incremental"]);
    assert_eq!(others, ["dist"]);
}

/// Only releases are remapped. Releases and opted-in trials are stripped, and the program that cargo made is never touched: the flag is written once, behind the
/// word that makes a release and behind the caller's own flags; the strip is of the copy in the app, before signing; and cargo is asked to strip
/// the two programs for Linux by the environment of those two builds only.
#[test]
fn bundle_sh_remaps_releases_and_strips_releases_and_opted_in_trials() {
    let script = read("bundle.sh");
    let lines = code(&script);
    let flag = lines.iter().position(|line| line.contains("--remap-path-prefix")).expect("bundle.sh gives cargo the remap flag");
    assert_eq!(lines.iter().filter(|line| line.contains("--remap-path-prefix")).count(), 1, "the flag is written once");
    assert_eq!(lines[flag], "export RUSTFLAGS=\"--remap-path-prefix=$cargo_home=/cargo\"", "one flag, and nothing after it");
    for word in ["CURSIO_RELEASE_REPO", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"] {
        assert!(lines[flag - 1].contains(word), "the line before the flag does not ask for {word}: {}", lines[flag - 1]);
    }
    let build = lines.iter().position(|line| line.starts_with("cargo build --release")).expect("bundle.sh builds");
    assert!(flag < build, "the flag is given before the build, not after it");

    // Trials can opt in. A release must still strip even when CURSIO_STRIP=0.
    let copy = lines.iter().position(|line| *line == "cp \"$program\" \"$app/Contents/MacOS/cursio\"").expect("the program is copied into the app");
    assert_eq!(lines.iter().filter(|line| line.starts_with("strip ") || line.contains(" strip ")).count(), 1, "one strip, and of nothing but the app's program");
    assert_eq!(lines[copy + 1], r#"if [ -n "${CURSIO_RELEASE_REPO:-}" ] || [ "${CURSIO_STRIP:-0}" = 1 ]; then"#);
    assert_eq!(lines[copy + 2], "strip -S -x \"$app/Contents/MacOS/cursio\"", "`-S` takes the debug entries (they name the builder's folder), `-x` the local symbols");

    // The programs for Linux: cargo strips them, by the environment of their two builds, and a release only.
    let asks: Vec<&&str> = lines.iter().filter(|line| line.contains("CARGO_PROFILE_RELEASE_STRIP")).collect();
    assert_eq!(asks.len(), 1, "cargo is asked to strip in one place: {asks:?}");
    assert!(asks[0].contains("CURSIO_RELEASE_REPO") && asks[0].ends_with("strip_linux=\"CARGO_PROFILE_RELEASE_STRIP=symbols\""), "a release only: {}", asks[0]);
    assert!(lines.iter().any(|line| line.starts_with("if env \"$linker=rust-lld\" $strip_linux cargo build --release --no-default-features")), "the build of each program for Linux gets it");
}

/// The page tells whoever makes a release what is taken out and how to look at a built program.
#[test]
fn release_md_says_what_a_built_program_must_not_carry_and_how_to_look() {
    let page = read("docs/RELEASE.md");
    let heading = "## What a built program must not carry\n";
    assert_eq!(page.matches(heading).count(), 1, "ONE section of this name");
    let words = page[page.find(heading).unwrap() + heading.len()..].split("\n## ").next().unwrap();
    for needle in ["CURSIO_RELEASE_REPO", "--remap-path-prefix=$CARGO_HOME=/cargo", "strip -S -x", "CARGO_PROFILE_RELEASE_STRIP=symbols", "`[profile.release]`", "grep -a -o -F \"$HOME\"", "bundle_arch_test.sh"] {
        assert!(words.contains(needle), "the section does not say {needle}:\n{words}");
    }
}

/// The release workflow looks at the built program for the folder of the account that built it, and ends the run on a mention (b1910). The flag of the
/// Build step and the strip of `bundle.sh` keep the folder out, and no test fails when a later change takes either away; the step reads the program that is
/// signed next, and the programs for Linux inside the app, before any draft is made. `release/check_home_test.sh` runs the script with stand-in programs.
#[test]
fn the_release_workflow_ends_the_run_when_a_built_program_names_the_builders_folder() {
    let workflow = read(".github/workflows/release.yml");
    let lines = code(&workflow);
    let look = lines.iter().position(|line| *line == "bash release/check_home.sh \"$app\"").expect("the release workflow runs release/check_home.sh on the app");
    let head = lines[..look].iter().rposition(|line| line.starts_with("- name:")).expect("a step holds it");
    assert_eq!(lines[head], "- name: Look at what was made", "the look is part of the step that looks at what was made");
    let end = lines[look..].iter().position(|line| line.starts_with("- name:")).map_or(lines.len(), |next| look + next);
    let step = &lines[head..end];
    assert!(step.iter().any(|line| line.starts_with("set -euo pipefail")), "a failed look ends the step: {step:?}");
    assert!(step.iter().position(|line| line.starts_with("codesign --verify")).is_some_and(|signed| signed < look - head), "the signature is verified, then the program is looked at: {step:?}");
    assert!(!step.iter().any(|line| line.contains("continue-on-error") || (line.contains("|| true") && line.contains("check_home"))), "a mention must fail the run: {step:?}");

    // The script counts every mention in the program, in the speech program of an app that a person builds for themselves and in each program for Linux, and its last word is the verdict.
    let script = read("release/check_home.sh");
    let body = code(&script);
    assert!(body.iter().any(|line| line.contains("grep -a -o -F -- \"$home\"")), "the look is a fixed string, in the bytes as they are: {body:?}");
    assert!(body.iter().any(|line| line.contains("Contents/MacOS/cursio")) && body.iter().any(|line| line.contains("Contents/Resources/remote")), "the program and the programs for Linux are both looked at");
    assert!(body.iter().any(|line| line.contains("Contents/MacOS/speech")), "the speech program that CURSIO_SPEECH_PROGRAM puts in an app is looked at too: cargo does not build it, and the one that is approved names its builder's folder");
    assert_eq!(body.last(), Some(&"[ \"$bad\" = 0 ]"), "the script ends with the verdict, so that one mention fails the run");
    assert!(read("docs/RELEASE.md").contains("release/check_home.sh"), "the page that says how to look names the script that does it");
}
