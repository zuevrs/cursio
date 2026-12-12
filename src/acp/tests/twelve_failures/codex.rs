//! The twelve failures of Codex (`twelve_failures.rs` says what each cell holds). Its adapter passes the library's own error to the Thread with `data.codexErrorInfo` (the card reads the cause
//! off it, `failure_cause`), and the client of the library words a refusal of its provider as ONE line (`unexpected status 401 Unauthorized: ..., url: ...`) that the adapter says as its
//! answer and then ends the turn well with (`failure_in_answer`). The one real recording that the tree holds of it is the refusal of `session/new` of a program that is signed out
//! (`real_signed_out/codex-adapter-2.13.0.json`); every other frame is made in the shape of the card's dialect and of `error_shapes/codex.tsv`, and what the library says over its window,
//! its demand and its connection is from its public source, owed to a real run.

use super::*;

/// The address that the client of the library says at the end of a refusal.
const ADDRESS: &str = "https://api.openai.com/v1/responses";

/// The refusal of the provider with `status` and `reason`, whose body is `body`, as the client words it and the adapter says it as the answer of the turn.
fn refusal(status: u16, reason: &str, body: &str) -> Vec<Sent> {
    answered(&format!("unexpected status {status} {reason}: {body}, url: {ADDRESS}, request id: req_5a1b2c3d4e5f"))
}

/// Each row of `topic` for `cause` as the body of a refusal with `status` and `reason`.
fn refusals(status: u16, reason: &str, topic: &str, cause: &str) -> Vec<Sent> {
    all(rows_of(topic, cause).iter().map(|body| refusal(status, reason, &body.replace('\n', " "))).collect())
}

pub(super) fn cells() -> Vec<Cell> {
    vec![
        Cell {
            n: 1,
            from: "recorded: codex-adapter-2.13.0, session/new refused",
            day: Day::Recorded(&[include_str!("../real_signed_out/codex-adapter-2.13.0.json")]),
        },
        Cell {
            n: 2,
            from: "shape: codex signed_out; card: codexErrorInfo unauthorized; the 401 line of the client as the answer",
            day: Day::Turns(vec![turn(
                all(vec![
                    shapes("codex", "signed_out"),
                    shapes_with("codex", "signed_out", json!({"codexErrorInfo": "unauthorized"})),
                    refusal(401, "Unauthorized", "Missing bearer or basic authentication in header"),
                ]),
                Gist::SignedOut,
                Some(Action::SignIn),
            )]),
        },
        Cell {
            n: 3,
            from: "shape: codex plan_limit; card: codexErrorInfo usageLimitExceeded; the 402 and the spent 403 lines as the answer",
            day: Day::Turns(vec![turn(
                all(vec![
                    shapes("codex", "plan_limit"),
                    shapes_with("codex", "plan_limit", json!({"codexErrorInfo": "usageLimitExceeded"})),
                    with_data("Quota exceeded. Check your plan and billing details.", json!({"codexErrorInfo": "usageLimitExceeded"})),
                    refusal(402, "Payment Required", "insufficient_quota"),
                    refusal(403, "Forbidden", "You exceeded your current quota, please check your plan and billing details."),
                ]),
                Gist::PlanLimit,
                Some(Action::TryAgain),
            )]),
        },
        Cell {
            n: 4,
            from: "shape: codex rate_limit; the 429 line of the client as the answer",
            day: Day::Turns(vec![turn(
                all(vec![
                    shapes("codex", "rate_limit"),
                    refusal(
                        429,
                        "Too Many Requests",
                        "Rate limit reached for gpt-5-codex in organization org-abc on tokens per min (TPM): Limit 30000, Used 28000, Requested 4000. Please try again in 6s.",
                    ),
                ]),
                Gist::RateLimit,
                Some(Action::TryAgain),
            )]),
        },
        Cell {
            n: 5,
            from: "shape: openai no_model, as an error and as the body of the 404 line; card: codexErrorInfo badRequest; the engine's own sentence of a model that a start asked for",
            day: Day::Turns(vec![turn(
                all(vec![
                    shapes("openai", "no_model"),
                    shapes_with("openai", "no_model", json!({"codexErrorInfo": "badRequest"})),
                    refusals(404, "Not Found", "openai", "no_model"),
                    unoffered("Codex"),
                ]),
                Gist::NoModel,
                Some(Action::SwitchModel),
            )]),
        },
        Cell {
            n: 6,
            from: "shape: codex lost, socket lost and timed_out, openai busy; card: codexErrorInfo httpConnectionFailed, responseStreamDisconnected, serverOverloaded, internalServerError; the 502 and 503 lines as the answer",
            day: Day::Turns(vec![
                turn(
                    all(vec![
                        shapes("codex", "lost"),
                        shapes("socket", "lost"),
                        with_data(
                            "Connection failed: error sending request for url (https://chatgpt.com/backend-api/codex/responses)",
                            json!({"codexErrorInfo": {"httpConnectionFailed": {"httpStatusCode": null}}}),
                        ),
                        with_data(
                            "stream disconnected before completion: stream closed before response.completed",
                            json!({"codexErrorInfo": "responseStreamDisconnected"}),
                        ),
                    ]),
                    Gist::Lost,
                    Some(Action::TryAgain),
                ),
                turn(
                    all(vec![
                        shapes("openai", "busy"),
                        with_data("We're currently experiencing high demand, which may cause temporary errors.", json!({"codexErrorInfo": "internalServerError"})),
                        with_data("Selected model is at capacity. Please try a different model.", json!({"codexErrorInfo": "serverOverloaded"})),
                        refusal(503, "Service Unavailable", "upstream connect error or disconnect/reset before headers"),
                        refusal(502, "Bad Gateway", "bad gateway"),
                    ]),
                    Gist::Busy,
                    Some(Action::TryAgain),
                ),
                turn(shapes("socket", "timed_out"), Gist::TimedOut, Some(Action::TryAgain)),
            ]),
        },
        Cell {
            n: 7,
            from: "shape: openai too_long, as an error and as the body of the 400 line; card: codexErrorInfo contextWindowExceeded with the library's own sentence",
            day: Day::Turns(vec![turn(
                all(vec![
                    shapes("openai", "too_long"),
                    with_data(
                        "Codex ran out of room in the model's context window. Start a new thread or clear earlier history before retrying.",
                        json!({"codexErrorInfo": "contextWindowExceeded"}),
                    ),
                    refusals(400, "Bad Request", "openai", "too_long"),
                ]),
                Gist::TooLong,
                Some(Action::NewThread),
            )]),
        },
        Cell { n: 8, from: "frames: tool_call, tool_call_update failed, then the agent's words and end_turn", day: Day::Tool },
        Cell { n: 9, from: "events: the process ends with each code, and with none", day: Day::Exits },
        Cell { n: 10, from: "frames: not JSON, an unknown method, an answer under no id, a notice without its update", day: Day::Wire },
        Cell { n: 11, from: "frames: initialize with protocolVersion 2, 0 and none", day: Day::Version },
        Cell { n: 12, from: "the Thread's folder removed while it is up; a folder that may not be read", day: Day::Folder },
    ]
}
