//! Signing in to omp from the Thread. omp's RPC mode lists the providers it can sign in to (`get_login_providers`) and signs in to one (`login`); the
//! bridge sends and reads both (`omp_rpc.rs`), and this is what the Thread and the window say of them: the providers are told to the window that
//! lists them, the page of the sign-in is opened and said in a note with the words that omp gives with it (the code to enter where the page asks for
//! one), and the end is a note that says how it went. A code that is to be pasted comes as the Thread's ordinary question, which is omp's own
//! `input` request (`omp_rpc::translate_event_to_acp`), and so is not made here.

use super::*;
use super::account::identity::provider_id;

/// The most providers that one event carries, and the longest id, name and line of words of one: they are omp's words, and a window takes an event
/// of a bound size.
const MOST_PROVIDERS: usize = 200;
const ID_CHARS: usize = 80;
const NAME_CHARS: usize = 80;
const WORDS_CHARS: usize = 300;
/// The longest address of a sign-in's page that is opened: an OAuth address carries a long query, and none is longer than a link is.
const MOST_ADDRESS: usize = 2048;

/// What a note calls a provider: the name that omp gave it, and else its id.
pub(super) fn shown_name(name: &str, id: &str) -> String {
    crate::wire::tidy(name, NAME_CHARS).or_else(|| crate::wire::tidy(id, ID_CHARS)).unwrap_or_else(|| "the provider".to_string())
}

/// Whether the page that omp opens a sign-in with is one that the window may open: `https`, a plain host (letters, digits, `.` and `-`, and a port) with
/// no name or secret before it, and nothing in it that is a space, a control sign, a sign that takes no room or a backslash. What is not is said in the
/// Thread and never opened: the address is the agent's text, and a window opens no other scheme for it.
fn is_sign_in_page(address: &str) -> bool {
    let Some(rest) = address.strip_prefix("https://") else { return false };
    if address.len() > MOST_ADDRESS || address.chars().any(|ch| ch.is_control() || ch.is_whitespace() || crate::graphemes::is_unseen(ch) || ch == '\\') {
        return false;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let (name, port) = host.split_once(':').unwrap_or((host, ""));
    !name.is_empty()
        && !name.starts_with(['.', '-'])
        && name.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-'))
        && port.chars().all(|ch| ch.is_ascii_digit())
}

impl Engine {
    /// The window of the providers opened: omp is asked which it can sign in to, and the answer comes back as `omp_login_providers`. Only omp's
    /// bridge has the command.
    pub(super) fn read_login_providers(&mut self, out: &mut Vec<Out>) {
        if self.opts.omp_rpc && !self.profile_blocked(out) {
            out.push(Out::Agent(notice("omp/login_providers", json!({}))));
        }
    }

    /// A provider was picked in that window: omp is told to sign in to it, and the Thread says so at once, so that a sign-in that waits for a
    /// browser is not silent. `name` is what the window calls the provider.
    pub(super) fn sign_in_to_provider(&mut self, provider: String, name: String, out: &mut Vec<Out>) {
        if !self.opts.omp_rpc {
            return;
        }
        let Some(provider) = provider_id(&provider, ID_CHARS) else {
            self.read_login_providers(out);
            return;
        };
        if self.profile_blocked(out) {
            return;
        }
        let name = shown_name(&name, provider);
        self.window(out, chat::Event::Note { text: tr_f!("Signing in to {who}\u{2026}", who = name), bad: false });
        out.push(Out::Agent(notice("omp/login", json!({"providerId": provider, "name": name}))));
    }

    /// What omp said of the providers it can sign in to (`omp_login_providers`), or why it could not say: the window is told them whole.
    pub(super) fn login_providers_told(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.opts.omp_rpc || self.profile_blocked(out) {
            return;
        }
        let flag = |row: &Value, key: &str| row.get(key).and_then(Value::as_bool).unwrap_or(false);
        let providers: Vec<chat::LoginProvider> = update
            .get("providers")
            .and_then(Value::as_array)
            .map(|rows| {
                let mut ids = std::collections::HashSet::new();
                let mut duplicates = std::collections::HashSet::new();
                for id in rows.iter().filter_map(|row| row.get("id")?.as_str()) {
                    if !ids.insert(id) {
                        duplicates.insert(id);
                    }
                }
                rows.iter()
                    .filter_map(|row| {
                        let id = provider_id(row.get("id")?.as_str()?, ID_CHARS)?;
                        if duplicates.contains(id) {
                            return None;
                        }
                        let id = id.to_owned();
                        let name = text(row, "name").and_then(|name| crate::wire::tidy(name, NAME_CHARS)).unwrap_or_default();
                        Some(chat::LoginProvider { id, name, available: flag(row, "available"), authenticated: flag(row, "authenticated") })
                    })
                    .take(MOST_PROVIDERS)
                    .collect()
            })
            .unwrap_or_default();
        let error = text(update, "error").and_then(|why| crate::wire::tidy(why, WORDS_CHARS));
        let providers = if update.get("error").is_some() { Vec::new() } else { providers };
        self.window(out, chat::Event::LoginProviders { providers, error });
    }

    /// The page that omp opens the sign-in with, and the words it gives with it (`omp_login_link`): the window opens the page, and the Thread says
    /// where it is and what omp says to do there. A page that is no plain web address is said and not opened.
    pub(super) fn login_link_told(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.opts.omp_rpc || self.profile_blocked(out) {
            return;
        }
        let name = shown_name(text(update, "name").unwrap_or_default(), text(update, "providerId").unwrap_or_default());
        let address = update.get("url").and_then(Value::as_str).unwrap_or_default();
        let words = text(update, "instructions").and_then(|words| crate::wire::tidy(words, WORDS_CHARS));
        if !is_sign_in_page(address) {
            let shown = crate::wire::tidy(address, WORDS_CHARS).unwrap_or_default();
            let said = tr_f!("Signing in to {name}: omp asked for a page that is not a plain https address, so it was not opened: {shown}", name = name, shown = shown);
            self.window(out, chat::Event::Note { text: said, bad: true });
            return;
        }
        self.window(out, chat::Event::OpenUrl { url: address.to_string() });
        let mut said = tr_f!("Signing in to {name}: the page is {address}", name = name, address = address);
        if let Some(words) = words {
            said.push_str(&format!(". {words}"));
        }
        self.window(out, chat::Event::Note { text: said, bad: false });
    }

    /// The sign-in ended (`omp_login_done`): a note says how it went, with omp's own reason where it did not.
    pub(super) fn login_done(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.opts.omp_rpc || self.profile_blocked(out) {
            return;
        }
        let name = shown_name(text(update, "name").unwrap_or_default(), text(update, "providerId").unwrap_or_default());
        // The bridge refreshes models on success. Re-read availability and
        // authentication even on failure, since a previous login may have expired.
        self.read_login_providers(out);
        let valid = update.get("providerId").and_then(Value::as_str).and_then(|id| provider_id(id, ID_CHARS));
        if valid.is_none() && update.get("error").is_none() {
            self.window(out, chat::Event::Note { text: tr!("omp gave no reason").to_string(), bad: true });
            return;
        }
        match update.get("error") {
            None => self.window(out, chat::Event::Note { text: tr_f!("Signed in to {name}.", name = name), bad: false }),
            Some(why) => {
                let why = why.as_str().and_then(|why| crate::wire::tidy(why, WORDS_CHARS)).unwrap_or_else(|| tr!("omp gave no reason").to_string());
                self.window(out, chat::Event::Note { text: tr_f!("Signing in to {name} failed: {why}", name = name, why = why), bad: true });
            }
        }
    }
}

#[cfg(test)]
mod login_tests {
    use super::*;

    #[test]
    fn conflicting_rows_and_failed_queries_never_offer_stale_logins() {
        let mut engine = Engine::new(Options { omp_rpc: true, ..crate::acp::tests::chatty() });
        let mut out = Vec::new();
        let mut update = json!({"providers": [
            {"id":"a", "authenticated":true}, {"id":"a", "authenticated":false},
            {"id":" b"}, {"id":"b", "authenticated":false, "available":true}
        ]});
        engine.login_providers_told(&update, &mut out);
        update["error"] = json!("expired");
        engine.login_providers_told(&update, &mut out);
        let mut lists = out.iter().filter_map(|item| match item {
            Out::Chat(chat::Event::LoginProviders { providers, .. }) => Some(providers),
            _ => None,
        });
        let rows = lists.next().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "b");
        assert!(rows[0].available && !rows[0].authenticated);
        assert!(lists.next().unwrap().is_empty());
    }
}
