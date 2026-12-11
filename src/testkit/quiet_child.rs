//! A harmless program that stays alive until the test ends it: the stand-in for another person's program when a test asks about a process that is not Cursio's.

use std::process::{Child, Command, Stdio};

/// A `sleep` with no input or output that lives a minute at most. Whoever takes it ends it (`kill`, then `wait`).
pub fn quiet_child() -> Child {
    Command::new("sleep").arg("60").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("a stand-in program")
}
