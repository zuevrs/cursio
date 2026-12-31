//! Only the owner can bind a channel. Credentials stay in the local environment.
use super::{Fault, connectors, record::Assistant, store::Store};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    Telegram, Slack, Discord,
    #[serde(rename = "github")]
    GitHub,
    Linear, Webhook,
}

impl ChannelKind {
    /// A vendor credential can only travel to that vendor's API.
    pub fn endpoint(self) -> Option<&'static str> {
        Some(match self {
            Self::Telegram => "https://api.telegram.org",
            Self::Slack => "https://slack.com/api",
            Self::Discord => "https://discord.com/api/v10",
            Self::GitHub => "https://api.github.com",
            Self::Linear => "https://api.linear.app/graphql",
            Self::Webhook => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplyPolicy { #[default] Ask, Auto }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WhoCanAsk {
    pub default_deny: bool,
    pub allow_senders: Vec<String>,
    pub allow_chats: Vec<String>,
    pub reply_policy: ReplyPolicy,
}

impl Default for WhoCanAsk {
    fn default() -> Self {
        Self { default_deny: true, allow_senders: Vec::new(), allow_chats: Vec::new(), reply_policy: ReplyPolicy::Ask }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission { Denied, Allowed(ReplyPolicy) }

impl WhoCanAsk {
    /// A known group never vouches for a stranger, or a known sender for a new group.
    pub fn admit(&self, sender: &str, chat: &str) -> Admission {
        if self.default_deny && !sender.is_empty() && !chat.is_empty()
            && self.allow_senders.iter().any(|id| id == sender) && self.allow_chats.iter().any(|id| id == chat)
        { Admission::Allowed(self.reply_policy) } else { Admission::Denied }
    }
}

/// A legacy URL is never implicit consent to send replies there. Saving the
/// Webhook form records a separate callback and rotates the inbox binding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum ChannelEndpoint {
    Url(String),
    Callback { callback_url: String, bearer_env_var: Option<String> },
}

impl ChannelEndpoint {
    pub fn url(&self) -> &str {
        match self {
            Self::Url(url) => url,
            Self::Callback { callback_url, .. } => callback_url,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelConfig {
    pub id: String,
    pub kind: ChannelKind,
    pub label: String,
    #[serde(default)]
    pub enabled: bool,
    /// On a Webhook this is exclusively the incoming shared secret.
    pub token_env_var: Option<String>,
    pub endpoint_url: Option<ChannelEndpoint>,
    #[serde(default)]
    pub who_can_ask: WhoCanAsk,
}

fn invalid() -> Fault {
    Fault::Text(tr!("Check the server name, command or URL. Use variable names only.").into())
}

/// Telegram keys consist of a numeric bot ID followed by a URL-safe credential.
/// They can also appear embedded in a pasted API URL.
pub fn scrub(text: &str) -> String {
    let clean = crate::assistant_grants::scrub::text(text);
    if clean.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '-')).any(|part| {
        let lower = part.to_ascii_lowercase();
        ["xoxb-", "xoxp-", "xoxa-", "xoxs-", "xapp-", "lin_api_", "github_pat_", "gho_", "ghu_", "ghs_", "ghr_", "whsec_"]
            .iter().any(|prefix| lower.starts_with(prefix))
    }) { return crate::report::GONE.into() }
    for (i, _) in clean.match_indices(':') {
        if clean[..i].bytes().rev().take_while(u8::is_ascii_digit).count() >= 5
            && clean[i+1..].bytes().take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')).count() >= 16
        { return crate::report::GONE.into() }
    }
    clean
}

fn has_key_prefix(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    ["sk-", "sk_", "ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_", "xox", "akia", "asia",
     "bearer", "eyj", "whsec_", "aiza", "glpat-", "lin_api_"].iter().any(|prefix| lower.starts_with(prefix))
}

/// The optional CLI header and the configured credential must have different sources.
pub const WEBHOOK_HEADER_ENV: &str = "CURSIO_WEBHOOK_HEADER";

pub fn valid_channel_token(value: &str) -> bool {
    !value.is_empty() && value.len() <= 512 && value.bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\\'))
}

pub(super) fn variable(name: &str) -> bool {
    !name.is_empty() && name.len() <= 80 && !name.as_bytes()[0].is_ascii_digit()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !has_key_prefix(name) && scrub(name) == name
}

pub(crate) fn identifier(id: &str) -> bool {
    !id.is_empty() && id.len() <= 160 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_:@".contains(&b))
        && !has_key_prefix(id) && scrub(id) == id
}

fn endpoint(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else { return false };
    if url.len() > 512 || scrub(url) != url { return false }
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    // No userinfo, escapes, query strings, signed URLs or opaque webhook credentials.
    if path.split('/').any(|s| matches!(s.to_ascii_lowercase().as_str(),
        "token" | "secret" | "password" | "apikey" | "api_key" | "access_token" | "webhooks" | "services"))
        || !path.split('/').all(|s| s.len() <= 32 && !matches!(s, "." | "..") && !has_key_prefix(s)
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && !(s.len() >= 16 && s.contains(|c: char| c.is_ascii_digit()) && s.contains(|c: char| c.is_ascii_alphabetic())))
    { return false }
    let (host, port) = if let Some(after) = authority.strip_prefix('[') {
        let Some((ip, suffix)) = after.split_once(']') else { return false };
        if ip.parse::<std::net::Ipv6Addr>().is_err() || !suffix.is_empty() && !suffix.starts_with(':') { return false }
        (ip, suffix.strip_prefix(':'))
    } else {
        let (host, port) = authority.split_once(':').map_or((authority, None), |(h, p)| (h, Some(p)));
        if host.len() > 253 || !host.split('.').all(|s| !s.is_empty() && s.len() <= 63
            && !s.starts_with('-') && !s.ends_with('-') && !has_key_prefix(s)
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) { return false }
        (host, port)
    };
    if port.is_some_and(|p| !p.bytes().all(|b| b.is_ascii_digit()) || !p.parse::<u16>().is_ok_and(|n| n > 0)) { return false }
    url.starts_with("https://") || host.eq_ignore_ascii_case("localhost")
        || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

impl ChannelConfig {
    pub fn callback(&self) -> Option<(&str, Option<&str>)> {
        match &self.endpoint_url {
            Some(ChannelEndpoint::Callback { callback_url, bearer_env_var }) if self.kind == ChannelKind::Webhook =>
                Some((callback_url, bearer_env_var.as_deref())),
            _ => None,
        }
    }

    /// An ID denotes one account for the lifetime of its cursors and inbox.
    /// Access lists, labels and reply policies do not change that account.
    pub fn rotate_if_changed(&mut self, previous: &Self) -> Result<(), Fault> {
        if self.kind != previous.kind || self.endpoint_url != previous.endpoint_url
            || self.token_env_var != previous.token_env_var {
            let mut nonce = [0; 16];
            crate::os_fs::random_bytes(&mut nonce).ok_or(Fault::NoId)?;
            self.id = crate::sha256::hex(&nonce);
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), Fault> {
        let who = &self.who_can_ask;
        if !identifier(&self.id) || self.label.trim().is_empty() || self.label.len() > 120
            || self.label.chars().any(char::is_control) || scrub(&self.label) != self.label
            || self.label.split_whitespace().any(has_key_prefix)
            || self.token_env_var.as_deref().is_some_and(|name| !variable(name))
            || self.endpoint_url.as_ref().is_some_and(|value| !endpoint(value.url()))
            || !who.default_deny || who.allow_senders.len() > 200 || who.allow_chats.len() > 200
            || !who.allow_senders.iter().chain(&who.allow_chats).all(|s| identifier(s))
            || self.enabled && self.token_env_var.is_none()
            || self.kind == ChannelKind::Webhook && self.token_env_var.as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case(WEBHOOK_HEADER_ENV))
            || match &self.endpoint_url {
                None => false,
                Some(ChannelEndpoint::Url(url)) => self.kind.endpoint().is_some_and(|base| url != base),
                Some(ChannelEndpoint::Callback { bearer_env_var, .. }) => self.kind != ChannelKind::Webhook
                    || bearer_env_var.as_deref().is_some_and(|name| !variable(name) || name.eq_ignore_ascii_case(WEBHOOK_HEADER_ENV)
                        || self.token_env_var.as_deref().is_some_and(|inbound| name.eq_ignore_ascii_case(inbound))),
            }
        { return Err(invalid()) }
        Ok(())
    }
}

fn validate(rows: &[ChannelConfig]) -> Result<(), Fault> {
    if rows.len() > 32 { return Err(invalid()) }
    for (i, row) in rows.iter().enumerate() {
        row.validate()?;
        if rows[..i].iter().any(|old| old.id == row.id) { return Err(invalid()) }
        if let Some((_, Some(name))) = row.callback()
            && rows.iter().any(|other| other.kind == ChannelKind::Webhook
                && other.token_env_var.as_deref().is_some_and(|key| key.eq_ignore_ascii_case(name))) {
            return Err(invalid());
        }
    }
    Ok(())
}

pub fn read(one: &Assistant) -> Result<Vec<ChannelConfig>, Fault> {
    let Some(value) = one.other.get("channels") else { return Ok(Vec::new()) };
    let rows: Vec<ChannelConfig> = serde_json::from_value(value.clone()).map_err(|_| invalid())?;
    validate(&rows)?;
    Ok(rows)
}

pub fn save(store: &Store, opened: &Assistant, rows: &[ChannelConfig]) -> Result<(), Fault> {
    validate(rows)?;
    let previous = read(opened)?;
    let mut next = rows.to_vec();
    for row in &mut next {
        if let Some(old) = previous.iter().find(|old| old.id == row.id) { row.rotate_if_changed(old)?; }
    }
    validate(&next)?;
    connectors::save_setting(store, opened, "channels", serde_json::json!(next))
}

#[cfg(test)]
pub(super) fn example() -> ChannelConfig {
    ChannelConfig { id: "local".into(), kind: ChannelKind::Telegram, label: "Office".into(), enabled: true,
        token_env_var: Some("BOT_TOKEN".into()), endpoint_url: None,
        who_can_ask: WhoCanAsk { allow_senders: vec!["7".into()], allow_chats: vec!["-8".into()], ..Default::default() } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::fixtures::{personal, place, store_at};

    #[test]
    fn both_ids_must_be_explicit_and_auto_never_widens_access() {
        assert_eq!(WhoCanAsk::default().admit("7", "-8"), Admission::Denied);
        let mut policy = example().who_can_ask;
        assert_eq!(policy.admit("7", "-8"), Admission::Allowed(ReplyPolicy::Ask));
        policy.reply_policy = ReplyPolicy::Auto;
        assert_eq!(policy.admit("7", "-8"), Admission::Allowed(ReplyPolicy::Auto));
        for (s, c) in [("07", "-8"), ("7", "8"), ("", "")] { assert_eq!(policy.admit(s, c), Admission::Denied) }
        policy.default_deny = false;
        assert_eq!(policy.admit("7", "-8"), Admission::Denied);
    }

    #[test]
    fn only_names_and_clean_endpoints_survive() {
        for name in ["", "8BOT", "A=abc", "A B", "ghp_example", "xoxb_test", "123456:example", "SK_live_demo", "AKIAvalue"] {
            assert!(!variable(name));
        }
        for url in ["https://service.test/hook", "http://localhost:5000", "http://[::1]:8000/in", "http://127.0.0.1"] {
            assert!(endpoint(url));
        }
        for url in ["http://service.test/", "http://localhost.evil", "https://u:p@domain", "https://host/foo?token=x",
            "https://hooks.slack.com/services/team/bot/opaque", "https://host/api/webhooks/1/opaque",
            "https://host/token/value", "https://host/sk-test", "https://host/%20", "https://host:0", "https://host/#x", "https://host/bot123456:fake"] {
            assert!(!endpoint(url));
        }
    }

    #[test]
    fn enabled_channels_need_a_variable_and_a_trusted_destination() {
        for kind in [ChannelKind::Telegram, ChannelKind::Slack, ChannelKind::Discord, ChannelKind::GitHub,
            ChannelKind::Linear, ChannelKind::Webhook] {
            let mut channel = ChannelConfig { kind, ..example() };
            // An inbound-only Webhook needs no callback.
            channel.validate().unwrap();
            channel.endpoint_url = Some(ChannelEndpoint::Url(kind.endpoint().unwrap_or("http://[::1]:8000/in").into()));
            channel.validate().unwrap();
            for name in [None, Some("lin_api_fake"), Some("github_pat_fake"), Some("xoxb-fake"), Some("TOKEN=literal")] {
                channel.token_env_var = name.map(str::to_owned);
                assert!(channel.validate().is_err());
            }
            channel.token_env_var = Some("LOCAL_CHANNEL_TOKEN".into());
            for url in ["http://api.example.org", "https://example.org/hook?key=x", "https://other.example.org"] {
                channel.endpoint_url = Some(ChannelEndpoint::Url(url.into()));
                assert_eq!(channel.validate().is_ok(), kind == ChannelKind::Webhook && url == "https://other.example.org");
            }
        }
        for prefix in ["lin_api_", "github_pat_", "xoxb-", "ghs_", "whsec_"] {
            assert!(!scrub(&format!("message {prefix}canary")).contains("canary"));
        }
    }

    #[test]
    fn only_a_reviewed_callback_can_receive_replies_and_its_token_is_separate() {
        let mut row = ChannelConfig { kind: ChannelKind::Webhook, ..example() };
        let url = "https://example.test/reply";
        row.endpoint_url = Some(ChannelEndpoint::Url(url.into()));
        let legacy = serde_json::to_value(&row).unwrap();
        assert_eq!(legacy["endpoint_url"], url);
        assert!(serde_json::from_value::<ChannelConfig>(legacy).unwrap().callback().is_none());
        let old = row.clone();
        let callback = |url: &str, name: &str| Some(ChannelEndpoint::Callback {
            callback_url: url.into(), bearer_env_var: Some(name.into()),
        });
        for name in ["BOT_TOKEN", "bot_token", WEBHOOK_HEADER_ENV, "TOKEN=bad", "ghp_fake"] {
            row.endpoint_url = callback(url, name);
            assert!(row.validate().is_err());
        }
        for bad in ["http://example.test", "https://user@host", "https://host/foo?token=x", "https://host/whsec_fake"] {
            row.endpoint_url = callback(bad, "REPLY_KEY");
            assert!(row.validate().is_err());
        }
        row.endpoint_url = callback("http://127.0.0.1:8800/reply", "REPLY_KEY");
        row.validate().unwrap();
        row.rotate_if_changed(&old).unwrap();
        assert_ne!(row.id, old.id);
        assert_eq!(serde_json::from_value::<ChannelConfig>(serde_json::to_value(&row).unwrap()).unwrap(), row);
        let other = ChannelConfig { id: "other".into(), token_env_var: Some("REPLY_KEY".into()), ..old };
        assert!(validate(&[other, row.clone()]).is_err());
        row.kind = ChannelKind::Slack;
        assert!(row.validate().is_err());
    }

    #[test]
    fn saving_a_new_account_replaces_only_the_edited_binding() {
        let store = store_at(&place("channel-account"));
        let id = store.create(personal("Blue")).unwrap();
        let other = ChannelConfig { id: "other".into(), ..example() };
        save(&store, store.read().get(&id).unwrap(), &[example(), other.clone()]).unwrap();
        let changed = ChannelConfig { token_env_var: Some("NEXT_TOKEN".into()), ..example() };
        save(&store, store.read().get(&id).unwrap(), &[changed.clone(), other.clone()]).unwrap();
        let rows = read(store.read().get(&id).unwrap()).unwrap();
        assert_ne!(rows[0].id, changed.id);
        assert_eq!(rows[0].token_env_var, changed.token_env_var);
        assert_eq!(rows[1], other);
    }

    #[test]
    fn saves_are_revision_checked_and_bad_updates_are_atomic() {
        let store = store_at(&place("channels"));
        let id = store.create(personal("Blue")).unwrap();
        let original = store.read().get(&id).unwrap().clone();
        save(&store, &original, &[example()]).unwrap();
        assert!(matches!(save(&store, &original, &[]), Err(Fault::Stale { .. })));
        let current = store.inspect().get(&id).unwrap().clone();
        assert_eq!(read(&current).unwrap(), [example()]);
        let mut bad = example();
        bad.token_env_var = Some("A=value".into());
        assert!(save(&store, &current, &[bad]).is_err());
        assert!(save(&store, &current, &[example(), example()]).is_err());
        assert_eq!(store.inspect().get(&id), Some(&current));
    }
}
