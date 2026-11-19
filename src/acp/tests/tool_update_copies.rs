//! b2714: what the transcript copies each time that an agent tells of a call again. An agent that says the whole of what a command printed in each of its updates
//! (a `rawOutput` of megabytes, told fifty times) had it copied whole for each telling, and `content` and `rawInput` with it (`Transcript::tool_call`), so the
//! program asked the allocator for hundreds of megabytes for one command. What a telling asks for is counted here in bytes (`testkit::alloc::asked_by`), which is
//! the same on every machine where a clock is not.

use super::*;
use crate::testkit::alloc::asked_by;

/// How many times the agent tells of the call.
const TELLINGS: u64 = 50;

/// What a command printed: about `bytes` of lines, each a little different, as a build prints them.
fn printed(bytes: usize) -> String {
    let mut text = String::with_capacity(bytes + 100);
    let mut at = 0;
    while text.len() < bytes {
        text.push_str(&format!("line {at}: the build says something that is about this long\n"));
        at += 1;
    }
    text
}

/// What an agent says of a command that is at work: the whole of what it has printed, in `content` and in `rawOutput`, and what it ran.
fn told(output: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "c1",
        "status": "in_progress",
        "rawInput": {"command": "cargo build --release", "description": "Build it"},
        "content": [{"type": "content", "content": {"type": "text", "text": output}}],
        "rawOutput": output,
    })
}

/// A call that begins, and the transcript that has heard it.
fn begun() -> Transcript {
    let mut transcript = Transcript::default();
    let _ = transcript.tool_call(&call("c1", "Run the build", "execute", "in_progress"));
    transcript
}

#[test]
fn a_call_that_is_told_again_with_the_same_output_is_not_copied_for_each_telling() {
    let output = printed(5 << 20);
    let size = output.len() as u64;
    let update = told(&output);
    let mut transcript = begun();
    let (_, first) = asked_by(|| transcript.tool_call(&update));
    let (_, later) = asked_by(|| {
        for _ in 1..TELLINGS {
            let _ = transcript.tool_call(&update);
        }
    });
    eprintln!(
        "b2714: an output of {size} bytes told {TELLINGS} times: the first telling asked for {first} bytes, the other {} for {later} ({} each)",
        TELLINGS - 1,
        later / (TELLINGS - 1)
    );
    // The first telling holds what it must (one copy of each of the two that the call keeps); a telling that says what is held says nothing new.
    assert!(
        later < 2 * size,
        "{} tellings of the same {size} bytes asked for {later} bytes more: each telling was copied again",
        TELLINGS - 1
    );
}

#[test]
fn a_call_that_is_told_again_with_more_output_each_time_is_measured() {
    // What an agent that says the whole of the output so far does: each telling is longer than the one before it, so what is held changes each time and
    // is held again; this is the measure of that, which a clone that is skipped for a telling that says the same does not touch.
    let step = 100 << 10;
    let mut transcript = begun();
    let mut asked = 0;
    for at in 1..=TELLINGS {
        let output = printed(at as usize * step);
        let update = told(&output);
        asked += asked_by(|| transcript.tool_call(&update)).1;
    }
    let last = TELLINGS as usize * step;
    eprintln!("b2714: an output that grows by {step} bytes to {last} bytes in {TELLINGS} tellings: the transcript asked for {asked} bytes in all");
    assert!(asked > 0);
}
