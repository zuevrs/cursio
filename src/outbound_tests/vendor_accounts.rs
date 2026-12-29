//! The accounts at the vendors are the person's, and nothing of ours may get one banned.
//!
//! On 2026-11-28 Google told the makers of another window for coding agents that an app which calls Antigravity's internal service, or tells it that it is another
//! editor, can have a paid account flagged; Anthropic's terms put products that are built on its Agent SDK on API keys. Cursio does neither of the first two, and
//! these tests keep it so. Cursio reaches an agent only through the agent's own program or its documented protocol (the Agent Client Protocol, hooks, the
//! program's own flags and commands); it never calls a vendor's service or internal endpoint with the person's login; it never reads, copies, refreshes or sends
//! the CONTENT of an agent's token, keyring entry or credential file (that such a file is there may be asked); and it names itself truthfully wherever it says a name.
//!
//! One test for each rule, over the text of the product that is not a test (`programs::sources`, as `hosts.rs` reads it), and a hostile sample for each rule that proves
//! the scan sees what it is for (a scan that sees nothing passes for ever). A table below only goes down: a row says the file, how many lines and why, and a row
//! that has more lines than its file has must be lowered, so that a line that is removed is not left as room for another.
//!
//! - (a) The name that Cursio sends as `clientInfo` is `cursio` (or `cursio-omp-rpc`, the name it gives the MCP servers of a person's own that it starts for omp).
//! - (b) No place names the internal service of a vendor: the quota and model calls of Google's code service, the paths of Anthropic's and OpenAI's own apps.
//! - (c) No place asks a keychain or a keyring for anything, and no crate for one is a dependency.
//! - (d) No place opens a file that is named like a login of an agent; the lines that name one are in a table, and each only says that a file is there.
//! - (e) Every user agent that Cursio says is `Cursio`; the one other way a name is set is in a table.
//!
//! The two asks of limits (`limits/codex_ask.rs` and `limits/antigravity_ask.rs`) run only on a press and never in a test, and the sign-in check (`firstrun.rs`) asks
//! only that a file is there: the last test holds all three to no file and no host at all.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::programs::sources;

/// The text of the product that is not a test, read once for every rule of this file.
fn product() -> &'static [(String, String)] {
    static TEXT: OnceLock<Vec<(String, String)>> = OnceLock::new();
    TEXT.get_or_init(sources)
}

/// The text of one file of the product, by its name below `src/`.
fn file_of(name: &str) -> &'static str {
    product().iter().find(|(rel, _)| rel == name).map(|(_, text)| text.as_str()).unwrap_or_else(|| panic!("{name} is not among the files that the rules read"))
}

/// The code of a line: `None` for a line that is a comment as a whole, and for another the line without the comment that ends it (a `//` that is not inside a string).
fn code_of(line: &str) -> Option<&str> {
    if line.trim_start().starts_with("//") {
        return None;
    }
    let bytes = line.as_bytes();
    let (mut quotes, mut at) = (0, 0);
    while at + 1 < bytes.len() {
        match bytes[at] {
            b'\\' => at += 1,
            b'"' => quotes += 1,
            b'/' if bytes[at + 1] == b'/' && quotes % 2 == 0 => return Some(&line[..at]),
            _ => {}
        }
        at += 1;
    }
    Some(line)
}

/// The lines of code of `text` that hold one of `needles` (written in lower case; the line is compared without regard to case): the number of the line and the line.
fn lines_with(text: &str, needles: &[&str]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let Some(code) = code_of(line) else { continue };
        let lower = code.to_ascii_lowercase();
        if needles.iter().any(|needle| lower.contains(needle)) {
            found.push((at + 1, line.trim().to_string()));
        }
    }
    found
}

/// What `rule` finds in every file of the product: the file, the line and what the rule says of it.
fn everywhere(rule: impl Fn(&str) -> Vec<(usize, String)>) -> Vec<(String, usize, String)> {
    let mut found = Vec::new();
    for (rel, text) in product() {
        for (line, said) in rule(text) {
            found.push((rel.clone(), line, said));
        }
    }
    found
}

/// How many places each key has, for the keys of `found` (a file, or a file and a name).
fn counted(found: &[(String, usize, String)]) -> BTreeMap<String, usize> {
    let mut by_key = BTreeMap::new();
    for (key, _, _) in found {
        *by_key.entry(key.clone()).or_default() += 1;
    }
    by_key
}

/// Holds what a rule found to its table: every key has a row with as many lines as it has, and every row has a key. A row that has more than the file has is a fault too
/// (the table only goes down), and the message says each difference at once.
fn check_table(rule: &str, found: &BTreeMap<String, usize>, table: &[(&str, usize, &str)], mend: &str) {
    let mut faults = Vec::new();
    for (key, count) in found {
        match table.iter().find(|(name, _, _)| *name == key.as_str()) {
            None => faults.push(format!("{key}: {count} line(s), and no row of the table")),
            Some((_, owed, _)) if owed < count => faults.push(format!("{key}: {count} line(s), the table allows {owed}")),
            Some((_, owed, _)) if owed > count => faults.push(format!("{key}: {count} line(s), the table says {owed}: lower the row")),
            Some(_) => {}
        }
    }
    for (key, owed, _) in table {
        if !found.contains_key(*key) {
            faults.push(format!("{key}: the table has a row for {owed} line(s) and the product has none: delete the row"));
        }
    }
    assert!(faults.is_empty(), "{rule}: {mend}\n{}", faults.join("\n"));
}

/// Holds a rule that allows nothing: it found no line.
fn none_found(rule: &str, mend: &str, found: Vec<(String, usize, String)>) {
    let lines: Vec<String> = found.iter().map(|(rel, line, said)| format!("{rel}:{line}: {said}")).collect();
    assert!(lines.is_empty(), "{rule}: {mend}\n{}", lines.join("\n"));
}

// ---- (a) the name that Cursio says --------------------------------------------------------------------------------------

/// The names that Cursio may send as `clientInfo`. A table row below cannot name another: this list is the one that a vendor reads as truthful.
const OUR_NAMES: &[&str] = &["cursio", "cursio-omp-rpc"];

/// Every place of the product that sends a `clientInfo` name: the file and the name, how many times, and why.
const CLIENT_NAMES: &[(&str, usize, &str)] = &[
    ("core/src/acp/engine/session.rs cursio", 1, "the `initialize` of every Thread (`initialize_params`)"),
    ("core/src/acp/models_read.rs cursio", 1, "the read of an agent's list of models, which stops at `initialize` or `session/new`"),
    ("core/src/acp/list.rs cursio", 1, "`session/list`, the Earlier list of an agent's sessions"),
    ("core/src/acp/sign_out.rs cursio", 1, "`Sign out` on Accounts: `initialize`, then the agent's own documented `logout` where it says it has one; nothing of a token is read or sent"),
    ("core/src/acp/write.rs cursio", 1, "the one-off session that asks an agent for a short text"),
    ("core/src/acp/keeping.rs cursio", 1, "`Delete…` and a rename on a Sessions row: `initialize`, then the agent's own documented `session/delete` or `session/set_title` where it says it has one; nothing of a token is read or sent"),
    ("core/src/catalogue.rs cursio", 1, "the probe of Find an agent: `initialize` only, to learn what sign-in the program offers"),
    ("core/src/limits/codex_ask.rs cursio", 1, "the one ask of `codex app-server` that the usage line makes on a press"),
    // The isolated voice probe identifies itself independently of the Thread adapter.
    ("core/src/codex_bridge/subscription.rs cursio", 1, "the Mac voice check uses the official Codex app server"),
    ("core/src/codex_bridge.rs cursio", 1, "`cursio codex-bridge`: joins a thread of the person's own Codex daemon through Codex's own proxy command"),
    ("core/src/acp/omp_rpc.rs cursio-omp-rpc", 1, "the MCP `initialize` with a stdio server that the person configured for omp, a program of the person's own: not a vendor's service"),
];

/// The names that the text sends as `clientInfo`: for each `"clientInfo"` key, the string after the next `"name":` in the lines that follow it (`<not a string>` when it is not one).
fn client_names(text: &str) -> Vec<(usize, String)> {
    const KEY: &str = "\"clientInfo\"";
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let Some(code) = code_of(line) else { continue };
        let Some(key) = code.find(KEY) else { continue };
        let mut rest = code[key + KEY.len()..].to_string();
        for next in lines.iter().skip(at + 1).take(3) {
            rest.push(' ');
            rest.push_str(code_of(next).unwrap_or(""));
        }
        found.push((at + 1, name_in(&rest)));
    }
    found
}

/// The string after the first `"name":` of `text`, or a word that says there is none.
fn name_in(text: &str) -> String {
    text.find("\"name\"")
        .map(|at| text[at + "\"name\"".len()..].trim_start())
        .and_then(|after| after.strip_prefix(':'))
        .map(str::trim_start)
        .and_then(|after| after.strip_prefix('"'))
        .and_then(|after| after.split('"').next())
        .map_or_else(|| "<not a string>".to_string(), str::to_string)
}

#[test]
fn the_name_that_cursio_says_to_an_agent_is_cursio() {
    for (key, _, _) in CLIENT_NAMES {
        let name = key.rsplit(' ').next().unwrap_or("");
        assert!(OUR_NAMES.contains(&name), "the table of client names lets `{name}` through: only {OUR_NAMES:?} say who Cursio is");
    }
    let said: Vec<(String, usize, String)> = everywhere(client_names).into_iter().map(|(rel, line, name)| (format!("{rel} {name}"), line, name)).collect();
    check_table(
        "a `clientInfo` name",
        &counted(&said),
        CLIENT_NAMES,
        "Cursio names itself `cursio` to every agent it talks to, never `zed` or the name of another client (Google flags a paid account for that); a new place is a row here with its reason",
    );
}

// ---- (b) a vendor's internal service ----------------------------------------------------------------------------------

/// What a vendor keeps for its own programs: the quota and model-list calls and the code service of Google's Antigravity (Google told another app that calling them with a
/// person's login can flag the account), the internal path of that service, the paths of Anthropic's and OpenAI's own apps for the login, the usage and the refresh of a token.
/// The hosts that Cursio may name at all (feeds, install pages, home pages) are the table of `hosts.rs`; these are the names that no table may let in.
const INTERNAL: &[&str] = &[
    "cloudcode-pa",
    "v1internal",
    "retrieveuserquotasummary",
    "fetchavailablemodels",
    "api.anthropic.com",
    "console.anthropic.com",
    "platform.claude.com",
    "claude.ai/api",
    "chatgpt.com/backend-api",
    "auth.openai.com",
    "api.openai.com",
    "oauth2.googleapis.com",
    "generativelanguage.googleapis.com",
    "api2.cursor.sh",
    "api.x.ai",
    "/oauth/token",
    "/api/oauth",
];

/// The lines that name a vendor's internal service.
fn internal_names(text: &str) -> Vec<(usize, String)> {
    lines_with(text, INTERNAL)
}

#[test]
fn no_vendors_internal_service_is_named() {
    none_found(
        "a vendor's internal service is named",
        "Cursio reaches an agent through the agent's own program or its documented protocol; an internal endpoint of a vendor, called with the person's login, is what a vendor flags an account for",
        everywhere(internal_names),
    );
}

// ---- (c) a keychain or a keyring ---------------------------------------------------------------------------------------

/// What asks a keychain or a keyring of the system: the command of macOS, the crates and calls of the three systems, the files of the macOS keychain. The word `keychain`
/// alone is not here: it is in the flag that keeps a browser from asking for one, and in the words that guard a folder.
const KEYCHAIN: &[&str] = &[
    "find-generic-password",
    "find-internet-password",
    "dump-keychain",
    "security_framework",
    "security-framework",
    "keyring",
    "secitem",
    "secret-tool",
    "libsecret",
    "read_credentials",
    "write_credentials",
    "delete_credentials",
    "credread",
    "login.keychain",
    "/library/keychains",
];

/// The crates that would give Cursio a way into a keychain or a keyring of its own. GPUI carries two of its own for its own calls, which Cursio's source never makes; a crate that is
/// DIRECT here would be a way for the next change.
const KEYCHAIN_CRATES: &[&str] = &["keyring", "security-framework", "security-framework-sys", "oo7", "secret-service", "libsecret", "keychain-services", "wincred"];

/// The lines that ask a keychain or a keyring.
fn keychain_reads(text: &str) -> Vec<(usize, String)> {
    lines_with(text, KEYCHAIN)
}

/// Whether the text of a `Cargo.toml` lists the crate `name` in any table of dependencies: a line `name = ...` or `name.workspace = ...`, or a table `[...dependencies.name]`.
fn declares_crate(cargo: &str, name: &str) -> bool {
    let mut in_table = false;
    for line in cargo.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            in_table = header.ends_with("dependencies");
            if header.rsplit_once("dependencies.").is_some_and(|(_, table)| table.trim_matches('"') == name) {
                return true;
            }
        } else if in_table && !line.starts_with('#') && line.split(['=', '.']).next().is_some_and(|key| key.trim().trim_matches('"') == name) {
            return true;
        }
    }
    false
}

#[test]
fn no_keychain_is_asked_and_no_crate_for_one_is_a_dependency() {
    none_found(
        "a keychain or a keyring is asked",
        "an agent keeps its login in the system's keychain or keyring for itself; Cursio never reads, copies or refreshes it, and asks the agent's own program whether it is signed in",
        everywhere(keychain_reads),
    );
    let cargo = std::fs::read_to_string(crate::testkit::tree::root().join("Cargo.toml")).expect("Cargo.toml");
    assert!(declares_crate(&cargo, "gpui-kit"), "the reader of Cargo.toml no longer finds gpui-kit");
    let found: Vec<&&str> = KEYCHAIN_CRATES.iter().filter(|name| declares_crate(&cargo, name)).collect();
    assert!(found.is_empty(), "a crate that reads a keychain or a keyring is a dependency of Cursio now ({found:?}): that is a way to a login that is not Cursio's");
}

// ---- (d) a file that is named like a login ------------------------------------------------------------------------------

/// The names of the files in which agents keep a login (lower case; a name counts where it is the end of a longer one: `.credentials.json`).
const CREDENTIAL_NAMES: &[&str] =
    &["auth.json", "credentials.json", "credentials.toml", "oauth_creds", "acp_token", "mcp-oauth-tokens", "google_accounts", "auth.encrypted", "token.json"];

/// What opens or copies a file: the standard library's ways and Cursio's own readers of text (`os_fs`, `install`, `library_mcp`, `forced_effort`).
const READS: &[&str] = &[
    "read_to_string",
    "read_to_end",
    "file::open",
    "fs::read",
    "fs::copy",
    "openoptions",
    "read_text",
    "read_regular_capped",
    "read_for_status",
    "read_agent_file",
    "json_of(",
    "os_fs::",
];

/// How many lines above and below the line that names a file are looked at for a read.
const WINDOW: usize = 3;

/// Every line of the product that names a file of a login, how many for each file, and why. Each only says that a file is there (the sign-in check of a card, which
/// `firstrun::sign_in_file_there` answers with `fs::metadata` and never opens), or is a deny list that keeps such a file from being given to a model.
const CREDENTIAL_NAME_LINES: &[(&str, usize, &str)] = &[
    ("core/src/assistant_grants/refs.rs", 1, "a deny list in one line: a file with such a name is never named in what is handed to another agent, whatever it holds"),
    ("core/src/plugin_customize/copy.rs", 1, "a deny list in one line: a file with such a name stays behind when a plugin is copied for an agent to change, whatever it holds"),
    ("core/src/vendors/claude.rs", 1, "the sign-in check of the card: `~/.claude/.credentials.json`, asked as a file that is there"),
    ("core/src/vendors/codex.rs", 1, "the sign-in check of the card: `~/.codex/auth.json`, asked as a file that is there"),
    ("core/src/vendors/devin.rs", 1, "the sign-in check of the card: `~/.local/share/devin/credentials.toml`, asked as a file that is there"),
    ("core/src/vendors/gemini.rs", 2, "`oauth_creds.json`: the sign-in check of the card, and one of the marks that a folder is Gemini CLI's own (`folder_is_its_own`), each asked as a file that is there"),
    ("core/src/vendors/grok.rs", 1, "the sign-in check of the card: `~/.grok/auth.json`, the file that Grok's authentication guide names for a login, asked as a file that is there"),
    ("core/src/vendors/opencode.rs", 1, "the sign-in check of the card: `~/.local/share/opencode/auth.json`, asked as a file that is there"),
    ("core/src/vendors/pi.rs", 1, "the sign-in check of the card: `~/.pi/agent/auth.json`, asked as a file that is there"),
    ("workspace/ship_text.rs", 2, "a deny list in two lines (the plain names, and the names that a cloud's tools give a key file, `gcp-credentials.json`): a file with such a name is never given as text, whatever it holds"),
];

/// The lines that name a file of a login.
fn credential_names(text: &str) -> Vec<(usize, String)> {
    lines_with(text, CREDENTIAL_NAMES)
}

/// The lines that name a file of a login with a read of a file within `WINDOW` lines of them.
fn credential_reads(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (at, said) in credential_names(text) {
        let from = (at - 1).saturating_sub(WINDOW);
        let near = lines[from..lines.len().min(at + WINDOW)].iter().filter_map(|line| code_of(line)).any(|code| {
            let lower = code.to_ascii_lowercase();
            READS.iter().any(|verb| lower.contains(verb))
        });
        if near {
            found.push((at, said));
        }
    }
    found
}

#[test]
fn no_file_that_is_named_like_a_login_is_opened() {
    none_found(
        "a file named like a login is read or copied",
        "an agent's login is the agent's own: Cursio asks only that the file is there (`fs::metadata`), and asks the agent's own program whether it is signed in",
        everywhere(credential_reads),
    );
}

#[test]
fn every_line_that_names_a_file_of_a_login_is_in_the_table() {
    let found: Vec<(String, usize, String)> = everywhere(credential_names);
    check_table(
        "a file named like a login",
        &counted(&found),
        CREDENTIAL_NAME_LINES,
        "a line that names such a file only asks that it is there, or keeps it out of what is given to a model; a new line is a row here with its reason, and the table only goes down",
    );
}

// ---- (e) the user agent --------------------------------------------------------------------------------------------------

/// The other ways that a name is set, as a user agent, in a web view or a client, besides the `--user-agent` word of `curl`.
const OTHER_AGENT_WAYS: &[&str] = &["user_agent(", "applicationnameforuseragent", "customuseragent", "set_user_agent", "useragent("];

/// Every line that sets a user agent in a way other than `curl`'s: the file, how many, and why. It is the one place where Cursio does not say `Cursio`.
const OTHER_USER_AGENTS: &[(&str, usize, &str)] = &[(
    "browser/native/macos.rs",
    1,
    "the in-app browser says the application name of a web view to the web pages that a person opens: Safari's version first (`Version/18.0 Safari/605.1.15`), so that they draw as they do in Safari, and `Cursio/VERSION` after it (`application_name`, b4418), so that the user agent names who is asking; it is said to web pages, not to an agent's service",
)];

/// What each `--user-agent` word of a `curl` command line says: the string that follows it, or the name of the constant that holds it, as `{NAME}`.
fn curl_user_agents(text: &str) -> Vec<(usize, String)> {
    const KEY: &str = "\"--user-agent\"";
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let Some(code) = code_of(line) else { continue };
        let Some(key) = code.find(KEY) else { continue };
        let mut rest = code[key + KEY.len()..].trim_start().trim_start_matches(',').trim_start().to_string();
        if rest.is_empty() {
            rest = lines.get(at + 1).and_then(|next| code_of(next)).unwrap_or("").trim_start().to_string();
        }
        let said = match rest.strip_prefix('"') {
            Some(quoted) => quoted.split('"').next().unwrap_or("").to_string(),
            None => format!("{{{}}}", rest.chars().take_while(|letter| letter.is_alphanumeric() || *letter == '_' || *letter == ':').collect::<String>()),
        };
        found.push((at + 1, said));
    }
    found
}

/// The lines that set a user agent in a way other than `curl`'s, and do not say `Cursio` if they are a header typed out (`User-Agent: ...`).
fn other_user_agents(text: &str) -> Vec<(usize, String)> {
    let mut found = lines_with(text, OTHER_AGENT_WAYS);
    for (at, line) in lines_with(text, &["user-agent:"]) {
        let lower = line.to_ascii_lowercase();
        let said = lower.find("user-agent:").map_or("", |from| &lower[from + "user-agent:".len()..]);
        if !said.trim_start().starts_with("cursio") && !found.iter().any(|(seen, _)| *seen == at) {
            found.push((at, line));
        }
    }
    found.sort();
    found
}

#[test]
fn every_user_agent_that_cursio_says_is_cursio() {
    let says = everywhere(curl_user_agents);
    // Mended to the new fact: the update check asks of a server in one place now (`update_check/transport.rs`), so the product has three `--user-agent` words of `curl` and no longer six or more.
    // The scan must still see that place, or it no longer reads the product.
    assert!(says.len() >= 3, "the scan sees only {} `--user-agent` words of `curl`: it no longer reads the product", says.len());
    assert!(
        says.iter().any(|(rel, _, said)| rel == "core/src/update_check/transport.rs" && said == "{USER_AGENT}"),
        "the scan no longer sees the `--user-agent` word of the update check's transport: it no longer reads the product"
    );
    let wrong: Vec<(String, usize, String)> = says.into_iter().filter(|(_, _, said)| said != "Cursio" && said != "{USER_AGENT}").collect();
    none_found("a `curl` says a user agent that is not Cursio", "every question that Cursio asks of a server says `--user-agent Cursio` and nothing else (no cookie, no login)", wrong);
    let update = file_of("core/src/update_check.rs");
    assert!(update.lines().any(|line| line.trim() == "const USER_AGENT: &str = \"Cursio\";"), "the constant `USER_AGENT` of `update_check.rs` is no longer `\"Cursio\"`");
    let other: Vec<(String, usize, String)> = everywhere(other_user_agents);
    check_table(
        "another way of setting a user agent",
        &counted(&other),
        OTHER_USER_AGENTS,
        "Cursio names itself in every user agent; the one row of the table is the in-app browser's, and a new row is a reason that a vendor would read as truthful",
    );
}

// ---- the asks of limits and the sign-in check read no file --------------------------------------------------------------

#[test]
fn the_sign_in_check_and_the_asks_of_limits_read_no_file_and_name_no_host() {
    for name in ["core/src/firstrun.rs", "core/src/limits/codex_ask.rs", "core/src/limits/antigravity_ask.rs"] {
        let text = file_of(name);
        for (rule, found) in [("opens a file", lines_with(text, READS)), ("names a file of a login", credential_names(text)), ("names a host", lines_with(text, &["://"]))] {
            assert!(found.is_empty(), "{name} {rule}: it asks a program, or asks that a file is there, and nothing more:\n{found:?}");
        }
    }
    assert!(
        lines_with(file_of("core/src/firstrun.rs"), &["fs::metadata("]).len() == 1,
        "the sign-in check no longer asks that a file is there by `fs::metadata` alone (the one line of `sign_in_file_there`)"
    );
    // The press is the only way in: the two asks are `pub(crate)` entry points that a test never calls with a real program (the tests of the files give them a stand-in).
    assert!(file_of("core/src/limits/antigravity_ask.rs").contains("\"/usage\""), "the Antigravity ask is no longer the program's own `/usage` command");
}

#[test]
fn the_rules_read_the_whole_product() {
    let files = product();
    assert!(files.len() > 500, "the rules read only {} files: `programs::sources` no longer finds the product", files.len());
    for name in ["core/src/acp/engine/session.rs", "core/src/firstrun.rs", "core/src/limits/codex_ask.rs", "core/src/limits/antigravity_ask.rs", "core/src/vendors/antigravity.rs", "core/src/accounts.rs", "core/src/update_check.rs"] {
        assert!(files.iter().any(|(rel, _)| rel == name), "{name} is not among the files that the rules read");
    }
    for needles in [INTERNAL, KEYCHAIN, CREDENTIAL_NAMES, READS, OTHER_AGENT_WAYS, KEYCHAIN_CRATES] {
        for needle in needles {
            assert_eq!(*needle, needle.to_ascii_lowercase(), "`{needle}` must be written in lower case: lines are compared in lower case");
        }
    }
    let names = everywhere(client_names);
    assert!(names.len() >= CLIENT_NAMES.len(), "the scan sees {} `clientInfo` names, the table has {} rows", names.len(), CLIENT_NAMES.len());
}

// ---- the samples that prove each scan sees what it is for ------------------------------------------------------------------

const ANOTHER_EDITOR: &str = "
    json!({
        \"protocolVersion\": 1,
        \"clientInfo\": { \"name\": \"zed\", \"title\": \"Zed\", \"version\": \"1\" },
    })
";

#[test]
fn sample_a_client_that_says_it_is_another_editor_is_seen() {
    assert_eq!(client_names(ANOTHER_EDITOR), vec![(4, "zed".to_string())]);
    assert_eq!(client_names("\"clientInfo\": {\n    \"name\": \"cursio\",\n"), vec![(1, "cursio".to_string())], "the name may stand on the next line");
    assert_eq!(client_names("\"clientInfo\": { \"name\": NAME, \"version\": \"1\" }"), vec![(1, "<not a string>".to_string())]);
    assert!(client_names("// \"clientInfo\": { \"name\": \"zed\" }").is_empty(), "a comment says nothing");
    assert!(client_names("let a = 1; // \"clientInfo\": { \"name\": \"zed\" }").is_empty(), "a comment that ends a line says nothing");
}

#[test]
fn sample_a_call_to_the_internal_service_of_a_vendor_is_seen() {
    let sample = "let url = \"https://cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary\";\nlet other = \"https://api.anthropic.com/api/oauth/usage\";\n";
    assert_eq!(internal_names(sample).len(), 2);
    assert_eq!(internal_names("let url = \"https://chatgpt.com/backend-api/wham/usage\";").len(), 1);
    assert_eq!(internal_names("let ask = \"fetchAvailableModels\";").len(), 1);
    assert!(internal_names("// cloudcode-pa is what the program calls").is_empty(), "a comment is not a call");
    assert!(internal_names("let url = \"https://downloads.claude.ai/claude-code-releases/latest\";").is_empty(), "a public feed is not an internal service");
}

#[test]
fn sample_a_keychain_that_is_asked_is_seen() {
    assert_eq!(keychain_reads("Command::new(\"security\").args([\"find-generic-password\", \"-s\", \"Claude Code-credentials\", \"-w\"])").len(), 1);
    assert_eq!(keychain_reads("let entry = keyring::Entry::new(\"claude\", \"me\")?;").len(), 1);
    assert_eq!(keychain_reads("use security_framework::passwords::get_generic_password;").len(), 1);
    assert_eq!(keychain_reads("let found = cx.read_credentials(url);").len(), 1);
    assert_eq!(keychain_reads("let keys = SecItemCopyMatching(query, &mut out);").len(), 1);
    assert!(keychain_reads("\"--use-mock-keychain\",").is_empty(), "the flag that keeps a browser from asking is not an ask");
    assert!(keychain_reads("// find-generic-password is never run here").is_empty());
    assert!(declares_crate("[dependencies]\nserde = \"1\"\nkeyring = \"3\"\n", "keyring"));
    assert!(declares_crate("[dependencies]\nkeyring.workspace = true\n", "keyring"));
    assert!(declares_crate("[target.'cfg(unix)'.dependencies.oo7]\nversion = \"0.3\"\n", "oo7"));
    assert!(declares_crate("[dev-dependencies]\n\"security-framework\" = \"3\"\n", "security-framework"));
    assert!(!declares_crate("[dependencies]\nserde = \"1\"\n# keyring = \"3\"\n", "keyring"), "a comment is not a dependency");
    assert!(!declares_crate("[package]\nname = \"keyring\"\n[dependencies]\nserde = \"1\"\n", "keyring"), "a package of that name is not a dependency");
}

#[test]
fn sample_a_login_file_that_is_opened_is_seen() {
    let reads = "\n    let path = home.join(\".claude\").join(\".credentials.json\");\n    let text = std::fs::read_to_string(&path)?;\n";
    assert_eq!(credential_reads(reads).len(), 1, "the read is two lines from the name");
    let copies = "std::fs::copy(profile.join(\"auth.json\"), other.join(\"auth.json\"))?;";
    assert_eq!(credential_reads(copies).len(), 1, "a copy of a login file is a read, and says it on the same line");
    let data = "signed_in: SignedIn { files: &[\".codex/auth.json\"], vars: &[\"OPENAI_API_KEY\"], command: None },";
    assert_eq!(credential_names(data).len(), 1, "the name is seen");
    assert!(credential_reads(data).is_empty(), "a name given as data, with no read near it, is only asked about");
    let far = "let name = \"auth.json\";\n\n\n\n\n\n\nlet text = std::fs::read_to_string(other)?;";
    assert!(credential_reads(far).is_empty(), "a read that is not within the window is another read");
    assert!(credential_names("// the file auth.json is never opened").is_empty(), "a comment says nothing");
    assert_eq!(credential_names("let file = home.join(\"OAuth_Creds.json\");").len(), 1, "the case of the name does not matter");
}

#[test]
fn sample_a_user_agent_that_is_not_cursio_is_seen() {
    assert_eq!(curl_user_agents("let words = [\"-q\", \"--user-agent\", \"zed\", \"--\"];"), vec![(1, "zed".to_string())]);
    assert_eq!(curl_user_agents("let words = [\"-q\", \"--user-agent\", \"Cursio\", \"--\"];"), vec![(1, "Cursio".to_string())]);
    assert_eq!(curl_user_agents("words.extend([\"--max-redirs\", \"0\", \"--user-agent\", USER_AGENT, \"--\"]);"), vec![(1, "{USER_AGENT}".to_string())]);
    assert_eq!(curl_user_agents("\"--user-agent\", NAME_OF_ANOTHER_CLIENT,"), vec![(1, "{NAME_OF_ANOTHER_CLIENT}".to_string())]);
    assert_eq!(curl_user_agents("\"--user-agent\",\n    \"Mozilla/5.0\","), vec![(1, "Mozilla/5.0".to_string())], "the value may stand on the next line");
    assert!(curl_user_agents("// \"--user-agent\", \"zed\"").is_empty());
    assert_eq!(other_user_agents("configuration.setApplicationNameForUserAgent(name);").len(), 1);
    assert_eq!(other_user_agents("request.header(\"User-Agent: Mozilla/5.0\");").len(), 1, "a header that is typed out and is not Cursio");
    assert!(other_user_agents("request.header(\"User-Agent: Cursio\");").is_empty(), "a header that says Cursio is the rule");
    assert_eq!(other_user_agents("let client = Client::builder().user_agent(\"zed\");").len(), 1);
    assert!(other_user_agents("let a = \"includeUserAgentShadowDOM\";").is_empty(), "a word of a page's script is not a way to set one");
}
