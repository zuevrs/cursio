//! Whether a TIFF holds more than one picture. What makes a PNG of a TIFF (`picture_png`) reads the first picture of it, so a file that has more than that one is not made a PNG: what is left out would be left
//! out without a word.
//!
//! A TIFF is a line of directories, each of which describes a picture. A scanner and a fax write one for each sheet, and a camera's file of raw pictures keeps a small copy of its picture in the first directory and
//! names the picture itself as one that the first holds (`SubIFDs`). A directory that says it is a smaller copy of another picture or a mask of one (`NewSubfileType`) is no other picture, so a TIFF that carries
//! copies of its picture or a mask is one picture, and a directory with no strips and no tiles has no picture in it to leave out (the small JPEG that an Exif block keeps). The first directory is the picture of the
//! file, unless it is a small copy that holds the picture itself. The walk goes no further than `MOST_DIRECTORIES`, goes round no line, and reads nothing but the bytes that it is given; a file that cannot be walked
//! is told to hold one picture, and what the decoder makes of it is what it was.

/// The most directories that are looked at: a line of copies of a picture that is longer than this is one that nobody wrote.
const MOST_DIRECTORIES: usize = 64;

/// What the walk needs to know of a directory.
#[derive(Default)]
struct Found {
    /// `NewSubfileType` (tag 254): bit 0 says a smaller copy of another picture, bit 1 one sheet of several, bit 2 a mask.
    kind: u32,
    /// It has `SubIFDs` (tag 330): directories that it holds, apart from the line.
    holds_others: bool,
    /// It has strips or tiles (tags 273 and 324), which is where the points of a picture are.
    has_points: bool,
}

/// Whether the TIFF in `bytes` holds more than one picture. None of what cannot be told (not a TIFF, cut short, a line that goes round or points past the end) is said to: that is one.
pub(super) fn holds_several(bytes: &[u8]) -> bool {
    walk(bytes).unwrap_or(false)
}

/// The walk of the directories of `bytes`: whether one of them is a picture of its own, or none where the bytes do not let the walk be done.
fn walk(bytes: &[u8]) -> Option<bool> {
    let little = match bytes.get(..2)? {
        [b'I', b'I'] => true,
        [b'M', b'M'] => false,
        _ => return None,
    };
    let short = |at: usize| -> Option<u16> {
        let two: [u8; 2] = bytes.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if little { u16::from_le_bytes(two) } else { u16::from_be_bytes(two) })
    };
    let long = |at: usize| -> Option<u32> {
        let four: [u8; 4] = bytes.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if little { u32::from_le_bytes(four) } else { u32::from_be_bytes(four) })
    };
    // The directory at `at`: what it is, and the place where its entries end, which is where the place of the next one stands.
    let directory_at = |at: usize| -> Option<(Found, usize)> {
        let count = usize::from(short(at)?);
        let mut found = Found::default();
        for entry in 0..count {
            let place = at.checked_add(2 + 12 * entry)?;
            match short(place)? {
                // A SHORT or a LONG, whose value stands in the entry itself.
                254 => found.kind = if short(place.checked_add(2)?)? == 3 { u32::from(short(place.checked_add(8)?)?) } else { long(place.checked_add(8)?)? },
                273 | 324 => found.has_points = true,
                330 => found.holds_others = true,
                _ => {}
            }
        }
        Some((found, at.checked_add(2 + 12 * count)?))
    };
    let mut at = usize::try_from(long(4)?).ok()?;
    let mut seen: Vec<usize> = Vec::new();
    for index in 0..MOST_DIRECTORIES {
        if at == 0 || seen.contains(&at) {
            return Some(false);
        }
        seen.push(at);
        let (found, after) = directory_at(at)?;
        let (copy, mask) = (found.kind & 1 != 0, found.kind & 4 != 0);
        if index == 0 {
            // The first is the picture of the file, unless it is a smaller copy of the picture that it holds: what the decoder reads is then the small copy, and the picture itself is lost.
            if copy && found.holds_others {
                return Some(true);
            }
        } else if found.has_points && !copy && !mask {
            // A picture that is no copy and no mask of the first: another one.
            return Some(true);
        }
        at = usize::try_from(long(after)?).ok()?;
    }
    Some(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::tiff_pages::{Directory, next_pointer_at, sheets, tiff};

    /// A picture of one point, which says nothing of itself.
    const PLAIN: Directory = Directory { kind: None, holds_next: false, grey: 77, without_points: false };

    #[test]
    fn a_tiff_holds_several_pictures_where_a_later_directory_is_a_picture_of_its_own_or_the_first_is_a_small_copy_that_holds_the_picture() {
        let (copy, mask, sheet) = (Directory { kind: Some(1), ..PLAIN }, Directory { kind: Some(4), ..PLAIN }, Directory { kind: Some(2), ..PLAIN });
        let small_jpeg = Directory { without_points: true, ..PLAIN };
        let raw = vec![Directory { kind: Some(1), holds_next: true, ..PLAIN }, PLAIN];
        let table: Vec<(&str, Vec<Directory>, bool)> = vec![
            ("one picture", vec![PLAIN], false),
            ("one sheet of a scan", vec![sheet], false),
            ("a smaller copy of a picture that is not in the file", vec![copy], false),
            ("a picture that holds smaller copies of itself", vec![Directory { holds_next: true, ..PLAIN }, copy], false),
            ("a picture and a smaller copy of it", vec![PLAIN, copy], false),
            ("a picture and two smaller copies of it", vec![PLAIN, copy, copy], false),
            ("a picture and its mask", vec![PLAIN, mask], false),
            ("a picture, a copy and a mask", vec![PLAIN, copy, mask], false),
            ("a picture and the small JPEG of an Exif block", vec![PLAIN, small_jpeg], false),
            ("a picture, a copy and the small JPEG of an Exif block", vec![PLAIN, copy, small_jpeg], false),
            ("two pictures", vec![PLAIN, PLAIN], true),
            ("two sheets", vec![sheet, sheet], true),
            ("three sheets", sheets(3), true),
            ("a sheet and a picture", vec![sheet, PLAIN], true),
            ("a picture, a copy and then another picture", vec![PLAIN, copy, PLAIN], true),
            ("a picture, a mask and then another picture", vec![PLAIN, mask, PLAIN], true),
            ("a small JPEG and then a picture", vec![PLAIN, small_jpeg, PLAIN], true),
            ("a small copy and then the picture", vec![copy, PLAIN], true),
            ("a raw file: a small copy that holds the picture", raw, true),
        ];
        for little in [true, false] {
            for (what, directories, several) in &table {
                assert_eq!(holds_several(&tiff(little, directories)), *several, "{what}, {} end", if little { "little" } else { "big" });
            }
        }
    }

    #[test]
    fn a_tiff_that_is_cut_short_is_read_no_further_than_it_goes_and_says_several_of_nothing_that_it_did_not_show() {
        let bytes = tiff(true, &sheets(3));
        // A sheet has ten entries: its count, the entries and the place of the next, and its point on an even place. The second begins after the first, and the walk is told by the tag of its last entry,
        // which it reads before it reads the rest of that entry or anything after it: a cut before that tells nothing of it, and a cut after its entries cannot be told from the whole.
        let second = 8 + (2 + 12 * 10 + 4 + 1usize).next_multiple_of(2);
        let (last_tag, entries_end) = (second + 2 + 12 * 9, second + 2 + 12 * 10);
        for cut in 0..last_tag {
            assert!(!holds_several(&bytes[..cut]), "cut at {cut} of {}: the second sheet is not there to be told", bytes.len());
        }
        for cut in entries_end..=bytes.len() {
            assert!(holds_several(&bytes[..cut]), "cut at {cut} of {}: the second sheet is there", bytes.len());
        }
    }

    #[test]
    fn a_tiff_whose_directories_go_round_or_point_past_the_end_or_are_none_is_told_to_hold_one_picture() {
        let two = [PLAIN, Directory { kind: Some(1), ..PLAIN }];
        for little in [true, false] {
            let long = |value: u32| if little { value.to_le_bytes() } else { value.to_be_bytes() };
            let (first, second) = (next_pointer_at(&two, 0), next_pointer_at(&two, 1));
            // The copy names the first directory as the one after it.
            let mut round = tiff(little, &two);
            round[second..second + 4].copy_from_slice(&long(8));
            assert!(!holds_several(&round), "a line that goes round");
            // The first names itself as the one after it.
            let mut itself = tiff(little, &two);
            itself[first..first + 4].copy_from_slice(&long(8));
            assert!(!holds_several(&itself), "a directory that follows itself");
            // The first names a place that is a long way past the end of the file.
            let mut past = tiff(little, &two);
            past[first..first + 4].copy_from_slice(&long(0x7FFF_FFF0));
            assert!(!holds_several(&past), "a place past the end");
            // The first says that it has 65535 entries, and the file has not so many bytes.
            let mut many = tiff(little, &two);
            many[8..10].copy_from_slice(&if little { 0xFFFFu16.to_le_bytes() } else { 0xFFFFu16.to_be_bytes() });
            assert!(!holds_several(&many), "a count of entries that the file has not got");
        }
        let hostile: [&[u8]; 9] = [b"", b"I", b"II", b"MM", b"MM\0*", b"II*\0", b"II*\0\x08\0\0\0", b"BM", &[0xFF; 64]];
        for bytes in hostile {
            assert!(!holds_several(bytes), "{bytes:?}");
        }
    }
}
