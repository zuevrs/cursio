//! The twelve failures of Grok (`twelve_failures.rs` says what each cell holds). Its card has no quirk of failure: what the xAI API says stands in the message of the error (or in
//! `data.details` under the protocol's own `Internal error`), in the shapes of `error_shapes/xai.tsv` (a body whose `code` is a sentence and whose `error` is a string). The one real
//! recording that the tree holds of it is the refusal of `session/new` of a program that is signed out (`real_signed_out/grok-1.0.106.json`). Where the table of xAI's has no row for a
//! failure (a busy service, a window that is too long) the cell uses the row of the provider that has one and says so, and what Grok itself says over it is owed to a real run.

use super::*;

pub(super) fn cells() -> Vec<Cell> {
    vec![
        Cell {
            n: 1,
            from: "recorded: grok-1.0.106, session/new refused",
            day: Day::Recorded(&[include_str!("../real_signed_out/grok-1.0.106.json")]),
        },
        Cell {
            n: 2,
            from: "shape: xai signed_out (the key that is not right)",
            day: Day::Turns(vec![turn(shapes("xai", "signed_out"), Gist::SignedOut, Some(Action::SignIn))]),
        },
        Cell {
            n: 3,
            from: "shape: xai plan_limit (the credits or the monthly limit spent)",
            day: Day::Turns(vec![turn(shapes("xai", "plan_limit"), Gist::PlanLimit, Some(Action::TryAgain))]),
        },
        Cell {
            n: 4,
            from: "shape: xai rate_limit",
            day: Day::Turns(vec![turn(shapes("xai", "rate_limit"), Gist::RateLimit, Some(Action::TryAgain))]),
        },
        Cell {
            n: 5,
            from: "shape: xai no_model; the engine's own sentence of a model that a start asked for",
            day: Day::Turns(vec![turn(all(vec![shapes("xai", "no_model"), unoffered("Grok")]), Gist::NoModel, Some(Action::SwitchModel))]),
        },
        Cell {
            n: 6,
            from: "shape: socket lost and timed_out, openai busy (xai's table has none: owed what Grok says of a busy service)",
            day: Day::Turns(vec![
                turn(shapes("socket", "lost"), Gist::Lost, Some(Action::TryAgain)),
                turn(shapes("openai", "busy"), Gist::Busy, Some(Action::TryAgain)),
                turn(shapes("socket", "timed_out"), Gist::TimedOut, Some(Action::TryAgain)),
            ]),
        },
        Cell {
            n: 7,
            from: "shape: openai too_long (xai's table has none: owed what Grok says over its window)",
            day: Day::Turns(vec![turn(shapes("openai", "too_long"), Gist::TooLong, Some(Action::NewThread))]),
        },
        Cell { n: 8, from: "frames: tool_call, tool_call_update failed, then the agent's words and end_turn", day: Day::Tool },
        Cell { n: 9, from: "events: the process ends with each code, and with none", day: Day::Exits },
        Cell { n: 10, from: "frames: not JSON, an unknown method, an answer under no id, a notice without its update", day: Day::Wire },
        Cell { n: 11, from: "frames: initialize with protocolVersion 2, 0 and none", day: Day::Version },
        Cell { n: 12, from: "the Thread's folder removed while it is up; a folder that may not be read", day: Day::Folder },
    ]
}
