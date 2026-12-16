//! Tests only: a TIFF written by hand with as many directories as a test asks for, because the encoder that the tests have writes one. A scanner and a fax write a directory for each sheet, and a camera's file of
//! raw pictures keeps a small copy of its picture in the first directory and the picture itself in one that the first names. Each directory holds one point of one grey (eight bits, not compressed), so that
//! a decoder that is asked for the first of them can read it.

/// One directory of a TIFF.
#[derive(Clone, Copy, Debug, Default)]
pub struct Directory {
    /// What the directory says it is (`NewSubfileType`, tag 254): bit 0 a smaller copy of another picture, bit 1 one sheet of several, bit 2 a mask. None where it says nothing, as the directory of a plain picture does.
    pub kind: Option<u32>,
    /// It names the directory that follows it in the file as one that it holds (`SubIFDs`, tag 330) and ends the line of directories there, as the first directory of a raw picture does; it is never the last. Where it is
    /// false the next directory follows it in the line.
    pub holds_next: bool,
    /// The grey of its point.
    pub grey: u8,
    /// It has no strips: where the point would be it has the place of a small JPEG (`JPEGInterchangeFormat`, tag 513), as the directory of the thumbnail of an Exif block has. A decoder cannot read a picture from it.
    pub without_points: bool,
}

/// `count` directories that each say that they are one sheet of several, each of a grey of its own.
pub fn sheets(count: u8) -> Vec<Directory> {
    (0..count).map(|at| Directory { kind: Some(2), grey: 40u8.wrapping_mul(at.wrapping_add(1)), ..Directory::default() }).collect()
}

/// The entries of a directory, as `(tag, kind of value, value)` in the order of their tags (kind 3 is a SHORT and 4 a LONG). `point` is where its point is in the file, and `held` the place of the directory that it holds.
fn entries(directory: &Directory, point: u32, held: u32) -> Vec<(u16, u16, u32)> {
    let mut found = vec![(256, 3, 1), (257, 3, 1), (258, 3, 8), (259, 3, 1), (262, 3, 1), (277, 3, 1), (278, 3, 1)];
    if let Some(kind) = directory.kind {
        found.push((254, 4, kind));
    }
    if directory.without_points {
        found.push((513, 4, point));
        found.push((514, 4, 1));
    } else {
        found.push((273, 4, point));
        found.push((279, 4, 1));
    }
    if directory.holds_next {
        found.push((330, 4, held));
    }
    found.sort_by_key(|(tag, _, _)| *tag);
    found
}

/// The places where the directories lie in the file, and the end of it: a directory is its count, its entries, the place of the one after it and the byte of its point, and the next one begins on an even place.
fn places(directories: &[Directory]) -> Vec<usize> {
    let mut places = vec![8usize];
    for directory in directories {
        let size = (2 + 12 * entries(directory, 0, 0).len() + 4 + 1).next_multiple_of(2);
        places.push(places[places.len() - 1] + size);
    }
    places
}

/// Where the four bytes stand that say, in the file of `tiff(_, directories)`, the place of the directory after the `at`-th (nought where there is none).
pub fn next_pointer_at(directories: &[Directory], at: usize) -> usize {
    places(directories)[at] + 2 + 12 * entries(&directories[at], 0, 0).len()
}

/// The TIFF of `directories`, in the order of the file, with the end that is asked for (`II` where `little`, `MM` where not).
pub fn tiff(little: bool, directories: &[Directory]) -> Vec<u8> {
    let short = |value: u16| if little { value.to_le_bytes() } else { value.to_be_bytes() };
    let long = |value: u32| if little { value.to_le_bytes() } else { value.to_be_bytes() };
    let places = places(directories);
    let mut file = Vec::new();
    file.extend(if little { *b"II" } else { *b"MM" });
    file.extend(short(42));
    file.extend(long(8));
    for (at, directory) in directories.iter().enumerate() {
        assert_eq!(file.len(), places[at], "the directories lie where they were counted to");
        assert!(!directory.holds_next || at + 1 < directories.len(), "a directory that holds the next one is not the last");
        let point = (next_pointer_at(directories, at) + 4) as u32;
        let found = entries(directory, point, places[at + 1] as u32);
        file.extend(short(found.len() as u16));
        for (tag, kind, value) in found {
            file.extend(short(tag));
            file.extend(short(kind));
            file.extend(long(1));
            if kind == 3 {
                file.extend(short(value as u16));
                file.extend([0u8, 0]);
            } else {
                file.extend(long(value));
            }
        }
        let next = if directory.holds_next || at + 1 == directories.len() { 0 } else { places[at + 1] as u32 };
        assert_eq!(file.len(), next_pointer_at(directories, at), "the place of the next stands after the entries");
        file.extend(long(next));
        file.push(directory.grey);
        if file.len() % 2 == 1 {
            file.push(0);
        }
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_that_is_written_is_a_tiff_that_a_decoder_reads_as_the_first_of_its_directories() {
        let raw = vec![Directory { kind: Some(1), holds_next: true, grey: 9, ..Directory::default() }, Directory { grey: 200, ..Directory::default() }];
        for little in [true, false] {
            for directories in [vec![Directory { grey: 77, ..Directory::default() }], sheets(3), raw.clone()] {
                let bytes = tiff(little, &directories);
                assert_eq!(&bytes[..4], if little { b"II*\0" } else { b"MM\0*" }, "the sign");
                let first = image::load_from_memory_with_format(&bytes, image::ImageFormat::Tiff).unwrap_or_else(|error| panic!("{} directories, little end {little}: {error}", directories.len()));
                assert_eq!((first.width(), first.height()), (1, 1));
                assert_eq!(first.into_luma8().get_pixel(0, 0).0, [directories[0].grey], "the point of the first");
            }
        }
    }

    #[test]
    fn the_places_that_are_told_are_where_the_pointers_and_the_points_are() {
        let line = [Directory { grey: 1, ..Directory::default() }, Directory { kind: Some(1), without_points: true, grey: 2, ..Directory::default() }, Directory { kind: Some(2), grey: 3, ..Directory::default() }];
        for little in [true, false] {
            let bytes = tiff(little, &line);
            let long = |at: usize| {
                let four: [u8; 4] = bytes[at..at + 4].try_into().unwrap();
                if little { u32::from_le_bytes(four) } else { u32::from_be_bytes(four) }
            };
            assert_eq!(long(next_pointer_at(&line, 0)) as usize, places(&line)[1], "the first names the second");
            assert_eq!(long(next_pointer_at(&line, 1)) as usize, places(&line)[2], "the second names the third");
            assert_eq!(long(next_pointer_at(&line, 2)), 0, "and the third names none");
            assert_eq!(bytes[next_pointer_at(&line, 0) + 4], 1, "the point of the first is after its pointer");
        }
    }
}
