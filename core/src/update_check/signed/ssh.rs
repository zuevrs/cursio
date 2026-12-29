//! The two formats of OpenSSH that a release's signature is written in: the public key on one line (`ssh-ed25519 AAAA... comment`, as `ssh-keygen`
//! writes it into a `.pub` file) and the signature that `ssh-keygen -Y sign` writes (the file format of PROTOCOL.sshsig: an armored block
//! of base64 that holds the key, the namespace, the hash that was used and the signature itself). Both are read here and nothing is written but the
//! bytes that the signature covers; the people who sign use OpenSSH itself.

#[cfg(any(test, test_support))]
use sha2::{Digest as _, Sha256};

/// Reads base64 (the standard alphabet, with its `=` at the end) into bytes, and nothing else: a letter after the `=`, the wrong count of `=`, a
/// character that is not of the alphabet and bits left over that are not zero are all `None`. White space is skipped, as the armor of a signature is wrapped.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0u32);
    let (mut letters, mut padding) = (0usize, 0usize);
    for byte in text.bytes() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                padding += 1;
                continue;
            }
            _ => return None,
        };
        if padding > 0 {
            return None;
        }
        letters += 1;
        held = (held << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    let whole = letters % 4;
    if whole == 1 || padding != (4 - whole) % 4 || held != 0 {
        return None;
    }
    Some(out)
}

/// Writes bytes as base64, with the `=` at the end when `padded` (the fingerprints of OpenSSH have none).
#[cfg(any(test, test_support))]
pub fn base64_encode(bytes: &[u8], padded: bool) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut group = [0u8; 3];
        group[..chunk.len()].copy_from_slice(chunk);
        let number = (u32::from(group[0]) << 16) | (u32::from(group[1]) << 8) | u32::from(group[2]);
        let shown = chunk.len() + 1;
        for at in 0..4 {
            if at < shown {
                out.push(ALPHABET[((number >> (18 - 6 * at)) & 63) as usize] as char);
            } else if padded {
                out.push('=');
            }
        }
    }
    out
}

/// What the wire format of SSH is read from: numbers of four bytes (the most first) and strings that begin with their length.
struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Reader<'a> {
        Reader { rest: bytes }
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        if count > self.rest.len() {
            return None;
        }
        let (head, tail) = self.rest.split_at(count);
        self.rest = tail;
        Some(head)
    }

    fn number(&mut self) -> Option<u32> {
        let bytes: [u8; 4] = self.take(4)?.try_into().ok()?;
        Some(u32::from_be_bytes(bytes))
    }

    fn string(&mut self) -> Option<&'a [u8]> {
        let length = self.number()? as usize;
        self.take(length)
    }

    fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }
}

/// A string as the wire format holds it.
fn put_string(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(bytes);
}

/// An Ed25519 public key: the bytes that OpenSSH calls its blob (the name of the kind, then the 32 bytes) and the 32 bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicKey {
    pub blob: Vec<u8>,
    pub point: [u8; 32],
}

/// The key of a line as `ssh-keygen` writes it into a `.pub` file: `ssh-ed25519`, the base64 of the blob, and a comment that is not read. Any other kind of key is `None`.
pub fn parse_public_key(line: &str) -> Option<PublicKey> {
    let mut words = line.split_whitespace();
    if words.next()? != "ssh-ed25519" {
        return None;
    }
    let blob = base64_decode(words.next()?)?;
    let mut reader = Reader::new(&blob);
    if reader.string()? != b"ssh-ed25519" {
        return None;
    }
    let point: [u8; 32] = reader.string()?.try_into().ok()?;
    if !reader.is_empty() {
        return None;
    }
    Some(PublicKey { blob, point })
}

/// The name of a key that people compare, as `ssh-keygen -l` writes it: `SHA256:` and the base64 of the hash of the blob, with no `=`.
#[cfg(any(test, test_support))]
pub fn fingerprint(key: &PublicKey) -> String {
    format!("SHA256:{}", base64_encode(&Sha256::digest(&key.blob), false))
}

/// What a signature file says, read: the key that made it (the blob), the namespace and the hash that it was made with, and the 64 bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub key_blob: Vec<u8>,
    pub namespace: Vec<u8>,
    pub hash_algorithm: Vec<u8>,
    pub signature: [u8; 64],
}

const BEGIN: &str = "-----BEGIN SSH SIGNATURE-----";
const END: &str = "-----END SSH SIGNATURE-----";

/// The bytes inside the armor of a signature file: the lines between the `BEGIN` and the `END` line, with nothing before the first or after the last.
pub fn dearmor(text: &str) -> Option<Vec<u8>> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    if lines.next()? != BEGIN {
        return None;
    }
    let mut body = String::new();
    loop {
        let line = lines.next()?;
        if line == END {
            break;
        }
        body.push_str(line);
    }
    if lines.next().is_some() {
        return None;
    }
    base64_decode(&body)
}

/// A signature file's bytes read (PROTOCOL.sshsig): the six letters `SSHSIG`, the version one, the key, the namespace, a field that is kept for the future, the name of the
/// hash and the signature, which is itself a name (`ssh-ed25519`) and the 64 bytes. Anything left over, or anything of another kind, is `None`.
pub fn parse_signature(raw: &[u8]) -> Option<Parsed> {
    let mut reader = Reader::new(raw);
    if reader.take(6)? != b"SSHSIG" || reader.number()? != 1 {
        return None;
    }
    let key_blob = reader.string()?.to_vec();
    let namespace = reader.string()?.to_vec();
    let _reserved = reader.string()?;
    let hash_algorithm = reader.string()?.to_vec();
    let inner = reader.string()?;
    if !reader.is_empty() {
        return None;
    }
    let mut inner = Reader::new(inner);
    if inner.string()? != b"ssh-ed25519" {
        return None;
    }
    let signature: [u8; 64] = inner.string()?.try_into().ok()?;
    if !inner.is_empty() {
        return None;
    }
    Some(Parsed { key_blob, namespace, hash_algorithm, signature })
}

/// What the Ed25519 key signs, for a message whose hash is `hashed`: the six letters, the namespace, an empty reserved field, the name of the hash and the hash
/// (OpenSSH makes it in the same way whatever the file says in its own reserved field).
pub fn signed_data(namespace: &[u8], hash_algorithm: &[u8], hashed: &[u8]) -> Vec<u8> {
    let mut out = b"SSHSIG".to_vec();
    put_string(&mut out, namespace);
    put_string(&mut out, b"");
    put_string(&mut out, hash_algorithm);
    put_string(&mut out, hashed);
    out
}

#[cfg(test)]
mod tests;
