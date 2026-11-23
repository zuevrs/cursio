//! What `deeplink::parse` takes of an address and what it refuses. A link is written by a stranger, so most of these are hostile on purpose: the thing that
//! is pinned is that nothing but the known acts gets through, and that what gets through is plain words.

use crate::deeplink::{Link, MOST_LINE, MOST_TEXT, Refusal, SCHEME, parse};

fn taken(url: &str) -> Link {
    match parse(url) {
        Some(Ok(link)) => link,
        other => panic!("{url:?} should be a link, and is {other:?}"),
    }
}

fn refused(url: &str) -> Refusal {
    match parse(url) {
        Some(Err(why)) => why,
        other => panic!("{url:?} should be refused, and is {other:?}"),
    }
}

fn prompt(words: &str) -> Link {
    Link::Prompt(words.to_string())
}

#[test]
fn a_prompt_link_gives_its_words_decoded_and_a_plus_is_a_space() {
    assert_eq!(taken("cursio://prompt?text=hello%20world"), prompt("hello world"));
    assert_eq!(taken("cursio://prompt?text=a+b%2Bc"), prompt("a b+c"));
    assert_eq!(taken("cursio://prompt?text=%E2%9C%93%20done"), prompt("\u{2713} done"), "UTF-8 is read as UTF-8");
    assert_eq!(taken("cursio://prompt?text=one%0Atwo%09three"), prompt("one\ntwo\tthree"), "a line break and a tab are words");
    assert_eq!(taken("cursio://prompt?text=one%0D%0Atwo"), prompt("one\ntwo"), "a Windows line break is one line break");
    assert_eq!(taken("cursio://prompt?text=%20%20padded%20%20"), prompt("padded"), "the blanks at the ends are not words");
    // Another name beside the text is none of its business.
    assert_eq!(taken("cursio://prompt?x=1&text=hi&y=2"), prompt("hi"));
    // A fragment belongs to the page that made the link.
    assert_eq!(taken("cursio://prompt?text=hi#and-more"), prompt("hi"));
}

#[test]
fn the_scheme_the_act_and_the_name_of_a_field_are_read_in_any_case_and_a_slash_before_the_question_mark_is_fine() {
    assert_eq!(taken("CURSIO://Prompt?TEXT=hi"), prompt("hi"));
    assert_eq!(taken("cursio://prompt/?text=hi"), prompt("hi"));
    assert_eq!(taken("  cursio://prompt?text=hi\n"), prompt("hi"), "what the system hands over may have a blank at its ends");
}

#[test]
fn an_address_of_another_scheme_is_not_ours_and_says_nothing() {
    for url in [
        "https://example.com/prompt?text=hi",
        "file:///tmp/x",
        "javascript:cursio://prompt?text=hi",
        "cursiox://prompt?text=hi",
        "xcursio://prompt?text=hi",
        "cursio",
        "",
        "prompt?text=hi",
    ] {
        assert_eq!(parse(url), None, "{url:?}");
    }
}

#[test]
fn a_link_that_is_not_whole_is_refused() {
    for url in [
        "cursio:prompt?text=hi",
        "cursio:/prompt?text=hi",
        "cursio:",
        "cursio://prompt?text=%",
        "cursio://prompt?text=%4",
        "cursio://prompt?text=%zz",
        "cursio://prompt?text=%FF",
        "cursio://prompt?text=%C3%28",
        "cursio://prompt?te%xt=hi",
    ] {
        assert_eq!(refused(url), Refusal::Malformed, "{url:?}");
    }
}

#[test]
fn a_prompt_with_no_words_is_refused() {
    for url in ["cursio://prompt", "cursio://prompt?", "cursio://prompt?text=", "cursio://prompt?text=%20%0A%20", "cursio://prompt?other=1"] {
        assert_eq!(refused(url), Refusal::NoText, "{url:?}");
    }
}

#[test]
fn words_that_hide_something_are_refused_whole_and_not_cleaned() {
    let hidden = [
        ("a control character that starts a colour", "%1B%5B31m"),
        ("a nul", "%00"),
        ("a lone carriage return", "a%0Db"),
        ("a bell", "%07"),
        ("a mark that turns the line round (right-to-left override)", "%E2%80%AE"),
        ("an isolate that turns the line round", "%E2%81%A6"),
        ("a zero-width space", "a%E2%80%8Bb"),
        ("a word joiner", "a%E2%81%A0b"),
        ("a byte order mark", "%EF%BB%BFa"),
        ("a tag character, which spells a message that only an agent reads", "hello%F3%A0%80%81%F3%A0%81%B4"),
    ];
    for (what, bytes) in hidden {
        assert_eq!(refused(&format!("cursio://prompt?text={bytes}")), Refusal::Hidden, "{what}");
    }
    // A joiner that makes an emoji out of three is a letter, and stays.
    assert_eq!(taken("cursio://prompt?text=%F0%9F%91%A8%E2%80%8D%F0%9F%91%A9"), prompt("\u{1F468}\u{200D}\u{1F469}"));
}

#[test]
fn the_length_of_a_prompt_and_of_a_link_is_bounded() {
    let exactly = "a".repeat(MOST_TEXT);
    assert_eq!(taken(&format!("cursio://prompt?text={exactly}")), prompt(&exactly));
    assert_eq!(refused(&format!("cursio://prompt?text={exactly}a")), Refusal::TooMuchText);
    // Characters are counted, not bytes: three bytes each here, nine in the link, and still as many as are allowed.
    let marks = "%E2%9C%93".repeat(MOST_TEXT);
    assert_eq!(taken(&format!("cursio://prompt?text={marks}")), prompt(&"\u{2713}".repeat(MOST_TEXT)));
    assert_eq!(refused(&format!("cursio://prompt?text={}", "a".repeat(100_000))), Refusal::TooLong, "the whole link is bounded before it is read");
}

#[test]
fn a_field_that_is_given_twice_is_refused_whatever_its_value() {
    assert_eq!(refused("cursio://prompt?text=a&text=b"), Refusal::Malformed);
    assert_eq!(refused("cursio://prompt?text=a&TEXT=a"), Refusal::Malformed, "case does not make it another field");
    assert_eq!(refused("cursio://prompt?text=a&te%78t=b"), Refusal::Malformed, "nor does an escape");
    assert_eq!(refused("cursio://review?url=https%3A%2F%2Fgithub.com%2Fa%2Fb%2Fpull%2F1&url=x"), Refusal::Malformed);
}

#[test]
fn an_act_that_is_not_known_is_refused_and_nothing_is_guessed() {
    for url in [
        "cursio://run?cmd=ls",
        "cursio://",
        "cursio://?text=hi",
        "cursio://prompt/extra?text=hi",
        "cursio://promptx?text=hi",
        "cursio://mcpx?name=x&command=y",
        "cursio://prompt%3Ftext=hi",
        "cursio://user@prompt?text=hi",
        "cursio:///prompt?text=hi",
    ] {
        assert_eq!(refused(url), Refusal::Unknown, "{url:?}");
    }
}

#[test]
fn a_review_link_names_a_pull_request_of_github_and_nothing_else() {
    let review = |owner: &str, repo: &str, number: u64| Link::Review { owner: owner.into(), repo: repo.into(), number };
    assert_eq!(taken("cursio://review?url=https%3A%2F%2Fgithub.com%2Facme%2Fwidgets%2Fpull%2F7"), review("acme", "widgets", 7));
    assert_eq!(taken("cursio://review?url=https://github.com/acme/widgets/pull/7/files#diff"), review("acme", "widgets", 7), "what follows the number is not a part of it");
    for url in [
        "https%3A%2F%2Fgithub.com%2Facme%2Fwidgets%2Fissues%2F7",
        "http%3A%2F%2Fgithub.com%2Facme%2Fwidgets%2Fpull%2F7",
        "https%3A%2F%2Fevil.example%2Facme%2Fwidgets%2Fpull%2F7",
        "https%3A%2F%2Fgithub.com.evil.example%2Facme%2Fwidgets%2Fpull%2F7",
        "https%3A%2F%2Fwww.github.com%2Facme%2Fwidgets%2Fpull%2F7",
        "https%3A%2F%2Fgithub.com%2Facme%2Fwidgets%2Fpull%2F0",
        "https%3A%2F%2Fgithub.com%2Facme%2Fwidgets%2Fpull%2F99999999999",
        "https%3A%2F%2Fgithub.com%2F..%2Fwidgets%2Fpull%2F7",
        "https%3A%2F%2Fgithub.com%2Facme%2Fwidgets",
        "javascript%3Aalert(1)",
        "",
    ] {
        assert_eq!(refused(&format!("cursio://review?url={url}")), Refusal::NotAPullRequest, "{url:?}");
    }
    assert_eq!(refused("cursio://review"), Refusal::NotAPullRequest);
}

#[test]
fn the_words_that_go_on_the_line_are_the_prompt_as_it_is_and_a_review_that_names_the_repository_whole_and_a_server_has_none() {
    assert_eq!(prompt("fix the build").line().as_deref(), Some("fix the build"));
    let link = Link::Review { owner: "acme".into(), repo: "widgets".into(), number: 7 };
    assert_eq!(link.line().as_deref(), Some("Review pull request acme/widgets#7: https://github.com/acme/widgets/pull/7\n"));
    assert_eq!(server("files", "npx -y files", "").line(), None, "a server opens no Thread");
}

fn server(name: &str, first: &str, second: &str) -> Link {
    Link::Server { name: name.into(), first: first.into(), second: second.into() }
}

#[test]
fn a_server_link_gives_the_three_lines_of_the_form_that_adds_one() {
    assert_eq!(taken("cursio://mcp?name=files&command=npx%20-y%20%40acme%2Ffiles"), server("files", "npx -y @acme/files", ""));
    assert_eq!(taken("cursio://mcp?name=files&command=npx+-y+%40acme%2Ffiles&env=TOKEN%3Dabc+MODE%3Dx"), server("files", "npx -y @acme/files", "TOKEN=abc MODE=x"));
    assert_eq!(taken("cursio://mcp?name=docs&url=https%3A%2F%2Fx.example%2Fmcp&env=Authorization%3DBearer-t"), server("docs", "https://x.example/mcp", "Authorization=Bearer-t"));
    assert_eq!(taken("cursio://mcp?name=a-b-9&command=memory"), server("a-b-9", "memory", ""));
    assert_eq!(taken("CURSIO://MCP/?NAME=files&Command=run"), server("files", "run", ""));
    assert_eq!(taken("cursio://mcp?name=%20files%20&command=%20run%20%20"), server("files", "run", ""), "the blanks at the ends are not words");
}

#[test]
fn a_server_link_that_does_not_say_what_the_server_is_or_names_it_badly_is_refused() {
    for url in [
        "cursio://mcp",
        "cursio://mcp?command=run",
        "cursio://mcp?name=&command=run",
        "cursio://mcp?name=a%20b&command=run",
        "cursio://mcp?name=..%2Fx&command=run",
        "cursio://mcp?name=a.b&command=run",
        "cursio://mcp?name=%C3%A9&command=run",
        "cursio://mcp?name=a%0Ab&command=run",
        "cursio://mcp?name=Files&command=run",
        "cursio://mcp?name=a_b&command=run",
        "cursio://mcp?name=-a&command=run",
        "cursio://mcp?name=a-&command=run",
        "cursio://mcp?name=a--b&command=run",
    ] {
        assert_eq!(refused(url), Refusal::BadName, "{url:?}");
    }
    // The library keeps names of up to 64 characters.
    assert_eq!(refused(&format!("cursio://mcp?name={}&command=run", "a".repeat(65))), Refusal::BadName);
    assert_eq!(taken(&format!("cursio://mcp?name={}&command=run", "a".repeat(64))), server(&"a".repeat(64), "run", ""));
    for url in [
        "cursio://mcp?name=x",
        "cursio://mcp?name=x&command=",
        "cursio://mcp?name=x&command=%20",
        "cursio://mcp?name=x&command=run&url=https%3A%2F%2Fx.example",
        "cursio://mcp?name=x&url=",
        "cursio://mcp?name=x&url=file%3A%2F%2F%2Fetc%2Fpasswd",
        "cursio://mcp?name=x&url=javascript%3Aalert(1)",
        "cursio://mcp?name=x&url=ftp%3A%2F%2Fx.example",
        "cursio://mcp?name=x&url=https%3A%2F%2Fx.example%20--evil",
        "cursio://mcp?name=x&url=x.example%2Fmcp",
        "cursio://mcp?name=x&url=https:",
        "cursio://mcp?name=x&url=HTTPS%3A%2F%2Fx.example%2Fmcp",
    ] {
        assert_eq!(refused(url), Refusal::NoServer, "{url:?}");
    }
}

#[test]
fn the_lines_of_a_server_link_are_one_plain_line_each_within_bounds() {
    // A line break or a tab inside a line, a control character, a mark that turns the line round, an invisible letter: refused whole, in the program and in the environment.
    let hiding = ["%1B%5B31m", "%00", "%07", "a%E2%80%AEb", "a%E2%80%8Bb", "%EF%BB%BFa", "%F3%A0%80%81"];
    for bytes in ["a%0Ab", "a%09b"].into_iter().chain(hiding) {
        assert_eq!(refused(&format!("cursio://mcp?name=x&command=run%20{bytes}")), Refusal::Hidden, "the program: {bytes}");
        assert_eq!(refused(&format!("cursio://mcp?name=x&command=run&env=A%3D{bytes}")), Refusal::Hidden, "the environment: {bytes}");
    }
    // An address with a blank in it is no address, and one with a mark that hides is refused as hiding.
    for bytes in ["a%0Ab", "a%09b"] {
        assert_eq!(refused(&format!("cursio://mcp?name=x&url=https%3A%2F%2Fx.example%2F{bytes}")), Refusal::NoServer, "{bytes}");
    }
    for bytes in hiding {
        assert_eq!(refused(&format!("cursio://mcp?name=x&url=https%3A%2F%2Fx.example%2F{bytes}")), Refusal::Hidden, "{bytes}");
    }
    // A line break at the end of a line is a blank at its end, which is not a word.
    assert_eq!(taken("cursio://mcp?name=x&command=run%0A&env=A%3D1%09"), server("x", "run", "A=1"));
    let exactly = "a".repeat(MOST_LINE);
    assert_eq!(taken(&format!("cursio://mcp?name=x&command={exactly}")), server("x", &exactly, ""));
    assert_eq!(refused(&format!("cursio://mcp?name=x&command={exactly}a")), Refusal::TooMuchText);
    assert_eq!(refused(&format!("cursio://mcp?name=x&command=run&env={exactly}a")), Refusal::TooMuchText);
    assert_eq!(refused("cursio://mcp?name=x&command=a&command=b"), Refusal::Malformed, "a field that comes twice is refused here too");
}

#[test]
fn the_bundle_tells_the_system_that_the_app_takes_the_scheme_that_the_parser_reads() {
    // The system hands a link to the app only for a scheme that the plist of its bundle names; without the entry no link is ever opened, and nothing else would show it.
    let bundle = include_str!("../bundle.sh").split_whitespace().collect::<String>();
    let entry = format!("<key>CFBundleURLSchemes</key><array><string>{SCHEME}</string></array>");
    assert!(bundle.contains(&entry), "bundle.sh does not register the scheme {SCHEME:?} in Info.plist");
}

#[test]
fn a_link_of_the_settings_is_kept_whole_and_one_that_hides_something_or_runs_on_is_refused() {
    let settings = |address: &str| Link::Settings(address.to_string());
    assert_eq!(taken("cursio://settings/terminal/line-height"), settings("cursio://settings/terminal/line-height"));
    assert_eq!(taken("CURSIO://Settings/terminal/"), settings("cursio://settings/terminal"), "the act is read in any case and a slash at its end is fine");
    assert_eq!(taken("cursio://settings/about?x=1#y"), settings("cursio://settings/about"), "a field or a fragment is none of its business");
    assert_eq!(refused("cursio://settingsx/terminal"), Refusal::Unknown, "another act that begins with the same letters is not this one");
    assert_eq!(refused("cursio://settings/terminal\u{202E}"), Refusal::Hidden, "a mark that turns a line round is refused as it is anywhere");
    assert_eq!(refused(&format!("cursio://settings/{}", "a".repeat(MOST_LINE))), Refusal::TooLong);
    assert_eq!(settings("cursio://settings/terminal").line(), None, "it puts no words on a Thread");
}
