//! Ed25519 against the vectors of RFC 8032 (section 7.1), against signatures that a reference implementation made for other keys and messages, and against every
//! way that a signature, a key or a message can be changed: none of the changes may pass. The numbers of the arithmetic were worked out with Python's own big integers.

use super::*;

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2).map(|at| u8::from_str_radix(&text[at * 2..at * 2 + 2], 16).expect("hex")).collect()
}

fn array<const N: usize>(text: &str) -> [u8; N] {
    unhex(text).try_into().expect("the length of the array")
}

/// `(public key, message, signature)` as the RFC and the reference implementation give them.
fn vectors() -> Vec<([u8; 32], Vec<u8>, [u8; 64])> {
    let block = Sha512::digest(b"message 2");
    let mut long = Vec::new();
    while long.len() < 1000 {
        long.extend_from_slice(block.as_slice());
    }
    long.truncate(1000);
    vec![
        // RFC 8032, TEST 1: the empty message.
        (
            array("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"),
            Vec::new(),
            array("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"),
        ),
        // RFC 8032, TEST 2: one byte.
        (
            array("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c"),
            unhex("72"),
            array("92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00"),
        ),
        (
            array("16b1b50b13c4e8675609e93108297583f448baf7d988d0347c9eafc05acdcd04"),
            unhex("98"),
            array("828f7f52831009ff2e7c70226eed0a986a5e3c31ff5191639e6d590e62e0c2b70ffaf65877ff4947db1c408edc7194001f2bd5ece80fcfac9828ba572543ef00"),
        ),
        (
            array("79386d20b2886a37124a78b03ba089406ec69bcfcf1ec12a9deecf0c8c6d35d7"),
            unhex("3d18456b3800a9cf4f8a22b0d25c61ae7bee4c6d07683829d9f8ddf2ed9c6e8539de1acc94a477335c3f00597620889b0924dba1f747d0bf9ac5ba812da56035"),
            array("9f880487d5c0a413d3786e1552573c247f2e081015287de6390a86c99e310b20f9b7344120fc4b77ee6def48766f34ff3497519b726edcd26a82fecea04a3108"),
        ),
        (
            array("1bd753fab62aa1305001b353cb2592d8e8cec2e13f9b685b8a6f7f244c75518a"),
            long,
            array("572dc646d8f8e3b47e69bef3750116d1d0bf74c4444881eac9b6de8f200ff80bc8fb3cedf712583a676ab36ed07f8849c438e7347df57177ec220d60975cb00b"),
        ),
    ]
}

#[test]
fn every_signature_of_the_vectors_verifies() {
    for (at, (public, message, signature)) in vectors().iter().enumerate() {
        assert!(verify(public, message, signature), "vector {at} is a signature that the reference made");
    }
}

#[test]
fn a_changed_message_key_or_signature_does_not_verify() {
    let (public, message, signature) = vectors().remove(3);
    assert!(verify(&public, &message, &signature));
    // One bit of the message, at the first, a middle and the last byte.
    for at in [0, message.len() / 2, message.len() - 1] {
        let mut changed = message.clone();
        changed[at] ^= 1;
        assert!(!verify(&public, &changed, &signature), "message byte {at}");
    }
    assert!(!verify(&public, &message[1..], &signature), "a message with its first byte gone");
    let mut longer = message.clone();
    longer.push(0);
    assert!(!verify(&public, &longer, &signature), "a message with a byte more");
    // One bit of every byte of the signature: R, and S (which, changed, is either not below the order or is another number).
    for at in 0..64 {
        let mut changed = signature;
        changed[at] ^= 0x01;
        assert!(!verify(&public, &message, &changed), "signature byte {at}");
    }
    // One bit of the key, which is another point or none.
    for at in [0, 7, 16, 31] {
        let mut changed = public;
        changed[at] ^= 0x01;
        assert!(!verify(&changed, &message, &signature), "key byte {at}");
    }
    // The signature of another message under this key, and this signature under another key.
    let (other_public, other_message, other_signature) = vectors().remove(2);
    assert!(!verify(&public, &other_message, &signature));
    assert!(!verify(&public, &message, &other_signature));
    assert!(!verify(&other_public, &message, &signature));
}

#[test]
fn a_number_that_is_not_below_the_order_is_refused_though_the_equation_holds_for_it() {
    // S + L is the same number to the equation of the check, and a different 32 bytes: a signature that is made again by adding the order passes a check that does not look.
    let (public, message, signature) = vectors().remove(0);
    let mut sum = [0u8; 32];
    let mut carry = 0u16;
    for at in 0..32 {
        let both = u16::from(signature[32 + at]) + u16::from(ORDER[at]) + carry;
        sum[at] = both as u8;
        carry = both >> 8;
    }
    assert_eq!(carry, 0, "S plus the order still fits in 32 bytes");
    assert_eq!(sum.to_vec(), unhex("4c8c7872aa064e049dbb3013fbf29380d25bf5f0595bbe24655141438e7a101b"), "the number that was made is the one that Python made");
    let mut again = signature;
    again[32..].copy_from_slice(&sum);
    assert!(!below_order(&sum));
    assert!(!verify(&public, &message, &again));
    assert!(verify(&public, &message, &signature), "and the signature itself still passes");
}

#[test]
fn a_key_that_is_not_a_point_of_the_curve_is_refused() {
    let (_, message, signature) = vectors().remove(1);
    let curve = Curve::new().expect("the curve");
    // y = 2 has no x: the first number that has none.
    let mut two = [0u8; 32];
    two[0] = 2;
    assert!(curve.decompress(&two).is_none());
    assert!(!verify(&two, &message, &signature));
    // y = p is the same number as 0 and is not how 0 is written; so is every y at or above p.
    let p: [u8; 32] = array("edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f");
    assert!(curve.decompress(&p).is_none());
    let mut above = p;
    above[0] = 0xee;
    assert!(curve.decompress(&above).is_none());
    // x = 0 with the sign bit set is no point: y = 1 is the identity, whose x is 0.
    let mut identity_negative = [0u8; 32];
    identity_negative[0] = 1;
    identity_negative[31] = 0x80;
    assert!(curve.decompress(&identity_negative).is_none());
    identity_negative[31] = 0;
    assert!(curve.decompress(&identity_negative).is_some(), "the identity itself is a point");
}

#[test]
fn the_base_point_and_the_constants_are_the_ones_of_the_curve() {
    let curve = Curve::new().expect("the curve");
    assert_eq!(curve.compress(&curve.base), BASE_BYTES, "the base point writes back as it was read");
    assert_eq!(curve.root_of_minus_one.square().to_bytes(), Fe::ONE.neg().to_bytes(), "the root of minus one squares to minus one");
    assert_eq!(curve.d.to_bytes(), array::<32>("a3785913ca4deb75abd841414d0a700098e879777940c78c73fe6f2bee6c0352"), "d is minus 121665 over 121666");
    let mut one = [0u8; 32];
    one[0] = 1;
    assert_eq!(curve.compress(&curve.times(&ORDER, &curve.base)), one, "the order times the base is the identity");
    let mut two = [0u8; 32];
    two[0] = 2;
    let twice = curve.add(&curve.base, &curve.base);
    assert_eq!(curve.compress(&twice), curve.compress(&curve.times(&two, &curve.base)), "adding a point to itself is doubling it");
}

#[test]
fn the_arithmetic_of_the_field_agrees_with_big_integers() {
    // Numbers that Python worked out: (2^200 + 7) * (2^100 + 13) and the inverse of 123456789, modulo 2^255 - 19.
    let a = Fe::from_bytes(&array("0700000000000000000000000000000000000000000000000001000000000000"));
    let b = Fe::from_bytes(&array("0d00000000000000000000001000000000000000000000000000000000000000"));
    assert_eq!(a.mul(&b).to_bytes(), array::<32>("5b0000000060020000000000700000000000000000000000000d000000000000"));
    assert_eq!(Fe::small(123456789).invert().to_bytes(), array::<32>("3d7ca9f4afb05841df434f71ea46fd4fe77e794cc489b4e8d71dcf8d616bbc58"));
    // The prime itself is zero and is written as zero, and one below it is minus one.
    let p = Fe::from_bytes(&array("edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f"));
    assert_eq!(p.to_bytes(), [0u8; 32]);
    let below = Fe::from_bytes(&array("ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f"));
    assert_eq!(below.to_bytes(), array::<32>("ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f"));
    assert_eq!(below.add(&Fe::ONE).to_bytes(), [0u8; 32]);
    assert_eq!(Fe::ZERO.sub(&Fe::ONE).to_bytes(), below.to_bytes());
    // The sum and the difference round trip, and the inverse of every small number gives one.
    for number in [1u64, 2, 3, 19, 121665, 121666, u32::MAX as u64] {
        assert_eq!(Fe::small(number).mul(&Fe::small(number).invert()).to_bytes(), Fe::ONE.to_bytes(), "{number}");
        assert_eq!(Fe::small(number).add(&Fe::small(7)).sub(&Fe::small(7)).to_bytes(), Fe::small(number).to_bytes(), "{number}");
    }
}

#[test]
fn a_hash_is_brought_below_the_order_as_big_integers_do_it() {
    let mut hash = [0u8; 64];
    assert_eq!(reduced(&hash), [0u8; 32], "zero");
    hash[..32].copy_from_slice(&ORDER);
    assert_eq!(reduced(&hash), [0u8; 32], "the order itself");
    hash[..32].copy_from_slice(&unhex("ecd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010"));
    assert_eq!(reduced(&hash).to_vec(), unhex("ecd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010"), "one below the order stays");
    let mut at_256 = [0u8; 64];
    at_256[32] = 1;
    assert_eq!(reduced(&at_256).to_vec(), unhex("1d95988d7431ecd670cf7d73f45befc6feffffffffffffffffffffffffffff0f"), "2^256");
    let mut high = [0u8; 64];
    high[63] = 0x80;
    high[0..2].copy_from_slice(&12345u16.to_le_bytes());
    assert_eq!(reduced(&high).to_vec(), unhex("b021c9d07e3a0cfe0e98be05c38a76f232dffa0be93976e71e4d18be8da0cc09"), "2^511 + 12345");
    assert_eq!(reduced(&[0xff; 64]).to_vec(), unhex("000f9c44e31106a447938568a71b0ed065bef517d273ecce3d9a307c1b419903"), "2^512 - 1");
    assert!(below_order(&unhex("ecd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010").try_into().unwrap()));
    assert!(!below_order(&ORDER));
}
