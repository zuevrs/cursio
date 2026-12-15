//! The tests of `errors_form`: the shapes that real agents and providers say, a file of them for each topic (`error_shapes/`, each row a cause and what was
//! said), a neighbour of the same family beside each row of the table of causes, the forms of a status and of the id of a request, the bodies of JSON, and
//! the properties that hold whatever is said: over garbage and over every cut of every real shape the line is one calm sentence of the table, and what was
//! said is whole behind `more`. A new member of a class is a row of a table here, and not a test of its own.

use super::errors_form::{Cause, OWN, ROWS, cause_of, limit_kind, parts_of, request_id_of, say, status_in};
use super::*;
use crate::testkit::hostile;

const NOW: i64 = 1_760_000_000;

// ---- the fixtures: a file for each topic

const TOPICS: [(&str, &str); 15] = [
    ("anthropic", include_str!("error_shapes/anthropic.tsv")),
    ("openai", include_str!("error_shapes/openai.tsv")),
    ("deepseek", include_str!("error_shapes/deepseek.tsv")),
    ("google", include_str!("error_shapes/google.tsv")),
    ("xai", include_str!("error_shapes/xai.tsv")),
    ("moonshot", include_str!("error_shapes/moonshot.tsv")),
    ("zai", include_str!("error_shapes/zai.tsv")),
    ("openrouter", include_str!("error_shapes/openrouter.tsv")),
    ("cursor", include_str!("error_shapes/cursor.tsv")),
    ("codex", include_str!("error_shapes/codex.tsv")),
    ("local_router", include_str!("error_shapes/local_router.tsv")),
    ("socket", include_str!("error_shapes/socket.tsv")),
    ("ssh", include_str!("error_shapes/ssh.tsv")),
    ("engine", include_str!("error_shapes/engine.tsv")),
    ("opencode", include_str!("error_shapes/opencode.tsv")),
];

/// One row of a fixture: the topic, the cause that it must be told as, and what was said.
struct Shape {
    topic: &'static str,
    cause: &'static str,
    said: String,
}

fn shapes() -> Vec<Shape> {
    let mut out = Vec::new();
    for (topic, rows) in TOPICS {
        for (at, line) in rows.lines().enumerate() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (cause, said) = line.split_once('\t').unwrap_or_else(|| panic!("{topic}:{}: a row is a cause, a tab and what was said", at + 1));
            out.push(Shape { topic, cause, said: said.replace("<NL>", "\n") });
        }
    }
    out
}

/// The names that the fixtures give the causes, and for the two limits which one it is.
const CAUSES: [(&str, Cause, Option<LimitKind>); 31] = [
    ("no_reason", Cause::NoReason, None),
    ("told", Cause::Told, None),
    ("did_not_start", Cause::DidNotStart, None),
    ("no_answer", Cause::NoAnswer, None),
    ("provider_refused", Cause::ProviderRefused, None),
    ("account_refused", Cause::AccountRefused, None),
    ("silent_note", Cause::SilentNote, None),
    ("declined", Cause::Declined, None),
    ("no_model", Cause::NoModel, None),
    ("no_allowed_model", Cause::NoAllowedModel, None),
    ("rate_limit", Cause::Limit, Some(LimitKind::Rate)),
    ("plan_limit", Cause::Limit, Some(LimitKind::Plan)),
    ("no_balance", Cause::NoBalance, None),
    ("signing_in_failed", Cause::SigningInFailed, None),
    ("proxy_sign_in", Cause::ProxySignIn, None),
    ("proxy_blocked", Cause::ProxyBlocked, None),
    ("signed_out", Cause::SignedOut, None),
    ("no_access", Cause::NoAccess, None),
    ("too_long", Cause::TooLong, None),
    ("disk_full", Cause::DiskFull, None),
    ("in_use", Cause::InUse, None),
    ("session_gone", Cause::SessionGone, None),
    ("not_loaded", Cause::NotLoaded, None),
    ("timed_out", Cause::TimedOut, None),
    ("no_address", Cause::NoAddress, None),
    ("not_verified", Cause::NotVerified, None),
    ("region", Cause::Region, None),
    ("lost", Cause::Lost, None),
    ("busy", Cause::Busy, None),
    ("refused", Cause::Refused, None),
    ("unknown", Cause::Unknown, None),
];

fn cause_named(name: &str) -> (Cause, Option<LimitKind>) {
    CAUSES.iter().find(|(named, ..)| *named == name).map(|&(_, cause, kind)| (cause, kind)).unwrap_or_else(|| panic!("no cause is named {name}"))
}

/// What each cause says as its line and as its button, as a person reads them. The line of a limit has a wait or a hint after it, and the line of the
/// engine's own sentence is that sentence. (`too_long` is not in it: the word of its button was pinned here and is the one that carries the summary now, b3401; the
/// shapes below check what that cause is told as and what it offers.)
const SAYS: [(&str, &str, &str); 21] = [
    ("no_reason", "The agent gave no reason", "Try again"),
    ("declined", "The agent declined to answer", "Try again"),
    ("no_model", "This model is not available", "Switch model"),
    ("no_allowed_model", "The agent has no model it may use. Open its own screen to pick one or sign in", "Sign in"),
    ("no_balance", "The model's provider has no balance left", "Switch model"),
    ("signing_in_failed", "Signing in failed", "Sign in"),
    ("signed_out", "You are not signed in", "Sign in"),
    ("no_access", "This account has no access to the model", "Switch model"),
    ("in_use", "Another program has this Thread open", "Try again"),
    ("session_gone", "The agent no longer has the earlier messages", "Try again"),
    ("not_loaded", "The agent could not load the earlier messages", "Try again"),
    ("timed_out", "The service did not answer in time", "Try again"),
    ("no_answer", "The agent did not answer in time", "Try again"),
    ("no_address", "The address of the service was not found", "Try again"),
    ("not_verified", "The certificate of the service was not accepted", "Try again"),
    ("region", "The service is not available from this country or network", "Try again"),
    ("lost", "The connection was lost", "Try again"),
    ("busy", "The service is busy", "Try again"),
    ("refused", "The request was refused", "Try again"),
    ("unknown", "The agent stopped with an error", "Try again"),
    ("rate_limit", "Rate limit reached. Try again later", "Try again"),
];

/// Whether `line` is a calm sentence: one line, short, and none of what a person should not read as the line of a failure (the name of a code, a number, a
/// brace, an id, a status). `Err` says which.
fn calm(line: &str) -> Result<(), String> {
    let words: Vec<&str> = line.split(|ch: char| !ch.is_ascii_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let status = words.iter().any(|word| word.len() == 3 && word.parse::<u16>().is_ok_and(|code| (400..=599).contains(&code)));
    let lower = line.to_ascii_lowercase();
    let first = line.chars().next();
    let last = line.chars().last();
    let faults = [
        (line.is_empty(), "is empty"),
        (line.contains('\n'), "is more than one line"),
        (line.chars().count() > MOST_LINE, "is longer than the most"),
        (["internal error", "api error", "error:", "could not", "cannot"].iter().any(|open| lower.starts_with(open)), "opens with a code or a refusal to say"),
        (first.is_some_and(|ch| ch.is_ascii_digit() || matches!(ch, '{' | '[' | '(' | '"' | '\'' | '<')), "opens with a number or a mark"),
        (line.contains('{') || line.contains('}'), "holds a brace"),
        (lower.contains("request_id") || lower.contains("req_"), "holds the id of a request"),
        (status, "holds a status"),
        (last.is_some_and(|ch| !ch.is_alphanumeric() && ch != '\u{2026}'), "ends in a mark"),
        (line.ends_with(" \u{2026}"), "ends in a cut after a space"),
    ];
    match faults.iter().find(|(is, _)| *is) {
        Some((_, why)) => Err((*why).to_string()),
        None => Ok(()),
    }
}

/// Whether `line` is one that the table can say: the line of a cause, a limit's (with its wait), or the engine's own sentence whole.
fn is_a_line_of_the_table(line: &str) -> bool {
    let fixed = SAYS.iter().any(|(_, text, _)| *text == line) || line == Cause::TooLong.line(&parts_of(""));
    let limit = [words::RATE_LIMIT, words::PLAN_LIMIT].iter().any(|head| line == *head || line.starts_with(&format!("{head}. ")));
    let lower = line.to_ascii_lowercase();
    let own = OWN.iter().any(|own| lower.starts_with(own.lead) && lower.ends_with(own.end) && lower.len() >= own.lead.len() + own.end.len());
    fixed || limit || own
}

/// What a failure is told as, with the program's own prefix that the engine puts in front of it, and everything that must hold of it whatever was said.
fn told(said: &str) -> Plain {
    let raw = format!("it failed: {said}");
    let plain = plain_error_for(&raw, None, None, NOW);
    if let Err(why) = calm(&plain.line) {
        panic!("the line {why}: {:?} for {said:?}", plain.line);
    }
    assert!(is_a_line_of_the_table(&plain.line), "{:?} is no line of the table, for {said:?}", plain.line);
    let whole = clean_error_words(&raw);
    let is_its_own = plain.line.eq_ignore_ascii_case(whole.trim_end_matches('.'));
    assert!(plain.details == whole || (is_its_own && plain.details.is_empty()), "what was said is whole behind more: {:?} for {said:?}", plain.details);
    plain
}

// ---- real shapes

#[test]
fn the_table_has_the_real_shapes_of_many_providers_and_each_is_told_as_its_cause() {
    let shapes = shapes();
    let mut topics: Vec<&str> = shapes.iter().map(|shape| shape.topic).collect();
    topics.dedup();
    assert!(shapes.len() >= 40, "{} shapes", shapes.len());
    assert!(topics.len() >= 12, "{topics:?}");
    for shape in &shapes {
        let (cause, kind) = cause_named(shape.cause);
        let parts = parts_of(&shape.said);
        let context = format!("{}: {:?}", shape.topic, shape.said);
        assert_eq!(cause_of(&parts), cause, "{context}");
        if let Some(kind) = kind {
            assert_eq!(limit_kind(&parts), kind, "{context}");
        }
        let plain = told(&shape.said);
        let (_, line, button) = SAYS.iter().find(|(name, ..)| *name == shape.cause || (cause == Cause::Limit && *name == "rate_limit")).copied().unwrap_or((shape.cause, "", ""));
        match cause {
            Cause::Told => {
                assert!(plain.line.eq_ignore_ascii_case(&shape.said), "{context}: {:?}", plain.line);
                assert!(plain.details.is_empty(), "{context}: the engine's sentence is all it says");
                assert_eq!(plain.action, Some(Action::TryAgain), "{context}");
            }
            Cause::Limit => {
                let head = if kind == Some(LimitKind::Plan) { words::PLAN_LIMIT } else { words::RATE_LIMIT };
                assert!(plain.line.starts_with(head), "{context}: {:?}", plain.line);
                assert_eq!(plain.action, Some(Action::TryAgain), "{context}: no account and no agent to go on with");
            }
            Cause::TooLong => {
                assert_eq!(plain.line, Cause::TooLong.line(&parts_of("")), "{context}");
                assert_eq!(plain.action, Some(Action::NewThread), "{context}: a new Thread, with the summary");
            }
            _ => {
                assert_eq!(plain.line, line, "{context}");
                assert_eq!(plain.action.as_ref().map(|action| action.label().to_string()), Some(button.to_string()), "{context}");
            }
        }
        assert_eq!(plain.also, None, "{context}");
    }
}

/// The two ways that a model is said not to be there that no provider writes: the agent's own (`Model 'x' not found`) and the engine's, which it writes of the model that a start asked
/// for once the agent's list of models was read (`acp::engine`), with that list after the words. Each is the cause that a model is not there, with the button that opens the models, and
/// the same sentence of a mode or of an effort that is not offered is no model's.
#[test]
fn a_model_that_is_not_there_is_told_so_in_the_agents_own_sentence_and_in_the_engines_and_the_button_is_the_models() {
    let said = [
        "Model 'claude-opus-9' not found",
        "model `claude-opus-9` is not offered by Claude Code (offered: default, sonnet, opus, haiku)",
        "model `llm-router/no-such-model` is not offered by omp (offered: llm-router/glm-5.3, llm-router/glm-5.3-flash)",
        "model `gpt-99` is not offered by Codex (no models offered)",
    ];
    for said in said {
        assert_eq!(cause_of(&parts_of(said)), Cause::NoModel, "{said}");
        let plain = told(said);
        assert_eq!((plain.line.as_str(), plain.action.clone()), ("This model is not available", Some(Action::SwitchModel)), "{said}");
    }
    for neighbour in [
        "mode `bypassPermissions` is not offered by Claude Code (offered: default, plan, acceptEdits)",
        "effort `max` is not offered by Claude Code (offered: low, medium, high)",
        "effort `high` is not offered by Claude Code (it offers no effort)",
    ] {
        assert_ne!(cause_of(&parts_of(neighbour)), Cause::NoModel, "{neighbour}");
    }
}

#[test]
fn the_id_of_a_request_is_found_in_every_shape_that_has_one_and_is_never_in_the_line() {
    let mut with_id = 0;
    for shape in shapes() {
        let lower = shape.said.to_ascii_lowercase();
        let has_one = lower.contains("request_id") || lower.contains("req_") || lower.contains("request id") || lower.contains("request-id");
        let found = request_id_of(&shape.said);
        assert_eq!(found.is_some(), has_one, "{}: {:?} -> {found:?}", shape.topic, shape.said);
        if let Some(id) = found {
            with_id += 1;
            let plain = told(&shape.said);
            assert!(!plain.line.contains(&id), "{}: the id is a button and not the line: {:?}", shape.topic, plain.line);
            assert!(plain.details.contains(&id), "{}: and it is whole behind more", shape.topic);
        }
    }
    assert!(with_id >= 4, "{with_id} shapes with an id");
}

#[test]
fn a_text_that_no_row_says_is_one_line_that_says_only_that_the_agent_stopped() {
    for shape in shapes().into_iter().filter(|shape| shape.cause == "unknown") {
        let plain = told(&shape.said);
        assert_eq!((plain.line.as_str(), plain.action.clone()), ("The agent stopped with an error", Some(Action::TryAgain)), "{:?}", shape.said);
        assert_eq!(plain.details, shape.said, "what was said is whole behind more");
    }
    for garbage in ["}{", "\\\\\\", "[[[[", "%%%%", "\u{0}\u{1}", "<<>>"] {
        let plain = told(garbage);
        assert_eq!(plain.line, say::STOPPED, "{garbage:?}");
    }
}

// ---- the table of causes: a neighbour of the same family beside each row

/// For each row of `ROWS` (by what it stands for): a text that it says, and a neighbour of the same family that it does not.
pub(super) const NEIGHBOURS: &[(&str, &str, &str)] = &[
    (
        "an agent that was given up on for taking too long to start",
        "the agent did not answer when Cursio started it: does it speak the Agent Client Protocol?",
        "the agent said nothing for 30s after it was asked for a session",
    ),
    (
        "an agent that said nothing for as long as a session may take to open",
        "the agent said nothing for 2m after it was asked for a session",
        "the agent said nothing for 2m after it was asked to stop",
    ),
    (
        "a refusal of the agent's provider that its own log said",
        "OpenCode's provider refused it: Free usage limit reached",
        "OpenCode's provider refused it:",
    ),
    (
        "an account of a kind that the agent's provider no longer takes",
        "Google says: \u{201c}This client is no longer supported for Gemini Code Assist for individuals. To continue using Gemini, please migrate to the Antigravity suite of products: https://antigravity.google\u{201d}",
        "This client is no longer supported for this model, please update the app",
    ),
    (
        "the note of a card about the silence of its agent",
        "OpenCode says nothing until a provider is set up. Set one up in its Terminal with opencode auth login.",
        "OpenCode says nothing until a provider is set up. Set one up in its Terminal with opencode auth login. Try the other one.",
    ),
    ("words that say nothing a person can use", "<none>", "None of the files could be read"),
    ("a sentence that the engine wrote of a turn that gave up", "The answer did not come after pi tried again", "The answer did not come after pi tri"),
    ("the one word that an agent says when it will not answer", "it refused", "it refused to run the tool because the file is gone"),
    ("an agent that has no model that this account may use", "No allowed model available", "The model is not allowed to run the tool"),
    ("a model that this account is not to have", "model_not_found: The model 'gpt-5-preview' does not exist", "The model is overloaded"),
    ("a limit of rate or of plan that the accounts read", "429 Too Many Requests", "Warning: you are approaching your usage limit"),
    ("an account of the provider with nothing left", "402 Payment Required", "Insufficient permissions to write the file"),
    ("a sign in that was tried and failed", "signing in failed: the browser was closed", "signing in is not needed"),
    ("a proxy that wants a sign in of its own", "HTTP/1.1 407 Proxy Authentication Required", "Authentication failed for https://llm-proxy.corp.example/v1"),
    ("a proxy that blocked the connection", "CONNECT api.example.com:443 blocked by proxy", "Connection reset by peer talking to https://proxy.example.com/v1/messages"),
    (
        "the block page of an edge network, which an agent may word as a refusal of the sign-in",
        "Failed to authenticate. API Error: 403 Attention Required! | Cloudflare",
        "Failed to authenticate. API Error: 403 Forbidden",
    ),
    ("a login that is missing or has run out", "HTTP 401 Unauthorized", "The author of the file is not named"),
    ("an account that may not use it", "403 Forbidden", "Permission denied (publickey)."),
    ("what was asked is longer than the model takes", "prompt is too long: 215000 tokens > 200000 maximum", "The file is too long to show"),
    ("a disk with no room left to write on", "ENOSPC: no space left on device, write", "Cannot allocate memory (os error 12)"),
    ("a session that another program has open", "Session abc is already in use by another process", "The port is in use"),
    ("a session that the agent no longer has", "Unknown sessionId: abc", "Unknown option --verbose"),
    ("a session that the agent could not load", "session load failed", "the session ended"),
    ("a service that did not answer in time", "Request timed out.", "The request was answered in time"),
    ("a name of a service that has no address", "getaddrinfo ENOTFOUND api.example.com", "The address book has no entry"),
    ("a certificate or a key of the other end that was not accepted", "unable to verify the first certificate", "The certification course ended"),
    ("a service that does not serve this country or network", "403 Country, region, or territory not supported", "The region of the file is not set"),
    ("a connection that was refused dropped or lost", "read ECONNRESET", "The connection string is missing"),
    ("a service that is overloaded or has a fault of its own", "503 Service Unavailable", "The service is not configured"),
    ("a request that was refused as it was made", "400 Bad Request", "The request was accepted"),
];

#[test]
fn each_row_of_the_table_of_causes_has_a_neighbour_that_it_says_and_one_that_it_does_not() {
    for row in ROWS {
        let rows: Vec<_> = NEIGHBOURS.iter().filter(|(stands_for, ..)| *stands_for == row.stands_for).collect();
        assert_eq!(rows.len(), 1, "the row that stands for {:?} has one neighbour in NEIGHBOURS", row.stands_for);
        let (_, says, does_not) = rows[0];
        assert_eq!(cause_of(&parts_of(says)), row.cause, "{says:?} is what {:?} stands for", row.stands_for);
        assert_ne!(cause_of(&parts_of(does_not)), row.cause, "{does_not:?} is a neighbour of {:?} that it does not say", row.stands_for);
    }
    assert_eq!(NEIGHBOURS.len(), ROWS.len(), "a neighbour is of a row of the table");
}

#[test]
fn every_cause_but_the_unknown_one_is_made_of_a_row_and_each_row_says_what_it_stands_for() {
    for (name, cause, _) in CAUSES {
        let has_a_row = ROWS.iter().any(|row| row.cause == cause);
        assert_eq!(has_a_row, cause != Cause::Unknown, "{name}");
    }
    for row in ROWS {
        assert!(row.stands_for.split_whitespace().count() >= 3, "{:?} says what it stands for in a few words", row.stands_for);
        let is_made_of_something = !row.status.is_empty() || !row.kinds.is_empty() || !row.words.is_empty() || row.check.is_some();
        assert!(is_made_of_something, "{:?} has nothing that says it", row.stands_for);
        for phrase in row.words.iter().chain(row.kinds).chain(row.unless) {
            assert!(!phrase.is_empty() && phrase.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '_' | '+' | '/')), "{phrase:?} is lower case words joined by an underscore");
        }
    }
    for own in OWN {
        assert!(own.stands_for.split_whitespace().count() >= 3, "{:?}", own.stands_for);
        assert!(own.lead.chars().all(|ch| !ch.is_ascii_uppercase()) && own.end.chars().all(|ch| !ch.is_ascii_uppercase()), "{:?} is lower case", own.lead);
    }
}

#[test]
fn what_each_cause_says_and_the_button_that_mends_it_are_the_words_of_the_table() {
    for (name, line, button) in SAYS {
        let (cause, _) = cause_named(name);
        let said = cause.line(&parts_of(""));
        assert_eq!(said.split(". ").next().unwrap_or_default(), line.split(". ").next().unwrap_or_default(), "{name}");
        assert_eq!(cause.action().label(), button, "{name}");
        assert_eq!(calm(&said), Ok(()), "{name}");
    }
}

#[test]
fn a_limit_is_of_the_plan_where_a_phrase_of_the_plan_is_there_and_of_the_rate_otherwise() {
    for (said, kind) in [
        ("You exceeded your current quota, please check your plan and billing details", LimitKind::Plan),
        ("Your credit balance is too low to access the Anthropic API", LimitKind::Plan),
        ("You've hit your usage limit. Upgrade to Pro", LimitKind::Plan),
        ("insufficient_quota", LimitKind::Plan),
        ("Usage limit reached for 5 hour", LimitKind::Plan),
        ("you reached its monthly spending limit", LimitKind::Plan),
        ("Rate limit reached for gpt-4o in organization org-abc", LimitKind::Rate),
        ("429 Too Many Requests", LimitKind::Rate),
        ("RESOURCE_EXHAUSTED: fast requests limit", LimitKind::Rate),
        ("This request would exceed your organization's rate limit of 50 requests per minute", LimitKind::Rate),
    ] {
        assert_eq!(limit_kind(&parts_of(said)), kind, "{said}");
    }
}

// ---- the forms of a status

/// What a text says as the status of HTTP, in each of the forms that a status is said in, and the numbers that stand in none of them.
const STATUS_FORMS: &[(&str, Option<u16>)] = &[
    ("HTTP 402", Some(402)),
    ("HTTP/1.1 429 Too Many Requests", Some(429)),
    ("HTTP/2 503", Some(503)),
    ("status: 402", Some(402)),
    ("status=500", Some(500)),
    ("\"status\":404", Some(404)),
    ("statusCode: 429", Some(429)),
    ("API Error: 402 Insufficient Balance", Some(402)),
    ("Internal error: API Error: 402 Insufficient Balance (request_id: req_019abcxyz99)", Some(402)),
    ("Error code: 429 - {'error': {'message': 'slow down'}}", Some(429)),
    ("Request failed with status code 502", Some(502)),
    ("unexpected status 401 Unauthorized: Missing bearer", Some(401)),
    ("returned 503 from the upstream", Some(503)),
    ("402 - Insufficient Balance", Some(402)),
    ("429 Too Many Requests", Some(429)),
    ("401 Unauthorized", Some(401)),
    ("404 Not Found", Some(404)),
    ("500 Internal Server Error", Some(500)),
    ("a 402 error from the provider", Some(402)),
    ("Insufficient Balance (402)", Some(402)),
    ("rate limited [429]", Some(429)),
    ("took 402 ms to answer", None),
    ("listening on port 4040", None),
    ("3 files in 404 seconds", None),
    ("version 1.402", None),
    ("HTTP 200 OK", None),
    ("error 1113", None),
    ("line 502 of main.rs", None),
    ("exit code 137", None),
    ("response in 450ms", None),
    ("(4021)", None),
    ("", None),
];

#[test]
fn a_status_is_read_in_each_of_the_forms_it_is_said_in_and_a_number_that_is_no_status_is_not() {
    for (text, status) in STATUS_FORMS {
        assert_eq!(status_in(text), *status, "{text:?}");
    }
}

// ---- the forms of an id

const ID_FORMS: &[(&str, Option<&str>)] = &[
    ("API Error: 402 Insufficient Balance (request_id: req_019abcxyz99)", Some("req_019abcxyz99")),
    ("something broke [request-id: abc123def]", Some("abc123def")),
    ("x-request-id: 7f3a9c2e-1b4d-4e5f-8a6b-0c1d2e3f4a5b", Some("7f3a9c2e-1b4d-4e5f-8a6b-0c1d2e3f4a5b")),
    ("{\"request_id\":\"req_011CVnTb8mXy4pQz9wLk2dEf\"}", Some("req_011CVnTb8mXy4pQz9wLk2dEf")),
    ("{\\\"request_id\\\":\\\"req_011CVnTb8mXy4pQz9wLk2dEf\\\"}", Some("req_011CVnTb8mXy4pQz9wLk2dEf")),
    ("unexpected status 401, request id: req_5a1b2c3d4e5f", Some("req_5a1b2c3d4e5f")),
    ("Request ID abc-1234567 was logged", Some("abc-1234567")),
    ("requestId=ab12cd34", Some("ab12cd34")),
    ("failed with req_9f8e7d6c5b4a in the proxy", Some("req_9f8e7d6c5b4a")),
    ("request_id: required", None),
    ("the request id is missing", None),
    ("req_ab", None),
    ("request_id: 12345", None),
    ("", None),
];

#[test]
fn the_id_of_a_request_is_found_after_any_marker_and_a_word_that_only_looks_like_one_is_not() {
    for (text, id) in ID_FORMS {
        assert_eq!(request_id_of(text).as_deref(), *id, "{text:?}");
    }
}

// ---- the bodies of JSON

/// Text with a body of JSON in it, in the places that an error puts one, and what is read of it: the status, a kind, a phrase of its message.
const BODIES: &[(&str, Option<u16>, &str, &str)] = &[
    (r#"{"error":{"message":"The model is slow","type":"invalid_request_error"}}"#, None, "invalid_request_error", "the_model_is_slow"),
    (r#"{"message":"Too many","status":429}"#, Some(429), "", "too_many"),
    (r#"{"detail":"Not authenticated"}"#, None, "", "not_authenticated"),
    (r#"{"errors":[{"message":"Quota exceeded","code":"quota_exceeded"}]}"#, None, "quota_exceeded", "quota_exceeded"),
    (r#"API Error: "{\"error\":{\"message\":\"Overloaded\",\"type\":\"overloaded_error\"}}""#, None, "overloaded_error", "overloaded"),
    (r#"{"error":"model 'x' not found"}"#, None, "", "model+not_found"),
    (r#"{"error":{"code":"1113","message":"Insufficient balance or no resource package"}}"#, None, "", "insufficient_balance"),
    (r#"{"error":{"code":"503","message":"gone"}}"#, Some(503), "", "gone"),
    (r#"data: {"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#, None, "overloaded_error", "overloaded"),
    (r#"status 429 {"error":{"message":"slow down"}}"#, Some(429), "", "slow_down"),
    (r#"{"error":{"code":404,"message":"gone","status":"NOT_FOUND"}}"#, Some(404), "not_found", "gone"),
    (r#"{"error":{"message":"cut"#, None, "", "cut"),
];

#[test]
fn a_body_of_json_gives_its_message_its_kind_and_its_status_wherever_it_stands_in_the_text() {
    for (text, status, kind, phrase) in BODIES {
        let parts = parts_of(text);
        assert_eq!(parts.status, *status, "{text}");
        assert!(kind.is_empty() || parts.kinds.iter().any(|have| have == kind), "{text}: {:?}", parts.kinds);
        assert!(parts.says(phrase), "{text}");
    }
}

// ---- what holds whatever is said

/// A small generator of the same numbers on every run (xorshift): the garbage is not left to chance, and a failure can be told again.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// The pieces that garbage is made of: marks of JSON, numbers that are and are not statuses, ids, names with an underscore, words of the table, words of no
/// table, and letters that are not ASCII.
const PIECES: &[&str] = &[
    "{", "}", "[", "]", "\"", ":", ",", "\\", "\\\"", "'", "(", ")", " ", " ", " ", "\n", "\t", "402", "429", "503", "200", "4040", "req_019abc", "request_id", "request_id: ", "_",
    "rate_limit", "EAI_AGAIN", "type", "message", "error", "Error:", "API Error: ", "HTTP ", "status", "code", "balance", "Insufficient", "model", "not found", "overloaded", "timed out",
    "certificate", "sign in", "Unauthorized", "the", "agent", "failed", "это", "日本語", "👨\u{200d}👩\u{200d}👧", "e\u{301}", "x", "abc", "Session", "in use", "it refused",
];

fn garbage(dice: &mut Dice) -> String {
    let mut out = String::new();
    for _ in 0..1 + dice.below(40) {
        out.push_str(PIECES[dice.below(PIECES.len())]);
    }
    out
}

#[test]
fn whatever_is_said_the_line_is_one_calm_sentence_of_the_table_and_what_was_said_is_whole_behind_more() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for _ in 0..6000 {
        let said = garbage(&mut dice);
        told(&said);
    }
    for said in ["", " ", "\n\n", "it failed:", "Error:", "{", "}", "\"", "\\", "req_", "402", "402 402 402"] {
        told(said);
    }
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), format!("API Error: 402 {text}"), format!("{{\"error\":{{\"message\":\"{}\",\"type\":\"x_y\"}}}}", text.replace(['"', '\\'], "")), text.repeat(40)] {
            told(&said);
        }
    });
}

#[test]
fn every_cut_of_every_real_shape_is_told_in_one_calm_line_that_never_ends_in_half_a_word_or_an_id() {
    for shape in shapes() {
        let said = &shape.said;
        told(said);
        for (at, ch) in said.char_indices() {
            told(&said[..at + ch.len_utf8()]);
        }
        // The same said with a second line after it, and with the id of a request after it.
        told(&format!("{said}\nthe agent printed more after it"));
        told(&format!("{said} (request_id: req_0123456789abcdef)"));
    }
}

#[test]
fn the_engines_own_sentence_is_said_whole_or_not_at_all_and_a_cut_of_it_is_no_half_a_sentence() {
    let said = "The answer did not come after pi tried again";
    for (at, ch) in said.char_indices() {
        let end = at + ch.len_utf8();
        let plain = told(&said[..end]);
        if end < said.len() {
            assert_eq!(plain.line, say::STOPPED, "{:?}", &said[..end]);
        } else {
            assert_eq!(plain.line, said);
        }
    }
    // A name of the agent that is longer than a name, or a mark of a code between the words, is no sentence of the engine's.
    let long = format!("The answer did not come after {} tried again", "x".repeat(60));
    for said in ["The answer did not come after {\"a\":402} tried again", "The answer did not come after (pi) tried again", long.as_str()] {
        assert_eq!(told(said).line, say::STOPPED, "{said}");
    }
}

/// What the engine says when the program of the agent ended, and words that only begin like it (is the text that sentence of the engine's).
const ENDED: &[(&str, bool)] = &[
    ("the agent ended", true),
    ("the agent ended (exit code 1)", true),
    ("the agent ended (exit code 137)", true),
    ("The agent ended (exit code 3)", true),
    ("the agent ended; the first it printed was: node:internal/process: EPERM", true),
    ("the agent ended up with no files", false),
    ("The agent endedness is a word", false),
    ("Warning: the agent ended its turn early", false),
    ("so the agent ended (exit code 1)", false),
];

#[test]
fn the_engines_note_that_the_program_of_the_agent_ended_is_its_first_words_and_the_code_is_behind_more() {
    for (said, is_the_note) in ENDED {
        let plain = told(said);
        if *is_the_note {
            assert_eq!(plain.line, "The agent ended", "{said}");
            assert_eq!(plain.action, Some(Action::TryAgain), "{said}");
            assert_eq!(plain.details.is_empty(), said.eq_ignore_ascii_case("the agent ended"), "{said}: the code and what was printed are behind more");
        } else {
            assert_eq!(plain.line, say::STOPPED, "{said}");
        }
    }
}

/// A note that a card of an agent has of its silence (`silent_start_note`) is written for a person: its first sentence is the line, and all of it is behind `more`.
#[test]
fn the_note_that_a_card_has_of_the_silence_of_its_agent_is_told_by_its_first_sentence_and_all_of_it_is_behind_more() {
    let mut notes = 0;
    for id in crate::testkit::vendors::all() {
        let Some(note) = id.spec().acp_quirks.silent_start_note() else { continue };
        notes += 1;
        let plain = plain_error_for(&format!("it failed: {note}"), None, None, NOW);
        let first = note.split(". ").next().unwrap_or_default().trim_end_matches('.');
        assert_eq!(plain.line, first, "{id:?}");
        assert_eq!(calm(&plain.line), Ok(()), "{id:?}");
        assert_eq!(plain.details, note, "{id:?}");
        assert_eq!(plain.action, Some(Action::TryAgain), "{id:?}");
        // The same words with one more sentence after them are not the note of a card, and are told as every text that no row says.
        let other = plain_error_for(&format!("it failed: {note} Try the other one."), None, None, NOW);
        assert_eq!(other.line, say::STOPPED, "{id:?}");
    }
    assert!(notes >= 1, "a card has a note of the silence of its agent");
}

/// What the engine says in its own words of a start that it gave up on, what the agent's own log said of its provider's refusal, and the note that a card has of its agent's silence were each
/// a branch in front of the table (`tell`) and no row of it (b2216): the table called such a text what no row says, so whatever asks it for the line or the button of a cause, and not `tell`,
/// was told `The agent stopped with an error`. Each is a row of the table, and `tell` only reads out what the table says of the text.
#[test]
fn what_the_engine_and_the_cards_say_in_their_own_words_is_a_row_of_the_table_and_not_a_branch_in_front_of_it() {
    use crate::vendors::{VendorId, own_log};
    let refusal = own_log::told("OpenCode", "Free usage limit reached. Free models work in OpenCode (https://opencode.ai); subscribe to OpenCode Go to keep going: https://opencode.ai/go");
    let silence = VendorId::OpenCode.spec().acp_quirks.silent_start_note().expect("OpenCode's card has a note of the silence of its agent").to_string();
    let said = [
        ("a start that was given up on, with what the agent printed first", "the agent did not answer when Cursio started it; the first it printed was: npm WARN something".to_string()),
        ("a start that was given up on, with nothing printed", "the agent did not answer when Cursio started it: does it speak the Agent Client Protocol?".to_string()),
        ("a launcher that was given up on", "`npx` did not start the agent in 2m: a slow or missing network is the usual cause. Try again starts it once more.".to_string()),
        ("a refusal of the agent's provider", refusal),
        ("the note of a card of its agent's silence", silence),
    ];
    for (what, text) in &said {
        let parts = parts_of(text);
        let cause = cause_of(&parts);
        let plain = plain_error_for(text, None, Some(crate::vendors::VendorId::Codex), NOW);
        assert_ne!(cause, Cause::Unknown, "{what}: a row of the table says it");
        assert_eq!(cause.line(&parts), plain.line, "{what}: the line is the cause's");
        assert_eq!(Some(cause.action()), plain.action, "{what}: and so is the button");
        assert_eq!(cause.also(Some(VendorId::Codex)), plain.also, "{what}: and the second way out, where it has one");
    }
}
