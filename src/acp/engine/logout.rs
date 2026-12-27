//! Signing out of omp from the Thread. omp's RPC mode lists the accounts that are signed in for a provider (`get_logout_accounts`) and forgets one (`logout`); the bridge
//! asks for the accounts of every provider that omp has a login for and tells them as one list, and sends the pick (`omp_rpc.rs`). This is what the window and the
//! Thread say of them: the accounts are told to the window that lists them, and the end of a sign-out is a note that says how it went.

use super::account::identity::provider_id;
use super::login::shown_name;
use super::*;

/// The most accounts that one event carries, and the longest id, label and line of words of one: they are omp's words, and a window takes an event of a bound size.
const MOST_ACCOUNTS: usize = 200;
const ID_CHARS: usize = 80;
const LABEL_CHARS: usize = 120;
const WORDS_CHARS: usize = 300;

impl Engine {
    /// The window of the accounts opened: omp is asked which it has a login for, and the answer comes back as `omp_logout_accounts`. Only omp's bridge has the command.
    pub(super) fn read_logout_accounts(&mut self, out: &mut Vec<Out>) {
        if self.opts.omp_rpc && !self.profile_blocked(out) {
            out.push(Out::Agent(notice("omp/logout_accounts", json!({}))));
        }
    }

    /// An account was picked in that window: omp is told to forget it. `name` is what the window calls its provider and `label` the account, for the note that says how
    /// it went.
    pub(super) fn sign_out_of_account(&mut self, provider: String, credential: u64, label: String, name: String, out: &mut Vec<Out>) {
        if !self.opts.omp_rpc {
            return;
        }
        let Some(provider) = provider_id(&provider, ID_CHARS) else {
            self.read_logout_accounts(out);
            return;
        };
        if self.profile_blocked(out) {
            return;
        }
        out.push(Out::Agent(notice("omp/logout", json!({"providerId": provider, "credentialId": credential, "name": name, "label": label}))));
    }

    /// What omp said of the accounts it has a login for (`omp_logout_accounts`), or why it could not say: the window is told them whole.
    pub(super) fn logout_accounts_told(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.opts.omp_rpc || self.profile_blocked(out) {
            return;
        }
        let accounts: Vec<chat::LogoutAccount> = update
            .get("accounts")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| {
                        let provider = provider_id(row.get("providerId")?.as_str()?, ID_CHARS)?.to_owned();
                        let id = row.get("credentialId").and_then(Value::as_u64)?;
                        let provider_name = text(row, "providerName").and_then(|name| crate::wire::tidy(name, LABEL_CHARS)).unwrap_or_default();
                        let label = text(row, "label").and_then(|label| crate::wire::tidy(label, LABEL_CHARS)).unwrap_or_default();
                        Some(chat::LogoutAccount { provider, provider_name, id, label })
                    })
                    .take(MOST_ACCOUNTS)
                    .collect()
            })
            .unwrap_or_default();
        let error = text(update, "error").and_then(|why| crate::wire::tidy(why, WORDS_CHARS));
        let accounts = if update.get("error").is_some() { Vec::new() } else { accounts };
        self.window(out, chat::Event::LogoutAccounts { accounts, error });
    }

    /// The sign-out ended (`omp_logout_done`): a note says how it went, with omp's own reason where it did not, where omp forgot the account and the provider could not confirm revoking the
    /// login (`signOutError`: the login may still stand there, which is a note that is red, and why), and where omp says the provider is still signed in by another way, which.
    pub(super) fn logout_done(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.opts.omp_rpc || self.profile_blocked(out) {
            return;
        }
        let name = shown_name(text(update, "name").unwrap_or_default(), text(update, "providerId").unwrap_or_default());
        let label = text(update, "label").and_then(|label| crate::wire::tidy(label, LABEL_CHARS));
        match update.get("error") {
            None => {
                let mut said = match label {
                    Some(label) => tr_f!("Signed out {label} from {name}.", label = label, name = name),
                    None => tr_f!("Signed out of {name}.", name = name),
                };
                let mut unconfirmed = false;
                if let Some(why) = text(update, "signOutError").and_then(|why| crate::wire::tidy(why, WORDS_CHARS)) {
                    unconfirmed = true;
                    said.push(' ');
                    said.push_str(&tr_f!("{name} did not confirm the sign-out, so the login may still be active: {why}", name = name, why = why));
                }
                if let Some(source) = text(update, "remaining").and_then(|source| crate::wire::tidy(source, WORDS_CHARS)) {
                    said.push(' ');
                    said.push_str(&tr_f!("{name} is still signed in through {source}.", name = name, source = source));
                }
                self.window(out, chat::Event::Note { text: said, bad: unconfirmed });
            }
            Some(why) => {
                let why = why.as_str().and_then(|why| crate::wire::tidy(why, WORDS_CHARS)).unwrap_or_else(|| tr!("omp gave no reason").to_string());
                self.window(out, chat::Event::Note { text: tr_f!("Signing out of {name} failed: {why}", name = name, why = why), bad: true });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_reads_and_noncanonical_keys_cannot_offer_a_sign_out() {
        let mut engine = Engine::new(Options { omp_rpc: true, ..crate::acp::tests::chatty() });
        let mut out = Vec::new();
        let mut update = json!({"accounts":[
            {"providerId":" a","credentialId":1},
            {"providerId":"a","credentialId":2}
        ]});
        engine.logout_accounts_told(&update, &mut out);
        update["error"] = json!("expired");
        engine.logout_accounts_told(&update, &mut out);
        let mut lists = out.iter().filter_map(|event| match event {
            Out::Chat(chat::Event::LogoutAccounts { accounts, .. }) => Some(accounts),
            _ => None,
        });
        let rows = lists.next().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, 2);
        assert!(lists.next().unwrap().is_empty());
    }
}
