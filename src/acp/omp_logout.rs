//! The accounts that omp has a login for, as the window of `/logout` is told them (b2394). omp lists accounts one provider at a time (`get_logout_accounts` takes a `providerId`), and the
//! providers that have a key are the ones that `get_login_providers` flags `authenticated`, so the bridge asks for the providers first, then for the accounts of each of those, and tells the
//! window one list when every answer is in. This is the part of that which holds no connection: what is waited for, what came, and the two updates that go to the engine. The bridge sends
//! the commands and reads the answers (`omp_rpc.rs`), as it does for the sign-in.

use serde_json::{Value, json};
use std::collections::HashMap;

/// The most providers whose accounts are asked for in one reading: a window takes a list of a bound size, and omp has some thirty providers.
const MOST_PROVIDERS: usize = 60;

/// What a refusal that came with no words of its own is called in the update.
const NO_REASON: &str = "omp refused the question";

/// A reading of the accounts that a window asked for, while answers are waited for.
#[derive(Debug)]
pub(super) struct LogoutRead {
    /// The id of the question for the providers, until its answer comes.
    providers: Option<String>,
    /// The questions for the accounts of one provider that have no answer yet, by the id of the command: the provider's id and the name that omp gave it.
    asked: HashMap<String, (String, String)>,
    /// What the answers gave so far, as the update carries each account.
    accounts: Vec<Value>,
    /// The first refusal's words: said in the update when no account came of the whole reading.
    error: Option<String>,
}

impl LogoutRead {
    /// A reading that has asked for the providers under `providers`.
    pub(super) fn asking(providers: String) -> Self {
        LogoutRead { providers: Some(providers), asked: HashMap::new(), accounts: Vec::new(), error: None }
    }

    /// Whether `id` is the id of the question for the providers.
    pub(super) fn is_providers(&self, id: Option<&str>) -> bool {
        id.is_some() && self.providers.as_deref() == id
    }

    /// Whether `id` is the id of a question for the accounts of a provider that has no answer yet.
    pub(super) fn is_accounts(&self, id: Option<&str>) -> bool {
        id.is_some_and(|id| self.asked.contains_key(id))
    }

    /// The providers came: the id and the name of each that omp has a key for, as many as are asked of (`MOST_PROVIDERS`). A refusal gives none, and is what the update says if nothing else comes.
    pub(super) fn providers_heard(&mut self, success: bool, data: Option<&Value>, error: Option<&str>) -> Vec<(String, String)> {
        self.providers = None;
        if !success {
            self.error = Some(error.unwrap_or(NO_REASON).to_string());
            return Vec::new();
        }
        data.and_then(|data| data.get("providers"))
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter(|row| row.get("authenticated").and_then(Value::as_bool).unwrap_or(false))
                    .filter_map(|row| {
                        let id = row.get("id").and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty())?;
                        Some((id.to_string(), row.get("name").and_then(Value::as_str).unwrap_or_default().to_string()))
                    })
                    .take(MOST_PROVIDERS)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The bridge asked for the accounts of `provider` under `id`.
    pub(super) fn asked_of(&mut self, id: String, provider: String, name: String) {
        self.asked.insert(id, (provider, name));
    }

    /// The accounts of one provider came, or a refusal: the accounts join the list, and the first refusal's words are kept.
    pub(super) fn accounts_heard(&mut self, id: &str, success: bool, data: Option<&Value>, error: Option<&str>) {
        let Some((provider, name)) = self.asked.remove(id) else { return };
        if !success {
            self.error.get_or_insert_with(|| error.unwrap_or(NO_REASON).to_string());
            return;
        }
        let rows = data.and_then(|data| data.get("accounts")).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        for row in rows {
            self.accounts.push(json!({
                "providerId": provider,
                "providerName": name,
                "credentialId": row.get("credentialId").cloned().unwrap_or(Value::Null),
                "label": row.get("label").cloned().unwrap_or(Value::Null),
            }));
        }
    }

    /// Nothing is waited for any more.
    pub(super) fn is_over(&self) -> bool {
        self.providers.is_none() && self.asked.is_empty()
    }

    /// What the window is told: the accounts, and the first refusal's words where no account came.
    pub(super) fn update(self) -> Value {
        let error = self.error.filter(|_| self.accounts.is_empty());
        let mut update = json!({"sessionUpdate": "omp_logout_accounts", "accounts": self.accounts});
        if let Some(why) = error {
            update["error"] = json!(why);
        }
        update
    }
}

/// A sign-out that the window began (`omp/logout`): which provider and account, and what the window calls them (the words of the note that says how it went).
#[derive(Clone, Debug)]
pub(super) struct SigningOut {
    pub provider: String,
    pub name: String,
    pub label: String,
}

/// The update that says a sign-out that the window began is over: `remaining` is what omp says the provider is still signed in through, `unconfirmed` is omp's reason where it forgot the
/// account and the provider could not confirm revoking the login (`signOutError` of its answer, omp 19.4.1: the login may still stand there), and `error` is omp's reason where it did
/// not end well.
pub(super) fn logout_done_update(done: &SigningOut, remaining: Option<&str>, unconfirmed: Option<&str>, error: Option<&str>) -> Value {
    let mut update = json!({"sessionUpdate": "omp_logout_done", "providerId": done.provider, "name": done.name, "label": done.label});
    if let Some(source) = remaining {
        update["remaining"] = json!(source);
    }
    if let Some(why) = unconfirmed {
        update["signOutError"] = json!(why);
    }
    if let Some(why) = error {
        update["error"] = json!(why);
    }
    update
}

#[cfg(test)]
mod tests {
    use super::*;

    fn providers() -> Value {
        json!({"providers": [
            {"id": "anthropic", "name": "Anthropic (Claude Pro/Max)", "available": true, "authenticated": true},
            {"id": "github-copilot", "name": "GitHub Copilot", "available": true, "authenticated": false},
            {"id": "openai-codex", "name": "ChatGPT Plus/Pro (Codex)", "available": true, "authenticated": true},
            {"id": "  ", "name": "No id", "available": true, "authenticated": true},
        ]})
    }

    #[test]
    fn only_the_providers_omp_has_a_key_for_are_asked_of_and_a_provider_with_no_id_is_not() {
        let mut read = LogoutRead::asking("rpc_1".into());
        assert!(read.is_providers(Some("rpc_1")) && !read.is_providers(Some("rpc_2")) && !read.is_providers(None));
        let asked = read.providers_heard(true, Some(&providers()), None);
        assert_eq!(asked, [("anthropic".to_string(), "Anthropic (Claude Pro/Max)".to_string()), ("openai-codex".to_string(), "ChatGPT Plus/Pro (Codex)".to_string())]);
        assert!(!read.is_providers(Some("rpc_1")), "the question is answered");
    }

    #[test]
    fn the_list_is_told_when_the_last_answer_is_in_and_not_before() {
        let mut read = LogoutRead::asking("rpc_1".into());
        let asked = read.providers_heard(true, Some(&providers()), None);
        assert!(!asked.is_empty());
        read.asked_of("rpc_2".into(), "anthropic".into(), "Anthropic".into());
        read.asked_of("rpc_3".into(), "openai-codex".into(), "Codex".into());
        assert!(!read.is_over(), "two answers are still to come");
        assert!(read.is_accounts(Some("rpc_2")) && !read.is_accounts(Some("rpc_9")) && !read.is_accounts(None));
        read.accounts_heard("rpc_3", true, Some(&json!({"accounts": [{"credentialId": 31, "label": "me@example.com"}]})), None);
        assert!(!read.is_over() && !read.is_accounts(Some("rpc_3")));
        read.accounts_heard("rpc_2", true, Some(&json!({"accounts": [{"credentialId": 11, "label": "work@example.com"}, {"credentialId": 12, "label": "home@example.com"}]})), None);
        assert!(read.is_over());
        let update = read.update();
        assert_eq!(update["sessionUpdate"], "omp_logout_accounts");
        let rows: Vec<(&str, &str, u64, &str)> = update["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| (row["providerId"].as_str().unwrap(), row["providerName"].as_str().unwrap(), row["credentialId"].as_u64().unwrap(), row["label"].as_str().unwrap()))
            .collect();
        assert_eq!(rows, [("openai-codex", "Codex", 31, "me@example.com"), ("anthropic", "Anthropic", 11, "work@example.com"), ("anthropic", "Anthropic", 12, "home@example.com")], "in the order the answers came");
        assert!(update.get("error").is_none(), "{update}");
    }

    #[test]
    fn a_reading_with_no_provider_to_ask_of_is_over_at_once_and_tells_an_empty_list_with_no_error() {
        let mut read = LogoutRead::asking("rpc_1".into());
        assert!(!read.is_over());
        let asked = read.providers_heard(true, Some(&json!({"providers": [{"id": "x", "authenticated": false}]})), None);
        assert!(asked.is_empty() && read.is_over());
        let update = read.update();
        assert_eq!(update["accounts"], json!([]));
        assert!(update.get("error").is_none(), "{update}");
    }

    #[test]
    fn a_refused_list_of_providers_is_the_reason_of_an_empty_list() {
        let mut read = LogoutRead::asking("rpc_1".into());
        let asked = read.providers_heard(false, None, Some("Unknown command: get_login_providers"));
        assert!(asked.is_empty() && read.is_over());
        assert_eq!(read.update()["error"], "Unknown command: get_login_providers");
        let mut bare = LogoutRead::asking("rpc_1".into());
        bare.providers_heard(false, None, None);
        assert_eq!(bare.update()["error"], NO_REASON, "a refusal that gave no words has some");
    }

    #[test]
    fn a_refusal_of_one_provider_does_not_take_the_accounts_of_the_others_and_says_nothing_when_some_came() {
        let mut read = LogoutRead::asking("rpc_1".into());
        read.providers_heard(true, Some(&providers()), None);
        read.asked_of("rpc_2".into(), "anthropic".into(), "Anthropic".into());
        read.asked_of("rpc_3".into(), "openai-codex".into(), "Codex".into());
        read.accounts_heard("rpc_2", false, None, Some("providerId must be a string"));
        read.accounts_heard("rpc_3", true, Some(&json!({"accounts": [{"credentialId": 31, "label": "me@example.com"}]})), None);
        let update = read.update();
        assert_eq!(update["accounts"].as_array().map(Vec::len), Some(1));
        assert!(update.get("error").is_none(), "an account came, so the refusal of the other is not the window's failure: {update}");
        let mut none = LogoutRead::asking("rpc_1".into());
        none.providers_heard(true, Some(&providers()), None);
        none.asked_of("rpc_2".into(), "anthropic".into(), "Anthropic".into());
        none.accounts_heard("rpc_2", false, None, Some("providerId must be a string"));
        assert_eq!(none.update()["error"], "providerId must be a string", "and where none came, the first refusal is said");
    }

    #[test]
    fn an_answer_that_nobody_asked_for_changes_nothing() {
        let mut read = LogoutRead::asking("rpc_1".into());
        read.accounts_heard("rpc_7", true, Some(&json!({"accounts": [{"credentialId": 1, "label": "x"}]})), None);
        assert!(read.accounts.is_empty() && !read.is_over());
    }

    #[test]
    fn the_end_of_a_sign_out_names_the_account_and_what_omp_said_of_it() {
        let done = SigningOut { provider: "anthropic".into(), name: "Anthropic".into(), label: "home@example.com".into() };
        let ok = logout_done_update(&done, None, None, None);
        assert_eq!((ok["sessionUpdate"].as_str(), ok["providerId"].as_str(), ok["name"].as_str(), ok["label"].as_str()), (Some("omp_logout_done"), Some("anthropic"), Some("Anthropic"), Some("home@example.com")));
        assert!(ok.get("error").is_none() && ok.get("remaining").is_none() && ok.get("signOutError").is_none(), "{ok}");
        assert_eq!(logout_done_update(&done, Some("env"), None, None)["remaining"], "env");
        assert_eq!(logout_done_update(&done, None, Some("the provider timed out"), None)["signOutError"], "the provider timed out");
        assert_eq!(logout_done_update(&done, None, None, Some("Credential 12 is not stored for anthropic"))["error"], "Credential 12 is not stored for anthropic");
    }
}
