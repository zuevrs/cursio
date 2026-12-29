//! The signature of a release's list of checksums, and the key that it is checked against.
//!
//! A release publishes `SHA256SUMS`, a line of checksum and name for each file, and the updater has always checked a download against the checksum that sits beside
//! it. That proves the file came whole, not that it is the one that was published: whoever can replace a release's file can replace its checksum too. So the
//! list is signed, once for each release, by the person who publishes it, with an Ed25519 key of their own and the tool that every Mac has (`ssh-keygen -Y sign`,
//! namespace `cursio-release`), and the signature is published beside it as `SHA256SUMS.sig`. A build holds the PUBLIC half of that key (`release/signing/cursio-release.pub`,
//! put into the program when it is built) and checks the list against it before it believes a line of it. The private half is never here: not in this repository, not in a
//! test, not in anything this program reads or makes.
//!
//! What a build does with what it finds:
//!   - a signature that checks, and a list that names the file with the checksum that the file has: the download is `Signed`;
//!   - a release with no signature, which is every release before this one: the download goes on, as it always did, and is told to the person as `Unsigned` (unless the release
//!     is one that is meant to be signed, see `required_from`);
//!   - a signature that does not check, a list that does not name the file, or a checksum that is not the listed one: the download is refused and what came is removed.
//!
//! A build with no key in it (a build of the source, before a key was put in the repository) asks for no signature at all and behaves as it did before.

mod ed25519;
mod ssh;
mod sums;

pub use sums::Sums;

/// The namespace that a signature of a release's list is made in. A signature made for anything else (a commit, a file of another kind) with the same key does not pass
/// for this: it covers other bytes, and the namespace is part of what is signed.
pub const NAMESPACE: &str = "cursio-release";

/// The public key of the release's signer, as `ssh-keygen` writes a `.pub` file (and the lines of comments before it that this file may have), and the first version that
/// is meant to be signed. Both are files of the repository so that a person who signs puts them there and nothing in the program has to change (`release/signing/README.md`).
const KEY_FILE: &str = include_str!("../../../release/signing/cursio-release.pub");
const REQUIRED_FILE: &str = include_str!("../../../release/signing/signed-from");

/// The first line of a file of the folder `release/signing` that is not empty and not a comment.
fn first_line(file: &'static str) -> Option<&'static str> {
    file.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with('#'))
}

/// The key that signs the releases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseKey {
    key: ssh::PublicKey,
}

impl ReleaseKey {
    /// The key of a line that `ssh-keygen` wrote into a `.pub` file; none for a line that is not an Ed25519 key.
    pub fn parse(line: &str) -> Option<ReleaseKey> {
        ssh::parse_public_key(line).map(|key| ReleaseKey { key })
    }

    /// The name that people compare keys by, `SHA256:` and 43 letters (the same as `ssh-keygen -l`).
    #[cfg(any(test, test_support))]
    pub fn fingerprint(&self) -> String {
        ssh::fingerprint(&self.key)
    }

    /// The key in this build, none when the repository holds none yet. A line that is there and is not a key is no key either (a test says the file is one or the other).
    pub fn embedded() -> Option<ReleaseKey> {
        ReleaseKey::parse(first_line(KEY_FILE)?)
    }
}

/// The key of this build, read once: none while the repository holds none.
#[cfg(not(any(test, test_support)))]
pub fn this_build_key() -> Option<&'static ReleaseKey> {
    static KEY: std::sync::OnceLock<Option<ReleaseKey>> = std::sync::OnceLock::new();
    KEY.get_or_init(ReleaseKey::embedded).as_ref()
}

/// The key of this build as a test sees it: none, unless the test gave one to its own thread (`use_key_in_this_test`), so that putting the real key into the repository changes no test.
#[cfg(any(test, test_support))]
pub fn this_build_key() -> Option<&'static ReleaseKey> {
    KEY_OF_THIS_TEST.with(|slot| slot.get())
}

#[cfg(any(test, test_support))]
thread_local! {
    static KEY_OF_THIS_TEST: std::cell::Cell<Option<&'static ReleaseKey>> = const { std::cell::Cell::new(None) };
}

/// Gives the key on `line` to the code that runs on this thread, until the value that is returned is dropped (a window test runs its window on the test's own thread). The thread takes the key
/// back at the end of the test, also when it fails, so that a test that runs on the same thread after it holds none.
#[cfg(any(test, test_support))]
pub fn use_key_in_this_test(line: &str) -> KeyOfThisTest {
    let key: &'static ReleaseKey = Box::leak(Box::new(ReleaseKey::parse(line).expect("the line of a test is a key")));
    KEY_OF_THIS_TEST.with(|slot| slot.set(Some(key)));
    KeyOfThisTest
}

/// What `use_key_in_this_test` gives back: the key is the thread's for as long as this is held.
#[cfg(any(test, test_support))]
#[must_use = "the key is taken back from the thread as soon as this is dropped: hold it for the whole test"]
pub struct KeyOfThisTest;

#[cfg(any(test, test_support))]
impl Drop for KeyOfThisTest {
    fn drop(&mut self) {
        KEY_OF_THIS_TEST.with(|slot| slot.set(None));
    }
}

/// The text of the embedded key's file, for the test that holds it to being a key or nothing.
#[cfg(any(test, test_support))]
pub fn key_line() -> Option<&'static str> {
    first_line(KEY_FILE)
}

/// The first version that must come with a signature, when the repository names one: a release of that version or a later one that has no signature is refused, because the
/// absence of a signature is what a replaced release would show. None while the first signed release is not out (the older releases have none).
pub fn required_from() -> Option<&'static str> {
    first_line(REQUIRED_FILE)
}

/// Why a signature is not taken. The words for a person are one (`download::Failure::Signature`); the reasons are told apart so that a test says which one it found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bad {
    /// The file is not a signature of OpenSSH: not its armor, not its fields, not an Ed25519 signature.
    Armor,
    /// The signature was made by another key than the release key.
    Key,
    /// The signature was made in another namespace than `cursio-release`.
    Namespace,
    /// The signature was made over a hash that is not SHA-256 or SHA-512.
    Hash,
    /// The signature is the right kind and does not match the list.
    Signature,
}

/// Whether `signature_file` (the text of `SHA256SUMS.sig`) is a signature by `key`, in the namespace of the releases, of exactly the bytes `list`.
pub fn verify(key: &ReleaseKey, list: &[u8], signature_file: &str) -> Result<(), Bad> {
    use sha2::{Digest as _, Sha256, Sha512};
    let parsed = ssh::dearmor(signature_file).and_then(|raw| ssh::parse_signature(&raw)).ok_or(Bad::Armor)?;
    if parsed.key_blob != key.key.blob {
        return Err(Bad::Key);
    }
    if parsed.namespace != NAMESPACE.as_bytes() {
        return Err(Bad::Namespace);
    }
    let hashed: Vec<u8> = match parsed.hash_algorithm.as_slice() {
        b"sha256" => Sha256::digest(list).to_vec(),
        b"sha512" => Sha512::digest(list).to_vec(),
        _ => return Err(Bad::Hash),
    };
    let covered = ssh::signed_data(&parsed.namespace, &parsed.hash_algorithm, &hashed);
    if ed25519::verify(&key.key.point, &covered, &parsed.signature) { Ok(()) } else { Err(Bad::Signature) }
}

/// What the signature says of a download.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Trust {
    /// Nothing was asked: this build holds no key, or the file was kept before it asked. What `Record` holds before anything was learned.
    #[default]
    Unchecked,
    /// The release has no signature (it came out before releases were signed, or it was made without one); the checksum beside the file was all that there was to check.
    Unsigned,
    /// The list is signed by the release key and names the file with its checksum.
    Signed,
}

impl Trust {
    /// How the record keeps it: a word, nothing for what is not known.
    pub fn word(self) -> &'static str {
        match self {
            Trust::Unchecked => "",
            Trust::Unsigned => "unsigned",
            Trust::Signed => "signed",
        }
    }

    /// The trust that a word of the record stands for; anything else is not known.
    pub fn from_word(word: &str) -> Trust {
        match word {
            "unsigned" => Trust::Unsigned,
            "signed" => Trust::Signed,
            _ => Trust::Unchecked,
        }
    }
}

#[cfg(any(test, test_support))]
pub mod fixtures;
#[cfg(test)]
mod tests;
