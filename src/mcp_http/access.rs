//! Who may use the door (`fix102_security_inbound`, in the words of that census: a socket is a door, and a door asks who knocks).
//!
//! A program on this computer can reach any port on the loopback address, so the address keeps nobody out. The door asks three things of
//! each request, in this order, and answers the first that fails and nothing else:
//!
//! 1. The name it was made to: `Host` is exactly `127.0.0.1:PORT`. A page in a browser that was talked into asking for this port under a name
//!    of its own (a rebinding of the name to this address) says another name, and is refused.
//! 2. Where it comes from: a request with an `Origin` header at all is a page's, and the agent's client sends none. Refused, whatever it says.
//! 3. The key: `Authorization: Bearer KEY`, the 32 random bytes that this door made for this Thread and gave to the agent in the request that
//!    began the session, compared in the same time for any word of the same length. Nothing is said of what was wrong with it.

use super::wire::{Has, Head};

/// How many random bytes a key has.
const BYTES: usize = 32;

/// The key of one door: 32 random bytes of the system's, in hex. It is never written to a file, a log or a line of a person's (its `Debug`
/// says nothing of it); the one place that reads it out is the request that gives it to the agent (`Key::reveal`).
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Key(String);

impl Key {
    /// A new key from the system's random numbers, or none where the system gives none: a door that cannot have a key is not opened.
    pub(super) fn make() -> Option<Key> {
        use std::io::Read as _;
        let mut bytes = [0_u8; BYTES];
        std::fs::File::open("/dev/urandom").ok()?.read_exact(&mut bytes).ok()?;
        Some(Key::of(bytes))
    }

    /// The key that these bytes are.
    pub(super) fn of(bytes: [u8; BYTES]) -> Key {
        Key(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }

    /// The words of the key, for the request that hands it to the agent and for nothing else.
    pub(super) fn reveal(&self) -> &str {
        &self.0
    }

    /// Whether `word` is this key, taking the same time for any word of the same length (what differs is not found by how soon the answer comes).
    pub(super) fn is(&self, word: &str) -> bool {
        let (key, word) = (self.0.as_bytes(), word.as_bytes());
        key.len() == word.len() && key.iter().zip(word).fold(0_u8, |difference, (a, b)| difference | (a ^ b)) == 0
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Key(..)")
    }
}

/// What the door says of a request before it looks at what it asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    /// It may go on.
    Let,
    /// The name or the origin is not the agent's client's: 403.
    Forbidden,
    /// The key is missing or wrong: 401.
    Unauthorized,
}

/// What a door lets in.
pub(super) struct Access {
    key: Key,
    /// What `Host` must be, whole: the loopback address and the door's port.
    host: String,
}

impl Access {
    pub(super) fn new(key: Key, port: u16) -> Access {
        Access { key, host: format!("127.0.0.1:{port}") }
    }

    pub(super) fn key(&self) -> &Key {
        &self.key
    }

    /// The first of the three questions that a request fails, in the order they are asked.
    pub(super) fn judge(&self, head: &Head) -> Verdict {
        match head.header("host") {
            Has::One(host) if host == self.host => {}
            _ => return Verdict::Forbidden,
        }
        // Any `Origin`, an empty one and `null` too: the client of an agent is no page.
        if head.header("origin") != Has::No {
            return Verdict::Forbidden;
        }
        match head.header("authorization") {
            Has::One(value) if self.bears(value) => Verdict::Let,
            _ => Verdict::Unauthorized,
        }
    }

    /// Whether `value` is `Bearer ` and this door's key. The word `Bearer` is the scheme's and has no case; the key has.
    fn bears(&self, value: &str) -> bool {
        let Some((scheme, word)) = value.split_once(' ') else { return false };
        // The key is checked even when the scheme is not, so that both answers take the same time.
        let key = self.key.is(word);
        scheme.eq_ignore_ascii_case("bearer") && key
    }
}
