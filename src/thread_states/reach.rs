//! The failures that are about the way to an agent's servers, told with the servers named and, where the words say it, whose side it is.
//!
//! `errors_form` says what happened by the FORM of the text and never by whose agent said it, so its line for a connection that dropped, a service that did not answer, a name with no
//! address, a certificate that was not accepted or a country that is not served fits every provider (`The connection was lost`). Where the agent is one whose own program talks to one
//! company's servers (Claude Code to Claude's, Codex to OpenAI's), a person can be told which servers it is and who has the trouble, in the one sentence that the Thread has for it:
//! `Cursio cannot reach Claude’s servers from this network`. The cause is still the table's (`cause_of`); only the sentence is made for the agent, and only where it is true to make it:
//!   - an agent that talks to any provider the person names (omp, pi, OpenCode, dsh, Hermes) has no servers of its own to name, and keeps the table's line;
//!   - a text that names an address of this computer or of its own network (a router that is down, Ollama on the same Mac) is no fault of a vendor's servers, and keeps the table's line;
//!   - a text that names a host that is not the company's own (a gateway of the person's company, a cloud that serves the model) is about that host, and keeps the table's line;
//!   - a line that is not the table's own for its cause (a start that was given up on, the engine's own sentence, a refusal of the provider) is left as it is.
//!
//! What was said is whole behind `more` for every line, as for the table's (`Plain::details`), so a person who wants the program's words reads them there and never as the line.

use super::errors_form::{Cause, Parts, cause_of, parts_of};
use super::{MOST_LINE, Plain, clean_error_words, cut_at_word};
use crate::vendors::service::{Service, service_of};

/// The words that say that the way to the servers is closed, and not that a connection that was open dropped: nobody answered at that address, or there is no road to it.
const UNREACHABLE: &[&str] = &[
    "econnrefused",
    "connection_refused",
    "ehostunreach",
    "enetunreach",
    "no_route_to_host",
    "network_is_unreachable",
    "network_error",
    "fetch_failed",
    "connection_failed",
    "unable_to_connect",
    "connectionrefused",
    "failedtoopensocket",
];

/// The line of `cause` for the servers of `service`, where there is one for it. The sentences name who has the trouble: this network (it cannot reach them, it cannot find them, it
/// does not have the certificate right), or the servers (they did not answer, they do not serve this country or network). `parts` is the text, which says whether the road was closed
/// or a connection that was open dropped (`UNREACHABLE`).
fn named(cause: Cause, parts: &Parts, service: &Service) -> Option<String> {
    let name = service.name;
    let line = match cause {
        Cause::Lost if UNREACHABLE.iter().any(|phrase| parts.says(phrase)) => tr_f!("Cursio cannot reach {service}\u{2019}s servers from this network", service = name),
        Cause::Lost => tr_f!("The connection to {service}\u{2019}s servers was lost", service = name),
        Cause::TimedOut => tr_f!("{service}\u{2019}s servers did not answer in time", service = name),
        Cause::NoAddress => tr_f!("This network could not find {service}\u{2019}s servers", service = name),
        Cause::NotVerified => tr_f!("The certificate of {service}\u{2019}s servers was not accepted on this network", service = name),
        Cause::Region => tr_f!("{service}\u{2019}s servers do not serve this country or network", service = name),
        _ => return None,
    };
    Some(cut_at_word(&line, MOST_LINE))
}

/// Whether the text names an address that is this computer's or its own network's: `localhost`, a loopback or private address of IPv4, `::1`, or a name that only a network of its own
/// has (`.local`, `.internal`, `.lan`). A refusal there is a router or a program of the person's that is not running, and no servers of a vendor are in it.
fn names_a_local_address(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if ["localhost", "[::1]", "::1"].iter().any(|mark| lower.contains(mark)) || [".local", ".internal", ".lan"].iter().any(|ending| ends_a_name(&lower, ending)) {
        return true;
    }
    text.split(|ch: char| !(ch.is_ascii_digit() || ch == '.')).filter_map(address_of).any(is_local_address)
}

/// Whether `ending` ends a name somewhere in `lower`: it is followed by a mark or by the end, and not by more of a word (`.lan` ends `nas.lan:8080` and not `api.langchain.com`).
fn ends_a_name(lower: &str, ending: &str) -> bool {
    lower.match_indices(ending).any(|(at, _)| !lower[at + ending.len()..].chars().next().is_some_and(|next| next.is_ascii_alphanumeric() || next == '-'))
}

/// The four numbers of a dotted address of IPv4 that `word` is, none for any other word (a version of a program with four numbers is one too, and is told as an address: it only keeps the table's line).
fn address_of(word: &str) -> Option<[u8; 4]> {
    let mut numbers = word.split('.');
    let mut address = [0u8; 4];
    for slot in &mut address {
        *slot = numbers.next()?.parse().ok()?;
    }
    numbers.next().is_none().then_some(address)
}

fn is_local_address(address: [u8; 4]) -> bool {
    matches!(address, [0 | 10 | 127, ..] | [192, 168, ..] | [169, 254, ..]) || (address[0] == 172 && (16..=31).contains(&address[1]))
}

/// The host that a URL starts with, from what follows its `://`: no sign-in in front of it, no port or path after it, in lower case (`user:key@Api.Example.com:443/v1` is `api.example.com`).
fn host_of(after_scheme: &str) -> String {
    // An address of IPv6 stands in brackets, and the closing one is no end of the URL: `[::1]:8790` is the host `::1`.
    let mut in_address = false;
    let mut end = after_scheme.len();
    for (at, ch) in after_scheme.char_indices() {
        if in_address {
            if ch == ']' {
                in_address = false;
                continue;
            }
            if ch.is_ascii_hexdigit() || matches!(ch, ':' | '.' | '%') {
                continue;
            }
        } else if ch == '[' {
            in_address = true;
            continue;
        }
        if ch.is_whitespace() || matches!(ch, '/' | '?' | '#' | ')' | ']' | '"' | '\'' | '<' | '>' | ',' | ';') {
            end = at;
            break;
        }
    }
    let authority = &after_scheme[..end];
    let host = authority.rsplit('@').next().unwrap_or(authority);
    let host = match host.rsplit_once(':') {
        Some((name, port)) if !port.is_empty() && port.chars().all(|ch| ch.is_ascii_digit()) => name,
        _ => host,
    };
    host.trim_matches(['[', ']', '.']).to_ascii_lowercase()
}

/// The hosts that the text names: those of its URLs, and the name that comes after `ENOTFOUND`, `EAI_AGAIN` and `lookup` where it has a dot in it (`getaddrinfo ENOTFOUND api.example.com`,
/// `dial tcp: lookup api.example.com: no such host`; the `address` of `failed to lookup address information` is no name).
fn hosts_in(text: &str) -> Vec<String> {
    let mut hosts: Vec<String> = text.match_indices("://").map(|(at, _)| host_of(&text[at + 3..])).collect();
    let words: Vec<&str> = text.split(|ch: char| ch.is_whitespace() || matches!(ch, '(' | ')' | ',' | ';' | '"' | '\'' | ':')).filter(|word| !word.is_empty()).collect();
    for pair in words.windows(2) {
        if ["enotfound", "eai_again", "lookup"].iter().any(|key| pair[0].eq_ignore_ascii_case(key)) && pair[1].contains('.') {
            hosts.push(pair[1].trim_matches('.').to_ascii_lowercase());
        }
    }
    hosts.retain(|host| !host.is_empty());
    hosts
}

/// The line that the Thread of `who` says of the failure `said` (what the program said, as `plain_error_for` read it), where the servers of the agent can be named and the failure is of the
/// road to them. None where the table's line is the one to say.
pub(crate) fn line_for(who: &str, said: &str) -> Option<String> {
    let service = service_of(crate::vendors::by_name(who)?)?;
    let said = clean_error_words(said);
    if said.is_empty() || names_a_local_address(said) || hosts_in(said).iter().any(|host| !service.owns(host)) {
        return None;
    }
    let parts = parts_of(said);
    named(cause_of(&parts), &parts, service)
}

/// `plain` as the Thread of `who` says it: the line of a failure of the road to the servers, with the servers named, where `line_for` has one and the line is the table's own for its
/// cause. The button and what was said behind `more` are as they were.
pub(crate) fn named_plain(mut plain: Plain, who: &str) -> Plain {
    if plain.details.is_empty() {
        return plain;
    }
    let parts = parts_of(&plain.details);
    if plain.line == cause_of(&parts).line(&parts)
        && let Some(line) = line_for(who, &plain.details)
    {
        plain.line = line;
    }
    plain
}

#[cfg(test)]
#[path = "reach_tests.rs"]
mod tests;
