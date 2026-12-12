//! The twelve failures of Cursor Agent (`twelve_failures.rs` says what each cell holds). Its program says a failure as a reply (`failure_said_as_answer` of the card: `Please sign in to continue`,
//! `Upgrade your plan to continue`, `Add a payment method to continue`, `Error: ...`) and ends the turn well, or answers the request with an error whose message carries the lead
//! of the engine and the sentence or the `ConnectError: [code]` of its service (`error_shapes/cursor.tsv`). The tree holds no recording of its own program signed out: the card of
//! the sign-in is made from the way that its dialect lists (`cursor_login`, `auth.rs`), and what its program says over a window, a model or a connection is owed to a real run. Nothing
//! here reads the person's own login: a stand-in says every line.

use super::*;

pub(super) fn cells() -> Vec<Cell> {
    vec![
        Cell {
            n: 1,
            from: "stand-in: initialize lists the way cursor_login, session/new refused with Authentication required (no recording of its own program)",
            day: Day::WantsSignIn(&[("cursor_login", "Cursor Login")]),
        },
        Cell {
            n: 2,
            from: "shape: cursor signed_out; card: the reply Please sign in to continue; the ConnectError of its service as an error and as an Error: reply",
            day: Day::Turns(vec![turn(
                all(vec![
                    shapes("cursor", "signed_out"),
                    answered("Please sign in to continue"),
                    answered("Please sign in to continue."),
                    answered("Error: ConnectError: [unauthenticated] Error"),
                ]),
                Gist::SignedOut,
                Some(Action::SignIn),
            )]),
        },
        Cell {
            n: 3,
            from: "shape: cursor plan_limit; card: the replies Upgrade your plan to continue and Add a payment method to continue",
            day: Day::Turns(vec![turn(
                all(vec![
                    shapes("cursor", "plan_limit"),
                    answered("Upgrade your plan to continue"),
                    answered("Add a payment method to continue"),
                ]),
                Gist::PlanLimit,
                Some(Action::TryAgain),
            )]),
        },
        Cell {
            n: 4,
            from: "shape: cursor rate_limit, as an error and as an Error: reply",
            day: Day::Turns(vec![turn(
                all(vec![shapes("cursor", "rate_limit"), answered("Error: ConnectError: [resource_exhausted] Error")]),
                Gist::RateLimit,
                Some(Action::TryAgain),
            )]),
        },
        Cell {
            n: 5,
            from: "shape: no_model of every provider that its models come from; the engine's own sentence of a model that a start asked for",
            day: Day::Turns(vec![turn(all(vec![any("no_model"), unoffered("Cursor Agent")]), Gist::NoModel, Some(Action::SwitchModel))]),
        },
        Cell {
            n: 6,
            from: "shape: socket lost and timed_out and no_address, cursor busy; its busy sentence as an Error: reply",
            day: Day::Turns(vec![
                turn(shapes("socket", "lost"), Gist::Lost, Some(Action::TryAgain)),
                turn(
                    all(vec![shapes("cursor", "busy"), answered("Error: [unavailable] the model service did not answer")]),
                    Gist::Busy,
                    Some(Action::TryAgain),
                ),
                turn(shapes("socket", "timed_out"), Gist::TimedOut, Some(Action::TryAgain)),
                turn(shapes("socket", "no_address"), Gist::NoAddress, Some(Action::TryAgain)),
            ]),
        },
        Cell {
            n: 7,
            from: "shape: too_long of every provider that its models come from (owed: what its own program says over a window)",
            day: Day::Turns(vec![turn(any("too_long"), Gist::TooLong, Some(Action::NewThread))]),
        },
        Cell { n: 8, from: "frames: tool_call, tool_call_update failed, then the agent's words and end_turn", day: Day::Tool },
        Cell { n: 9, from: "events: the process ends with each code, and with none", day: Day::Exits },
        Cell { n: 10, from: "frames: not JSON, an unknown method, an answer under no id, a notice without its update", day: Day::Wire },
        Cell { n: 11, from: "frames: initialize with protocolVersion 2, 0 and none", day: Day::Version },
        Cell { n: 12, from: "the Thread's folder removed while it is up; a folder that may not be read", day: Day::Folder },
    ]
}
