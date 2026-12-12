//! The twelve failures of Gemini CLI (`twelve_failures.rs` says what each cell holds). Its card has no quirk of failure: what the Gemini API says stands in the message of the error (or in
//! `data.details` under the protocol's own `Internal error`), in the shapes of `error_shapes/google.tsv`. The one real recording that the tree holds of it is the refusal of `session/new`
//! of a program that is signed out (`real_signed_out/gemini-0.72.1.json`). Where the table of Google's has no row for a failure (a rate limit that is not the quota, a window that is
//! too long) the cell uses the row of the provider that has one and says so, and what Gemini CLI itself says over it is owed to a real run.

use super::*;

pub(super) fn cells() -> Vec<Cell> {
    vec![
        Cell {
            n: 1,
            from: "recorded: gemini-0.72.1, session/new refused",
            day: Day::Recorded(&[include_str!("../real_signed_out/gemini-0.72.1.json")]),
        },
        Cell {
            n: 2,
            from: "shape: google signed_out (the key that is not valid)",
            day: Day::Turns(vec![turn(shapes("google", "signed_out"), Gist::SignedOut, Some(Action::SignIn))]),
        },
        Cell {
            n: 3,
            from: "shape: google plan_limit (RESOURCE_EXHAUSTED, which is also what the quota per minute says)",
            day: Day::Turns(vec![turn(shapes("google", "plan_limit"), Gist::PlanLimit, Some(Action::TryAgain))]),
        },
        Cell {
            n: 4,
            from: "shape: openai rate_limit (google's table has none: owed what Gemini CLI says of a rate that is not the quota)",
            day: Day::Turns(vec![turn(shapes("openai", "rate_limit"), Gist::RateLimit, Some(Action::TryAgain))]),
        },
        Cell {
            n: 5,
            from: "shape: google no_model; the engine's own sentence of a model that a start asked for",
            day: Day::Turns(vec![turn(
                all(vec![shapes("google", "no_model"), unoffered("Gemini CLI")]),
                Gist::NoModel,
                Some(Action::SwitchModel),
            )]),
        },
        Cell {
            n: 6,
            from: "shape: socket lost, google busy (503 and 500) and timed_out (504)",
            day: Day::Turns(vec![
                turn(shapes("socket", "lost"), Gist::Lost, Some(Action::TryAgain)),
                turn(shapes("google", "busy"), Gist::Busy, Some(Action::TryAgain)),
                turn(shapes("google", "timed_out"), Gist::TimedOut, Some(Action::TryAgain)),
            ]),
        },
        Cell {
            n: 7,
            from: "shape: openai too_long (google's table has none: owed what Gemini CLI says over its window)",
            day: Day::Turns(vec![turn(shapes("openai", "too_long"), Gist::TooLong, Some(Action::NewThread))]),
        },
        Cell { n: 8, from: "frames: tool_call, tool_call_update failed, then the agent's words and end_turn", day: Day::Tool },
        Cell { n: 9, from: "events: the process ends with each code, and with none", day: Day::Exits },
        Cell { n: 10, from: "frames: not JSON, an unknown method, an answer under no id, a notice without its update", day: Day::Wire },
        Cell { n: 11, from: "frames: initialize with protocolVersion 2, 0 and none", day: Day::Version },
        Cell { n: 12, from: "the Thread's folder removed while it is up; a folder that may not be read", day: Day::Folder },
    ]
}
