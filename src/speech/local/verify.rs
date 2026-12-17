//! Checking a file against what is pinned for it: its size, its SHA-256, and the head that a loader needs a model file to have.
//!
//! Nothing here is trusted because of where it came from. A file that was downloaded, copied by hand or left by an earlier run is checked the same way, in the same order, cheapest first: the size
//! (a download that stopped is short), the head (a file that is not a model is told apart in a few bytes, and the engine's own words for it are a program's, not a person's), and last the digest,
//! which reads every byte once and can be stopped between pieces.

use super::cancel::Cancel;
use sha2::{Digest as _, Sha256};
use std::io::Read as _;
use std::path::Path;

/// The piece of a file that is read at once: big enough that the disk is the limit, small enough that a `stop` is seen within a few milliseconds.
const PIECE: usize = 256 * 1024;

/// What is wrong with a file that was meant to be a pinned one. It says what, and no more: the words for a person are `says`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// There is no such file, or it cannot be read: in the system's words.
    Unreadable(String),
    /// What stands at the place is not a file (a folder, say).
    NotAFile,
    /// The file is not the size that was pinned: a download that stopped, or a file that is not the one.
    Size { want: u64, got: u64 },
    /// The content is not what was pinned.
    Digest { want: String, got: String },
    /// The head of the file is not that of a model that the loader takes.
    Head(Head),
    /// The person stopped it before it was known.
    Cancelled,
}

/// What is wrong with the head of a model file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    /// The file ends before its head does.
    TooShort,
    /// It does not begin with the mark of a GGUF file.
    Mark,
    /// A version of the format that the loader does not read.
    Version(u32),
    /// A count that no model has: no tensors, or more than a file could hold.
    Counts { tensors: u64, keys: u64 },
}

/// What a GGUF head says of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gguf {
    pub version: u32,
    pub tensors: u64,
    pub keys: u64,
}

/// The bytes of a head: the mark, the version, the count of tensors and the count of keys.
const HEAD_BYTES: usize = 24;
const MOST_TENSORS: u64 = 1_000_000;
const MOST_KEYS: u64 = 100_000;

/// The first four bytes of a GGUF file: `GGUF`.
const GGUF_MARK: [u8; 4] = [b'G', b'G', b'U', b'F'];

/// The four bytes at `at`, read as a number (none when the head is not that long).
fn le_u32(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..at.checked_add(4)?).and_then(|four| <[u8; 4]>::try_from(four).ok()).map(u32::from_le_bytes)
}

/// The eight bytes at `at`, read as a number (none when the head is not that long).
fn le_u64(bytes: &[u8], at: usize) -> Option<u64> {
    bytes.get(at..at.checked_add(8)?).and_then(|eight| <[u8; 8]>::try_from(eight).ok()).map(u64::from_le_bytes)
}

/// What the first bytes of a file say, if they are the head of a GGUF model of a version that is read (2 or 3).
pub fn gguf_head(bytes: &[u8]) -> Result<Gguf, Head> {
    if bytes.len() < HEAD_BYTES {
        return Err(Head::TooShort);
    }
    if bytes[..4] != GGUF_MARK {
        return Err(Head::Mark);
    }
    let (Some(version), Some(tensors), Some(keys)) = (le_u32(bytes, 4), le_u64(bytes, 8), le_u64(bytes, 16)) else {
        return Err(Head::TooShort);
    };
    if !(2..=3).contains(&version) {
        return Err(Head::Version(version));
    }
    if tensors == 0 || tensors > MOST_TENSORS || keys > MOST_KEYS {
        return Err(Head::Counts { tensors, keys });
    }
    Ok(Gguf { version, tensors, keys })
}

fn unreadable(error: &std::io::Error) -> Wrong {
    Wrong::Unreadable(crate::io_words::why(error))
}

/// The head of the file at `path`.
pub fn gguf(path: &Path) -> Result<Gguf, Wrong> {
    let mut head = Vec::with_capacity(HEAD_BYTES);
    let file = std::fs::File::open(path).map_err(|error| unreadable(&error))?;
    file.take(HEAD_BYTES as u64).read_to_end(&mut head).map_err(|error| unreadable(&error))?;
    gguf_head(&head).map_err(Wrong::Head)
}

/// The size of the file at `path`, when it is a file.
pub fn size_of(path: &Path) -> Result<u64, Wrong> {
    let meta = std::fs::metadata(path).map_err(|error| unreadable(&error))?;
    if !meta.is_file() {
        return Err(Wrong::NotAFile);
    }
    Ok(meta.len())
}

/// The SHA-256 of the file at `path`, in lower case. `read` is told how many bytes have been read so far, after each piece; a `stop` is looked at before each piece.
pub fn sha256_of(path: &Path, read: &mut dyn FnMut(u64), stop: &Cancel) -> Result<String, Wrong> {
    let mut file = std::fs::File::open(path).map_err(|error| unreadable(&error))?;
    let mut hash = Sha256::new();
    let mut piece = vec![0u8; PIECE];
    let mut total = 0u64;
    loop {
        if stop.is_cancelled() {
            return Err(Wrong::Cancelled);
        }
        match file.read(&mut piece) {
            Ok(0) => break,
            Ok(count) => {
                hash.update(&piece[..count]);
                total += count as u64;
                read(total);
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(unreadable(&error)),
        }
    }
    Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The cheap check: the file is as big as was pinned and begins as a model does. It reads a few bytes, so it is asked whenever the question is whether a file is worth trying.
pub fn quick(path: &Path, bytes: u64) -> Result<Gguf, Wrong> {
    let got = size_of(path)?;
    if got != bytes {
        return Err(Wrong::Size { want: bytes, got });
    }
    gguf(path)
}

/// The whole check: `quick`, and then every byte against the digest. `read` and `stop` are those of `sha256_of`.
pub fn deep(path: &Path, bytes: u64, sha256: &str, read: &mut dyn FnMut(u64), stop: &Cancel) -> Result<(), Wrong> {
    quick(path, bytes)?;
    let got = sha256_of(path, read, stop)?;
    if got != sha256 {
        return Err(Wrong::Digest { want: sha256.to_string(), got });
    }
    Ok(())
}

impl Wrong {
    /// Whether the file is damaged or is not the one (and so is better taken away and fetched again), as against one that was not read or was stopped, which says nothing of it.
    pub fn is_damage(&self) -> bool {
        matches!(self, Wrong::Size { .. } | Wrong::Digest { .. } | Wrong::Head(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    /// A file that has the head of a model of `tensors` tensors, filled to `len` bytes with a pattern.
    fn model_bytes(len: usize, tensors: u64) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(len);
        bytes.extend_from_slice(b"GGUF");
        bytes.extend_from_slice(&3u32.to_le_bytes());
        bytes.extend_from_slice(&tensors.to_le_bytes());
        bytes.extend_from_slice(&5u64.to_le_bytes());
        while bytes.len() < len {
            bytes.push((bytes.len() % 251) as u8);
        }
        bytes
    }

    fn digest(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn put(scratch: &Scratch, name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path = scratch.create().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn the_digest_of_a_file_is_the_one_that_shasum_gives() {
        let scratch = Scratch::new("verify-sum");
        let abc = put(&scratch, "abc", b"abc");
        assert_eq!(sha256_of(&abc, &mut |_| {}, &Cancel::new()).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let none = put(&scratch, "none", b"");
        assert_eq!(sha256_of(&none, &mut |_| {}, &Cancel::new()).unwrap(), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    #[test]
    fn a_good_model_file_passes_both_checks() {
        let scratch = Scratch::new("verify-good");
        let bytes = model_bytes(PIECE * 2 + 17, 12);
        let path = put(&scratch, "model.gguf", &bytes);
        assert_eq!(quick(&path, bytes.len() as u64), Ok(Gguf { version: 3, tensors: 12, keys: 5 }));
        deep(&path, bytes.len() as u64, &digest(&bytes), &mut |_| {}, &Cancel::new()).unwrap();
    }

    #[test]
    fn progress_counts_up_to_the_size_of_the_file() {
        let scratch = Scratch::new("verify-progress");
        let bytes = model_bytes(PIECE * 3 + 5, 1);
        let path = put(&scratch, "model.gguf", &bytes);
        let mut seen = Vec::new();
        sha256_of(&path, &mut |total| seen.push(total), &Cancel::new()).unwrap();
        assert!(seen.len() >= 4, "one report for each piece: {seen:?}");
        assert!(seen.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(seen.last().copied(), Some(bytes.len() as u64));
    }

    #[test]
    fn a_short_file_is_told_by_its_size_before_a_byte_of_it_is_hashed() {
        let scratch = Scratch::new("verify-size");
        let bytes = model_bytes(1000, 1);
        let path = put(&scratch, "model.gguf", &bytes[..600]);
        let mut hashed = false;
        let result = deep(&path, 1000, &digest(&bytes), &mut |_| hashed = true, &Cancel::new());
        assert_eq!(result, Err(Wrong::Size { want: 1000, got: 600 }));
        assert!(!hashed);
        assert!(result.unwrap_err().is_damage());
    }

    #[test]
    fn a_file_of_the_right_size_with_other_content_is_told_by_its_digest() {
        let scratch = Scratch::new("verify-digest");
        let mut bytes = model_bytes(5000, 4);
        let want = digest(&bytes);
        bytes[4000] ^= 0xff;
        let path = put(&scratch, "model.gguf", &bytes);
        match deep(&path, 5000, &want, &mut |_| {}, &Cancel::new()) {
            Err(Wrong::Digest { want: pinned, got }) => {
                assert_eq!(pinned, want);
                assert_eq!(got, digest(&bytes));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_file_that_is_not_a_model_is_told_by_its_head_before_it_is_hashed() {
        let scratch = Scratch::new("verify-head");
        let mut hashed = false;
        let text = put(&scratch, "text.gguf", &vec![b'x'; 4096]);
        assert_eq!(deep(&text, 4096, "0", &mut |_| hashed = true, &Cancel::new()), Err(Wrong::Head(Head::Mark)));
        assert!(!hashed);
    }

    #[test]
    fn the_head_is_read_for_what_a_loader_needs_of_it() {
        let good = model_bytes(64, 7);
        assert_eq!(gguf_head(&good), Ok(Gguf { version: 3, tensors: 7, keys: 5 }));
        assert_eq!(gguf_head(&good[..23]), Err(Head::TooShort));
        assert_eq!(gguf_head(b""), Err(Head::TooShort));
        let mut bad = good.clone();
        bad[0] = b'X';
        assert_eq!(gguf_head(&bad), Err(Head::Mark));
        for version in [0u32, 1, 4, 99] {
            let mut other = good.clone();
            other[4..8].copy_from_slice(&version.to_le_bytes());
            assert_eq!(gguf_head(&other), Err(Head::Version(version)), "version {version}");
        }
        let mut two = good.clone();
        two[4..8].copy_from_slice(&2u32.to_le_bytes());
        assert!(gguf_head(&two).is_ok(), "version 2 is read");
        for (tensors, keys) in [(0u64, 5u64), (MOST_TENSORS + 1, 5), (7, MOST_KEYS + 1), (u64::MAX, u64::MAX)] {
            let mut counts = good.clone();
            counts[8..16].copy_from_slice(&tensors.to_le_bytes());
            counts[16..24].copy_from_slice(&keys.to_le_bytes());
            assert_eq!(gguf_head(&counts), Err(Head::Counts { tensors, keys }));
        }
    }

    #[test]
    fn a_stop_is_seen_between_pieces_and_says_nothing_of_the_file() {
        let scratch = Scratch::new("verify-stop");
        let bytes = model_bytes(PIECE * 4, 2);
        let path = put(&scratch, "model.gguf", &bytes);
        let stop = Cancel::new();
        let mut pieces = 0;
        let result = sha256_of(&path, &mut |_| {
            pieces += 1;
            stop.cancel();
        }, &stop);
        assert_eq!(result, Err(Wrong::Cancelled));
        assert_eq!(pieces, 1, "no piece is read after the stop");
        assert!(!Wrong::Cancelled.is_damage(), "a file that was not read to the end is not a damaged file");
        let already = Cancel::new();
        already.cancel();
        assert_eq!(sha256_of(&path, &mut |_| panic!("read after a stop"), &already), Err(Wrong::Cancelled));
    }

    #[test]
    fn a_file_that_is_missing_or_is_a_folder_is_not_read_and_is_not_called_damaged() {
        let scratch = Scratch::new("verify-missing");
        let folder = scratch.create().to_path_buf();
        let missing = quick(&folder.join("not-there.gguf"), 10);
        assert!(matches!(missing, Err(Wrong::Unreadable(_))), "{missing:?}");
        assert!(!missing.unwrap_err().is_damage());
        let a_folder = quick(&folder, 10);
        assert_eq!(a_folder, Err(Wrong::NotAFile));
        assert!(!a_folder.unwrap_err().is_damage());
    }
}
