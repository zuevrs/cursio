//! The twelve failures of Claude Code (`twelve_failures.rs` says what each cell holds). Its adapter answers a failed turn with an error whose `data.errorKind` is its own word for the
//! cause (`failure_cause` of the card); what the model's provider says stands in the message, in the shapes of `chat_states/error_shapes/anthropic.tsv`. The one real recording that the
//! tree holds of it is the refusal of the first message of a program that is signed out (`real_signed_out/claude-adapter-0.115.1.json`).

use super::*;

pub(super) fn cells() -> Vec<Cell> {
    vec![
        Cell {
            n: 1,
            from: "recorded: claude-adapter-0.115.1, the first message refused",
            day: Day::Recorded(&[include_str!("../real_signed_out/claude-adapter-0.115.1.json")]),
        },
        Cell {
            n: 2,
            from: "shape: anthropic signed_out; card: errorKind authentication_failed and oauth_org_not_allowed",
            day: Day::Turns(vec![turn(
                all(vec![
                    shapes("anthropic", "signed_out"),
                    with_data("Internal error", json!({"errorKind": "authentication_failed"})),
                    with_data("Internal error", json!({"errorKind": "oauth_org_not_allowed"})),
                ]),
                Gist::SignedOut,
                Some(Action::SignIn),
            )]),
        },
        Cell {
            n: 3,
            from: "shape: anthropic plan_limit; card: errorKind billing_error and account_on_hold; its own line of a spent limit",
            day: Day::Turns(vec![
                turn(
                    all(vec![
                        shapes("anthropic", "plan_limit"),
                        with_data("Internal error", json!({"errorKind": "billing_error"})),
                        with_data("Internal error", json!({"errorKind": "account_on_hold"})),
                    ]),
                    Gist::PlanLimit,
                    Some(Action::TryAgain),
                ),
                turn(
                    with_data("You've hit your limit · resets 4pm", json!({"errorKind": "rate_limit"})),
                    Gist::Limit,
                    Some(Action::TryAgain),
                ),
            ]),
        },
        Cell {
            n: 4,
            from: "shape: anthropic rate_limit; card: errorKind rate_limit",
            day: Day::Turns(vec![turn(
                all(vec![shapes("anthropic", "rate_limit"), with_data("Internal error", json!({"errorKind": "rate_limit"}))]),
                Gist::RateLimit,
                Some(Action::TryAgain),
            )]),
        },
        Cell {
            n: 5,
            from: "shape: anthropic no_model; card: errorKind model_not_found; the engine's own sentence of a model that a start asked for",
            day: Day::Turns(vec![turn(
                all(vec![
                    shapes("anthropic", "no_model"),
                    with_data("Internal error", json!({"errorKind": "model_not_found"})),
                    unoffered("Claude Code"),
                ]),
                Gist::NoModel,
                Some(Action::SwitchModel),
            )]),
        },
        Cell {
            n: 6,
            from: "shape: socket lost, anthropic busy and timed_out; card: errorKind overloaded and server_error",
            day: Day::Turns(vec![
                turn(shapes("socket", "lost"), Gist::Lost, Some(Action::TryAgain)),
                turn(
                    all(vec![
                        shapes("anthropic", "busy"),
                        with_data("Internal error", json!({"errorKind": "overloaded"})),
                        with_data("Internal error", json!({"errorKind": "server_error"})),
                    ]),
                    Gist::Busy,
                    Some(Action::TryAgain),
                ),
                turn(shapes("anthropic", "timed_out"), Gist::TimedOut, Some(Action::TryAgain)),
            ]),
        },
        Cell {
            n: 7,
            from: "shape: anthropic too_long; card: errorKind invalid_request with the adapter's own sentence",
            day: Day::Turns(vec![turn(
                all(vec![shapes("anthropic", "too_long"), with_data("Prompt is too long", json!({"errorKind": "invalid_request"}))]),
                Gist::TooLong,
                Some(Action::NewThread),
            )]),
        },
        Cell { n: 8, from: "frames: tool_call, tool_call_update failed, then the agent's words and end_turn", day: Day::Tool },
        Cell { n: 9, from: "events: the process ends with each code, and with none", day: Day::Exits },
        Cell { n: 10, from: "frames: not JSON, an unknown method, an answer under no id, a notice without its update", day: Day::Wire },
        Cell { n: 11, from: "frames: initialize with protocolVersion 2, 0 and none", day: Day::Version },
        Cell { n: 12, from: "the Thread's folder removed while it is up", day: Day::Folder },
    ]
}
