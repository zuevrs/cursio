//! What the release page and the release workflow say about keeping the signing keys and the build honest (fix108, the questions of `fix103`
//! that were left: `L10` and `L11` as words of `docs/RELEASE.md` (`o8`), `L12` as a line of `release.yml` (`o9`)). Nothing here builds or
//! signs: the files are read as text, as the other pins of this audit read them, and a line of them that moves is a new fact for the owner.

use std::path::Path;

fn read(rel: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap_or_else(|why| panic!("{rel} was not read: {why}"))
}

/// The section of a page that begins at the heading `## NAME`, up to the next heading of that level (or the end).
fn section<'a>(page: &'a str, name: &str) -> &'a str {
    let heading = format!("## {name}\n");
    let start = page.find(&heading).unwrap_or_else(|| panic!("no section `## {name}`")) + heading.len();
    page[start..].split("\n## ").next().unwrap()
}

#[test]
fn release_md_has_one_short_section_that_says_what_to_do_when_signing_starts() {
    let page = read("docs/RELEASE.md");
    assert_eq!(page.matches("## When signing starts\n").count(), 1, "ONE section of this name");
    let words = section(&page, "When signing starts");
    for needle in [
        "Environment",
        "`release`",
        "`v*`",
        "`environment: release`",
        "six secrets",
        "`rust-cache`",
        "measure",
    ] {
        assert!(words.contains(needle), "the section does not say {needle}:\n{words}");
    }
    assert!(words.lines().filter(|line| !line.trim().is_empty()).count() <= 14, "a short section: {words}");

    // The section is about what comes with signing, and the workflow does not do it yet (L10, L11 of fix103: `Nothing in release.yml changes
    // for this`). The day `environment: release` is in the file, the section is the record of how it was done and this line is mended with it.
    let workflow = read(".github/workflows/release.yml");
    assert!(!workflow.lines().any(|line| line.trim_start().starts_with("environment:")), "release.yml names an environment now: mend the section and this test together");
}

// ---- o9 (L12): the build account's home folder is not written into the program --------------------------------------------------

/// The one flag that the release build gets: the paths of the libraries (`$HOME/.cargo/registry/src/...`, which a panic prints and which stand
/// in the program once for each file) are written as `/cargo/registry/src/...`. A path of Cursio's own sources is relative already.
const REMAP: &str = "--remap-path-prefix=$HOME/.cargo=/cargo";

const RELEASE: &str = ".github/workflows/release.yml";

/// The lines of a workflow that are not only a comment, each with its trimmed text.
fn code(text: &str) -> Vec<&str> {
    text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect()
}

/// The step `Build` of the release job, from its dash to the line before the next step.
fn build_step(text: &str) -> &str {
    let at = text.find("      - name: Build\n").expect("the step Build");
    let body = &text[at..];
    let end = body[1..].find("\n      - ").map_or(body.len(), |n| n + 1);
    &body[..end]
}

/// The Build step puts one flag in `RUSTFLAGS` and names no other, for the three programs: the step's own `cargo build` sees it by `export`,
/// and the later step `Bundle Cursio.app`, whose `bundle.sh` builds the app again and the two programs for Linux computers (the two musl
/// targets), sees it by `$GITHUB_ENV`; a build that saw another `RUSTFLAGS` would be another build for cargo, and the app that is bundled
/// would be the one made without the flag. Nowhere else in the file, and in no `.cargo/config.toml` of the repository's reading, is a flag set.
#[test]
fn the_build_step_remaps_the_cargo_home_for_all_three_programs_and_names_no_other_flag() {
    let text = read(RELEASE);
    let step = build_step(&text);
    let lines = code(step);
    let set: Vec<&&str> = lines.iter().filter(|line| line.starts_with("flags=")).collect();
    assert_eq!(set.len(), 1, "the Build step sets its one flag once:\n{step}");
    assert_eq!(**set[0], format!("flags=\"{REMAP}\""), "the one value is the remap of the cargo home and nothing else (no second flag after a space)");
    let export = lines.iter().position(|line| *line == "export RUSTFLAGS=\"$flags\"").expect("the step's own cargo gets the flag by `export RUSTFLAGS`");
    let to_next_steps = lines.iter().position(|line| *line == "echo \"RUSTFLAGS=$flags\" >> \"$GITHUB_ENV\"").expect("the later steps (bundle.sh) get it through GITHUB_ENV");
    let cargo = lines.iter().position(|line| line.starts_with("cargo build ")).expect("the step builds");
    assert!(export < cargo && to_next_steps < cargo, "the flag is given before the build, not after it");
    // Every other place that could set a flag: none, in the whole workflow and in the two scripts that it runs.
    for (file, body) in [(RELEASE, text.as_str()), ("bundle.sh", &read("bundle.sh"))] {
        let mentions: Vec<&str> = code(body).into_iter().filter(|line| ["RUSTFLAGS", "rustflags", "RUSTDOCFLAGS", "remap-path-prefix", "trim-paths"].iter().any(|word| line.contains(word))).collect();
        // The three lines of the Build step: the value, the export, the line to GITHUB_ENV. bundle.sh has two since a release built by hand is
        // remapped too (the new fact, said where it is pinned: release_strip.rs): the line that guards the flag (a release, and no flags of the caller's)
        // and the line that exports it.
        let want = if file == RELEASE { 3 } else { 2 };
        assert_eq!(mentions.len(), want, "{file} names a flag of the compiler in {} lines, not {want}: {mentions:?}", mentions.len());
    }
}

/// The page says that the first run after the flag compiles every crate again (what the cache holds was made without it), so that nobody takes
/// that one long run for a fault.
#[test]
fn release_md_says_that_the_first_run_after_the_remap_flag_builds_every_crate_again() {
    let page = read("docs/RELEASE.md");
    let flat = page.replace('\n', " ");
    for needle in ["--remap-path-prefix", "/cargo/registry", "first run", "every crate again", "cache"] {
        assert!(flat.contains(needle), "docs/RELEASE.md does not say `{needle}`");
    }
}
