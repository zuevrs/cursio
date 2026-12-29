//! The licences of what Cursio carries: the font in the app holds the glyphs of other people's icon sets, and three of the licences those
//! sets bring (the SIL Open Font License 1.1, the Apache License 2.0 and the Creative Commons Attribution 4.0 licence) ask that their text
//! travels with the font. `NOTICES.md` holds each text whole; here the text is pinned by its length and a checksum, so that a licence that
//! is shortened, reworded or dropped fails, and so does a folder of `assets/` that has a notice and no licence text.

const FONT_NOTICE: &str = include_str!("../../assets/fonts/NOTICE");

/// The licences, as `assets/fonts/NOTICE` says each of them, the heading of its block in `NOTICES.md`, and what the block is: its lines, its
/// bytes (every line with its line end) and the FNV-1a hash of those bytes. A deliberate change of a text is a new row, with its reason.
const TEXTS: &[(&str, &str, usize, usize, u64)] = &[
    ("SIL Open Font License 1.1", "SIL Open Font License, Version 1.1", 86, 4128, 0xd9e2_1b08_4062_d72a),
    ("Apache License 2.0", "Apache License, Version 2.0", 201, 10_847, 0xae7d_8dc8_d635_8463),
    ("Creative Commons Attribution 4.0", "Creative Commons Attribution 4.0 International", 395, 18_646, 0x8f80_50d1_5486_4331),
];

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// The lines of the code block that follows the heading `### NAME` in `NOTICES.md`, each with its line end, or none when the heading or
/// the block is not there.
fn block_after(heading: &str) -> Option<String> {
    let mut lines = crate::testkit::tree::read("NOTICES.md").lines();
    lines.find(|line| *line == format!("### {heading}"))?;
    lines.find(|line| *line == "```text")?;
    let mut block = String::new();
    for line in lines {
        if line == "```" {
            return Some(block);
        }
        block.push_str(line);
        block.push('\n');
    }
    None
}

#[test]
fn notices_holds_whole_each_licence_that_the_font_notice_names_besides_mit() {
    for (said, heading, lines, bytes, hash) in TEXTS {
        assert!(FONT_NOTICE.contains(said), "assets/fonts/NOTICE no longer names {said}: the row of this test goes with it");
        let block = block_after(heading).unwrap_or_else(|| panic!("NOTICES.md has no text of {said} under `### {heading}`"));
        assert_eq!((block.lines().count(), block.len()), (*lines, *bytes), "the text of {said} in NOTICES.md is not the whole text it was put in as");
        assert_eq!(fnv1a(block.as_bytes()), *hash, "the text of {said} in NOTICES.md was changed: a licence is copied, never reworded or shortened");
    }
}

#[test]
fn each_text_begins_and_ends_with_the_words_of_its_licence() {
    let first_and_last = |heading: &str| {
        let block = block_after(heading).expect("the text");
        let lines: Vec<&str> = block.lines().filter(|line| !line.trim().is_empty()).collect();
        (lines.first().map(|line| line.trim().to_string()).unwrap_or_default(), lines.last().map(|line| line.trim().to_string()).unwrap_or_default())
    };
    let (first, last) = first_and_last("SIL Open Font License, Version 1.1");
    assert!(first.starts_with("---"), "{first}");
    assert_eq!(last, "OTHER DEALINGS IN THE FONT SOFTWARE.");
    let (first, last) = first_and_last("Apache License, Version 2.0");
    assert_eq!(first, "Apache License");
    assert!(last.ends_with("limitations under the License."), "{last}");
    let (first, last) = first_and_last("Creative Commons Attribution 4.0 International");
    assert_eq!(first, "Attribution 4.0 International");
    assert_eq!(last, "Creative Commons may be contacted at creativecommons.org.");
}

#[test]
fn a_folder_of_assets_that_has_a_notice_has_the_text_of_its_licence_and_is_named_in_notices() {
    let assets = crate::testkit::tree::root().join("assets");
    let mut checked = 0;
    for entry in std::fs::read_dir(&assets).expect("assets/").flatten() {
        let folder = entry.path();
        if !folder.is_dir() || !folder.join("NOTICE").is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let licence = std::fs::read_to_string(folder.join("LICENSE")).unwrap_or_default();
        assert!(licence.trim().len() > 200, "assets/{name} has a NOTICE and no licence text: its LICENSE is missing or empty");
        assert!(crate::testkit::tree::read("NOTICES.md").contains(&format!("assets/{name}/")) || crate::testkit::tree::read("NOTICES.md").contains(&format!("`assets/{name}`")), "NOTICES.md does not name assets/{name}");
        checked += 1;
    }
    assert!(checked >= 2, "the folders of the logos and of the font are both looked at, not {checked}");
}

#[test]
fn the_pinned_checksum_is_the_one_of_a_text_that_is_not_the_empty_one() {
    // The fold starts from the offset basis and the empty text is that number: a block that was lost would not pass for the pin of a text.
    assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
    assert_ne!(fnv1a(b"a"), fnv1a(b"b"));
    assert!(TEXTS.iter().all(|row| row.4 != fnv1a(b"")));
}
