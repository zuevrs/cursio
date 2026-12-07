//! The two formats of OpenSSH, read from what OpenSSH itself wrote (`fixtures.rs`) and from texts that are almost right.

use super::*;
use crate::update_check::signed::fixtures::{FINGERPRINT_ONE, KEY_ONE, SIG_SHA256, SIG_SHA512};

#[test]
fn base64_is_the_standard_one_and_nothing_else_is_read() {
    // The vectors of RFC 4648.
    for (plain, written) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
        assert_eq!(base64_encode(plain.as_bytes(), true), written, "{plain:?}");
        assert_eq!(base64_decode(written).as_deref(), Some(plain.as_bytes()), "{written:?}");
        assert_eq!(base64_encode(plain.as_bytes(), false), written.trim_end_matches('='), "without the padding: {plain:?}");
    }
    // Every length round trips, and the 256 values of a byte do.
    let every: Vec<u8> = (0..=255u8).collect();
    for end in 0..40 {
        let part = &every[end * 3..(end * 3 + end % 7).min(256)];
        assert_eq!(base64_decode(&base64_encode(part, true)).as_deref(), Some(part), "{end}");
    }
    assert_eq!(base64_decode(&base64_encode(&every, true)).as_deref(), Some(every.as_slice()));
    // White space is skipped (the armor is wrapped); anything else that is not the alphabet is not read.
    assert_eq!(base64_decode("Zm9v\nYmFy\r\n").as_deref(), Some(b"foobar".as_slice()));
    for bad in ["Zm9", "Zm9v=", "Zg=", "Zg===", "Zg==Zg==", "Z", "Zm9v!", "Zm 9v=x", "Zg=a", "QR==", "Zh==", "Zm9=", "-_-_"] {
        assert_eq!(base64_decode(bad), None, "{bad:?}");
    }
}

#[test]
fn a_public_key_line_is_read_and_has_the_fingerprint_that_ssh_keygen_gives_it() {
    let key = parse_public_key(KEY_ONE).expect("a key that ssh-keygen wrote");
    assert_eq!(key.blob.len(), 4 + 11 + 4 + 32);
    assert_eq!(&key.blob[..15], b"\0\0\0\x0bssh-ed25519");
    assert_eq!(&key.blob[19..], &key.point);
    assert_eq!(fingerprint(&key), FINGERPRINT_ONE);
    // The comment is not read, and a line with none is the same key.
    let bare = KEY_ONE.split(' ').take(2).collect::<Vec<_>>().join(" ");
    assert_eq!(parse_public_key(&bare), Some(key.clone()));
    assert_eq!(parse_public_key(&format!("  {KEY_ONE}\n")), Some(key));
}

#[test]
fn a_line_that_is_not_an_ed25519_key_is_not_read() {
    let blob = KEY_ONE.split(' ').nth(1).unwrap();
    let raw = base64_decode(blob).unwrap();
    let bad = |name: &str, bytes: &[u8]| parse_public_key(&format!("{name} {}", base64_encode(bytes, true)));
    assert!(bad("ssh-ed25519", &raw).is_some());
    assert!(bad("ssh-rsa", &raw).is_none(), "another kind named on the line");
    assert!(bad("ssh-ed25519", &raw[..raw.len() - 1]).is_none(), "a key a byte short");
    let mut longer = raw.clone();
    longer.push(0);
    assert!(bad("ssh-ed25519", &longer).is_none(), "a byte after the key");
    let mut other_kind = raw.clone();
    other_kind[14] = b'1';
    assert!(bad("ssh-ed25519", &other_kind).is_none(), "another kind inside the blob");
    for line in ["", "ssh-ed25519", "ssh-ed25519 ", "ssh-ed25519 !!!!", "# a comment", "sk-ssh-ed25519@openssh.com AAAA"] {
        assert!(parse_public_key(line).is_none(), "{line:?}");
    }
}

#[test]
fn a_signature_file_that_openssh_made_is_read() {
    let key = parse_public_key(KEY_ONE).unwrap();
    for (file, hash) in [(SIG_SHA512, "sha512"), (SIG_SHA256, "sha256")] {
        let parsed = parse_signature(&dearmor(file).expect("the armor")).expect("the fields");
        assert_eq!(parsed.key_blob, key.blob);
        assert_eq!(parsed.namespace, b"cursio-release");
        assert_eq!(parsed.hash_algorithm, hash.as_bytes());
    }
}

#[test]
fn a_signature_file_that_is_cut_or_changed_is_not_read() {
    let lines: Vec<&str> = SIG_SHA512.lines().collect();
    let last = lines.len() - 1;
    let without = |gone: usize| lines.iter().enumerate().filter(|(at, _)| *at != gone).map(|(_, line)| *line).collect::<Vec<_>>().join("\n");
    assert!(dearmor(&without(0)).is_none(), "no BEGIN line");
    assert!(dearmor(&without(last)).is_none(), "no END line");
    assert!(dearmor(&format!("{SIG_SHA512}trailing words\n")).is_none(), "something after the END line");
    assert!(dearmor(&format!("before\n{SIG_SHA512}")).is_none(), "something before the BEGIN line");
    assert!(dearmor("-----BEGIN SSH SIGNATURE-----\n-----END SSH SIGNATURE-----\n").is_some_and(|raw| raw.is_empty()), "an armor with nothing in it reads as nothing");
    assert!(parse_signature(&[]).is_none());
    assert!(dearmor("-----BEGIN SSH SIGNATURE-----\n!!!!\n-----END SSH SIGNATURE-----\n").is_none());
    let raw = dearmor(SIG_SHA512).unwrap();
    assert!(parse_signature(&raw).is_some());
    // Every cut of the bytes, and a byte more, are not a signature.
    for end in 0..raw.len() {
        assert!(parse_signature(&raw[..end]).is_none(), "cut at {end}");
    }
    let mut longer = raw.clone();
    longer.push(0);
    assert!(parse_signature(&longer).is_none());
    // The magic, the version, the kind of the signature.
    let mut magic = raw.clone();
    magic[0] = b'X';
    assert!(parse_signature(&magic).is_none());
    let mut version = raw.clone();
    version[9] = 2;
    assert!(parse_signature(&version).is_none());
    let name_at = raw.windows(11).rposition(|window| window == b"ssh-ed25519").expect("the kind of the signature is named");
    let mut kind = raw.clone();
    kind[name_at + 10] = b'8';
    assert!(parse_signature(&kind).is_none());
}

#[test]
fn what_the_key_signs_is_the_letters_the_namespace_an_empty_field_the_hash_name_and_the_hash() {
    let hashed = [7u8; 64];
    let data = signed_data(b"cursio-release", b"sha512", &hashed);
    let mut want = b"SSHSIG".to_vec();
    want.extend_from_slice(&[0, 0, 0, 14]);
    want.extend_from_slice(b"cursio-release");
    want.extend_from_slice(&[0, 0, 0, 0]);
    want.extend_from_slice(&[0, 0, 0, 6]);
    want.extend_from_slice(b"sha512");
    want.extend_from_slice(&[0, 0, 0, 64]);
    want.extend_from_slice(&hashed);
    assert_eq!(data, want);
    assert_eq!(data.len(), 6 + 4 + 14 + 4 + 4 + 6 + 4 + 64);
}
