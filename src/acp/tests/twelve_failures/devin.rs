//! The twelve failures of Devin (`twelve_failures.rs` says what each cell holds). Its card has no quirk of failure, and the models that it runs are those of several providers, so what a
//! failed turn says is the body of the provider whose model it was (`ANY`). The two real recordings that the tree holds of it are a refusal of `session/new` of a program that is signed out
//! (`devin-3000.14.30821.json`) and a program that opens the session and refuses the first message (`devin-3000.16.16.json`). What Devin itself says over a window, a busy service or
//! a rate is owed to a real run.

use super::*;

pub(super) fn cells() -> Vec<Cell> {
    vec![
        Cell {
            n: 1,
            from: "recorded: devin-3000.14.30821 (session/new refused) and devin-3000.16.16 (the first message refused)",
            day: Day::Recorded(&[
                include_str!("../real_signed_out/devin-3000.14.30821.json"),
                include_str!("../real_signed_out/devin-3000.16.16.json"),
            ]),
        },
        Cell {
            n: 2,
            from: "shape: signed_out of every provider whose model it may run",
            day: Day::Turns(vec![turn(any("signed_out"), Gist::SignedOut, Some(Action::SignIn))]),
        },
        Cell {
            n: 3,
            from: "shape: plan_limit of every provider whose model it may run",
            day: Day::Turns(vec![turn(any("plan_limit"), Gist::PlanLimit, Some(Action::TryAgain))]),
        },
        Cell {
            n: 4,
            from: "shape: rate_limit of every provider whose model it may run",
            day: Day::Turns(vec![turn(any("rate_limit"), Gist::RateLimit, Some(Action::TryAgain))]),
        },
        Cell {
            n: 5,
            from: "shape: no_model of every provider whose model it may run; the engine's own sentence of a model that a start asked for; its own No allowed model available",
            day: Day::Turns(vec![
                turn(all(vec![any("no_model"), unoffered("Devin")]), Gist::NoModel, Some(Action::SwitchModel)),
                turn(with_data("No allowed model available", json!({})), Gist::NoAllowedModel, Some(Action::SignIn)),
            ]),
        },
        Cell {
            n: 6,
            from: "shape: socket lost and timed_out, busy of every provider whose model it may run",
            day: Day::Turns(vec![
                turn(shapes("socket", "lost"), Gist::Lost, Some(Action::TryAgain)),
                turn(any("busy"), Gist::Busy, Some(Action::TryAgain)),
                turn(shapes("socket", "timed_out"), Gist::TimedOut, Some(Action::TryAgain)),
            ]),
        },
        Cell {
            n: 7,
            from: "shape: too_long of every provider whose model it may run",
            day: Day::Turns(vec![turn(any("too_long"), Gist::TooLong, Some(Action::NewThread))]),
        },
        Cell { n: 8, from: "frames: tool_call, tool_call_update failed, then the agent's words and end_turn", day: Day::Tool },
        Cell { n: 9, from: "events: the process ends with each code, and with none", day: Day::Exits },
        Cell { n: 10, from: "frames: not JSON, an unknown method, an answer under no id, a notice without its update", day: Day::Wire },
        Cell { n: 11, from: "frames: initialize with protocolVersion 2, 0 and none", day: Day::Version },
        Cell { n: 12, from: "the Thread's folder removed while it is up; a folder that may not be read", day: Day::Folder },
    ]
}
