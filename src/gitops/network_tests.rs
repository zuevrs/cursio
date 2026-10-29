//! What `gh` prints when the network, GitHub's servers or its rate limit are the cause, and what is NOT that (fix132 r5, F17).
//! The table is what `gh` and Go's HTTP client really print, written out by hand (the sources are `cmd/gh/main.go` `printError`, go-gh's `HTTPError`
//! and `GraphQLError`, and Go's `net/http` errors); a line that the writer is not sure of is marked `shape guessed` in its label. The hostile rows
//! are the person's own text (a branch called `EOF`, a title with `timeout`, an escape sequence) that must never be told as a fault of the network.

use super::gh::failure;
use super::network::unreachable_of;
use super::{Error, Ran, Unreachable};

const NETWORK: Option<Unreachable> = Some(Unreachable::Network);
const LIMIT: Option<Unreachable> = Some(Unreachable::RateLimit { wait_secs: None });

fn server(status: u16) -> Option<Unreachable> {
    Some(Unreachable::Server { status })
}

fn limit(secs: u64) -> Option<Unreachable> {
    Some(Unreachable::RateLimit { wait_secs: Some(secs) })
}

/// What a failed `gh` printed on its error stream, and what it is: `None` is not a fault of the network.
fn rows() -> Vec<(&'static str, String, Option<Unreachable>)> {
    let request_id = "If you reach out to GitHub Support for help, please include the request ID 8A1C:1F2B:3C4D:5E6F:7081 and timestamp 2026-10-29 05:12:11 UTC.";
    let mut rows: Vec<(&'static str, String, Option<Unreachable>)> = Vec::new();
    let mut row = |label: &'static str, said: &str, trouble: Option<Unreachable>| rows.push((label, said.to_string(), trouble));

    // The connection did not hold: Go's `net/http` says it as `Method "URL": cause`.
    row("go: unexpected EOF", "Post \"https://api.github.com/graphql\": unexpected EOF", NETWORK);
    row("go: a bare EOF on a REST call", "Get \"https://api.github.com/repos/acme/app/pulls/12/comments?per_page=100\": EOF", NETWORK);
    row("go: dial timeout", "Post \"https://api.github.com/graphql\": dial tcp 140.82.121.6:443: i/o timeout", NETWORK);
    row(
        "go: the client's own timeout",
        "Post \"https://api.github.com/graphql\": context deadline exceeded (Client.Timeout exceeded while awaiting headers)",
        NETWORK,
    );
    row(
        "go: reset by the peer",
        "Post \"https://api.github.com/graphql\": read tcp 192.168.1.20:52114->140.82.121.6:443: read: connection reset by peer",
        NETWORK,
    );
    row("go: refused (a proxy that is down)", "Post \"https://api.github.com/graphql\": dial tcp 127.0.0.1:8080: connect: connection refused", NETWORK);
    row("go: a name that did not resolve, as gh's printError says it", "error connecting to api.github.com\ncheck your internet connection or https://githubstatus.com", NETWORK);
    row(
        "go: no such host, as net/http says it",
        "Post \"https://api.github.com/graphql\": dial tcp: lookup api.github.com on 192.168.1.1:53: no such host",
        NETWORK,
    );
    row("go: TLS handshake timeout", "Post \"https://api.github.com/graphql\": net/http: TLS handshake timeout", NETWORK);
    row("go: network is unreachable", "Get \"https://api.github.com/user\": dial tcp [2606:50c0:8000::6e]:443: connect: network is unreachable", NETWORK);
    row(
        "go: http2 GOAWAY",
        "Post \"https://api.github.com/graphql\": http2: server sent GOAWAY and closed the connection; LastStreamID=1999, ErrCode=NO_ERROR, debug=\"\"",
        NETWORK,
    );
    row(
        "go: broken pipe",
        "Post \"https://api.github.com/graphql\": write tcp 192.168.1.20:52114->140.82.121.6:443: write: broken pipe",
        NETWORK,
    );
    row(
        "go: a proxy that refuses",
        "Post \"https://api.github.com/graphql\": proxyconnect tcp: dial tcp 10.0.0.9:3128: connect: connection refused",
        NETWORK,
    );
    row(
        "go: a request cancelled while it waited for a connection",
        "Get \"https://api.github.com/repos/acme/app/actions/runs/123/logs\": net/http: request canceled while waiting for connection (Client.Timeout exceeded while awaiting headers)",
        NETWORK,
    );
    row(
        "shape guessed: a command that puts its own words before Go's",
        "error fetching the pull request: Post \"https://api.github.com/graphql\": unexpected EOF",
        NETWORK,
    );
    row(
        "git: gh pr create pushes first, and git cannot resolve the host",
        "fatal: unable to access 'https://github.com/acme/app.git/': Could not resolve host: github.com",
        NETWORK,
    );
    row("git: ssh that timed out", "ssh: connect to host github.com port 22: Operation timed out", NETWORK);

    // GitHub answered that a gateway or a service is down: go-gh's `HTTPError` is `HTTP code: message (URL)`.
    row("http: 502 bad gateway", "HTTP 502: Bad Gateway (https://api.github.com/graphql)", server(502));
    row("http: 503 service unavailable", "HTTP 503: Service Unavailable (https://api.github.com/repos/acme/app/pulls)", server(503));
    row("http: 504 gateway timeout", "HTTP 504: Gateway Timeout (https://api.github.com/graphql)", server(504));
    row(
        "http: 502 server error, with GitHub's own text after the line",
        "HTTP 502: Server Error (https://api.github.com/graphql)\nWe had issues producing the response to your request. Sorry about that.",
        server(502),
    );
    row("http: a status and no message", "HTTP 504 (https://api.github.com/repos/acme/app/actions/runs/1/logs)", server(504));
    row("shape guessed: gh api's own line for a bad gateway", "gh: Bad Gateway (HTTP 502)", server(502));

    // The rate limits: the primary one has no time in what `gh` prints, the secondary one says `a few minutes`.
    row("limit: primary, REST", &format!("HTTP 403: API rate limit exceeded for user ID 1234567. {request_id} (https://api.github.com/repos/acme/app/pulls/12)"), LIMIT);
    row("limit: primary, GraphQL", "GraphQL: API rate limit already exceeded for user ID 1234567.", LIMIT);
    row(
        "limit: secondary, REST (a few minutes is no number)",
        &format!("HTTP 403: You have exceeded a secondary rate limit. Please wait a few minutes before you try again. {request_id} (https://api.github.com/repos/acme/app/pulls)"),
        LIMIT,
    );
    row(
        "limit: gh api's line",
        &format!("gh: API rate limit exceeded for user ID 1234567. {request_id} (HTTP 403)"),
        LIMIT,
    );
    row(
        "shape guessed: the secondary limit that blocks content creation",
        "You have exceeded a secondary rate limit and have been temporarily blocked from content creation. Please retry your request again later.",
        LIMIT,
    );
    row("shape guessed: a 429", "HTTP 429: Too Many Requests (https://api.github.com/graphql)", LIMIT);
    row(
        "shape guessed: a secondary limit with a time in seconds",
        "HTTP 403: You have exceeded a secondary rate limit. Please wait 60 seconds before you try again. (https://api.github.com/graphql)",
        limit(60),
    );
    row("shape guessed: a primary limit with a time in minutes", "HTTP 403: API rate limit exceeded for user ID 1234567. Try again in 12 minutes. (https://api.github.com/user)", limit(720));
    row("shape guessed: a 429 with Retry-After", "HTTP 429: Retry-After: 30 (https://api.github.com/graphql)", limit(30));

    // The connection is made and the certificate is not accepted.
    let certificate = Some(Unreachable::Certificate);
    row(
        "go: a certificate from an authority that is not known",
        "Post \"https://api.github.com/graphql\": tls: failed to verify certificate: x509: certificate signed by unknown authority",
        certificate,
    );
    row(
        "go: a certificate that has expired (a clock that is wrong)",
        "Get \"https://api.github.com/user\": x509: certificate has expired or is not yet valid: current time 2026-10-29T08:00:00+03:00 is after 2026-01-01T00:00:00Z",
        certificate,
    );
    row(
        "git: a certificate that git does not know",
        "fatal: unable to access 'https://github.com/acme/app.git/': SSL certificate problem: unable to get local issuer certificate",
        certificate,
    );

    // The person's own text, and what gh says for other reasons: not a fault of the network.
    row("hostile: a branch called EOF", "no pull requests found for branch \"EOF\"", None);
    row("hostile: a branch called unexpected EOF in a validation error", "HTTP 422: Validation Failed (https://api.github.com/repos/acme/app/pulls)\nA pull request already exists for acme:unexpected EOF.", None);
    row("hostile: a title with i/o timeout in a refusal", "X Pull request #12 (\"Raise the i/o timeout of the sync\") is not mergeable: the base branch policy prohibits the merge.", None);
    row("hostile: a title with the words of a limit", "X Pull request #12 (\"Fix API rate limit exceeded handling\") is not mergeable: a review is required.", None);
    row("hostile: a title with HTTP 503 in the middle", "X Pull request #7 (\"Retry on HTTP 503: Service Unavailable\") has no checks", None);
    row("hostile: a branch called dial tcp fix", "a pull request for branch \"dial tcp fix\" into branch \"main\" already exists:\nhttps://github.com/acme/app/pull/7", None);
    row("hostile: a repository called EOF", "HTTP 404: Not Found (https://api.github.com/repos/acme/EOF/pulls/99)", None);
    row("hostile: an escape sequence in a branch name", "no pull requests found for branch \"fix/\u{1b}]0;connection reset by peer\u{7}\"", None);
    row(
        "hostile: an escape sequence that colours the words of a status",
        "\u{1b}[31mX\u{1b}[0m Pull request #3 is not mergeable: \u{1b}[1mHTTP 503: Service Unavailable\u{1b}[0m",
        None,
    );
    row("hostile: a row of a list with a tab in it", "HTTP 503 smoke\tfail\t1m\thttps://github.com/acme/app/actions/runs/1", None);
    row("hostile: a check that is called timeout", "timeout\tfail\t3m\thttps://github.com/acme/app/actions/runs/2", None);
    row("not the network: a request refused for another reason", "Get \"https://api.github.com/x\": unsupported protocol scheme \"EOF\"", None);
    row("not the network: not mergeable", "X Pull request #12 is not mergeable: the merge commit cannot be cleanly created.", None);
    row("not the network: no such pull request", "GraphQL: Could not resolve to a PullRequest with the number of 99999. (repository.pullRequest)", None);
    row("not the network: a token that may not do it", "HTTP 403: Resource not accessible by integration (https://api.github.com/repos/acme/app/pulls/12)", None);
    row("not the network: a server error that is GitHub's own and not a gateway", "HTTP 500: Internal Server Error (https://api.github.com/graphql)", None);
    row("not the network: a thing that is not found", "gh: Not Found (HTTP 404)", None);
    rows
}

fn ran(said: &str) -> Ran {
    Ran { code: Some(1), signal: None, stdout: Vec::new(), stderr: said.as_bytes().to_vec(), cut: false }
}

#[test]
fn what_gh_prints_is_told_by_its_shape_in_every_row_of_the_table() {
    let rows = rows();
    let real = rows.iter().filter(|(label, _, trouble)| trouble.is_some() && !label.contains("shape guessed")).count();
    assert!(real >= 20, "the table has {real} real outputs of a network fault, and the brief asks for 20");
    assert!(rows.len() >= 50, "{} rows", rows.len());
    for (label, said, expected) in &rows {
        assert_eq!(unreachable_of(said), *expected, "{label}: {said:?}");
        // Through `gh::failure`, which is where a window, a script and an agent get it from.
        match (failure(&ran(said)), expected) {
            (Error::GhUnreachable { why, output }, Some(expected)) => {
                assert_eq!((why, output.as_str()), (*expected, said.trim()), "{label}");
            }
            (Error::GhUnreachable { .. }, None) => panic!("{label}: the person's own text was told as a fault of the network: {said:?}"),
            (other, Some(_)) => panic!("{label}: not told as a fault of the network: {other:?}"),
            (_, None) => {}
        }
    }
}

#[test]
fn the_words_of_the_list_of_a_check_or_the_output_stream_are_never_read() {
    // `gh pr checks` prints its table on the output stream, and a check can be called anything: only the error stream is read.
    let table = "HTTP 503: smoke\tfail\t1m\thttps://github.com/acme/app/actions/runs/1\nunexpected EOF\tfail\t2m\thttps://github.com/acme/app/actions/runs/2";
    let listed = Ran { code: Some(1), signal: None, stdout: table.as_bytes().to_vec(), stderr: Vec::new(), cut: false };
    assert!(matches!(failure(&listed), Error::GhFailed { .. }), "{:?}", failure(&listed));
    // The error stream of the same call is read.
    let both = Ran { stderr: b"Post \"https://api.github.com/graphql\": unexpected EOF".to_vec(), ..listed };
    assert!(matches!(failure(&both), Error::GhUnreachable { why: Unreachable::Network, .. }), "{:?}", failure(&both));
}

#[test]
fn the_signed_out_and_the_remote_less_are_still_told_first() {
    // gh's own exit 4 and the lines that say there is no GitHub remote come before the network, as they did before this existed.
    let mut signed_out = ran("Post \"https://api.github.com/graphql\": unexpected EOF");
    signed_out.code = Some(4);
    assert_eq!(failure(&signed_out), Error::GhNotSignedIn);
    assert_eq!(failure(&ran("none of the git remotes configured for this repository point to a known GitHub host")), Error::NoGithubRemote);
}

#[test]
fn the_sentence_comes_first_and_gh_s_own_line_stays_behind_it_and_is_never_lost() {
    for (said, sentence) in [
        ("Post \"https://api.github.com/graphql\": unexpected EOF", "could not reach GitHub (the network dropped); try again in a moment"),
        ("HTTP 503: Service Unavailable (https://api.github.com/graphql)", "GitHub did not answer (error 503); try again in a moment"),
        ("GraphQL: API rate limit already exceeded for user ID 1234567.", "GitHub's rate limit is reached; try again later"),
        ("Post \"https://api.github.com/graphql\": x509: certificate has expired", "could not reach GitHub safely (its certificate was not accepted); check the date and any proxy"),
    ] {
        let error = failure(&ran(said));
        let words = error.to_string();
        assert!(words.starts_with(sentence), "{words}");
        assert!(!words.starts_with(said), "gh's line is never first: {words}");
        assert_eq!(words, format!("{sentence} (gh said: {said})"));
        assert_eq!(error.output(), Some(said), "the whole of what gh said is kept, for the details and for whoever looks it up");
    }
    // Where it said nothing there is nothing behind the sentence.
    let silent = Error::GhUnreachable { why: Unreachable::Network, output: String::new() };
    assert_eq!(silent.to_string(), "could not reach GitHub (the network dropped); try again in a moment");
    // Only the first line that matters is behind it, as one line, whatever else gh printed.
    let two = failure(&ran("error connecting to api.github.com\ncheck your internet connection or https://githubstatus.com"));
    assert_eq!(two.to_string(), "could not reach GitHub (the network dropped); try again in a moment (gh said: error connecting to api.github.com)");
    // And a control character in what gh said is no part of a line that is shown.
    let hostile = Error::GhUnreachable { why: Unreachable::Network, output: "Post \"https://x\": EOF\u{1b}[31m".to_string() };
    assert!(!hostile.to_string().contains('\u{1b}'), "{:?}", hostile.to_string());
}

#[test]
fn a_wait_that_gh_gives_is_told_in_whole_minutes_and_one_it_does_not_give_is_told_as_later() {
    let said = |why: Unreachable| why.words();
    assert_eq!(said(Unreachable::RateLimit { wait_secs: None }), "GitHub's rate limit is reached; try again later");
    assert_eq!(said(Unreachable::RateLimit { wait_secs: Some(45) }), "GitHub's rate limit is reached; try again in 45s");
    assert_eq!(said(Unreachable::RateLimit { wait_secs: Some(60) }), "GitHub's rate limit is reached; try again in 1m");
    assert_eq!(said(Unreachable::RateLimit { wait_secs: Some(90) }), "GitHub's rate limit is reached; try again in 2m", "a wait is never told shorter than it is");
    assert_eq!(said(Unreachable::RateLimit { wait_secs: Some(720) }), "GitHub's rate limit is reached; try again in 12m");
    assert_eq!(said(Unreachable::RateLimit { wait_secs: Some(3600) }), "GitHub's rate limit is reached; try again in 1h");
    // What `gh` can say of a time, and what is no time.
    for (said, secs) in [
        ("HTTP 403: API rate limit exceeded. Try again in 12 minutes. (u)", Some(720)),
        ("HTTP 403: You have exceeded a secondary rate limit. Please wait 60 seconds before you try again. (u)", Some(60)),
        ("HTTP 429: Retry-After: 30 (u)", Some(30)),
        ("HTTP 429: retry after 2 hours (u)", Some(7200)),
        ("HTTP 403: You have exceeded a secondary rate limit. Please wait a few minutes before you try again. (u)", None),
        ("HTTP 403: API rate limit exceeded for user ID 12. (u)", None),
        ("HTTP 403: API rate limit exceeded. Wait 5 widgets. (u)", None),
    ] {
        assert_eq!(unreachable_of(said), Some(Unreachable::RateLimit { wait_secs: secs }), "{said}");
    }
}

#[test]
fn only_a_certificate_that_is_not_accepted_does_not_pass_by_waiting() {
    for why in [Unreachable::Network, Unreachable::Server { status: 502 }, Unreachable::RateLimit { wait_secs: None }, Unreachable::RateLimit { wait_secs: Some(60) }] {
        assert!(why.passes(), "{why:?}");
    }
    assert!(!Unreachable::Certificate.passes());
}

#[test]
fn the_error_goes_over_the_wire_as_a_kind_of_its_own_and_comes_back_the_same() {
    // `cursio git ... --json`, the server and the window read `kind`: a new one is added, and `offline` of git is untouched.
    for (error, json) in [
        (
            Error::GhUnreachable { why: Unreachable::Network, output: "EOF".to_string() },
            r#"{"kind":"gh_unreachable","why":"network","output":"EOF"}"#,
        ),
        (
            Error::GhUnreachable { why: Unreachable::Server { status: 503 }, output: String::new() },
            r#"{"kind":"gh_unreachable","why":{"server":{"status":503}},"output":""}"#,
        ),
        (
            Error::GhUnreachable { why: Unreachable::RateLimit { wait_secs: Some(720) }, output: "limit".to_string() },
            r#"{"kind":"gh_unreachable","why":{"rate_limit":{"wait_secs":720}},"output":"limit"}"#,
        ),
        (
            Error::GhUnreachable { why: Unreachable::Certificate, output: "x509".to_string() },
            r#"{"kind":"gh_unreachable","why":"certificate","output":"x509"}"#,
        ),
        (Error::Offline { output: "no route".to_string() }, r#"{"kind":"offline","output":"no route"}"#),
    ] {
        assert_eq!(serde_json::to_string(&error).unwrap(), json);
        assert_eq!(serde_json::from_str::<Error>(json).unwrap(), error);
    }
}
