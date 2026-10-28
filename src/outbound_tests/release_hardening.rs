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
