//! The version of a release is written in ONE place, `Cargo.toml`, and every other place that names it either reads it from there or is pinned here
//! (build94_version_alpha2, v3). A bump used to be found one failing test and one wrong picture at a time; now `cargo test release_version` names what a
//! bump left behind, in a line that says what to mend. The list of every place, and how each follows the bump, is the last section of `docs/RELEASE.md`
//! ("Bumping the version"): this file keeps that list true.
//!
//! What is read: `Cargo.toml` and `Cargo.lock` (the entry `cursio` must say what the manifest says, or a `--locked` build is refused), the sentence of
//! `README.md` that says which alpha this is (the one place besides those two files where a person writes the number by hand), `docs/RELEASE.md`, which holds
//! no number of a version (its examples are words, `vVERSION`) and so cannot go old, and the line of `src/main.rs` that tells `--version`, which the scenes and
//! scripts of `.par` read. Those scenes and scripts once held the number written by hand: they are read only where `.par` is, and each says `skipped`
//! when it is not there.

use std::path::{Path, PathBuf};

/// Where the repository is: the folder of `Cargo.toml`.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|why| panic!("cannot read {relative}: {why}"))
}

/// The text between the quotes of a line `KEY = "value"` (a string of TOML on one line); none for any other line.
fn quoted_value(line: &str, key: &str) -> Option<String> {
    let rest = line.trim().strip_prefix(key)?.trim_start().strip_prefix('=')?.trim_start().strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_string())
}

/// The version of the package, as `Cargo.toml` says it: the first `version = "..."` line under `[package]`.
fn package_version(manifest: &str) -> Option<String> {
    let mut in_package = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package && let Some(version) = quoted_value(line, "version") {
            return Some(version);
        }
    }
    None
}

/// What the shell reads: `bundle.sh` and `release/check_tag.sh` take the first line that begins `version = "` (`sed -n 's/^version *= *"\(.*\)"/\1/p' | head -1`).
fn first_version_line(manifest: &str) -> Option<String> {
    manifest.lines().filter(|line| line.starts_with("version")).find_map(|line| quoted_value(line, "version"))
}

/// The version of the entry `cursio` of `Cargo.lock`: the entry whose name is exactly that.
fn lock_version(lock: &str) -> Option<String> {
    lock.split("[[package]]").find_map(|entry| {
        let name = entry.lines().find_map(|line| quoted_value(line, "name"))?;
        if name != "cursio" {
            return None;
        }
        entry.lines().find_map(|line| quoted_value(line, "version"))
    })
}

/// Every version that `text` writes: three numbers with dots between them and, after a hyphen, the words and numbers of a pre-release (`1.2.3`,
/// `0.1.0-alpha.2`). The `v` of a tag is not part of it, a number of four parts (an address) gives its first three, a stop that ends a sentence is not part.
fn versions_in(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() || (i > 0 && (bytes[i - 1].is_ascii_digit() || bytes[i - 1] == b'.')) {
            i += 1;
            continue;
        }
        let mut end = i;
        let mut groups = 0;
        while groups < 3 {
            let start = end;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end == start {
                break;
            }
            groups += 1;
            if groups < 3 && bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_digit) {
                end += 1;
            } else {
                break;
            }
        }
        if groups == 3 {
            if bytes.get(end) == Some(&b'-') {
                let mut tail = end + 1;
                while tail < bytes.len() && (bytes[tail].is_ascii_alphanumeric() || bytes[tail] == b'.') {
                    tail += 1;
                }
                if tail > end + 1 {
                    end = tail;
                }
            }
            found.push(text[i..end].trim_end_matches('.').to_string());
        }
        i = end.max(i + 1);
    }
    found
}

/// Whether a version has a pre-release part (`0.1.0-alpha.2` has, `0.1.0` has not).
fn is_pre_release(version: &str) -> bool {
    version.contains('-')
}

/// The numbers of a version without its pre-release part (`0.1.0` for `0.1.0-alpha.2`).
fn numbers_of(version: &str) -> &str {
    version.split('-').next().unwrap_or(version)
}

/// The lines of a page that a fenced block that says `example` does not hide, each with its number. A block says it in the word after its fence or in its
/// first line; what is in such a block is made up and may hold a version.
fn lines_outside_examples(page: &str) -> Vec<(usize, &str)> {
    let mut kept = Vec::new();
    let mut inside: Option<bool> = None; // in a fenced block: whether it says `example`
    let mut first = false;
    for (index, line) in page.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            if inside.is_some() {
                inside = None;
            } else {
                inside = Some(line.to_ascii_lowercase().contains("example"));
                first = true;
            }
            continue;
        }
        if let Some(says) = inside.as_mut() {
            if first && line.to_ascii_lowercase().contains("example") {
                *says = true;
            }
            first = false;
            if *says {
                continue;
            }
        }
        kept.push((index + 1, line));
    }
    kept
}

/// The versions that a page writes outside its examples, each with its line, as far as they are a number that goes old: one with a pre-release part
/// (`0.1.0-alpha.1`) or with the numbers of the crate's own version (`0.1.0`).
fn numbers_that_go_old(page: &str, crate_version: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (number, line) in lines_outside_examples(page) {
        for version in versions_in(line) {
            if is_pre_release(&version) || numbers_of(&version) == numbers_of(crate_version) {
                found.push((number, version));
            }
        }
    }
    found
}

#[test]
fn the_lock_and_the_shell_scripts_read_the_version_of_the_manifest() {
    let manifest = read("Cargo.toml");
    let version = package_version(&manifest).expect("Cargo.toml has no version under [package]");
    assert_eq!(version, env!("CARGO_PKG_VERSION"), "the version that cargo compiled in is not the one of Cargo.toml");
    assert_eq!(
        first_version_line(&manifest).as_deref(),
        Some(version.as_str()),
        "bundle.sh and release/check_tag.sh read the FIRST line that begins `version = \"` of Cargo.toml: it must be the package's own"
    );
    assert_eq!(
        lock_version(&read("Cargo.lock")).as_deref(),
        Some(version.as_str()),
        "the entry `cursio` of Cargo.lock does not say the version of Cargo.toml: mend them together (`cargo update -p cursio --offline`)"
    );
}

#[test]
fn the_version_line_is_the_one_the_scenes_read() {
    // The scene set-up `version_stand.sh` and four scripts of the suite take `cursio X.Y.Z-alpha.N` out of `--version`: the shape is theirs to rely on.
    // Since build104 t4 the line is made by `version_info::version_line` (the one place that Copy Version Info reads too), and `main.rs` prints it as it
    // is: the pin follows to the new fact, which is that function's bytes and the call that prints them, and it is no looser than it was.
    assert_eq!(crate::version_info::version_line(), format!("cursio {}", env!("CARGO_PKG_VERSION")));
    let main = read("src/main.rs");
    assert!(
        main.contains(r#"println!("{}", version_info::version_line())"#),
        "`cursio --version` no longer prints `version_info::version_line()` in src/main.rs: version_stand.sh (the scenes) and the e2e scripts read that line"
    );
}

#[test]
fn the_readme_says_which_version_this_is() {
    let version = env!("CARGO_PKG_VERSION");
    let readme = read("README.md");
    let mut said = false;
    for named in versions_in(&readme).into_iter().filter(|named| is_pre_release(named)) {
        assert_eq!(named, version, "README.md names the pre-release `{named}` and Cargo.toml says `{version}`: mend the sentence that says which alpha this is");
        said = true;
    }
    if is_pre_release(version) {
        assert!(said && readme.contains(&format!("`{version}`")), "README.md does not say `{version}` in a sentence of its own: say which alpha this is");
    }
}

#[test]
fn the_release_page_names_no_number_that_goes_old() {
    let version = env!("CARGO_PKG_VERSION");
    let page = read("docs/RELEASE.md");
    let found = numbers_that_go_old(&page, version);
    assert!(
        found.is_empty(),
        "docs/RELEASE.md writes a version where it will go old: {found:?}. Write it as a word (`vVERSION`, `X.Y.Z-alpha.N`), or put it in a fenced block whose first line says `example`"
    );
}

#[test]
fn the_release_page_ends_with_the_table_of_every_place() {
    let page = read("docs/RELEASE.md");
    let last = page.lines().rev().find(|line| line.starts_with("## ")).expect("docs/RELEASE.md has no section");
    assert_eq!(last, "## Bumping the version", "the last section of docs/RELEASE.md is the table of every place that names the version");
    let table = &page[page.rfind("## Bumping the version").unwrap_or(0)..];
    for place in ["Cargo.toml", "Cargo.lock", "README.md", "version_stand.sh", "bundle.sh", "release_version_tests"] {
        assert!(table.contains(place), "the table of 'Bumping the version' says nothing of {place}");
    }
}

#[test]
fn the_parsers_of_this_file_read_what_they_should() {
    // `Cargo.toml`: the package's version is the one under [package], not one of a dependency; the shell reads the first line that begins so.
    let manifest = "[package]\nname = \"x\"\nversion = \"0.1.0-alpha.2\"\n\n[dependencies.y]\nversion = \"9\"\n";
    assert_eq!(package_version(manifest).as_deref(), Some("0.1.0-alpha.2"));
    assert_eq!(first_version_line(manifest).as_deref(), Some("0.1.0-alpha.2"));
    assert_eq!(package_version("[dependencies.y]\nversion = \"9\"\n"), None, "a dependency's line is not the package's");
    assert_eq!(first_version_line("[package]\nname = \"x\"\n  version = \"1.0.0\"\n"), None, "the shell wants the line to begin with `version`");
    assert_eq!(quoted_value("versions = \"3\"", "version"), None, "a key that only begins like it is not it");
    // `Cargo.lock`: the entry whose name is exactly `cursio`, whatever stands before and after it.
    let lock = "[[package]]\nname = \"cursio-sdk\"\nversion = \"7.7.7\"\n\n[[package]]\nname = \"cursio\"\nversion = \"0.1.0-alpha.2\"\ndependencies = [\n \"cursio-sdk 7.7.7\",\n]\n\n[[package]]\nname = \"zed\"\nversion = \"1.0.0\"\n";
    assert_eq!(lock_version(lock).as_deref(), Some("0.1.0-alpha.2"));
    assert_eq!(lock_version("[[package]]\nname = \"zed\"\nversion = \"1.0.0\"\n"), None);
    // The versions of a text.
    assert_eq!(versions_in("tag `v0.1.0-alpha.2` and Cursio-0.1.0-arm64.dmg, then 1.2.3."), ["0.1.0-alpha.2", "0.1.0-arm64.dmg", "1.2.3"]);
    assert_eq!(versions_in("macOS 15 and 1.88, not versions"), Vec::<String>::new());
    assert_eq!(versions_in("127.0.0.1 gives its first three"), ["127.0.0"]);
    assert_eq!(versions_in("X.Y.Z-alpha.N and vVERSION are words"), Vec::<String>::new());
    // Examples: a block that says it in its fence or in its first line may hold a version; any other block and the prose may not.
    let page = "Prose says 0.1.0-alpha.1 here.\n\n```sh\n# an example of a tag\ngit tag v0.1.0-alpha.9\n```\n\n```example\n0.1.0-alpha.8\n```\n\n```sh\ngit tag v0.1.0-alpha.7\n```\n\nand 0.1.0 and 0.2.0 and `vX.Y.Z`.\n";
    let found = numbers_that_go_old(page, "0.1.0-alpha.2");
    assert_eq!(found, [(1, "0.1.0-alpha.1".to_string()), (13, "0.1.0-alpha.7".to_string()), (16, "0.1.0".to_string())]);
    assert_eq!(numbers_that_go_old("a plain 5.6.7 stays, it is not the crate's", "0.1.0"), Vec::<(usize, String)>::new());
}

// Scenes and scripts of `.par` that used to hold the number of the build written by hand. They ask the binary now (`--version`, through `version_stand.sh` for the
// scenes); a file that has been mended says `build94_version_alpha2` in a comment, and from then on it may hold no pre-release version in a line of code.
const SCENE_SETUPS: &[&str] = &["update_agents_setup.sh", "update_notice_setup.sh", "whats_new_setup.sh"];
const SUITE_SCRIPTS: &[&str] = &["update_agents_gui.sh", "update_notice_gui.sh", "whats_new_gui.sh", "machines_gui.sh"];
const MENDED: &str = "build94_version_alpha2";

/// The folder `.par` that sits next to this repository or above its worktree, when there is one (a checkout on GitHub has none).
fn find_par() -> Option<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().map(|folder| folder.join(".par")).find(|par| par.join("ui-kit/scenes").is_dir())
}

/// The pre-release versions that a script holds in a line of code (a line that begins with `#` is a comment and may name them).
fn versions_in_code(script: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (index, line) in script.lines().enumerate() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        found.extend(versions_in(line).into_iter().filter(|version| is_pre_release(version)).map(|version| (index + 1, version)));
    }
    found
}

#[test]
fn scenes_and_scripts_that_named_a_version_ask_the_binary() {
    let Some(par) = find_par() else {
        println!("skipped: no .par");
        return;
    };
    let mut checked = 0;
    let mut said = Vec::new();
    for (folder, names) in [("ui-kit/scenes", SCENE_SETUPS), ("e2e", SUITE_SCRIPTS)] {
        for name in names {
            let Ok(script) = std::fs::read_to_string(par.join(folder).join(name)) else {
                said.push(format!("skipped: {folder}/{name} is not there"));
                continue;
            };
            if !script.contains(MENDED) {
                said.push(format!("skipped: {folder}/{name} has not been mended yet (it does not say {MENDED})"));
                continue;
            }
            let held = versions_in_code(&script);
            assert!(
                held.is_empty(),
                "{folder}/{name} asks the binary for its version and still writes {held:?} in a line of code: take it from `$BUILD`, `$NEXT` or `$PREV` (version_stand.sh), not by hand"
            );
            checked += 1;
        }
    }
    println!("{checked} of {} scenes and scripts checked, none holds a version by hand\n{}", SCENE_SETUPS.len() + SUITE_SCRIPTS.len(), said.join("\n"));
    if checked > 0 {
        assert!(par.join("ui-kit/scenes/version_stand.sh").is_file(), "the set-ups of the scenes source version_stand.sh and it is not in the scenes folder of the workshop");
    }
}

#[test]
fn the_code_of_a_script_is_read_without_its_comments() {
    let script = "# said in 0.1.0-alpha.1\nBUILD=$(\"$B\" --version)\n  # and again 0.1.0-alpha.3\nTAG=v0.1.0-alpha.2\ntold down 99.0.0\n";
    assert_eq!(versions_in_code(script), [(4, "0.1.0-alpha.2".to_string())]);
}
