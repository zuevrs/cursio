//! The list of sums is read the way `shasum -a 256` writes it, and a line that is not one of its lines is left out.

use super::*;
use crate::update_check::signed::fixtures::LIST;

const HASH_A: &str = "cdfb06a2e3f8d1c5b1f2a7a6f5ae0c0a8e9f7d6c5b4a39281706f5e4d3c2b1a0";
const HASH_B: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

#[test]
fn the_list_of_a_release_is_read_by_name() {
    let sums = Sums::parse(LIST);
    assert!(!sums.is_empty());
    assert_eq!(sums.of("Cursio-9.9.9-arm64.dmg").collect::<Vec<_>>(), [HASH_A]);
    assert_eq!(sums.of("THIRD-PARTY-LICENSES.txt").collect::<Vec<_>>(), [HASH_B]);
    assert!(sums.names("Cursio.app/Contents/MacOS/cursio"));
    assert!(!sums.names("Cursio-9.9.9-x86_64.dmg"));
    assert!(sums.vouches("Cursio-9.9.9-arm64.dmg", HASH_A));
    assert!(sums.vouches("Cursio-9.9.9-arm64.dmg", &HASH_A.to_ascii_uppercase()), "a checksum is the same in either case");
    assert!(!sums.vouches("Cursio-9.9.9-arm64.dmg", HASH_B), "the checksum of another file");
    assert!(!sums.vouches("THIRD-PARTY-LICENSES.txt", HASH_A));
    assert!(!sums.vouches("Cursio-9.9.9-x86_64.dmg", HASH_A), "a file that is not named has no checksum");
    assert!(!sums.vouches("cursio-9.9.9-arm64.dmg", HASH_A), "a name is as it is written");
    assert!(!sums.vouches("Cursio-9.9.9-arm64.dmg", ""));
}

#[test]
fn the_ways_that_shasum_writes_a_line_are_read() {
    let text = format!("{HASH_A} *Binary.dmg\r\n{HASH_B}  ./Dotted.txt\n{HASH_A} Upper.txt\n");
    // The third line has one space only: it is not a line of `shasum` and is left out.
    let sums = Sums::parse(&text);
    assert_eq!(sums.of("Binary.dmg").collect::<Vec<_>>(), [HASH_A], "a star for a file that was read as binary, and a line end of two bytes");
    assert_eq!(sums.of("Dotted.txt").collect::<Vec<_>>(), [HASH_B], "a name that begins with ./ is the name");
    assert!(!sums.names("Upper.txt"));
    let upper = Sums::parse(&format!("{}  Upper.txt\n", HASH_A.to_ascii_uppercase()));
    assert_eq!(upper.of("Upper.txt").collect::<Vec<_>>(), [HASH_A], "the checksum is kept in lower case");
}

#[test]
fn a_line_that_is_not_a_line_of_the_list_is_left_out_and_the_others_stay() {
    let junk: Vec<String> = vec![
        String::new(),
        "# a comment".to_string(),
        "abc  too-short.txt".to_string(),
        format!("{HASH_A}  "),
        HASH_A.to_string(),
        format!("{HASH_A}\tTabbed.txt"),
        format!("{HASH_A}x  Longer.txt"),
        format!("{}  Not-hex.txt", "g".repeat(64)),
        format!("{}  Not-ascii.txt", "\u{e9}".repeat(32)),
    ];
    let text = format!("{}\n{HASH_B}  Kept.txt\n", junk.join("\n"));
    let sums = Sums::parse(&text);
    assert_eq!(sums.of("Kept.txt").collect::<Vec<_>>(), [HASH_B]);
    for name in ["too-short.txt", "Tabbed.txt", "Longer.txt", "Not-hex.txt", "Not-ascii.txt", ""] {
        assert!(!sums.names(name), "{name:?}");
    }
    assert!(Sums::parse("").is_empty());
    assert!(Sums::parse("nothing that is a line\n").is_empty());
}

#[test]
fn a_name_that_is_listed_twice_has_both_checksums() {
    // The program of a Mac with Apple silicon and of one with an Intel processor are two files of one name in two disk images.
    let text = format!("{HASH_A}  Cursio.app/Contents/MacOS/cursio\n{HASH_B}  Cursio.app/Contents/MacOS/cursio\n");
    let sums = Sums::parse(&text);
    assert_eq!(sums.of("Cursio.app/Contents/MacOS/cursio").count(), 2);
    assert!(sums.vouches("Cursio.app/Contents/MacOS/cursio", HASH_A));
    assert!(sums.vouches("Cursio.app/Contents/MacOS/cursio", HASH_B));
}
