//! The check of a release's list against its signature, with signatures that OpenSSH made (`fixtures.rs`) and with every change of the list, the signature or the key
//! that must not pass; and the files of the folder `release/signing`, which a build holds.

use super::fixtures::{KEY_ONE, KEY_TWO, LIST, SIG_OTHER_KEY, SIG_OTHER_NAMESPACE, SIG_SHA256, SIG_SHA512};
use super::*;

fn key_one() -> ReleaseKey {
    ReleaseKey::parse(KEY_ONE).expect("the first key")
}

/// The armor of the signature bytes `raw`, wrapped as OpenSSH wraps it.
fn armored(raw: &[u8]) -> String {
    let body = ssh::base64_encode(raw, true);
    let lines: Vec<&str> = body.as_bytes().chunks(70).map(|chunk| std::str::from_utf8(chunk).expect("base64 is ascii")).collect();
    format!("-----BEGIN SSH SIGNATURE-----\n{}\n-----END SSH SIGNATURE-----\n", lines.join("\n"))
}

#[test]
fn a_signature_that_openssh_made_of_the_list_verifies_whichever_hash_it_used() {
    assert_eq!(verify(&key_one(), LIST.as_bytes(), SIG_SHA512), Ok(()), "the default of ssh-keygen is SHA-512");
    assert_eq!(verify(&key_one(), LIST.as_bytes(), SIG_SHA256), Ok(()), "and it may be told SHA-256");
    assert_eq!(verify(&key_one(), LIST.as_bytes(), &SIG_SHA512.replace('\n', "\r\n")), Ok(()), "a file whose lines end in two bytes");
}

#[test]
fn a_list_that_is_changed_in_any_way_does_not_verify() {
    let key = key_one();
    let mut changes: Vec<Vec<u8>> = vec![Vec::new(), LIST.trim_end().as_bytes().to_vec(), format!("{LIST}\n").into_bytes(), LIST.replace('\n', "\r\n").into_bytes(), LIST.to_ascii_uppercase().into_bytes()];
    // One letter of the list at a time, from a name and from a checksum.
    for at in [0, 5, 70, 100, LIST.len() - 3] {
        let mut changed = LIST.as_bytes().to_vec();
        changed[at] = if changed[at] == b'7' { b'8' } else { b'7' };
        changes.push(changed);
    }
    for (at, changed) in changes.iter().enumerate() {
        assert_eq!(verify(&key, changed, SIG_SHA512), Err(Bad::Signature), "change {at}");
        assert_eq!(verify(&key, changed, SIG_SHA256), Err(Bad::Signature), "change {at}");
    }
}

#[test]
fn a_signature_by_another_key_or_for_another_use_is_refused_and_says_which() {
    assert_eq!(verify(&key_one(), LIST.as_bytes(), SIG_OTHER_KEY), Err(Bad::Key), "made by the second key");
    assert_eq!(verify(&ReleaseKey::parse(KEY_TWO).unwrap(), LIST.as_bytes(), SIG_SHA512), Err(Bad::Key), "the first key's signature against the second key");
    assert_eq!(verify(&key_one(), LIST.as_bytes(), SIG_OTHER_NAMESPACE), Err(Bad::Namespace), "made for `git`, which is no release");
    // A hash that is not one of the two: the same bytes with the name of the hash changed to one of the same length.
    let raw = ssh::dearmor(SIG_SHA512).unwrap();
    let at = raw.windows(6).position(|window| window == b"sha512").expect("the hash is named");
    let mut other_hash = raw.clone();
    other_hash[at..at + 6].copy_from_slice(b"sha384");
    assert_eq!(verify(&key_one(), LIST.as_bytes(), &armored(&other_hash)), Err(Bad::Hash));
    // The same bytes with the hash named as the other of the two: the signature covers a different hash and does not hold.
    let mut named_other = raw.clone();
    named_other[at..at + 6].copy_from_slice(b"sha256");
    assert_eq!(verify(&key_one(), LIST.as_bytes(), &armored(&named_other)), Err(Bad::Signature));
    // The namespace changed to another of the same length: the signature was made for the first.
    let at = raw.windows(14).position(|window| window == b"cursio-release").expect("the namespace is named");
    let mut other_namespace = raw.clone();
    other_namespace[at..at + 14].copy_from_slice(b"cursio-relea5e");
    assert_eq!(verify(&key_one(), LIST.as_bytes(), &armored(&other_namespace)), Err(Bad::Namespace));
}

#[test]
fn a_file_that_is_not_a_signature_is_refused() {
    let key = key_one();
    for text in ["", "no", LIST, KEY_ONE, "-----BEGIN SSH SIGNATURE-----\n-----END SSH SIGNATURE-----\n", &SIG_SHA512[..SIG_SHA512.len() - 40]] {
        assert_eq!(verify(&key, LIST.as_bytes(), text), Err(Bad::Armor), "{text:?}");
    }
}

#[test]
fn a_signature_with_any_letter_of_it_changed_never_passes() {
    let key = key_one();
    let lines: Vec<&str> = SIG_SHA512.lines().collect();
    let mut tried = 0;
    for (number, line) in lines.iter().enumerate().skip(1).take(lines.len() - 2) {
        for at in (0..line.len()).step_by(3) {
            let mut letters: Vec<u8> = line.bytes().collect();
            letters[at] = if letters[at] == b'A' { b'B' } else { b'A' };
            let mut all = lines.iter().map(|each| each.to_string()).collect::<Vec<_>>();
            all[number] = String::from_utf8(letters).unwrap();
            let changed = all.join("\n") + "\n";
            assert_ne!(verify(&key, LIST.as_bytes(), &changed), Ok(()), "line {number}, letter {at}");
            tried += 1;
        }
    }
    assert!(tried > 80, "{tried} letters were changed");
}

#[test]
fn the_key_has_the_name_that_ssh_keygen_gives_it() {
    assert_eq!(key_one().fingerprint(), super::fixtures::FINGERPRINT_ONE);
    assert!(ReleaseKey::parse("ssh-rsa AAAAB3NzaC1yc2E").is_none());
    assert!(ReleaseKey::parse("").is_none());
}

#[test]
fn what_the_record_keeps_of_the_trust_is_a_word_and_comes_back() {
    for trust in [Trust::Unchecked, Trust::Unsigned, Trust::Signed] {
        assert_eq!(Trust::from_word(trust.word()), trust);
    }
    assert_eq!(Trust::default(), Trust::Unchecked, "a record that holds nothing says nothing");
    assert_eq!(Trust::from_word("Signed"), Trust::Unchecked, "a word of the file that is not one of ours is not known");
    assert_eq!(Trust::from_word("verified"), Trust::Unchecked);
    assert_eq!(Trust::Unchecked.word(), "");
}

#[test]
fn the_folder_of_the_key_holds_a_key_and_a_version_or_nothing_yet() {
    // A line of the key file that is not a comment is a key that parses: a mistake in pasting it would make a build that asks for no signature at all, and that must not go unseen.
    match key_line() {
        Some(line) => {
            let key = ReleaseKey::parse(line).expect("the line of release/signing/cursio-release.pub is an Ed25519 public key");
            assert_eq!(ReleaseKey::embedded(), Some(key));
            assert!(!line.contains("PRIVATE"), "never a private key");
        }
        None => assert_eq!(ReleaseKey::embedded(), None, "no key line, no key"),
    }
    assert!(!super::KEY_FILE.contains("PRIVATE KEY"), "the private half is never in this folder");
    // The first version that must be signed is a version or is not named yet.
    if let Some(version) = required_from() {
        assert!(crate::update_version::is_version(version), "{version:?} is not a version");
    }
}
