//! Item t4 of the audit: the hosts that Cursio can contact, and the one fact that makes the list short: it has no HTTP client of its own.
//!
//! Every network call of the macOS build is a program that Cursio starts (`curl`, `git`, `gh`, `ssh`, the agents' own programs, a browser it
//! drives over a pipe). So the places that name a host are few, and this file pins them: a new host in the code is a new line of the table
//! of hosts in the README (`SECURITY.md`) and a reason here, never a silent addition.

use std::collections::BTreeMap;

use super::programs::sources;

/// The crates that would make Cursio talk to the network, or to a service that counts its users, from inside its own process. None is a
/// dependency; one that is added is read as a new door before it is let in.
const NETWORK_CRATES: &[&str] = &[
    "reqwest", "ureq", "hyper", "isahc", "surf", "attohttpc", "minreq", "curl", "tonic", "tungstenite", "tokio-tungstenite", "rustls",
    "native-tls", "openssl", "sentry", "posthog", "opentelemetry", "mixpanel", "segment", "bugsnag", "rollbar", "datadog", "amplitude",
];

/// The names of the crates that `Cargo.toml` lists under `[dependencies]` and under a `[target...dependencies]`, `[dev-dependencies]` and
/// `[build-dependencies]` table (a line `name = ...` or `name.workspace = ...` or a `[dependencies.name]` table).
fn dependency_names() -> Vec<String> {
    let text = std::fs::read_to_string(crate::testkit::tree::root().join("Cargo.toml")).expect("Cargo.toml");
    let mut names = Vec::new();
    let mut in_table = false;
    for line in text.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            in_table = header.ends_with("dependencies");
            if let Some((_, name)) = header.rsplit_once("dependencies.") {
                names.push(name.trim_matches('"').to_string());
            }
        } else if in_table && !line.starts_with('#')
            && let Some((name, _)) = line.split_once('=') {
                names.push(name.trim().split('.').next().unwrap_or("").trim_matches('"').to_string());
            }
    }
    names
}

/// The package names of a lock file's `[[package]]` entries, to say which crates the build has at all (a wasm-only dependency of a
/// library is there too: that is why the list of what is DIRECT is the one that is pinned).
#[test]
fn no_crate_that_speaks_to_the_network_or_counts_its_users_is_a_dependency_of_cursio() {
    let names = dependency_names();
    assert!(names.len() > 20, "the dependency tables of Cargo.toml were not read ({names:?})");
    assert!(names.iter().any(|name| name == "gpui-kit"), "the reader of Cargo.toml no longer finds gpui-kit: {names:?}");
    let found: Vec<&String> = names.iter().filter(|name| NETWORK_CRATES.contains(&name.as_str())).collect();
    assert!(
        found.is_empty(),
        "Cursio would have a way to the network of its own ({found:?}): every network call is a program that it starts, and the table of hosts \
         says so; a crate like this is a new door, to be read before it is added"
    );
}

/// The window never gives GPUI a client for HTTP (GPUI's own is `NullHttpClient`, which fails every request), so what a view asks of the
/// network by the kit's `img(url)` or `svg().path(url)` is never sent. A line that sets one is a new way out.
#[test]
fn the_window_gives_gpui_no_http_client() {
    let mut found = Vec::new();
    for (rel, text) in sources() {
        for (number, line) in text.lines().enumerate() {
            let code = line.trim_start();
            if !code.starts_with("//") && (code.contains("with_http_client") || code.contains("set_http_client") || code.contains("HttpClient")) {
                found.push(format!("{rel}:{}: {}", number + 1, line.trim()));
            }
        }
    }
    assert!(found.is_empty(), "a client for HTTP is given to GPUI, and views can now fetch what a hostile text names:\n{}", found.join("\n"));
}

/// The host of every `http://`, `https://`, `ws://` or `wss://` literal in the code that is not a test, with the files that name it. A
/// host that is built at run time (`{host}`) is `{dynamic}`.
fn named_hosts() -> BTreeMap<String, Vec<String>> {
    let mut hosts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (rel, text) in sources() {
        for line in text.lines() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            let mut rest = code;
            while let Some(at) = rest.find("://") {
                let scheme_start = rest[..at].rfind(|ch: char| !ch.is_ascii_alphabetic()).map_or(0, |ix| ix + 1);
                let scheme = &rest[scheme_start..at];
                let after = &rest[at + 3..];
                rest = after;
                if !matches!(scheme, "http" | "https" | "ws" | "wss") {
                    continue;
                }
                let end = after.find(['/', '"', '\'', ':', '?', '#', ' ', ')', '>', '\\', '`', ',']).unwrap_or(after.len());
                let host = after[..end].to_ascii_lowercase();
                // `https://...` in a line of help is no host.
                if !host.is_empty() && !host.contains(|ch: char| ch.is_ascii_alphanumeric() || ch == '{') {
                    continue;
                }
                let host = if host.is_empty() || host.contains('{') { "{dynamic}".to_string() } else { host };
                let files = hosts.entry(host).or_default();
                if !files.contains(&rel) {
                    files.push(rel.clone());
                }
            }
        }
    }
    hosts
}

/// The hosts that the code names, each with why, and the files that do. The table of hosts in the report and in `SECURITY.md` is made from
/// this list and from what is said in it; a host that is not here has no reason that anybody has read.
const HOSTS: &[(&str, &str)] = &[
    ("github.com", "Cursio's own newest-version check (`update_check.rs`: one HEAD of `releases/latest`, or on the `preview` channel one read of the first 192 KB of `releases.atom`, \
        once in 24 hours and when a person presses Check for Updates (once a minute at the most), no version in it, `check_updates = false` turns it off), \
        the download of a newer Cursio (`update_check/download.rs`, build135: the release's `Cursio-VERSION-arm64.dmg` and its `.sha256`, and where the build holds the release key its signed list `SHA256SUMS` and `SHA256SUMS.sig`, one HEAD and one GET for each by `curl`, https only, \
        no `-L`: GitHub's answer names the file host `release-assets.githubusercontent.com` or `objects.githubusercontent.com`, and Cursio follows that ONE step itself, to those two hosts and no other, \
        checks the SHA-256 before the file takes its name, never installs, opens or replaces anything; `download_updates = false` turns it off), \
        the check of the build that runs (`update_check/official.rs`: once for the program file, and only when the version that runs is the newest one found, the same two small signed-list files, no dmg; `check_updates = false` turns it off), \
        the feeds of Codex, OpenCode and Hermes Agent (the same request for `openai/codex`, `anomalyco/opencode` and `NousResearch/hermes-agent`), the links of the Help page and of the release notes, `plugin install owner/repo` (`plugin_install.rs`, \
        when a person says it), `Open repository` and `cursio git clone` (`gitops/clone.rs`, b873: the address that a person types, pastes or gives, which `git` or `gh repo clone` is told; \
        `owner/repo` is a repository here; a clone only when a person says it, https or ssh, no login prompt), and words in a sentence or a catalogue entry that name a page a person may open"),
    // Mended to a deliberate change (2026-11-19): Grok's card names the package of the registry's entry, `@xai-official/grok`, so it is read like the others.
    // Mended to the new fact (2026-11-21): dsh's package, `@deepseek-ai/dsh`, is read the same way; OpenCode's feed is its repository's latest release (`github.com`, above), not a package.
    ("registry.npmjs.org", "the newest version of an installed agent that is an npm package (`vendors/update_feed.rs`: Pi, Gemini CLI, Grok, omp, dsh; the same switch)"),
    ("downloads.claude.ai", "the newest version of Claude Code (`vendors/claude.rs`: a page whose body is the version; the same switch)"),
    // The page of Droid's newest build, read on 2026-11-21: its body is only the version.
    ("downloads.factory.ai", "the newest version of an installed Droid (`vendors/droid.rs`: ONE request for the page `factory-cli/LATEST`, whose body is the version; made by `curl` as the other feeds are, \
        https only, nothing followed; the same switch)"),
    // The files that Devin CLI and Antigravity's `agy` publish for their own updates, read on 2026-11-21: each answers with JSON, and only its `version` is read.
    ("static.devin.ai", "the newest version of an installed Devin CLI (`vendors/devin.rs`: ONE request for its `cli/current/manifest.json`, made by `curl` as the other feeds are, https only, \
        nothing followed; only the `version` of the file is read; the same switch)"),
    ("antigravity-cli-auto-updater-974169037036.us-central1.run.app", "the newest version of an installed Antigravity `agy` (`vendors/antigravity.rs`: ONE request for the file `manifests/PLATFORM.json` of \
        the kind of computer this is, which `vendors/update_feed.rs` names for Apple silicon, an Intel Mac and Linux on x86-64 and for no other kind, where nothing is asked; made by `curl` as above; \
        only the `version` of the file is read; the same switch)"),
    ("raw.githubusercontent.com", "the small file of agent versions that are known not to work (`known_bad_file.rs`: ONE file, `known_bad.json`, at the head of the repository that the \
        check for the newest Cursio asks about; `curl` as that check does it, at most once an hour, in a release build only and where `check_updates` is not off; 64 KiB and 45 s a try at \
        the most, https only; a list of words, nothing in it is run, installed or opened; a copy is kept in `known_bad.json` and only a 404 or a 410 lets it go)"),
    ("cdn.agentclientprotocol.com", "the list of agents of the official registry (`acp_registry.rs`: ONE request for `registry/v1/latest/registry.json`, made by `curl` only when a person \
        presses Open under `Find an agent` in Settings, Agents, never when the page opens; 1 MiB and 20 s at the most; a copy of a day is kept in `acp-registry.json` and read in its place; \
        nothing is downloaded, installed or run, and Add only fills a form; there is no setting, and deleting the copy forgets it)"),
    // The optional offline speech model (a Windows PC only; a Mac is never offered it): one file, fetched only by a press on `Download`.
    ("huggingface.co", "the optional offline speech model (`speech/local/pins.rs`, `speech/local/fetch.rs`): ONE file of 740 MB, made by `curl` only when a person presses Download in Settings, Dictation, never when the page \
        opens and never again by itself (a failed or stopped download waits for a press on Retry or Resume); https only, a redirect is followed by Cursio to this host and its file hosts (`hf.co`) and no other, the file \
        is checked against its pinned SHA-256 before it takes its name, and nothing in it is run; Remove deletes it. `pins.rs` also names the source repository of the pinned recognizer program on `github.com`, in words only"),
    ("duckduckgo.com", "the address field of the browser card, when what is typed is no address and `browser_search` is `duckduckgo`, as it is until the file says another (the engines' addresses are `SearchEngine::address` in \
        `config.rs`, and `browser/stream.rs` makes the search from the one that is chosen; the command and the agent's tool never search)"),
    // The other engines that `browser_search` can name (pack_wv_set_links, item 2): the same address field, the same one query, only when the file or the row in Settings, Tools, More says so.
    ("www.bing.com", "the address field of the browser card, when what is typed is no address and `browser_search` is `bing` (`config.rs`, `SearchEngine::address`; as `duckduckgo.com`)"),
    ("search.brave.com", "the address field of the browser card, when what is typed is no address and `browser_search` is `brave` (`config.rs`, `SearchEngine::address`; as `duckduckgo.com`)"),
    // Build259: where `Install Chrome` goes. The page is opened in the person's own browser by a click; Cursio itself never fetches it. It is also the search of the address field where
    // `browser_search` is `google` (`config.rs`, `SearchEngine::address`; as `duckduckgo.com`).
    ("www.google.com", "the page of Chrome that `Install Chrome` opens in the person's own browser (`settings_ui/browser_card.rs`, `workspace/browser_view.rs`) and that the line for an agent names when no browser was found (`browser/standing.rs`): opened by a click or shown, never fetched by Cursio; and the address field of the browser card, when what is typed is no address and `browser_search` is `google` (`config.rs`, `SearchEngine::address`; as `duckduckgo.com`)"),
    ("claude.ai", "an install line that the first run and the Agents page SHOW, copy or type into a terminal for the person to run (`firstrun.rs`; never run by Cursio)"),
    ("cursor.com", "the newest version of an installed Cursor Agent (`vendors/cursor.rs`, build285: ONE request for the page of its install script, `cursor.com/install`, made by `curl` as the \
        other feeds are, 64 KiB and 45 s at the most, https only, nothing followed; the page is read as text, one line of it, and never run, installed or opened; the same switch), an install line \
        (as above) and a homepage of the catalogue (`firstrun.rs`, `catalogue.rs`), the download page of the Cursor editor (`editor/table.rs`: the link of the \
        Editor row of Settings, Projects, when no editor is installed; opened in the person's own browser by a click, never fetched), and, on Windows, the address of Cursor Agent's page in the \
        words that say where to look in the place of a line (`vendors/cursor.rs`)"),
    ("downloads.cursor.com", "the text that stands before the newest build in the install script of Cursor Agent (`vendors/cursor.rs`, build285): the marker that the line of the script is found by, \
        never requested by Cursio, which asks `cursor.com` and nothing at this host"),
    ("opencode.ai", "an install line (as above) and a homepage of the catalogue"),
    // Mended to the new fact: the card of Hermes Agent names the page of its documentation as its homepage.
    ("hermes-agent.nousresearch.com", "a homepage of the catalogue (`catalogue.rs`), the install line of Hermes Agent that the first run and the Agents page SHOW, copy or type into a terminal for the person to run, and, on Windows, the address of its installer in the words that say where it is in the place of that line (`vendors/hermes.rs`; never run by Cursio): shown, opened by a click, never fetched"),
    ("cli.devin.ai", "the install line of Devin CLI that the first run and the Agents page SHOW, copy or type into a terminal for the person to run and, on Windows, the address of its installer in the words that say where it is in the place of a line (`vendors/devin.rs`; never run by Cursio)"),
    ("docs.devin.ai", "a homepage of the catalogue (`catalogue.rs`): shown, opened by a click, never fetched"),
    ("aider.chat", "a homepage of the catalogue of agents (`catalogue.rs`): shown, opened by a click"),
    // Mended to a deliberate change (2026-11-19): Grok's row of the catalogue sends a person to the documentation of Grok Build.
    ("docs.x.ai", "a homepage of the catalogue (`catalogue.rs`, Grok's row): the documentation of Grok Build, shown, opened by a click, never fetched"),
    // Windows (build183, t5): where Git for Windows is got. The address is in the words that say git is missing, and nothing is sent to it.
    ("git-scm.com", "the page of Git for Windows (`win_git.rs`, `worktree.rs`): its address is SHOWN in the words that say Git is missing, never fetched or opened by Cursio"),
    // build261: where each editor is got (`editor/table.rs`, one page for each of the twenty-five, seven of them added since: VSCodium, Trae, Positron, Void, Lapce, BBEdit and TextMate). The Editor row of Settings, Projects, links the first editor of the table
    // (`cursor.com`, above) when none is installed; the other addresses are the table's data and no row shows them yet. Shown or opened by a click, never fetched.
    ("code.visualstudio.com", "the download pages of VS Code and of VS Code Insiders (`editor/table.rs`): data of the table of editors, opened in the person's own browser only by a click, never fetched"),
    ("windsurf.com", "the download page of Windsurf (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("zed.dev", "the download pages of Zed and of Zed Preview (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("kiro.dev", "the download page of Kiro (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("antigravity.google", "the download page of the Antigravity editor (`editor/table.rs`; as `code.visualstudio.com`) and, for its coding agent `agy`, the line of its installer that the first run and the Agents page SHOW, copy or type into a terminal for the person to run (`vendors/antigravity.rs`; never run by Cursio), the address of its installer for Windows that the words name in the place of that line, and a homepage of the catalogue (`catalogue.rs`): shown or opened by a click, never fetched"),
    ("www.sublimetext.com", "the download page of Sublime Text (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("www.jetbrains.com", "the download pages of the JetBrains editors: IntelliJ IDEA, WebStorm, PyCharm, GoLand, RustRover and CLion (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("developer.android.com", "the download page of Android Studio (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("nova.app", "the page of Nova (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("vscodium.com", "the download page of VSCodium (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("www.trae.ai", "the download page of Trae (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("positron.posit.co", "the download page of Positron (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("voideditor.com", "the download page of Void (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("lap.dev", "the download page of Lapce (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("www.barebones.com", "the download page of BBEdit (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("macromates.com", "the download page of TextMate (`editor/table.rs`; as `code.visualstudio.com`)"),
    ("developer.apple.com", "the page of Xcode (`editor/table.rs`; as `code.visualstudio.com`)"),
    // Windows (build264, item 2): where Node.js is got, for the Thread of Claude Code, Codex and pi. Shown like the page of Git, and nothing is sent to it.
    // Mended to the new fact: the card and the band of a Thread whose Node.js is missing have `Open nodejs.org` where the computer has no Homebrew, which opens the page in the person's own browser by a press.
    ("nodejs.org", "the page of Node.js (`welcome/plan.rs`): its address is SHOWN in the words that say Node.js was not found, and opened in the person's own browser only by a press on `Open nodejs.org` of the card or the band of that Thread, never fetched by Cursio"),
    ("ampcode.com", "a homepage of the catalogue"),
    ("app.factory.ai", "an install line of the catalogue (shown, copied or typed, never run) and, on Windows, Factory's own line for PowerShell that the words of Droid's card quote (`vendors/droid.rs`; shown, never typed)"),
    ("block.github.io", "a homepage of the catalogue"),
    ("cline.bot", "a homepage of the catalogue"),
    ("factory.ai", "a homepage of the catalogue"),
    ("kilo.ai", "a homepage of the catalogue"),
    ("www.anthropic.com", "a homepage of the catalogue"),
    ("www.augmentcode.com", "a homepage of the catalogue"),
    ("docs.claude.com", "the `Documentation` button of the empty Subagents and Plugins lists of Customize (`settings_ui/customize/empty.rs`, build172): two pages of Claude Code's \
        own documentation, opened in the person's own browser by a click, never fetched by Cursio"),
    ("127.0.0.1", "this computer: a forwarded port opened in the browser card (`forward.rs`), a dev server's link in a Thread (`chat_ui/cursor.rs`), and the page of a port (`workspace/tab_facts.rs`)"),
    ("localhost", "this computer, as above"),
    ("0.0.0.0", "recognised as this computer in the text of a Thread (`chat_ui/cursor.rs`), never contacted"),
    // Mended to a deliberate change: the README's line for a PC links the install guide of the site, and the test that reads the README (`win_image_tests/readme.rs`) names that address.
    ("cursio.dev", "the site of Cursio: the address of its install guide is written in the README and read there by a test of the text (`win_image_tests/readme.rs`), never fetched or opened by Cursio"),
    ("www.w3.org", "the XML namespace of an SVG (`assets.rs`, `chat_ui/mermaid.rs`, `chat_ui/visual.rs`): a name that is written, never fetched"),
    // Windows (build206, l3): the namespaces of the settings that the manifest of the two programs names, as a test of the package reads them.
    ("schemas.microsoft.com", "the XML namespaces of the settings in the manifest of the Windows programs (`release/windows/cursio.manifest`, read by `win_image_tests/manifest.rs`): names that are written, never fetched"),
    ("{dynamic}", "an address that a person types, pastes or clicks, or that an agent's text or a file names: the `@url` mention (`chat_ui/context.rs`: one `curl`, http and https only, \
        no cookie, no login, `-q`), the browser card, a link that is opened in the person's own browser, the host of a pull request that `gh` is told, a plugin's source, the repository address that `Open repository` and `cursio git clone` give to `git` (`gitops/clone.rs`), and the address of the door that a Thread opens for its own tools, \
        told to an agent that takes tool servers over HTTP only (`mcp_http/door.rs`: `http://127.0.0.1:PORT/mcp`, this computer's loopback only)"),
];

#[test]
fn the_hosts_that_the_code_names_are_the_hosts_of_the_table() {
    let found = named_hosts();
    let known: Vec<&str> = HOSTS.iter().map(|(host, _)| *host).collect();
    let new: Vec<String> = found.iter().filter(|(host, _)| !known.contains(&host.as_str())).map(|(host, files)| format!("{host}: {}", files.join(", "))).collect();
    let gone: Vec<&&str> = known.iter().filter(|host| !found.contains_key(**host)).collect();
    assert!(
        new.is_empty() && gone.is_empty(),
        "the hosts that the code names are not the hosts of the table.\nnew (say why, and put it in the table of hosts of the README):\n{}\nno longer named (take the row out):\n{gone:?}",
        new.join("\n")
    );
}
