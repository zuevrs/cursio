//! Ed25519 verification (RFC 8032, section 5.1.7), in plain Rust.
//!
//! The updater checks one signature, made once for each release with a key that its owner keeps, and a library for it would bring a second
//! copy of the hash and a build step for every target. This is the check only: it never makes a signature and never holds a secret, every
//! number that goes through it is public, so none of it is written to run in constant time. It is held to the published test vectors and to
//! signatures that OpenSSH made (`signed_tests.rs`).
//!
//! The check is the strict one that OpenSSH and the reference code make: the number `S` of a signature must be below the order of the group
//! (a signature cannot be changed into another that also passes), the key must be a point of the curve, and `[S]B - [k]A` is written out
//! and its encoding is compared with the `R` of the signature, so an `R` that is not written in its one canonical form is not taken.

use sha2::{Digest as _, Sha512};

/// A number of the field of `2^255 - 19` as five limbs of 51 bits, the least first. After every operation a limb is a little over 51 bits
/// at most, which leaves room for the sums and the products below to stay inside 64 and 128 bits.
#[derive(Clone, Copy)]
struct Fe([u64; 5]);

const MASK: u64 = (1 << 51) - 1;

impl Fe {
    const ZERO: Fe = Fe([0; 5]);
    const ONE: Fe = Fe([1, 0, 0, 0, 0]);

    fn small(number: u64) -> Fe {
        Fe([number, 0, 0, 0, 0])
    }

    /// Moves what is above 51 bits of each limb into the next one (what is above the last comes back to the first, times 19, as `2^255` is 19).
    fn carry(limbs: [u64; 5]) -> Fe {
        let mut out = limbs;
        let over = [out[0] >> 51, out[1] >> 51, out[2] >> 51, out[3] >> 51, out[4] >> 51];
        for limb in out.iter_mut() {
            *limb &= MASK;
        }
        out[0] += over[4] * 19;
        out[1] += over[0];
        out[2] += over[1];
        out[3] += over[2];
        out[4] += over[3];
        Fe(out)
    }

    /// The number of the 32 bytes (the least first); the top bit of the last byte is not part of it.
    fn from_bytes(bytes: &[u8; 32]) -> Fe {
        let mut limbs = [0u64; 5];
        for bit in 0..255 {
            let one = (bytes[bit / 8] >> (bit % 8)) & 1;
            limbs[bit / 51] |= u64::from(one) << (bit % 51);
        }
        Fe(limbs)
    }

    /// The one 32-byte form of the number, below `2^255 - 19`.
    fn to_bytes(self) -> [u8; 32] {
        let mut limbs = Fe::carry(self.0).0;
        // The number is below twice the prime, so it is taken off once when it is not below it: `q` is that one or none.
        let mut q = (limbs[0] + 19) >> 51;
        q = (limbs[1] + q) >> 51;
        q = (limbs[2] + q) >> 51;
        q = (limbs[3] + q) >> 51;
        q = (limbs[4] + q) >> 51;
        limbs[0] += 19 * q;
        for at in 0..4 {
            limbs[at + 1] += limbs[at] >> 51;
            limbs[at] &= MASK;
        }
        limbs[4] &= MASK;
        let mut out = [0u8; 32];
        let (mut held, mut bits, mut at) = (0u128, 0u32, 0usize);
        for limb in limbs {
            held |= u128::from(limb) << bits;
            bits += 51;
            while bits >= 8 && at < 31 {
                out[at] = held as u8;
                held >>= 8;
                bits -= 8;
                at += 1;
            }
        }
        out[31] = held as u8;
        out
    }

    fn add(&self, other: &Fe) -> Fe {
        let (a, b) = (&self.0, &other.0);
        Fe::carry([a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3], a[4] + b[4]])
    }

    fn sub(&self, other: &Fe) -> Fe {
        // Sixteen times the prime is added first, so that no limb goes below zero.
        const PLUS: [u64; 5] = [(MASK - 18) << 4, MASK << 4, MASK << 4, MASK << 4, MASK << 4];
        let (a, b) = (&self.0, &other.0);
        Fe::carry([a[0] + PLUS[0] - b[0], a[1] + PLUS[1] - b[1], a[2] + PLUS[2] - b[2], a[3] + PLUS[3] - b[3], a[4] + PLUS[4] - b[4]])
    }

    fn neg(&self) -> Fe {
        Fe::ZERO.sub(self)
    }

    fn mul(&self, other: &Fe) -> Fe {
        let (a, b) = (&self.0, &other.0);
        let m = |x: u64, y: u64| u128::from(x) * u128::from(y);
        // The limbs that go past the fifth wrap round to the first, times 19.
        let (b1, b2, b3, b4) = (b[1] * 19, b[2] * 19, b[3] * 19, b[4] * 19);
        let c0 = m(a[0], b[0]) + m(a[4], b1) + m(a[3], b2) + m(a[2], b3) + m(a[1], b4);
        let mut c1 = m(a[1], b[0]) + m(a[0], b[1]) + m(a[4], b2) + m(a[3], b3) + m(a[2], b4);
        let mut c2 = m(a[2], b[0]) + m(a[1], b[1]) + m(a[0], b[2]) + m(a[4], b3) + m(a[3], b4);
        let mut c3 = m(a[3], b[0]) + m(a[2], b[1]) + m(a[1], b[2]) + m(a[0], b[3]) + m(a[4], b4);
        let mut c4 = m(a[4], b[0]) + m(a[3], b[1]) + m(a[2], b[2]) + m(a[1], b[3]) + m(a[0], b[4]);
        let mut out = [0u64; 5];
        c1 += u128::from((c0 >> 51) as u64);
        out[0] = (c0 as u64) & MASK;
        c2 += u128::from((c1 >> 51) as u64);
        out[1] = (c1 as u64) & MASK;
        c3 += u128::from((c2 >> 51) as u64);
        out[2] = (c2 as u64) & MASK;
        c4 += u128::from((c3 >> 51) as u64);
        out[3] = (c3 as u64) & MASK;
        let over = (c4 >> 51) as u64;
        out[4] = (c4 as u64) & MASK;
        out[0] += over * 19;
        out[1] += out[0] >> 51;
        out[0] &= MASK;
        Fe(out)
    }

    fn square(&self) -> Fe {
        self.mul(self)
    }

    /// The number to the power whose bits are all ones below `top`, but those that `holes` names: `2^top - 1` less the sum of the holes' bits.
    fn power(&self, top: u32, holes: &[u32]) -> Fe {
        let mut out = Fe::ONE;
        for bit in (0..top).rev() {
            out = out.square();
            if !holes.contains(&bit) {
                out = out.mul(self);
            }
        }
        out
    }

    /// `self ^ (p - 2)`: the number that gives one when it is multiplied by this one (`2^255 - 21` has no ones at its bits 2 and 4).
    fn invert(&self) -> Fe {
        self.power(255, &[2, 4])
    }

    /// `self ^ ((p - 5) / 8)`, which is `2^252 - 3`: all ones but the bit 1.
    fn power_p58(&self) -> Fe {
        self.power(252, &[1])
    }
}

/// The order of the group, as 32 bytes and as four words (the least first).
const ORDER: [u8; 32] = [
    0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10,
];
const ORDER_WORDS: [u64; 4] = [0x5812631a5cf5d3ed, 0x14def9dea2f79cd6, 0, 0x1000000000000000];

/// Whether the 32 bytes (the least first) are a number below the order of the group.
fn below_order(number: &[u8; 32]) -> bool {
    for at in (0..32).rev() {
        if number[at] != ORDER[at] {
            return number[at] < ORDER[at];
        }
    }
    false
}

/// A 64-byte hash read as a number and brought below the order of the group, one bit at a time from the top (a number below the order doubled and
/// given a bit stays under 2^254, so four words are always enough).
fn reduced(hash: &[u8; 64]) -> [u8; 32] {
    let mut rest = [0u64; 4];
    for bit in (0..512).rev() {
        let mut carry = u64::from((hash[bit / 8] >> (bit % 8)) & 1);
        for word in rest.iter_mut() {
            let next = *word >> 63;
            *word = (*word << 1) | carry;
            carry = next;
        }
        let at_least_order = (0..4).rev().find_map(|at| (rest[at] != ORDER_WORDS[at]).then_some(rest[at] > ORDER_WORDS[at])).unwrap_or(true);
        if at_least_order {
            let mut borrow = false;
            for at in 0..4 {
                let (first, one) = rest[at].overflowing_sub(ORDER_WORDS[at]);
                let (second, two) = first.overflowing_sub(u64::from(borrow));
                rest[at] = second;
                borrow = one || two;
            }
        }
    }
    let mut out = [0u8; 32];
    for (at, word) in rest.iter().enumerate() {
        out[at * 8..at * 8 + 8].copy_from_slice(&word.to_le_bytes());
    }
    out
}

/// The numbers of the curve that are worked out when they are first needed: `d`, twice `d`, the square root of minus one, and the base point.
struct Curve {
    two_d: Fe,
    d: Fe,
    root_of_minus_one: Fe,
    base: Point,
}

/// A point in extended coordinates: `x = X / Z`, `y = Y / Z` and `T = X * Y / Z`.
#[derive(Clone, Copy)]
struct Point {
    x: Fe,
    y: Fe,
    z: Fe,
    t: Fe,
}

/// How a point of the base is written: the `y` of it, which is 4/5, and a clear sign bit.
const BASE_BYTES: [u8; 32] = [
    0x58, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66,
    0x66, 0x66, 0x66, 0x66,
];

impl Curve {
    fn new() -> Option<Curve> {
        let d = Fe::small(121665).neg().mul(&Fe::small(121666).invert());
        // 2^((p - 1) / 4), the exponent `2^253 - 5`: all ones but the bit 2.
        let root_of_minus_one = Fe::small(2).power(253, &[2]);
        let mut curve = Curve { two_d: d.add(&d), d, root_of_minus_one, base: Point::identity() };
        curve.base = curve.decompress(&BASE_BYTES)?;
        Some(curve)
    }

    /// The point that the 32 bytes write, when they write one (RFC 8032, 5.1.3): the `y` below the prime, the sign of `x` in the top bit.
    fn decompress(&self, bytes: &[u8; 32]) -> Option<Point> {
        let sign = bytes[31] >> 7;
        let mut written = *bytes;
        written[31] &= 0x7f;
        let y = Fe::from_bytes(&written);
        if y.to_bytes() != written {
            return None;
        }
        let y2 = y.square();
        let u = y2.sub(&Fe::ONE);
        let v = self.d.mul(&y2).add(&Fe::ONE);
        // x = u v^3 (u v^7)^((p - 5) / 8) is the square root of u / v when there is one, or that times the root of minus one.
        let v3 = v.square().mul(&v);
        let v7 = v3.square().mul(&v);
        let mut x = u.mul(&v3).mul(&u.mul(&v7).power_p58());
        let vx2 = v.mul(&x.square()).to_bytes();
        if vx2 != u.to_bytes() {
            if vx2 != u.neg().to_bytes() {
                return None;
            }
            x = x.mul(&self.root_of_minus_one);
        }
        let bytes_of_x = x.to_bytes();
        if bytes_of_x == [0u8; 32] && sign == 1 {
            return None;
        }
        if bytes_of_x[0] & 1 != sign {
            x = x.neg();
        }
        Some(Point { x, y, z: Fe::ONE, t: x.mul(&y) })
    }

    /// The point written out in 32 bytes: its `y`, and the low bit of its `x` as the top bit.
    fn compress(&self, point: &Point) -> [u8; 32] {
        let back = point.z.invert();
        let x = point.x.mul(&back).to_bytes();
        let mut out = point.y.mul(&back).to_bytes();
        out[31] |= (x[0] & 1) << 7;
        out
    }

    /// The sum of two points. The formula of the curve is the same for two different points and for one added to itself, and it has no point where it fails.
    fn add(&self, one: &Point, other: &Point) -> Point {
        let a = one.y.sub(&one.x).mul(&other.y.sub(&other.x));
        let b = one.y.add(&one.x).mul(&other.y.add(&other.x));
        let c = one.t.mul(&self.two_d).mul(&other.t);
        let d = one.z.add(&one.z).mul(&other.z);
        let (e, f, g, h) = (b.sub(&a), d.sub(&c), d.add(&c), b.add(&a));
        Point { x: e.mul(&f), y: g.mul(&h), z: f.mul(&g), t: e.mul(&h) }
    }

    /// The point `scalar` times `point`, by doubling and adding from the top bit.
    fn times(&self, scalar: &[u8; 32], point: &Point) -> Point {
        let mut out = Point::identity();
        for byte in scalar.iter().rev() {
            for bit in (0..8).rev() {
                out = self.add(&out, &out);
                if (byte >> bit) & 1 == 1 {
                    out = self.add(&out, point);
                }
            }
        }
        out
    }
}

impl Point {
    fn identity() -> Point {
        Point { x: Fe::ZERO, y: Fe::ONE, z: Fe::ONE, t: Fe::ZERO }
    }

    fn negated(&self) -> Point {
        Point { x: self.x.neg(), y: self.y, z: self.z, t: self.t.neg() }
    }
}

/// Whether `signature` is the signature of `message` by the key `public`.
pub fn verify(public: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> bool {
    let mut written = [0u8; 32];
    written.copy_from_slice(&signature[..32]);
    let mut number = [0u8; 32];
    number.copy_from_slice(&signature[32..]);
    if !below_order(&number) {
        return false;
    }
    let Some(curve) = Curve::new() else { return false };
    let Some(key) = curve.decompress(public) else { return false };
    let mut hash = Sha512::new();
    hash.update(written);
    hash.update(public);
    hash.update(message);
    let mut digest = [0u8; 64];
    digest.copy_from_slice(hash.finalize().as_slice());
    let challenge = reduced(&digest);
    // The signature holds when [S]B - [k]A is the point that the signature wrote.
    let left = curve.times(&number, &curve.base);
    let right = curve.times(&challenge, &key);
    let found = curve.add(&left, &right.negated());
    curve.compress(&found) == written
}

#[cfg(test)]
mod tests;
