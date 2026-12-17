//! What the web view does when a site asks it to prove who it is, or shows it a certificate that the system cannot check. The web view hands such a challenge to its delegate, and a delegate that
//! does not answer it makes the system drop it: a staging site behind a password showed its bare 401 page, and a dev server on `https://localhost` with a certificate of its own did not open.
//! What is settled here is the part that needs no sheet and no web view: which of three answers a challenge gets, by the host that asks and the method it names. The sheets are the system's
//! (`macos.rs`, with the words of `dialogs.rs`).

use std::time::{Duration, Instant};

/// How a challenge says that the site is to be answered (`NSURLProtectionSpace.authenticationMethod`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// A name and a password (`NSURLAuthenticationMethodHTTPBasic`).
    Basic,
    /// A name and a password, answered to a challenge of the server (`NSURLAuthenticationMethodHTTPDigest`).
    Digest,
    /// The certificate that the server showed, for the system to check (`NSURLAuthenticationMethodServerTrust`).
    ServerTrust,
    /// Any other: a certificate of the person's own, NTLM, Kerberos, a proxy's own word. The system answers these as it always did.
    Other,
}

impl Method {
    /// The method that the system's name for it says.
    pub fn of(name: &str) -> Method {
        match name {
            "NSURLAuthenticationMethodHTTPBasic" => Method::Basic,
            "NSURLAuthenticationMethodHTTPDigest" => Method::Digest,
            "NSURLAuthenticationMethodServerTrust" => Method::ServerTrust,
            _ => Method::Other,
        }
    }
}

/// What a challenge is answered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    /// The person is asked for a name and a password of this host, in a sheet. They are used for this site and are never written down.
    Ask,
    /// The system answers as it would have with no delegate: a certificate that checks out, a certificate of the person's own, a proxy, every method that is not a password.
    Default,
    /// The certificate is of a server on this computer itself. When the system finds it wrong (a dev server with a certificate that it made for itself) the person is offered to go on to
    /// that host, once; when it checks out the challenge is the system's, as it is for every other host.
    TrustLoopback,
}

/// What a challenge from `host` by `method` is answered with. A certificate that cannot be checked is the person's to override only where the server is the computer's own: for any other
/// host that is exactly what the system refuses a page for.
pub fn reply(host: &str, method: Method) -> Reply {
    match method {
        Method::Basic | Method::Digest => Reply::Ask,
        Method::ServerTrust if is_loopback(host) => Reply::TrustLoopback,
        Method::ServerTrust | Method::Other => Reply::Default,
    }
}

/// Whether `host` is the computer itself: `localhost`, a name under it (`app.localhost`), an address of the loopback (`127.0.0.1` and the rest of `127/8`, `::1`), as the web view names it
/// (an address of the second kind may come in square brackets). Only a name that says it is the computer's own counts: `localhost.example.com` is another computer's, and so is the address of
/// the computer on its network.
pub fn is_loopback(host: &str) -> bool {
    let lower = host.trim().trim_end_matches('.').to_ascii_lowercase();
    let host = lower.strip_prefix('[').and_then(|inside| inside.strip_suffix(']')).unwrap_or(&lower);
    host == "localhost" || host.ends_with(".localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// How long a No to a certificate is also the answer to the next question of the same server. WebKit puts the question twice for one load, the second time at once after the first is answered; a
/// page that is tried again after this is asked again.
pub const REFUSAL_HOLDS: Duration = Duration::from_secs(3);

/// The servers (host and port) of this computer itself that the person said No to a moment ago. A No is the answer of the whole load that asked, and not of its first question only: the second
/// question of the same load finds the No here, so the person is not asked again for what was just refused.
#[derive(Default)]
pub struct Refusals(Vec<(String, Instant)>);

impl Refusals {
    /// Notes that the person said No to `server` at `at`.
    pub fn say_no(&mut self, server: &str, at: Instant) {
        self.0.push((server.to_string(), at));
    }

    /// Whether the person said No to `server` less than `REFUSAL_HOLDS` before `now`. A No that is older is forgotten.
    pub fn holds(&mut self, server: &str, now: Instant) -> bool {
        self.0.retain(|(_, at)| now.saturating_duration_since(*at) < REFUSAL_HOLDS);
        self.0.iter().any(|(was, _)| was == server)
    }

    /// The load is over, however it ended: a try after it is asked again.
    pub fn end_load(&mut self) {
        self.0.clear();
    }
}
