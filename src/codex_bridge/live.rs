//! The voice call of Codex itself (its realtime session) on a Thread that the relay already carries: what is known of it, what the relay refuses, and what is only built against a synthetic server.
//!
//! The question is whether a call can be on THIS Thread, with the permissions and tools that Thread already has and the task it is already doing, and the answer has two halves.
//!
//! What the public protocol allows. A realtime session belongs to one Thread of the server (`thread/realtime/*`; experimental, so a connection must opt in to `experimentalApi` when it
//! initializes). `start` makes the connection that asked a listener of the Thread, and a request that the server makes of its clients (a permission, a question of a tool) goes to EVERY listener of
//! the Thread. So a call is on this exact Thread, under its permissions and with its tools, only through the connection that already owns it, which is the adapter's, which is this relay's. A
//! second connection (another client, a helper that speaks to the server by itself) would be a second owner that hears, and may answer, the same permissions, and one is never made. The same holds
//! on the shared server, where other screens may already listen: there the owner cannot be told to be alone, so the Thread of a shared server is not one that a call may be put on. Voice that
//! reaches the Thread does so as the server's own handoff, a turn of that Thread, and never as a second conversation.
//!
//! What the relay lets through. Nothing that begins or feeds a call (`shut`). A `start` that names no transport is a WebSocket, which signs in with an API key (the provider's, the account's, or the
//! one in the environment of a ChatGPT sign-in) and so bills by the token, outside the person's plan; the audio, text and speech that feed a call are of use only to one that was started. The adapter
//! sends none of these (it ignores every `thread/realtime/*` notification and sends no request of that family), and the steering socket is the one door that takes a line from outside the adapter, so
//! both are shut, and a refused request is answered with an error so that no sender waits for it. Ending a call is never refused. A `start` is answered when the server has taken the request and not
//! when the call is up: the call is up at `thread/realtime/started`, and a failure to connect comes after the answer, as an error and a close.
//!
//! What is only built. `tests` holds a synthetic server that speaks the shapes of the public protocol strictly, the negotiation that asks it what a call needs, and the controller of one call, so that
//! busy Threads, permissions that wait, a replaced account, a dropped line, a stop that is answered before or after the server says it closed, stale audio and a quick restart are each known to end in
//! a state that closes the media once and leaves the task and the typed message alone. It is compiled into tests only: nothing in a program that ships can start a call. That the design holds is
//! feasibility at the level of the protocol, and says nothing of a microphone, a speaker, a subscription or what a call costs; those are the six things that `vendors::native_live` asks to be shown.

use serde_json::{json, Value};

/// The realtime requests that begin or feed a call. A call spends the person's plan or credits, and it is these that are shut: ending a call (`thread/realtime/stop`), reading the voices that the
/// server's own build knows (`thread/realtime/listVoices`, which is answered from the build and asks nothing of any account) and reading the history of a Thread (`thread/realtime/list`) are not.
const SPENDING: [&str; 4] = ["thread/realtime/start", "thread/realtime/appendAudio", "thread/realtime/appendText", "thread/realtime/appendSpeech"];

/// What the sender of a refused request is told.
const WHY: &str = "Cursio does not carry the voice call of Codex yet: it stays off until what it costs and where it runs are shown";

/// A line on its way to Codex that asks for a call: `Some` where the relay will not carry it, with the answer for the sender (none for a notification, which has no one to answer to).
pub(super) fn shut(line: &str) -> Option<Option<String>> {
    // Forwarded JSON can escape a slash or a letter in the method name.
    // Skip decoding only if neither spelling can name a voice request.
    if !line.contains("thread/realtime/") && !line.contains('\\') {
        return None;
    }
    let value = serde_json::from_str::<Value>(line).ok()?;
    let method = value.get("method")?.as_str()?;
    SPENDING.contains(&method).then(|| value.get("id").map(|id| json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": WHY}}).to_string()))
}

#[cfg(test)]
mod tests;
