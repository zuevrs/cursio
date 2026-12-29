//! The failures of the road to an agent's servers, told with the servers named (`reach`): one table of what the programs say, as each of them says it, and the one plain sentence that a person
//! reads for it, with whose side it is; then, for every cause, the text that must keep the table's own line because it is not about the vendor's servers (a router on this Mac, a gateway of the
//! person's company, a cloud that serves the model, a name that only looks like the vendor's), and the agents that have no servers of their own. No program runs here: what a program said is a text.

use super::*;
use crate::thread_states::ended::plain_here;
use crate::thread_states::{plain_error, reason_line};
use crate::vendors::{self, VendorId};

/// The agent, what its program said, the cause that the table reads it as, and the sentence that a person reads.
const ROADS: &[(&str, &str, Cause, &str)] = &[
    ("Claude Code", "API Error: Unable to connect to API (ConnectionRefused)", Cause::Lost, "Cursio cannot reach Claude\u{2019}s servers from this network"),
    ("Claude Code", "API Error: Unable to connect to API (FailedToOpenSocket)", Cause::Lost, "Cursio cannot reach Claude\u{2019}s servers from this network"),
    ("Claude Code", "API Error: Connection error.", Cause::Lost, "The connection to Claude\u{2019}s servers was lost"),
    ("Claude Code", "API Error: Request timed out.", Cause::TimedOut, "Claude\u{2019}s servers did not answer in time"),
    ("Claude Code", "API Error: Unable to connect to API (ENOTFOUND)", Cause::NoAddress, "This network could not find Claude\u{2019}s servers"),
    ("Claude Code", "API Error: Unable to connect to API (SELF_SIGNED_CERT_IN_CHAIN)", Cause::NotVerified, "The certificate of Claude\u{2019}s servers was not accepted on this network"),
    ("Claude Code", "App unavailable in region", Cause::Region, "Claude\u{2019}s servers do not serve this country or network"),
    (
        "Codex",
        "stream disconnected before completion: error sending request for url (https://api.openai.com/v1/responses)",
        Cause::Lost,
        "The connection to OpenAI\u{2019}s servers was lost",
    ),
    (
        "Codex",
        "error sending request for url (https://api.openai.com/v1/responses): error trying to connect: tcp connect error: Connection refused (os error 111)",
        Cause::Lost,
        "Cursio cannot reach OpenAI\u{2019}s servers from this network",
    ),
    (
        "Codex",
        "error sending request for url (https://chatgpt.com/backend-api/codex/responses): dns error: failed to lookup address information: Name or service not known",
        Cause::NoAddress,
        "This network could not find OpenAI\u{2019}s servers",
    ),
    ("Codex", "error sending request for url (https://api.openai.com/v1/responses): operation timed out", Cause::TimedOut, "OpenAI\u{2019}s servers did not answer in time"),
    (
        "Codex",
        "error sending request for url (https://api.openai.com/v1/responses): error trying to connect: invalid peer certificate: UnknownIssuer",
        Cause::NotVerified,
        "The certificate of OpenAI\u{2019}s servers was not accepted on this network",
    ),
    ("Codex", "403 Country, region, or territory not supported", Cause::Region, "OpenAI\u{2019}s servers do not serve this country or network"),
    (
        "Gemini CLI",
        r#"{"error":{"code":400,"message":"User location is not supported for the API use.","status":"FAILED_PRECONDITION"}}"#,
        Cause::Region,
        "Google\u{2019}s servers do not serve this country or network",
    ),
    // The same refusal as the line that Antigravity says as its answer (`status (code N): message`, with no body of JSON round it).
    (
        "Antigravity",
        "FAILED_PRECONDITION (code 400): User location is not supported for the API use.",
        Cause::Region,
        "Google\u{2019}s servers do not serve this country or network",
    ),
    ("Cursor Agent", "ConnectError: [unavailable] read ECONNRESET", Cause::Lost, "The connection to Cursor\u{2019}s servers was lost"),
];

#[test]
fn each_way_the_road_to_the_servers_fails_is_one_plain_sentence_that_names_the_servers_and_whose_side_it_is() {
    for (who, said, cause, sentence) in ROADS {
        assert_eq!(cause_of(&parts_of(said)), *cause, "{who}: {said}");
        let table = plain_error(said);
        let told = named_plain(table.clone(), who);
        assert_eq!(told.line, *sentence, "{who}: {said}");
        assert!(told.line.chars().count() <= MOST_LINE && !told.line.contains('\n') && !told.line.ends_with('.'), "{who}: a calm line: {}", told.line);
        assert_eq!((told.action, told.also, told.note.as_deref()), (table.action, table.also, table.note.as_deref()), "{who}: the way out is the table's");
        assert_eq!(told.details, table.details, "{who}: what the program said stays whole behind `more`");
        assert!(!told.line.contains(said.trim()) && !told.line.to_ascii_lowercase().contains("error"), "{who}: the program's own words are never the line: {}", told.line);
    }
}

#[test]
fn the_sentence_is_what_a_person_reads_at_every_door_that_tells_a_failure() {
    for (who, said, _, sentence) in ROADS {
        assert_eq!(reason_line(who, said), *sentence, "{who}: the card of a Thread that did not open");
        assert_eq!(plain_here(plain_error(said), who, true).line, *sentence, "{who}: the card over the field and its ways out");
        assert_eq!(plain_here(plain_error(said), who, false).line, *sentence, "{who}: on another computer too");
    }
}

/// A cause that the road can fail by, with a text of each shape that it has, for an agent that is a client of any provider: it has no servers of its own to name.
const SAID: &[&str] = &[
    "ECONNREFUSED",
    "read ECONNRESET",
    "Request timed out.",
    "getaddrinfo ENOTFOUND api.example.com",
    "unable to verify the first certificate",
    "403 Country, region, or territory not supported",
];

#[test]
fn an_agent_that_has_no_servers_of_its_own_keeps_the_tables_line() {
    for who in ["omp", "pi", "OpenCode", "dsh", "Hermes Agent", "", "   ", "Mine"] {
        for said in SAID {
            let table = plain_error(said);
            assert_eq!(named_plain(table.clone(), who), table, "{who:?}: {said}");
            assert_eq!(line_for(who, said), None, "{who:?}: {said}");
        }
    }
    // And the table's own line for a refusal of the road is still the generic one, as it was.
    assert_eq!(plain_error("ECONNREFUSED").line, "The connection was lost");
}

#[test]
fn the_agents_with_servers_of_their_own_are_named_by_the_company_and_the_others_by_none() {
    let expected = |id: VendorId| -> Option<&'static str> {
        match id {
            VendorId::Claude => Some("Claude"),
            VendorId::Codex => Some("OpenAI"),
            VendorId::Cursor => Some("Cursor"),
            VendorId::Gemini | VendorId::Antigravity => Some("Google"),
            VendorId::Grok => Some("xAI"),
            VendorId::Droid => Some("Factory"),
            VendorId::Devin => Some("Devin"),
            _ => None,
        }
    };
    for id in vendors::all() {
        let service = service_of(*id);
        assert_eq!(service.map(|service| service.name), expected(*id), "{id:?}");
        if let Some(service) = service {
            assert!(!service.domains.is_empty(), "{id:?}: a company whose hosts are none is never the one named");
            for domain in service.domains {
                assert!(domain.contains('.') && !domain.starts_with('.') && domain.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '.' || ch == '-'), "{id:?}: {domain}");
            }
        }
    }
}

/// Text that the table reads as a cause of the road to the servers, and that is NOT about the servers of the agent that said it: the line stays the table's. The third is why.
const KEPT: &[(&str, &str, &str)] = &[
    // Lost and refused: a program of the person's or a router, never a vendor.
    ("Codex", "error sending request for url (http://127.0.0.1:8790/v1/responses): error trying to connect: tcp connect error: Connection refused (os error 111)", "the router on this Mac"),
    ("Claude Code", "API Error: Unable to connect to API (ConnectionRefused) http://localhost:8790", "localhost"),
    ("Claude Code", "API Error: Unable to connect to API (ConnectionRefused) [::1]:8790", "the loopback address of IPv6"),
    ("Codex", "error sending request for url (http://192.168.1.20:11434/v1/responses): Connection refused", "an address of the person's own network"),
    ("Codex", "connect ECONNREFUSED 172.20.0.5:443", "a private address of 172.16.0.0/12"),
    ("Claude Code", "connect ECONNREFUSED nas.local:8080", "a name that only the person's network has"),
    // Timed out: a gateway of the person's company is not Claude's, or OpenAI's.
    ("Codex", "error sending request for url (https://llm-gateway.corp.example/v1/responses): operation timed out", "a gateway of the person's company"),
    // No address: a cloud that serves the model, a name that only begins with the company's, and one that only ends like it.
    ("Claude Code", "getaddrinfo ENOTFOUND bedrock-runtime.us-east-1.amazonaws.com", "a cloud that serves the model"),
    ("Claude Code", "getaddrinfo ENOTFOUND api.anthropic.com.evil.example", "a name that only begins with the company's"),
    ("Claude Code", "getaddrinfo ENOTFOUND api.evilanthropic.com", "a name that only ends like the company's"),
    ("Codex", "dial tcp: lookup api.internal.example: no such host", "a name that is the person's"),
    // Not verified: the proxy of a company re-signs what it carries, and it is the proxy that is named.
    ("Codex", "error sending request for url (https://proxy.corp.example:3128/): invalid peer certificate: UnknownIssuer", "a company's proxy"),
    // A country that is not served, said by a gateway that is not the vendor's.
    ("Codex", "403 Country, region, or territory not supported (https://api.my-gateway.example/v1)", "a gateway of the person's"),
    // Not the road at all: a service that is busy, a request that was refused, and a text of no form.
    ("Claude Code", r#"API Error: 529 {"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#, "the service is busy"),
    ("Claude Code", "API Error: 400 invalid_request_error: prompt is too long", "a request that was refused"),
    ("Claude Code", "\u{0}\u{1}\u{2} ???", "a text of no known form"),
    ("Claude Code", "", "nothing said"),
];

#[test]
fn what_is_not_about_the_servers_of_the_agent_keeps_the_tables_line() {
    for (who, said, why) in KEPT {
        let table = plain_error(said);
        assert_eq!(named_plain(table.clone(), who), table, "{who}: {why}: {said}");
        assert_eq!(line_for(who, said), None, "{who}: {why}: {said}");
        assert_eq!(reason_line(who, said), table.line, "{who}: {why}: the card says the table's line too");
    }
}

#[test]
fn a_line_that_is_not_the_tables_own_for_its_cause_is_left_as_it_is() {
    // A start that was given up on says its own sentence, and the words of what the launcher printed first are behind it: they are the launcher's (npm's) and not the agent's servers'.
    let mut plain = plain_error("getaddrinfo ENOTFOUND api.anthropic.com");
    assert_eq!(plain.line, "The address of the service was not found", "the table's line, and the guard below is of it");
    plain.line = "Claude Code did not start in time".to_string();
    assert_eq!(named_plain(plain.clone(), "Claude Code"), plain, "its own sentence is not changed");
    // Nothing behind `more`: the line is the program's own words, and there is nothing to read a cause from.
    let silent = Plain { line: "Rate limit reached".to_string(), action: None, also: None, details: String::new(), note: None };
    assert_eq!(named_plain(silent.clone(), "Claude Code"), silent);
}

#[test]
fn a_company_owns_its_domains_and_the_names_below_them_and_no_other_name() {
    let claude = service_of(VendorId::Claude).expect("Claude Code has servers of its own");
    for (host, owned) in [
        ("anthropic.com", true),
        ("api.anthropic.com", true),
        ("a.b.claude.ai", true),
        ("evilanthropic.com", false),
        ("anthropic.com.evil.example", false),
        ("anthropic.company", false),
        ("claude.ai.", false),
        ("com", false),
        ("", false),
    ] {
        assert_eq!(claude.owns(host), owned, "{host:?}");
    }
}

#[test]
fn the_hosts_that_a_text_names_are_read_from_its_urls_and_from_the_name_that_a_lookup_failed_for() {
    for (said, hosts) in [
        ("error sending request for url (https://api.openai.com/v1/responses): error trying to connect", vec!["api.openai.com"]),
        ("https://user:secret@Api.Example.com:8443/v1?x=1", vec!["api.example.com"]),
        ("getaddrinfo ENOTFOUND api.example.com", vec!["api.example.com"]),
        ("getaddrinfo EAI_AGAIN registry.example.org", vec!["registry.example.org"]),
        ("dial tcp: lookup api.example.com: no such host", vec!["api.example.com"]),
        ("http://[::1]:8790/v1", vec!["::1"]),
        ("two at once: http://a.example/x and https://b.example:1/y", vec!["a.example", "b.example"]),
        ("https://exämple.com/x", vec!["exämple.com"]),
        // The `address` of `failed to lookup address information` is no name; a text with no URL and no failed lookup names no host.
        ("dns error: failed to lookup address information: Name or service not known", vec![]),
        ("Connection error.", vec![]),
        ("", vec![]),
        ("see ://", vec![]),
        ("https://@@@/", vec![]),
    ] {
        assert_eq!(hosts_in(said), hosts, "{said:?}");
    }
}

#[test]
fn nothing_that_a_person_can_type_makes_the_reading_of_hosts_and_addresses_panic_or_name_a_host_that_is_not_there() {
    let long = "a.".repeat(5_000);
    for said in ["://://://", "\u{0}://\u{0}", "https://", "https://:::/", "::::", "[[[[", "1.1.1.1.1.1.1.1", "999.999.999.999", "ENOTFOUND", "ENOTFOUND ", "lookup . .", long.as_str(), "\u{2019}://\u{1F600}"] {
        for host in hosts_in(said) {
            assert!(!host.is_empty() && !host.starts_with('.') && !host.ends_with('.'), "{said:?}: {host:?}");
        }
        let _ = names_a_local_address(said);
        let _ = line_for("Claude Code", said);
        let _ = named_plain(plain_error(said), "Claude Code");
    }
}

#[test]
fn an_address_of_this_computer_or_of_its_own_network_is_told_from_one_of_the_internet() {
    for (text, local) in [
        ("connect ECONNREFUSED 127.0.0.1:8790", true),
        ("http://localhost:11434/v1", true),
        ("LOCALHOST", true),
        ("[::1]:80", true),
        ("0.0.0.0:80", true),
        ("10.0.0.1", true),
        ("172.16.0.1", true),
        ("172.31.255.255", true),
        ("192.168.1.1", true),
        ("169.254.169.254", true),
        ("nas.lan:80", true),
        ("db.internal", true),
        ("printer.local", true),
        ("172.32.0.1", false),
        ("172.15.0.1", false),
        ("8.8.8.8", false),
        ("api.anthropic.com", false),
        ("api.langchain.com", false),
        ("a.lanes.example", false),
        ("version 1.2.3.4 of the tool", false),
        ("version 1.2.3.4.5 of the tool", false),
        ("256.1.1.1", false),
        ("1.2.3", false),
        ("...", false),
        ("", false),
    ] {
        assert_eq!(names_a_local_address(text), local, "{text:?}");
    }
}

#[test]
fn every_sentence_of_every_company_is_one_calm_line_that_fits() {
    let texts = ["ECONNREFUSED", "read ECONNRESET", "Request timed out.", "getaddrinfo ENOTFOUND api.example.com", "self signed certificate", "403 Country, region, or territory not supported"];
    let mut told = 0;
    for id in vendors::all() {
        let Some(service) = service_of(*id) else { continue };
        for said in texts {
            let parts = parts_of(said);
            let Some(line) = named(cause_of(&parts), &parts, service) else { panic!("{id:?}: {said} has a sentence") };
            told += 1;
            assert!(line.chars().count() <= MOST_LINE, "{line}");
            assert!(line.contains(service.name) && line.contains('\u{2019}'), "{line}: it names the company and says it as a person does");
            // A sentence begins with a capital, or with the company's own name where that is written with a small letter (`xAI`).
            assert!(line.chars().next().is_some_and(|first| first.is_uppercase() || service.name.starts_with(first)) && !line.ends_with('.') && !line.contains('\n'), "{line}");
            assert!(!line.starts_with("Could not") && !line.starts_with("Cannot"), "{line}");
        }
    }
    assert!(told >= 6 * 8, "eight agents have servers of their own, and each is told six ways: {told}");
    // A cause that is not about the road has no sentence of this kind.
    let busy = parts_of("503 Service Unavailable");
    assert_eq!(named(cause_of(&busy), &busy, service_of(VendorId::Claude).expect("Claude Code has servers of its own")), None);
}
