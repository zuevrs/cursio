//! Named account profiles per coding agent (`Claude Code`, `Codex`, `Cursor Agent`, `OpenCode`, `omp`).
//!
//! Each profile has its own config and credential directory under `~/.config/cursio/accounts/<product>/<profile>/`,
//! mapped to the agent's environment variable override (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `CURSOR_CONFIG_DIR`,
//! `OPENCODE_CONFIG_DIR`, `OMP_CODING_AGENT_DIR`). Per-profile rate-limit and quota state (`ok`, `warning`,
//! `exhausted { reset_at }`) is tracked from `limits` windows and agent error messages so Cursio and scripts can
//! switch to the next available profile when one hits a quota wall.

use crate::control::Args;
use crate::limits::{self, Limits, Window};
use crate::sessions::Product;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const STATE_FILE: &str = "accounts.json";

/// The agents whose config and credential folders can be switched by an environment variable.
pub const PRODUCTS: [Product; 5] = [
    Product::Claude,
    Product::Codex,
    Product::Cursor,
    Product::OpenCode,
    Product::Omp,
];

const USAGE: &str = "\
usage: cursio account [list|add|use|status] [AGENT] [PROFILE] [--json]
       cursio account list [AGENT] [--json]
       cursio account add <AGENT> <PROFILE> [--json]
       cursio account use <AGENT> <PROFILE> [--json]
       cursio account status [AGENT] [PROFILE] [--json]
           named account profiles for Claude Code, Codex, Cursor Agent, OpenCode and omp
           list      list profiles and which one is active (all agents, or one)
           add       create ~/.config/cursio/accounts/<agent>/<profile>/
           use       switch the active profile for <agent> to <profile>
           status    show rate-limit / quota status (ok, warning, exhausted) per profile
           --json    print machine-readable JSON
           --machine NAME  on another computer
";

/// How a profile stands against its rate limits or quota.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum QuotaStatus {
    #[default]
    Ok,
    Warning,
    Exhausted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reset_at: Option<i64>,
    },
}

impl QuotaStatus {
    /// The short word for the status: `"ok"`, `"warning"`, or `"exhausted"`.
    pub fn word(self) -> &'static str {
        match self {
            QuotaStatus::Ok => "ok",
            QuotaStatus::Warning => "warning",
            QuotaStatus::Exhausted { .. } => "exhausted",
        }
    }

    /// When an exhausted quota resets (unix epoch seconds), if known.
    pub fn reset_at(self) -> Option<i64> {
        match self {
            QuotaStatus::Exhausted { reset_at } => reset_at,
            QuotaStatus::Ok | QuotaStatus::Warning => None,
        }
    }

    /// The status at `now`: an exhausted window whose `reset_at` has passed is `Ok` again.
    pub fn effective(self, now: i64) -> QuotaStatus {
        match self {
            QuotaStatus::Exhausted { reset_at: Some(at) } if now >= at => QuotaStatus::Ok,
            other => other,
        }
    }

    /// Whether the profile is exhausted at `now`.
    pub fn is_exhausted(self, now: i64) -> bool {
        matches!(self.effective(now), QuotaStatus::Exhausted { .. })
    }

    /// Derives quota status from 5-hour and weekly usage windows at `now`.
    /// Windows that have already passed their `resets_at` timestamp are ignored.
    pub fn from_limits(limits: &Limits, now: i64) -> QuotaStatus {
        let Some(live) = limits.live(now) else {
            return QuotaStatus::Ok;
        };
        let five = live.five_hour;
        let week = live.week;
        let exhausted_reset = match (five.filter(|w| w.used >= 100.0), week.filter(|w| w.used >= 100.0)) {
            (Some(a), Some(b)) => Some(Some(a.resets_at.max(b.resets_at))),
            (Some(w), None) | (None, Some(w)) => Some(Some(w.resets_at)),
            (None, None) => None,
        };
        if let Some(reset_at) = exhausted_reset {
            return QuotaStatus::Exhausted { reset_at };
        }
        if five.is_some_and(|w| w.used >= 80.0) || week.is_some_and(|w| w.used >= 80.0) {
            return QuotaStatus::Warning;
        }
        QuotaStatus::Ok
    }

    /// Infers a quota / rate-limit status change from an agent error or status message.
    pub fn from_error_message(message: &str, now: i64) -> Option<QuotaStatus> {
        let lower = message.to_ascii_lowercase();
        let is_exhausted = lower.contains("rate limit")
            || lower.contains("rate_limit")
            || lower.contains("ratelimit")
            || lower.contains("too many requests")
            || lower.contains("quota exceeded")
            || lower.contains("insufficient_quota")
            || lower.contains("usage limit")
            || lower.contains("limit reached")
            || lower.contains("hit your limit")
            || lower.contains("out of credits")
            || lower.contains("credit balance is too low")
            || lower.contains("exhausted")
            || has_status_429(&lower);
        if is_exhausted {
            return Some(QuotaStatus::Exhausted { reset_at: parse_reset_at(message, now) });
        }
        let is_warning = (lower.contains("approaching") && (lower.contains("limit") || lower.contains("quota")))
            || (lower.contains("warning") && (lower.contains("limit") || lower.contains("quota") || lower.contains("credit")))
            || lower.contains("low credits");
        if is_warning {
            return Some(QuotaStatus::Warning);
        }
        None
    }
}

fn has_status_429(lower: &str) -> bool {
    lower.split(|ch: char| !ch.is_ascii_alphanumeric()).any(|word| word == "429")
        && (lower.contains("http")
            || lower.contains("status")
            || lower.contains("error")
            || lower.contains("limit")
            || lower.contains("quota")
            || lower.contains("retry"))
}

/// Extracts a reset unix timestamp from JSON fields (`reset_at`, `resets_at`, `retry_after`) or relative text (`in 2h`, `in 30m`).
fn parse_reset_at(message: &str, now: i64) -> Option<i64> {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(message)
        && let Some(at) = reset_from_json(&value, now)
    {
        return Some(at);
    }
    let lower = message.to_ascii_lowercase();
    for key in ["\"reset_at\"", "\"resets_at\"", "\"resetsat\"", "reset_at=", "resets_at="] {
        if let Some(pos) = lower.find(key) {
            let tail = &lower[pos + key.len()..];
            if let Some(num) = first_number(tail) {
                return Some(if num > 1_000_000_000 { num } else { now.saturating_add(num) });
            }
        }
    }
    for key in ["\"retry_after\"", "\"retry-after\"", "retry-after:", "retry_after:", "retry after "] {
        if let Some(pos) = lower.find(key) {
            let tail = &lower[pos + key.len()..];
            if let Some(secs) = first_number(tail) {
                return Some(now.saturating_add(secs));
            }
        }
    }
    if let Some(secs) = parse_relative_in(&lower) {
        return Some(now.saturating_add(secs));
    }
    None
}

fn reset_from_json(value: &serde_json::Value, now: i64) -> Option<i64> {
    let obj = value.as_object()?;
    for key in ["reset_at", "resets_at", "resetsAt"] {
        if let Some(n) = obj.get(key).and_then(|v| v.as_i64()) {
            return Some(if n > 1_000_000_000 { n } else { now.saturating_add(n) });
        }
    }
    for key in ["retry_after", "retryAfter"] {
        if let Some(n) = obj.get(key).and_then(|v| v.as_i64()) {
            return Some(now.saturating_add(n));
        }
    }
    for nested in ["error", "data", "details"] {
        if let Some(child) = obj.get(nested)
            && let Some(at) = reset_from_json(child, now)
        {
            return Some(at);
        }
    }
    None
}

fn first_number(text: &str) -> Option<i64> {
    let trimmed = text.trim_start_matches(|ch: char| ch.is_whitespace() || ch == ':' || ch == '=' || ch == '"');
    let digits: String = trimmed.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    (!digits.is_empty()).then(|| digits.parse::<i64>().ok()).flatten()
}

fn parse_relative_in(lower: &str) -> Option<i64> {
    let tokens: Vec<&str> = lower
        .split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | '.' | ';' | ')' | '('))
        .filter(|s| !s.is_empty())
        .collect();
    for (ix, &word) in tokens.iter().enumerate() {
        if word != "in" {
            continue;
        }
        let next = *tokens.get(ix + 1)?;
        if let Some(secs) = compact_duration(next) {
            return Some(secs);
        }
        if let Ok(amount) = next.parse::<i64>()
            && let Some(&unit) = tokens.get(ix + 2)
        {
            let mult = match unit {
                "s" | "sec" | "secs" | "second" | "seconds" => Some(1),
                "m" | "min" | "mins" | "minute" | "minutes" => Some(60),
                "h" | "hr" | "hrs" | "hour" | "hours" => Some(3600),
                "d" | "day" | "days" => Some(86_400),
                _ => None,
            };
            if let Some(mult) = mult {
                return Some(amount.saturating_mul(mult));
            }
        }
    }
    None
}

fn compact_duration(word: &str) -> Option<i64> {
    let digits: String = word.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let amount = digits.parse::<i64>().ok()?;
    let unit = &word[digits.len()..];
    match unit {
        "s" | "sec" | "secs" => Some(amount),
        "m" | "min" | "mins" => Some(amount.saturating_mul(60)),
        "h" | "hr" | "hrs" => Some(amount.saturating_mul(3600)),
        "d" => Some(amount.saturating_mul(86_400)),
        _ => None,
    }
}

/// Resolves an agent name or slug (`claude`, `claude-code`, `codex`, `cursor`, `cursor-agent`, `opencode`, `omp`) to its `Product`.
pub fn product_named(word: &str) -> Option<Product> {
    match word.trim().to_ascii_lowercase().as_str() {
        "claude" | "claude-code" | "claude code" => Some(Product::Claude),
        "codex" | "codex-acp" => Some(Product::Codex),
        "cursor" | "cursor-agent" | "cursor agent" => Some(Product::Cursor),
        "opencode" | "open-code" | "open code" => Some(Product::OpenCode),
        "omp" | "oh-my-pi" => Some(Product::Omp),
        _ => None,
    }
}

/// The canonical slug for `<product>` in `~/.config/cursio/accounts/<product>/<profile>/` and `account-switch-{product}`.
pub fn product_slug(product: Product) -> &'static str {
    match product {
        Product::Claude => "claude",
        Product::Codex => "codex",
        Product::Cursor => "cursor",
        Product::OpenCode => "opencode",
        Product::Omp => "omp",
        Product::Pi => "pi",
    }
}

/// The environment variable that overrides the agent's config and credential directory.
pub fn env_var(product: Product) -> Option<&'static str> {
    match product {
        Product::Claude => Some("CLAUDE_CONFIG_DIR"),
        Product::Codex => Some("CODEX_HOME"),
        Product::Cursor => Some("CURSOR_CONFIG_DIR"),
        Product::OpenCode => Some("OPENCODE_CONFIG_DIR"),
        Product::Omp => Some("OMP_CODING_AGENT_DIR"),
        Product::Pi => None,
    }
}

/// Where named account profiles live (`~/.config/cursio/accounts` by default, or `CURSIO_ACCOUNTS_DIR`).
pub fn accounts_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CURSIO_ACCOUNTS_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    accounts_dir_of(&crate::config::config_path())
}

/// Where named account profiles live beside a given `config.toml` path.
pub fn accounts_dir_of(config_file: &Path) -> PathBuf {
    config_file.parent().map_or_else(|| PathBuf::from("accounts"), |dir| dir.join("accounts"))
}

/// The isolated directory for one `<product>/<profile>` under `base`.
pub fn profile_dir_in(base: &Path, product: Product, profile: &str) -> PathBuf {
    base.join(product_slug(product)).join(profile)
}

/// The isolated directory for one `<product>/<profile>` under `accounts_dir()`.
#[allow(dead_code)]
pub fn profile_dir(product: Product, profile: &str) -> PathBuf {
    profile_dir_in(&accounts_dir(), product, profile)
}

/// Validates a profile name: non-empty ASCII letters, digits, `-`, `_`, or `.` (never `.` or `..`).
pub fn valid_profile_name(profile: &str) -> Result<&str, String> {
    let trimmed = profile.trim();
    if trimmed.is_empty() {
        return Err("a profile name cannot be empty".to_string());
    }
    if trimmed == "." || trimmed == ".." {
        return Err(format!("`{trimmed}` is not a valid profile name"));
    }
    if !trimmed.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.')) {
        return Err(format!(
            "`{trimmed}` is not a valid profile name: use letters, digits, `-`, `_` or `.`"
        ));
    }
    Ok(trimmed)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct StoredWindow {
    used: f32,
    resets_at: i64,
}

impl From<Window> for StoredWindow {
    fn from(w: Window) -> Self {
        StoredWindow { used: w.used, resets_at: w.resets_at }
    }
}

impl From<StoredWindow> for Window {
    fn from(w: StoredWindow) -> Self {
        Window { used: w.used, resets_at: w.resets_at }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StoredProfile {
    #[serde(default)]
    status: QuotaStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    five_hour: Option<StoredWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    week: Option<StoredWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    updated_at: Option<i64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct ProductStore {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active: Option<String>,
    #[serde(default)]
    profiles: BTreeMap<String, StoredProfile>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    products: BTreeMap<String, ProductStore>,
}

fn state_file(base: &Path) -> PathBuf {
    base.join(STATE_FILE)
}

fn load_store(base: &Path) -> Store {
    let Ok(bytes) = std::fs::read(state_file(base)) else {
        return Store::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn save_store(base: &Path, store: &Store) -> Result<(), String> {
    let text = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    limits::write_private(&state_file(base), &format!("{text}\n")).map_err(|e| e.to_string())
}

fn ensure_private_dir(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// One profile and its current status, ready for the UI or `--json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileInfo {
    pub product: String,
    pub agent: String,
    pub profile: String,
    pub active: bool,
    pub dir: PathBuf,
    pub env_var: String,
    #[serde(flatten)]
    pub status: QuotaStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub five_hour_pct: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seven_day_pct: Option<u8>,
}

/// Discovers profile names for `product`: both what `accounts.json` recorded and any subdirectories on disk.
fn profile_names_in(base: &Path, store: &Store, product: Product) -> Vec<String> {
    let slug = product_slug(product);
    let mut names = BTreeSet::new();
    if let Some(ps) = store.products.get(slug) {
        for name in ps.profiles.keys() {
            names.insert(name.clone());
        }
        if let Some(active) = &ps.active {
            names.insert(active.clone());
        }
    }
    if let Ok(entries) = std::fs::read_dir(base.join(slug)) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|ft| ft.is_dir())
                && let Some(name) = entry.file_name().to_str()
                && valid_profile_name(name).is_ok()
            {
                names.insert(name.to_string());
            }
        }
    }
    names.into_iter().collect()
}

/// Reads any newer limits found inside the profile's own directory (`claude-limits.json`, `limits.json`, or Codex `sessions/`).
fn probe_profile_limits(dir: &Path, product: Product, now: i64) -> Option<Limits> {
    for candidate in ["claude-limits.json", "limits.json"] {
        let path = dir.join(candidate);
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Some(parsed) = limits::parse_claude_statusline(&text)
        {
            return parsed.live(now);
        }
    }
    if product == Product::Codex {
        let sessions = dir.join("sessions");
        if sessions.is_dir() {
            return limits::newest_codex(&sessions, now);
        }
    }
    None
}

fn probe_profile_error(dir: &Path, now: i64) -> Option<QuotaStatus> {
    let text = std::fs::read_to_string(dir.join("last-error.txt")).ok()?;
    QuotaStatus::from_error_message(&text, now)
}

fn build_profile_info(
    base: &Path,
    store: &Store,
    product: Product,
    profile: &str,
    now: i64,
) -> ProfileInfo {
    let slug = product_slug(product);
    let ps = store.products.get(slug);
    let active = ps.and_then(|p| p.active.as_deref()) == Some(profile);
    let stored = ps.and_then(|p| p.profiles.get(profile));
    let dir = profile_dir_in(base, product, profile);
    let probed = probe_profile_limits(&dir, product, now);

    let (five_hour, week, status) = match (stored, probed) {
        (Some(s), Some(p)) if s.updated_at.is_none_or(|u| p.seen_at >= u) => {
            (p.five_hour, p.week, QuotaStatus::from_limits(&p, now))
        }
        (Some(s), _) => {
            let five = s.five_hour.map(Window::from);
            let seven = s.week.map(Window::from);
            let effective = s.status.effective(now);
            let status = if effective != QuotaStatus::Ok {
                effective
            } else if five.is_some() || seven.is_some() {
                QuotaStatus::from_limits(
                    &Limits { five_hour: five, week: seven, seen_at: s.updated_at.unwrap_or(now), plan: None },
                    now,
                )
            } else {
                effective
            };
            (five, seven, status)
        }
        (None, Some(p)) => (p.five_hour, p.week, QuotaStatus::from_limits(&p, now)),
        (None, None) => (None, None, probe_profile_error(&dir, now).unwrap_or(QuotaStatus::Ok)),
    };

    let pct_of = |w: Option<Window>| -> Option<u8> {
        w.filter(|w| w.resets_at > now).map(|w| w.used.round().clamp(0.0, 100.0) as u8)
    };

    ProfileInfo {
        product: slug.to_string(),
        agent: product.name().to_string(),
        profile: profile.to_string(),
        active,
        dir,
        env_var: env_var(product).unwrap_or_default().to_string(),
        status,
        five_hour_pct: pct_of(five_hour),
        seven_day_pct: pct_of(week),
    }
}

/// Creates a named account profile under `<base>/<product>/<profile>/` and registers it.
/// If `product` has no active profile yet, the first added profile becomes active.
pub fn add_in(base: &Path, product: Product, profile: &str, now: i64) -> Result<ProfileInfo, String> {
    let env = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    let dir = profile_dir_in(base, product, profile);
    ensure_private_dir(&dir)?;

    let mut store = load_store(base);
    let ps = store.products.entry(product_slug(product).to_string()).or_default();
    ps.profiles.entry(profile.to_string()).or_default();
    if ps.active.is_none() {
        ps.active = Some(profile.to_string());
    }
    save_store(base, &store)?;
    let info = build_profile_info(base, &store, product, profile, now);
    debug_assert_eq!(info.env_var, env);
    Ok(info)
}

/// Creates a named account profile under `accounts_dir()`.
#[allow(dead_code)]
pub fn add(product: Product, profile: &str) -> Result<ProfileInfo, String> {
    add_in(&accounts_dir(), product, profile, limits::now())
}

/// Switches the active profile for `product` to `profile`.
/// The profile must already exist (via `add` or as a directory under `<base>/<product>/<profile>`),
/// except `"default"` which is created on demand.
pub fn use_profile_in(base: &Path, product: Product, profile: &str, now: i64) -> Result<ProfileInfo, String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    let slug = product_slug(product);
    let dir = profile_dir_in(base, product, profile);
    let mut store = load_store(base);
    let known = store
        .products
        .get(slug)
        .is_some_and(|ps| ps.profiles.contains_key(profile) || ps.active.as_deref() == Some(profile));
    if !known && !dir.is_dir() && profile != "default" {
        return Err(format!(
            "profile `{profile}` does not exist for {} (run `cursio account add {slug} {profile}` first)",
            product.name()
        ));
    }
    ensure_private_dir(&dir)?;
    let ps = store.products.entry(slug.to_string()).or_default();
    ps.profiles.entry(profile.to_string()).or_default();
    ps.active = Some(profile.to_string());
    save_store(base, &store)?;
    Ok(build_profile_info(base, &store, product, profile, now))
}

/// Switches the active profile for `product` in `accounts_dir()`.
pub fn use_profile(product: Product, profile: &str) -> Result<ProfileInfo, String> {
    use_profile_in(&accounts_dir(), product, profile, limits::now())
}

/// Lists configured profiles for `product` (or all supported products when `None`).
pub fn list_in(base: &Path, product: Option<Product>, now: i64) -> Vec<ProfileInfo> {
    let store = load_store(base);
    let products: &[Product] = match product {
        Some(ref one) => std::slice::from_ref(one),
        None => &PRODUCTS,
    };
    let mut out = Vec::new();
    for &prod in products {
        if env_var(prod).is_none() {
            continue;
        }
        for name in profile_names_in(base, &store, prod) {
            out.push(build_profile_info(base, &store, prod, &name, now));
        }
    }
    out
}

/// Lists configured profiles in `accounts_dir()`.
pub fn list(product: Option<Product>) -> Vec<ProfileInfo> {
    list_in(&accounts_dir(), product, limits::now())
}

/// Returns the active profile for `product` in `base`, if one is set.
pub fn active_profile_in(base: &Path, product: Product, now: i64) -> Option<ProfileInfo> {
    let store = load_store(base);
    let active = store.products.get(product_slug(product)).and_then(|ps| ps.active.as_deref())?;
    Some(build_profile_info(base, &store, product, active, now))
}

/// Returns the active profile for `product` in `accounts_dir()`, if one is set.
pub fn active_profile(product: Product) -> Option<ProfileInfo> {
    active_profile_in(&accounts_dir(), product, limits::now())
}

/// Returns the active profile directory for `product`, if an active profile is configured.
pub fn active_dir(product: Product) -> Option<PathBuf> {
    active_env(product).map(|(_, dir)| dir)
}

/// Returns the environment variable override `(ENV_VAR, dir)` for `product`'s active profile, if one is set.
pub fn active_env_in(base: &Path, product: Product, now: i64) -> Option<(&'static str, PathBuf)> {
    let var = env_var(product)?;
    let info = active_profile_in(base, product, now)?;
    Some((var, profile_dir_in(base, product, &info.profile)))
}

/// Returns the environment variable override `(ENV_VAR, dir)` for `product`'s active profile in `accounts_dir()`.
pub fn active_env(product: Product) -> Option<(&'static str, PathBuf)> {
    active_env_in(&accounts_dir(), product, limits::now())
}

/// Whether at least one profile is configured under `base`.
pub fn any_configured_in(base: &Path) -> bool {
    let store = load_store(base);
    PRODUCTS.iter().any(|&prod| !profile_names_in(base, &store, prod).is_empty())
}

/// Whether at least one profile is configured in `accounts_dir()`.
pub fn any_configured() -> bool {
    any_configured_in(&accounts_dir())
}

/// Updates the stored rate-limit windows and derived `QuotaStatus` for `<product>/<profile>`.
#[allow(dead_code)]
pub fn record_limits_in(
    base: &Path,
    product: Product,
    profile: &str,
    limits: &Limits,
    now: i64,
) -> Result<QuotaStatus, String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    let status = QuotaStatus::from_limits(limits, now);
    let mut store = load_store(base);
    let ps = store.products.entry(product_slug(product).to_string()).or_default();
    let entry = ps.profiles.entry(profile.to_string()).or_default();
    entry.five_hour = limits.five_hour.map(StoredWindow::from);
    entry.week = limits.week.map(StoredWindow::from);
    entry.status = status;
    entry.updated_at = Some(now);
    save_store(base, &store)?;
    Ok(status)
}

/// Updates a profile's quota status from an agent error message when the message indicates a rate limit or warning.
#[allow(dead_code)]
pub fn record_error_in(
    base: &Path,
    product: Product,
    profile: &str,
    message: &str,
    now: i64,
) -> Result<Option<QuotaStatus>, String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    let Some(status) = QuotaStatus::from_error_message(message, now) else {
        return Ok(None);
    };
    set_status_in(base, product, profile, status, now)?;
    Ok(Some(status))
}

/// Directly sets the `QuotaStatus` for `<product>/<profile>` in `base`.
#[allow(dead_code)]
pub fn set_status_in(
    base: &Path,
    product: Product,
    profile: &str,
    status: QuotaStatus,
    now: i64,
) -> Result<(), String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    let mut store = load_store(base);
    let ps = store.products.entry(product_slug(product).to_string()).or_default();
    let entry = ps.profiles.entry(profile.to_string()).or_default();
    entry.status = status;
    entry.updated_at = Some(now);
    save_store(base, &store)
}

/// Selects the next non-exhausted profile for `product` in `base`.
///
/// Candidates are ordered starting immediately after the currently active profile (wrapping around to the
/// active profile last). Profiles with `QuotaStatus::Ok` are preferred over `QuotaStatus::Warning`;
/// profiles that are `QuotaStatus::Exhausted` at `now` are skipped.
pub fn next_available_profile_in(base: &Path, product: Product, now: i64) -> Option<String> {
    let profiles = list_in(base, Some(product), now);
    if profiles.is_empty() {
        return None;
    }
    let len = profiles.len();
    let start = profiles
        .iter()
        .position(|p| p.active)
        .map_or(0, |ix| (ix + 1) % len);
    let ordered: Vec<&ProfileInfo> = (0..len).map(|offset| &profiles[(start + offset) % len]).collect();
    if let Some(ok) = ordered
        .iter()
        .find(|p| !p.status.is_exhausted(now) && p.status.effective(now) == QuotaStatus::Ok)
    {
        return Some(ok.profile.clone());
    }
    if let Some(warn) = ordered
        .iter()
        .find(|p| !p.status.is_exhausted(now) && p.status.effective(now) == QuotaStatus::Warning)
    {
        return Some(warn.profile.clone());
    }
    None
}

/// Selects the next non-exhausted profile for `product` in `accounts_dir()`.
pub fn next_available_profile(product: Product) -> Option<String> {
    next_available_profile_in(&accounts_dir(), product, limits::now())
}

/// Cycles to the next available profile for `product` (or the next profile in rotation if all are exhausted)
/// and marks it active. If no profiles exist yet, creates and activates `"default"`.
pub fn cycle_profile_in(base: &Path, product: Product, now: i64) -> Result<ProfileInfo, String> {
    let profiles = list_in(base, Some(product), now);
    if profiles.is_empty() {
        return use_profile_in(base, product, "default", now);
    }
    if let Some(next) = next_available_profile_in(base, product, now) {
        return use_profile_in(base, product, &next, now);
    }
    let len = profiles.len();
    let next_ix = profiles.iter().position(|p| p.active).map_or(0, |ix| (ix + 1) % len);
    use_profile_in(base, product, &profiles[next_ix].profile, now)
}

/// Cycles to the next available profile for `product` in `accounts_dir()`.
pub fn cycle_profile(product: Product) -> Result<ProfileInfo, String> {
    if let Some(next) = next_available_profile(product) {
        return use_profile(product, &next);
    }
    cycle_profile_in(&accounts_dir(), product, limits::now())
}

// ---- CLI (`cursio account`) ---------------------------------------------------------------------

pub fn command(args: &[String]) -> i32 {
    match run_in(args, &accounts_dir(), limits::now()) {
        Ok(text) => {
            print!("{text}");
            0
        }
        Err(message) => {
            eprintln!("cursio: {message}");
            2
        }
    }
}

pub fn run_in(args: &[String], base: &Path, now: i64) -> Result<String, String> {
    if args.iter().any(|arg| matches!(arg.as_str(), "--help" | "-h" | "help")) {
        return Ok(USAGE.to_string());
    }
    let parsed = Args::read(args, &["--json"], &[])?;
    let json = parsed.flag(&["--json"]);
    let sub = parsed.words.first().map(String::as_str).unwrap_or("list");

    match sub {
        "list" => {
            if parsed.words.len() > 2 {
                return Err(format!("`cursio account list` takes at most one agent\n\n{USAGE}"));
            }
            let product = match parsed.words.get(1) {
                Some(word) => Some(parse_product_arg(word)?),
                None => None,
            };
            let items = list_in(base, product, now);
            if json {
                return to_json_line(&items);
            }
            Ok(format_list(&items, product))
        }
        "add" => {
            let Some(agent_word) = parsed.words.get(1) else {
                return Err(format!("`cursio account add` needs <AGENT> and <PROFILE>\n\n{USAGE}"));
            };
            let Some(profile_word) = parsed.words.get(2) else {
                return Err(format!("`cursio account add` needs <PROFILE>\n\n{USAGE}"));
            };
            if parsed.words.len() > 3 {
                return Err(format!("too many words for `cursio account add`\n\n{USAGE}"));
            }
            let product = parse_product_arg(agent_word)?;
            let info = add_in(base, product, profile_word, now)?;
            if json {
                return to_json_line(&info);
            }
            Ok(format!(
                "added {} profile `{}` ({}={})\n",
                info.product,
                info.profile,
                info.env_var,
                info.dir.display()
            ))
        }
        "use" => {
            let Some(agent_word) = parsed.words.get(1) else {
                return Err(format!("`cursio account use` needs <AGENT> and <PROFILE>\n\n{USAGE}"));
            };
            let Some(profile_word) = parsed.words.get(2) else {
                return Err(format!("`cursio account use` needs <PROFILE>\n\n{USAGE}"));
            };
            if parsed.words.len() > 3 {
                return Err(format!("too many words for `cursio account use`\n\n{USAGE}"));
            }
            let product = parse_product_arg(agent_word)?;
            let info = use_profile_in(base, product, profile_word, now)?;
            if json {
                return to_json_line(&info);
            }
            Ok(format!(
                "using {} profile `{}` ({}={})\n",
                info.product,
                info.profile,
                info.env_var,
                info.dir.display()
            ))
        }
        "status" => {
            if parsed.words.len() > 3 {
                return Err(format!("too many words for `cursio account status`\n\n{USAGE}"));
            }
            let product = match parsed.words.get(1) {
                Some(word) => Some(parse_product_arg(word)?),
                None => None,
            };
            let profile_filter = parsed.words.get(2).map(String::as_str);
            let mut items = list_in(base, product, now);
            if let Some(filter) = profile_filter {
                items.retain(|item| item.profile == filter);
            }
            if json {
                let next = product.and_then(|p| next_available_profile_in(base, p, now));
                let payload = serde_json::json!({
                    "profiles": items,
                    "next_available": next,
                });
                return to_json_line(&payload);
            }
            Ok(format_status(&items, base, product, now))
        }
        other => Err(format!("`{other}` is not an account command (expected list, add, use, or status)\n\n{USAGE}")),
    }
}

fn parse_product_arg(word: &str) -> Result<Product, String> {
    product_named(word).ok_or_else(|| {
        format!("`{word}` is not a supported agent (expected claude, codex, cursor, opencode, or omp)")
    })
}

fn to_json_line<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value)
        .map(|text| format!("{text}\n"))
        .map_err(|error| error.to_string())
}

fn format_list(items: &[ProfileInfo], product: Option<Product>) -> String {
    if items.is_empty() {
        return match product {
            Some(p) => format!("no account profiles for {}\n", product_slug(p)),
            None => "no account profiles\n".to_string(),
        };
    }
    let mut out = String::new();
    for item in items {
        let mark = if item.active { "*" } else { " " };
        out.push_str(&format!(
            "{mark} {:<10} {:<14} {:<10} {}={}\n",
            item.product,
            item.profile,
            item.status.word(),
            item.env_var,
            item.dir.display()
        ));
    }
    out
}

fn format_status(items: &[ProfileInfo], base: &Path, product: Option<Product>, now: i64) -> String {
    if items.is_empty() {
        return match product {
            Some(p) => format!("no account profiles for {}\n", product_slug(p)),
            None => "no account profiles\n".to_string(),
        };
    }
    let mut out = String::new();
    for item in items {
        let mark = if item.active { "*" } else { " " };
        let mut detail = item.status.word().to_string();
        if let Some(reset) = item.status.reset_at() {
            detail.push_str(&format!(" (reset_at {reset})"));
        }
        if let Some(five) = item.five_hour_pct {
            detail.push_str(&format!(" 5h:{five}%"));
        }
        if let Some(seven) = item.seven_day_pct {
            detail.push_str(&format!(" 7d:{seven}%"));
        }
        out.push_str(&format!("{mark} {:<10} {:<14} {detail}\n", item.product, item.profile));
    }
    if let Some(prod) = product
        && let Some(next) = next_available_profile_in(base, prod, now)
    {
        out.push_str(&format!("next available: {next}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn temp_dir(label: &str) -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cursio-accounts-{label}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn env_var_maps_each_agent_to_its_isolated_config_variable() {
        assert_eq!(env_var(Product::Claude), Some("CLAUDE_CONFIG_DIR"));
        assert_eq!(env_var(Product::Codex), Some("CODEX_HOME"));
        assert_eq!(env_var(Product::Cursor), Some("CURSOR_CONFIG_DIR"));
        assert_eq!(env_var(Product::OpenCode), Some("OPENCODE_CONFIG_DIR"));
        assert_eq!(env_var(Product::Omp), Some("OMP_CODING_AGENT_DIR"));
    }

    #[test]
    fn adding_and_switching_profiles_creates_isolated_directories_and_updates_active_env() {
        let base = temp_dir("add-use");
        let work = add_in(&base, Product::Claude, "work", 1_760_000_000).unwrap();
        assert!(work.active);
        assert_eq!(work.dir, base.join("claude").join("work"));
        assert!(work.dir.is_dir());
        assert_eq!(work.env_var, "CLAUDE_CONFIG_DIR");

        let personal = add_in(&base, Product::Claude, "personal", 1_760_000_000).unwrap();
        assert!(!personal.active);
        assert_eq!(personal.dir, base.join("claude").join("personal"));
        assert!(personal.dir.is_dir());

        assert_eq!(
            active_env_in(&base, Product::Claude, 1_760_000_000),
            Some(("CLAUDE_CONFIG_DIR", base.join("claude").join("work")))
        );

        let switched = use_profile_in(&base, Product::Claude, "personal", 1_760_000_000).unwrap();
        assert!(switched.active);
        assert_eq!(
            active_env_in(&base, Product::Claude, 1_760_000_000),
            Some(("CLAUDE_CONFIG_DIR", base.join("claude").join("personal")))
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn quota_status_tracks_limits_error_messages_and_reset_expiry() {
        let now = 1_760_000_000;
        let ok_limits = Limits {
            five_hour: Some(Window { used: 42.0, resets_at: now + 3600 }),
            week: Some(Window { used: 30.0, resets_at: now + 86_400 }),
            seen_at: now,
            plan: None,
        };
        assert_eq!(QuotaStatus::from_limits(&ok_limits, now), QuotaStatus::Ok);

        let warn_limits = Limits {
            five_hour: Some(Window { used: 85.0, resets_at: now + 3600 }),
            week: Some(Window { used: 50.0, resets_at: now + 86_400 }),
            seen_at: now,
            plan: None,
        };
        assert_eq!(QuotaStatus::from_limits(&warn_limits, now), QuotaStatus::Warning);

        let exhausted_limits = Limits {
            five_hour: Some(Window { used: 100.0, resets_at: now + 1800 }),
            week: Some(Window { used: 60.0, resets_at: now + 86_400 }),
            seen_at: now,
            plan: None,
        };
        let status = QuotaStatus::from_limits(&exhausted_limits, now);
        assert_eq!(status, QuotaStatus::Exhausted { reset_at: Some(now + 1800) });
        assert_eq!(status.effective(now + 1799), QuotaStatus::Exhausted { reset_at: Some(now + 1800) });
        assert_eq!(status.effective(now + 1800), QuotaStatus::Ok);

        let err = QuotaStatus::from_error_message("HTTP 429: rate limit exceeded, retry-after: 120", now);
        assert_eq!(err, Some(QuotaStatus::Exhausted { reset_at: Some(now + 120) }));

        let err_in = QuotaStatus::from_error_message("You have hit your usage limit. Try again in 2h.", now);
        assert_eq!(err_in, Some(QuotaStatus::Exhausted { reset_at: Some(now + 7200) }));
    }

    #[test]
    fn next_available_profile_skips_exhausted_and_prefers_ok_over_warning() {
        let base = temp_dir("next-avail");
        let now = 1_760_000_000;
        add_in(&base, Product::Codex, "alpha", now).unwrap();
        add_in(&base, Product::Codex, "beta", now).unwrap();
        add_in(&base, Product::Codex, "gamma", now).unwrap();

        // alpha is active and exhausted; beta is warning; gamma is ok -> prefers gamma.
        record_error_in(&base, Product::Codex, "alpha", "quota exceeded, retry_after: 600", now).unwrap();
        set_status_in(&base, Product::Codex, "beta", QuotaStatus::Warning, now).unwrap();
        assert_eq!(next_available_profile_in(&base, Product::Codex, now).as_deref(), Some("gamma"));

        // When gamma is also exhausted, beta (warning) is chosen.
        set_status_in(
            &base,
            Product::Codex,
            "gamma",
            QuotaStatus::Exhausted { reset_at: Some(now + 900) },
            now,
        )
        .unwrap();
        assert_eq!(next_available_profile_in(&base, Product::Codex, now).as_deref(), Some("beta"));

        // When beta is also exhausted, none is available until reset_at passes.
        set_status_in(&base, Product::Codex, "beta", QuotaStatus::Exhausted { reset_at: None }, now).unwrap();
        assert_eq!(next_available_profile_in(&base, Product::Codex, now), None);

        // Once alpha's reset_at (now + 600) has passed, alpha is available again!
        assert_eq!(next_available_profile_in(&base, Product::Codex, now + 601).as_deref(), Some("alpha"));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cli_list_add_use_and_status_work_in_text_and_json() {
        let base = temp_dir("cli");
        let now = 1_760_000_000;
        let words = |s: &[&str]| s.iter().map(|w| w.to_string()).collect::<Vec<_>>();

        let added = run_in(&words(&["add", "cursor", "team", "--json"]), &base, now).unwrap();
        let val: serde_json::Value = serde_json::from_str(&added).unwrap();
        assert_eq!(val["product"], "cursor");
        assert_eq!(val["profile"], "team");
        assert_eq!(val["env_var"], "CURSOR_CONFIG_DIR");
        assert_eq!(val["status"], "ok");

        run_in(&words(&["add", "cursor", "solo"]), &base, now).unwrap();
        run_in(&words(&["use", "cursor", "solo"]), &base, now).unwrap();
        record_error_in(&base, Product::Cursor, "solo", "rate_limit reached, reset_at=1760000900", now).unwrap();

        let status_json = run_in(&words(&["status", "cursor", "--json"]), &base, now).unwrap();
        let status_val: serde_json::Value = serde_json::from_str(&status_json).unwrap();
        assert_eq!(status_val["next_available"], "team");
        let profiles = status_val["profiles"].as_array().unwrap();
        assert_eq!(profiles.len(), 2);

        let listed = run_in(&words(&["list", "cursor"]), &base, now).unwrap();
        assert!(listed.contains("* cursor     solo           exhausted"));
        assert!(listed.contains("  cursor     team           ok"));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cycle_profile_and_profile_limits_probe_work_across_all_products() {
        let base = temp_dir("cycle-probe");
        let now = 1_760_000_000;
        let slugs: Vec<&str> = PRODUCTS.into_iter().map(product_slug).collect();
        assert_eq!(slugs, vec!["claude", "codex", "cursor", "opencode", "omp"]);

        // Cycling when no profile is configured creates and activates "default".
        let first = cycle_profile_in(&base, Product::OpenCode, now).unwrap();
        assert_eq!(first.profile, "default");
        assert!(first.active);

        // Adding a second profile and cycling switches to it.
        add_in(&base, Product::OpenCode, "backup", now).unwrap();
        let second = cycle_profile_in(&base, Product::OpenCode, now).unwrap();
        assert_eq!(second.profile, "backup");
        assert!(second.active);

        // Writing a claude-limits.json inside a profile folder updates its status on read.
        let claude_work = add_in(&base, Product::Claude, "work", now).unwrap();
        let statusline = serde_json::json!({
            "rate_limits": {
                "five_hour": { "used_percentage": 92.0, "resets_at": now + 3600 },
                "seven_day": { "used_percentage": 40.0, "resets_at": now + 86_400 }
            }
        });
        std::fs::write(claude_work.dir.join("claude-limits.json"), statusline.to_string()).unwrap();
        let refreshed = active_profile_in(&base, Product::Claude, now).unwrap();
        assert_eq!(refreshed.status, QuotaStatus::Warning);
        assert_eq!(refreshed.five_hour_pct, Some(92));
        assert_eq!(refreshed.seven_day_pct, Some(40));

        let _ = std::fs::remove_dir_all(&base);
    }
}
