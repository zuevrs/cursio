//! The readers of the settings sheet, one agent at a time, in a throwaway home: what each says, what it leaves unsaid, and that it
//! never writes. No test reads the real home or starts a real agent.

use super::test_home::TestHome as Home;
use super::*;
use serde_json::json;

/// Values that must never reach the screen: they stand in every place of a fixture where a real secret may be.
const SECRET: [&str; 9] = [
    "FAKE-SECRET-VALUE-0001",
    "FAKE-SECRET-VALUE-0002",
    "FAKE-SECRET-VALUE-0003",
    "FAKE-SECRET-VALUE-0004",
    "FAKE-SECRET-VALUE-0005",
    "FAKE-SECRET-VALUE-0006",
    "FAKE-SECRET-VALUE-0007",
    "FAKE-SECRET-VALUE-0008",
    "FAKE-SECRET-VALUE-0009",
];

fn shown<'a>(facts: &'a Facts, id: &str) -> Option<&'a str> {
    facts.settings.iter().find(|setting| setting.key.id == id).unwrap_or_else(|| panic!("no key {id}: {:?}", facts.settings)).shown.as_deref()
}

fn server<'a>(facts: &'a Facts, name: &str) -> &'a ServerFact {
    facts.servers.iter().find(|server| server.name == name).unwrap_or_else(|| panic!("no server {name}: {:?}", facts.servers))
}

fn rule<'a>(facts: &'a Facts, label: &str) -> &'a RuleFact {
    facts.rules.iter().find(|rule| rule.label == label).unwrap_or_else(|| panic!("no rule {label}: {:?}", facts.rules))
}

const SEVEN: [VendorId; 7] = [VendorId::Claude, VendorId::Codex, VendorId::Cursor, VendorId::OpenCode, VendorId::Pi, VendorId::Gemini, VendorId::Dsh];

// ---- one agent at a time --------------------------------------------------------------------------------------------------------------

#[test]
fn claude_code_says_what_its_files_set_and_counts_what_it_does_not_show() {
    let home = Home::new("claude");
    let project = home.project();
    home.json(
        ".claude/settings.json",
        &json!({
            "permissions": { "defaultMode": "acceptEdits", "allow": ["Bash(ls:*)", "Read(~/x)"], "deny": ["Bash(rm:*)"] },
            "alwaysThinkingEnabled": true,
            "model": "opus",
            "env": { "ANTHROPIC_API_KEY": SECRET[0], "OTHER": SECRET[1] },
        }),
    );
    home.json(
        ".claude.json",
        &json!({
            "mcpServers": {
                "cursio": { "type": "stdio", "command": "/Applications/Cursio.app/Contents/MacOS/cursio", "args": ["mcp"] },
                "github": { "command": "npx", "args": ["-y", "@modelcontextprotocol/server-github"], "env": { "GITHUB_TOKEN": SECRET[2] } },
            },
            "projects": { project.to_string_lossy(): { "mcpServers": { "private": { "command": "uvx", "args": ["mcp-thing"] } } } },
        }),
    );
    home.json("project/.mcp.json", &json!({ "mcpServers": { "docs": { "type": "http", "url": "https://docs.example.com/mcp" } } }));
    home.write("project/CLAUDE.md", "one\ntwo\nthree\n");
    home.write("project/AGENTS.md", "x\n");

    let facts = home.facts(VendorId::Claude);
    assert_eq!(facts.title, "Claude Code");
    let file = facts.file.as_ref().unwrap();
    assert_eq!(file.label, "~/.claude/settings.json");
    assert_eq!(file.format, FileFormat::Json);
    assert!(matches!(file.state, FileState::Found { lines, .. } if lines > 5), "{:?}", file.state);
    assert!(facts.can_open_file() && facts.folder_exists);
    assert_eq!(facts.folder_label, "~/.claude");
    // What the file sets, in the words of the card.
    assert_eq!(shown(&facts, "mode"), Some("Accept edits"));
    assert_eq!(shown(&facts, "think"), Some("On"));
    assert_eq!(shown(&facts, "model"), Some("opus"));
    assert_eq!(shown(&facts, "rules"), Some("2 allowed \u{b7} 1 denied"));
    // An `env` is counted and never read.
    assert_eq!(facts.file_notes, ["2 environment variables are set here. Their values are not shown."]);
    // The servers: the person's own file, the folder's own entry in it, and the project's.
    assert_eq!(facts.servers.len(), 4, "{:?}", facts.servers);
    assert!(server(&facts, "cursio").ours && !server(&facts, "github").ours);
    assert_eq!(server(&facts, "cursio").how, "cursio");
    assert_eq!(server(&facts, "github").how, "npx @modelcontextprotocol/server-github");
    assert_eq!(server(&facts, "github").scope, "you");
    assert_eq!(server(&facts, "private").scope, "this project (private)");
    assert_eq!((server(&facts, "docs").how.as_str(), server(&facts, "docs").scope), ("docs.example.com", "project"));
    assert_eq!(facts.servers_from, ["~/.claude.json", ".mcp.json"]);
    // The rules: the CLAUDE.md is read, and AGENTS.md is there and is not.
    assert_eq!(rule(&facts, "CLAUDE.md").state, RuleState::Read);
    assert_eq!(rule(&facts, "CLAUDE.md").lines, 3);
    assert_eq!(rule(&facts, "AGENTS.md").state, RuleState::Skipped("Not read: a CLAUDE.md is here"));
}

#[test]
fn one_environment_variable_is_said_in_the_singular() {
    let home = Home::new("claude-one-env");
    home.json(".claude/settings.json", &json!({ "env": { "ONE": SECRET[0] } }));
    assert_eq!(home.facts(VendorId::Claude).file_notes, ["1 environment variable is set here. Its value is not shown."]);
    home.json(".claude/settings.json", &json!({ "env": {} }));
    assert!(home.facts(VendorId::Claude).file_notes.is_empty());
}

#[test]
fn codex_reads_its_toml_with_comments_and_the_nested_key_of_the_network() {
    let home = Home::new("codex");
    home.write(
        ".codex/config.toml",
        "# the model that a new Thread starts with\nmodel = \"gpt-5\"\nmodel_reasoning_effort = \"xhigh\"\napproval_policy = \"on-request\"\nsandbox_mode = \"workspace-write\"\n\n\
         [sandbox_workspace_write]\nnetwork_access = true\n\n[mcp_servers.cursio]\ncommand = \"/opt/cursio\"\nargs = [\"mcp\"]\n\n\
         [mcp_servers.files]\ncommand = \"npx\"\nargs = [\"-y\", \"files-server\"]\nenabled = false\n",
    );
    home.write(".codex/AGENTS.override.md", "mine\n");
    home.write(".codex/AGENTS.md", "mine too\n");
    home.write("project/AGENTS.md", "a\nb\n");
    home.write("project/.codex/config.toml", "[mcp_servers.local]\nurl = \"https://mcp.example.com:8443/path?token=x\"\n");

    let facts = home.facts(VendorId::Codex);
    let file = facts.file.as_ref().unwrap();
    assert_eq!((file.label.as_str(), file.format), ("~/.codex/config.toml", FileFormat::Toml));
    assert_eq!(shown(&facts, "model"), Some("gpt-5"));
    assert_eq!(shown(&facts, "effort"), Some("Extra high"));
    assert_eq!(shown(&facts, "approval"), Some("On request"));
    assert_eq!(shown(&facts, "sandbox"), Some("Project"));
    assert_eq!(shown(&facts, "network"), Some("On"));
    // The servers are in the same file: it is read for them once, and each shows what it is.
    assert_eq!(facts.servers.len(), 3, "{:?}", facts.servers);
    assert!(server(&facts, "cursio").ours);
    // Mended to the new fact: the server's own flag is Codex's `enabled`, which is a switch that Cursio may turn (it was `on: Option<bool>`, read by this test alone).
    assert_eq!(server(&facts, "files").switch, ServerSwitch::Off);
    assert_eq!(server(&facts, "local").switch, ServerSwitch::Cannot(NoSwitch::Project), "a server of the project's own file is the project's to change");
    assert_eq!(server(&facts, "local").how, "mcp.example.com:8443");
    // The override comes first in its folder, and AGENTS.md beside it is not read; the project has none.
    assert_eq!(rule(&facts, "~/.codex/AGENTS.override.md").state, RuleState::Read);
    assert_eq!(rule(&facts, "~/.codex/AGENTS.md").state, RuleState::Skipped("Not read: AGENTS.override.md comes first"));
    assert_eq!(rule(&facts, "AGENTS.md").state, RuleState::Read);
}

#[test]
fn cursor_agent_counts_its_permission_rules_and_never_reads_the_account() {
    let home = Home::new("cursor");
    home.json(
        ".cursor/cli-config.json",
        &json!({
            "approvalMode": "allowlist",
            "editor": { "vimMode": false },
            "permissions": { "allow": ["Shell(ls)", "Read(*)", "Write(src/**)"], "deny": [] },
            "authInfo": { "email": "someone@example.com", "accessToken": SECRET[0] },
        }),
    );
    home.json(".cursor/mcp.json", &json!({ "mcpServers": { "web": { "url": "https://u:p@web.example.com/x", "headers": { "X-Key": SECRET[1] } } } }));
    home.write("project/.cursor/rules/b-style.mdc", "---\nalwaysApply: true\n---\nuse tabs\n");
    home.write("project/.cursor/rules/a-first.md", "x\n");
    home.write("project/.cursor/rules/notes.txt", "not a rule\n");
    home.write("project/AGENTS.md", "a\n");

    let facts = home.facts(VendorId::Cursor);
    assert_eq!(facts.title, "Cursor Agent");
    assert_eq!(shown(&facts, "approval"), Some("Allow list"));
    assert_eq!(shown(&facts, "vim"), Some("Off"));
    assert_eq!(shown(&facts, "rules"), Some("3 allowed"));
    assert_eq!(server(&facts, "web").how, "web.example.com", "an address is its host and no user, password, path or query");
    // The rule files of the folder, in the order of their names, the ones that are rules only, and AGENTS.md after them.
    let labels: Vec<&str> = facts.rules.iter().map(|rule| rule.label.as_str()).collect();
    assert_eq!(labels, [".cursor/rules/a-first.md", ".cursor/rules/b-style.mdc", "AGENTS.md"]);
    assert_eq!(rule(&facts, ".cursor/rules/b-style.mdc").lines, 4);
}

#[test]
fn opencode_reads_a_file_with_comments_and_trailing_commas_and_does_not_change_it() {
    let home = Home::new("opencode");
    let text = "// my settings\n{\n  /* the main one */\n  \"model\": \"anthropic/claude-sonnet\",\n  \"small_model\": \"anthropic/haiku\",\n  \"share\": \"disabled\",\n  \
                \"provider\": { \"anthropic\": { \"options\": { \"apiKey\": \"FAKE-SECRET-VALUE-0001\", }, }, },\n  \"mcp\": {\n    \"cursio\": { \"type\": \"local\", \"command\": [\"/x/cursio\", \"mcp\"], \"enabled\": true, },\n    \
                \"search\": { \"type\": \"remote\", \"url\": \"https://search.example.com/mcp\", \"headers\": { \"Authorization\": \"Bearer FAKE-SECRET-VALUE-0002\" } },\n  },\n}\n";
    let path = home.write(".config/opencode/opencode.jsonc", text);
    home.write("project/AGENTS.md", "a\n");
    home.write("project/CLAUDE.md", "b\n");
    let before = std::fs::read(&path).unwrap();

    let facts = home.facts(VendorId::OpenCode);
    let file = facts.file.as_ref().unwrap();
    assert_eq!((file.label.as_str(), file.format), ("~/.config/opencode/opencode.jsonc", FileFormat::Jsonc));
    assert_eq!(shown(&facts, "model"), Some("anthropic/claude-sonnet"));
    assert_eq!(shown(&facts, "small"), Some("anthropic/haiku"));
    // Mended to the new fact: OpenCode took session sharing out in 1.19.1, so the sheet lists no setting for it, and the `share` key that this file still
    // has is read by no one and left as it is (the file is compared with what was read, below). It showed `Off` for this file before.
    assert!(facts.settings.iter().all(|setting| setting.key.id != "share"), "no setting for sharing is listed: {:?}", facts.settings);
    assert_eq!(server(&facts, "cursio").how, "cursio");
    assert!(server(&facts, "cursio").ours);
    assert_eq!(server(&facts, "search").how, "search.example.com");
    assert_eq!(rule(&facts, "AGENTS.md").state, RuleState::Read);
    assert_eq!(rule(&facts, "CLAUDE.md").state, RuleState::Skipped("Not read: AGENTS.md comes first"));
    assert_eq!(std::fs::read(&path).unwrap(), before, "a file with comments is read and never rewritten");
}

#[test]
fn opencode_prefers_the_json_file_that_is_there_and_names_the_one_it_would_have_when_none_is() {
    let home = Home::new("opencode-names");
    assert_eq!(home.facts(VendorId::OpenCode).file.unwrap().label, "~/.config/opencode/opencode.json");
    home.write(".config/opencode/opencode.jsonc", "{}");
    assert_eq!(home.facts(VendorId::OpenCode).file.unwrap().label, "~/.config/opencode/opencode.jsonc");
}

#[test]
fn pi_and_gemini_say_their_few_keys() {
    let home = Home::new("pi-gemini");
    home.json(".pi/agent/settings.json", &json!({ "defaultThinkingLevel": "xhigh", "theme": "solarized", "defaultModel": "claude-opus" }));
    home.json(".gemini/settings.json", &json!({ "ui": { "theme": "Dracula" }, "theme": "old" }));
    home.write("project/GEMINI.md", "g\n");
    home.write("project/AGENTS.md", "a\n");
    home.write("project/CLAUDE.md", "c\n");

    let pi = home.facts(VendorId::Pi);
    assert_eq!(pi.file.as_ref().unwrap().label, "~/.pi/agent/settings.json");
    assert_eq!(shown(&pi, "level"), Some("Extra high"));
    // A theme that is none of the three words of the card is shown as it is written.
    assert_eq!(shown(&pi, "theme"), Some("solarized"));
    assert_eq!(shown(&pi, "model"), Some("claude-opus"));
    assert_eq!(rule(&pi, "AGENTS.md").state, RuleState::Read);
    assert_eq!(rule(&pi, "CLAUDE.md").state, RuleState::Skipped("Not read: AGENTS.md comes first"));

    let gemini = home.facts(VendorId::Gemini);
    assert_eq!(gemini.title, "Gemini CLI");
    // The place that newer builds use is read first.
    assert_eq!(shown(&gemini, "theme"), Some("Dracula"));
    assert_eq!(rule(&gemini, "GEMINI.md").lines, 1);
    assert!(gemini.rules.iter().all(|rule| rule.label != "AGENTS.md"), "Gemini CLI does not read AGENTS.md here");
}

#[test]
fn dsh_has_a_folder_and_no_settings_file_and_no_servers() {
    let home = Home::new("dsh");
    let folder = home.path(".dsh");
    std::fs::create_dir_all(&folder).unwrap();
    let facts = home.facts(VendorId::Dsh);
    assert!(facts.file.is_none() && facts.settings.is_empty() && facts.rules.is_empty());
    assert!(!facts.has_servers && facts.servers.is_empty());
    assert!(!facts.can_open_file());
    assert!(facts.folder_exists);
    assert_eq!(facts.folder_label, "~/.dsh");
    // A folder that is not there cannot be opened.
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(!home.facts(VendorId::Dsh).folder_exists);
}

// ---- the states -----------------------------------------------------------------------------------------------------------------------

#[test]
fn with_no_file_the_agent_is_on_its_own_defaults_and_every_key_is_not_set() {
    let home = Home::new("nofile");
    for vendor in [VendorId::Claude, VendorId::Codex, VendorId::Cursor, VendorId::OpenCode, VendorId::Pi, VendorId::Gemini] {
        let facts = home.facts(vendor);
        let file = facts.file.as_ref().unwrap();
        assert_eq!(file.state, FileState::Missing, "{vendor:?}");
        assert!(!facts.can_open_file(), "{vendor:?}: there is no file to open");
        assert!(!facts.folder_exists, "{vendor:?}: nobody made its folder");
        assert!(!facts.settings.is_empty() && facts.settings.iter().all(|setting| setting.shown.is_none()), "{vendor:?}: {:?}", facts.settings);
        assert!(facts.servers.is_empty() && facts.rules.is_empty());
    }
}

#[test]
fn a_file_that_is_not_valid_says_its_line_and_never_the_text_of_it() {
    let home = Home::new("invalid");
    let json = format!("{{\n  \"model\": \"opus\",\n  \"env\": {{ \"KEY\": \"{}\" \"AFTER\": 1 }}\n}}\n", SECRET[0]);
    home.write(".claude/settings.json", &json);
    let facts = home.facts(VendorId::Claude);
    let state = &facts.file.as_ref().unwrap().state;
    assert_eq!(*state, FileState::Unreadable("Not valid JSON at line 3.".to_string()));
    // Nothing of it is said as a setting, and the file can still be opened to be mended.
    assert!(facts.settings.is_empty());
    assert!(facts.can_open_file());

    home.write(".codex/config.toml", &format!("model = \"x\"\nkey = {}\n", SECRET[1]));
    let facts = home.facts(VendorId::Codex);
    assert_eq!(facts.file.as_ref().unwrap().state, FileState::Unreadable("Not valid TOML at line 2.".to_string()));
    for words in [format!("{:?}", home.facts(VendorId::Claude)), format!("{facts:?}")] {
        assert!(!words.contains("FAKE-SECRET"), "the text of a line is never told: {words}");
    }
}

#[test]
fn a_comment_above_a_mistake_takes_the_line_away_so_that_the_sheet_does_not_say_a_wrong_one() {
    let home = Home::new("comment-line");
    home.write(".config/opencode/opencode.jsonc", "{\n  // a comment\n  \"model\": \"x\"\n  \"share\": \"auto\"\n}\n");
    let facts = home.facts(VendorId::OpenCode);
    assert_eq!(facts.file.as_ref().unwrap().state, FileState::Unreadable("Not valid JSON.".to_string()));
}

#[cfg(unix)]
#[test]
fn a_link_is_followed_as_the_agent_follows_it_and_a_link_to_nothing_is_no_file() {
    let home = Home::new("links");
    let elsewhere = home.write("dotfiles/claude-settings.json", "{ \"model\": \"sonnet\" }\n");
    std::fs::create_dir_all(home.path(".claude")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, home.path(".claude/settings.json")).unwrap();
    let facts = home.facts(VendorId::Claude);
    assert_eq!(shown(&facts, "model"), Some("sonnet"));
    assert!(facts.can_open_file());
    std::fs::remove_file(&elsewhere).unwrap();
    let facts = home.facts(VendorId::Claude);
    assert_eq!(facts.file.as_ref().unwrap().state, FileState::Missing, "a link to nothing has no file behind it");
    assert!(!facts.can_open_file());
}

#[test]
fn a_folder_in_the_place_of_the_file_and_a_file_that_is_too_large_are_said_and_not_read() {
    let home = Home::new("odd-files");
    std::fs::create_dir_all(home.path(".claude/settings.json")).unwrap();
    let facts = home.facts(VendorId::Claude);
    assert_eq!(facts.file.as_ref().unwrap().state, FileState::Unreadable("It is not a plain file.".to_string()));
    assert!(!facts.can_open_file(), "a folder is not opened as a file");

    // A very large list of servers (`~/.claude.json` grows with every project) is not read, and the sheet says so instead of "none".
    let big = home.path(".claude.json");
    std::fs::File::create(&big).unwrap().set_len(MAX_BYTES + 1).unwrap();
    let facts = home.facts(VendorId::Claude);
    assert!(facts.servers.is_empty());
    assert_eq!(facts.servers_notes, ["~/.claude.json: It is very large, so Cursio did not read it."]);

    // A file that is not text.
    home.json(".cursor/mcp.json", &json!({}));
    std::fs::write(home.path(".cursor/cli-config.json"), [0xff, 0xfe, 0x00, 0x80]).unwrap();
    let facts = home.facts(VendorId::Cursor);
    assert_eq!(facts.file.as_ref().unwrap().state, FileState::Unreadable("It is not text.".to_string()));
}

#[test]
fn a_list_of_servers_that_is_not_valid_is_told_by_its_line_and_the_settings_files_trouble_is_told_once() {
    let home = Home::new("servers-invalid");
    home.json(".claude/settings.json", &json!({ "model": "x" }));
    home.write(".claude.json", "{\n  \"mcpServers\": {\n}\n");
    home.write("project/.mcp.json", "not json at all");
    let facts = home.facts(VendorId::Claude);
    assert_eq!(facts.servers_notes, ["~/.claude.json: Not valid JSON at line 4.", ".mcp.json: Not valid JSON at line 1."]);
    assert!(facts.servers.is_empty());

    // Codex keeps its servers in the settings file itself: one red line on the file's card and none again under the servers.
    home.write(".codex/config.toml", "model = = 1\n");
    let facts = home.facts(VendorId::Codex);
    assert!(matches!(facts.file.as_ref().unwrap().state, FileState::Unreadable(_)));
    assert!(facts.servers_notes.is_empty(), "{:?}", facts.servers_notes);
}

#[test]
fn a_key_that_is_there_and_is_not_one_value_is_set_and_not_shown_and_a_null_is_not_set() {
    let home = Home::new("shapes");
    home.write(".codex/config.toml", &format!("approval_policy = {{ granular = {{ sandbox_approval = true }} }}\nmodel = \"{}\"\n", "x".repeat(100)));
    let codex = home.facts(VendorId::Codex);
    assert_eq!(shown(&codex, "approval"), Some("Set, not shown"));
    assert_eq!(shown(&codex, "model").unwrap().chars().count(), MAX_SHOWN + 1, "a long value is cut to what a page holds");
    assert!(shown(&codex, "model").unwrap().ends_with('\u{2026}'));
    assert_eq!(shown(&codex, "sandbox"), None);

    home.json(".claude/settings.json", &json!({ "model": null, "alwaysThinkingEnabled": "yes", "permissions": { "allow": [] } }));
    let claude = home.facts(VendorId::Claude);
    assert_eq!(shown(&claude, "model"), None, "a null is not a setting");
    assert_eq!(shown(&claude, "think"), Some("yes"), "a switch that is written another way is shown as written");
    assert_eq!(shown(&claude, "rules"), None, "no rule is not a line of rules");
}

// ---- the rules ------------------------------------------------------------------------------------------------------------------------

#[test]
fn claude_code_does_not_read_agents_md_beside_a_claude_md_or_below_one() {
    let home = Home::new("claude-rules");
    home.write("project/AGENTS.md", "a\n");
    assert_eq!(rule(&home.facts(VendorId::Claude), "AGENTS.md").state, RuleState::Read, "with no CLAUDE.md anywhere it is read");
    home.write("project/.claude/CLAUDE.md", "c\n");
    assert_eq!(rule(&home.facts(VendorId::Claude), "AGENTS.md").state, RuleState::Skipped("Not read: a CLAUDE.md is here"));
    std::fs::remove_file(home.path("project/.claude/CLAUDE.md")).unwrap();
    // A CLAUDE.md in a folder above the project (here, the home) is read for it, and AGENTS.md is not.
    home.write("CLAUDE.md", "above\n");
    assert_eq!(rule(&home.facts(VendorId::Claude), "AGENTS.md").state, RuleState::Skipped("Not read: a CLAUDE.md is in a folder above"));
    // And a rule file in the agent's own folder is listed by the way it is written.
    home.write(".claude/CLAUDE.md", "mine\n");
    assert_eq!(rule(&home.facts(VendorId::Claude), "~/.claude/CLAUDE.md").lines, 1);
}

#[test]
fn a_rule_file_that_is_a_link_to_another_is_read_and_a_missing_one_is_not_listed() {
    let home = Home::new("rule-links");
    home.write("shared/rules.md", "a\nb\nc\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink(home.path("shared/rules.md"), home.path("project/AGENTS.md")).unwrap();
    #[cfg(unix)]
    assert_eq!(rule(&home.facts(VendorId::Codex), "AGENTS.md").lines, 3);
    assert!(home.facts(VendorId::Gemini).rules.is_empty());
}

// ---- servers, one by one --------------------------------------------------------------------------------------------------------------

#[test]
fn a_server_is_told_by_its_program_and_the_package_of_a_launcher_and_by_nothing_that_a_flag_takes() {
    let how = |entry: Value| how_it_runs(&entry);
    assert_eq!(how(json!({ "command": "/usr/local/bin/my-server" })), "my-server");
    assert_eq!(how(json!({ "command": "npx", "args": ["-y", "@scope/pkg", "--token", SECRET[0]] })), "npx @scope/pkg");
    assert_eq!(how(json!({ "command": "uvx", "args": ["pkg"] })), "uvx pkg");
    // A flag that takes a value, before the package: the package is not told, and nor is the value.
    assert_eq!(how(json!({ "command": "uvx", "args": ["--api-key", SECRET[1], "pkg"] })), "uvx");
    // A program that is not a launcher: its arguments are not told, whatever they look like.
    assert_eq!(how(json!({ "command": "my-server", "args": [SECRET[2]] })), "my-server");
    assert_eq!(how(json!({ "command": "node", "args": ["/work/server.js", "--key=x"] })), "node");
    // A command that is a list (OpenCode).
    assert_eq!(how(json!({ "command": ["bunx", "--yes", "pkg", "x"] })), "bunx pkg");
    // An address: the host and no user, password, path, query or fragment.
    assert_eq!(how(json!({ "url": "https://user:pw@host.example.com:9000/a/b?key=1#frag" })), "host.example.com:9000");
    assert_eq!(how(json!({ "httpUrl": "http://localhost:3000" })), "localhost:3000");
    assert_eq!(how(json!({ "serverUrl": "https://a.example.com" })), "a.example.com");
    assert_eq!(how(json!({ "env": { "A": SECRET[3] } })), "No command or address");
}

#[test]
fn a_server_whose_command_or_address_is_written_with_a_secret_in_it_is_told_by_less_and_never_by_the_secret() {
    let how = |entry: Value| how_it_runs(&entry);
    // A command written with its arguments in it: its first word that is not an assignment, and no more.
    assert_eq!(how(json!({ "command": format!("npx -y pkg --api-key {}", SECRET[4]) })), "npx");
    assert_eq!(how(json!({ "command": format!("TOKEN={} /opt/bin/server --flag", SECRET[5]) })), "server");
    assert_eq!(how(json!({ "command": [format!("{}=1", SECRET[6]), "server"] })), "No command or address");
    // A login that is only a user name, or that is written as an address should be written: the host, and not the login.
    assert_eq!(how(json!({ "url": format!("https://{}@host.example.com/p", SECRET[7]) })), "host.example.com");
    assert_eq!(how(json!({ "url": format!("https://u:{}@host.example.com:8080/p", SECRET[8]) })), "host.example.com:8080");
    // A password with a `/`, a `?` or a `#` in it, which is not an address's way: what stands before the `@` is not told, nor the rest.
    for password in [format!("{}/x", SECRET[0]), format!("{}?x", SECRET[1]), format!("{}#x", SECRET[2])] {
        let told = how(json!({ "url": format!("https://user:{password}@host.example.com/p") }));
        assert_eq!(told, "A web address", "{password}");
    }
    // A path that has an `@` in it, which may be a token's way of being written: the address is not told either.
    assert_eq!(how(json!({ "url": format!("https://host.example.com/@{}/sse", SECRET[3]) })), "A web address");
    // A host that is not a plain name, or a port that is not a number, is not told.
    assert_eq!(how(json!({ "url": format!("https://host.example.com:{}/", SECRET[4]) })), "A web address");
    assert_eq!(how(json!({ "url": "https://[::1]:8080/mcp" })), "A web address");
}

// ---- no secret, anywhere ----------------------------------------------------------------------------------------------------------------

#[test]
fn no_value_of_a_secret_reaches_a_fact_of_any_agent() {
    let home = Home::new("secrets");
    let mut written: Vec<PathBuf> = Vec::new();
    written.push(home.json(
        ".claude/settings.json",
        &json!({ "model": "opus", "env": { "ANTHROPIC_API_KEY": SECRET[0] }, "apiKeyHelper": SECRET[1], "permissions": { "allow": [format!("Bash(curl -H {}:*)", SECRET[2])] } }),
    ));
    written.push(home.json(
        ".claude.json",
        &json!({
            "userID": SECRET[3],
            "oauthAccount": { "emailAddress": "x@example.com", "accessToken": SECRET[4] },
            "mcpServers": {
                "a": { "command": "npx", "args": ["-y", "pkg", "--api-key", SECRET[5]], "env": { "T": SECRET[6] } },
                "b": { "type": "http", "url": format!("https://u:{}@host.example.com/p?k={}", SECRET[7], SECRET[8]), "headers": { "Authorization": format!("Bearer {}", SECRET[0]) } },
                "c": { "command": "my-server", "args": [SECRET[1]] },
            },
        }),
    ));
    written.push(home.json("project/.mcp.json", &json!({ "mcpServers": { "d": { "command": "uvx", "args": ["--token", SECRET[2], "pkg"], "env": { "X": SECRET[3] } } } })));
    written.push(home.write(
        ".codex/config.toml",
        &format!(
            "model = \"gpt\"\n[model_providers.p]\nexperimental_bearer_token = \"{}\"\nhttp_headers = {{ X = \"{}\" }}\n[mcp_servers.s]\ncommand = \"npx\"\nargs = [\"-y\", \"s\"]\nenv = {{ TOKEN = \"{}\" }}\nbearer_token_env_var = \"{}\"\n",
            SECRET[4], SECRET[5], SECRET[6], SECRET[7]
        ),
    ));
    written.push(home.json(".cursor/cli-config.json", &json!({ "approvalMode": "allowlist", "authInfo": { "accessToken": SECRET[8], "refreshToken": SECRET[0] }, "privacyCache": { "id": SECRET[1] } })));
    written.push(home.json(".cursor/mcp.json", &json!({ "mcpServers": { "m": { "url": "https://m.example.com", "headers": { "X-Api-Key": SECRET[2] }, "env": { "K": SECRET[3] } } } })));
    written.push(home.json(
        ".config/opencode/opencode.json",
        &json!({
            "model": "p/m",
            "provider": { "anthropic": { "options": { "apiKey": SECRET[4], "baseURL": format!("https://{}.example.com", SECRET[5]) } } },
            "mcp": { "o": { "type": "remote", "url": "https://o.example.com", "headers": { "Authorization": SECRET[6] } }, "l": { "type": "local", "command": ["x", SECRET[7]], "environment": { "K": SECRET[8] } } },
        }),
    ));
    written.push(home.json(".pi/agent/settings.json", &json!({ "defaultThinkingLevel": "high", "anthropicApiKey": SECRET[0] })));
    written.push(home.json(".pi/agent/mcp.json", &json!({ "mcpServers": { "p": { "command": "npx", "args": ["-y", "pp"], "env": { "K": SECRET[1] } } } })));
    written.push(home.json(
        ".gemini/settings.json",
        &json!({ "ui": { "theme": "Dracula" }, "security": { "auth": { "apiKey": SECRET[2] } }, "mcpServers": { "g": { "httpUrl": "https://g.example.com", "headers": { "Authorization": SECRET[3] }, "env": { "K": SECRET[4] } } } }),
    ));
    // The test proves nothing if the secrets are not in the files.
    for path in &written {
        assert!(std::fs::read_to_string(path).unwrap().contains("FAKE-SECRET-VALUE-"), "{} holds none", path.display());
    }
    for vendor in SEVEN {
        let facts = home.facts(vendor);
        let everything = format!("{facts:?}");
        assert!(!everything.contains("FAKE-SECRET"), "{vendor:?} let a secret into its facts: {everything}");
        // The same through the words of each fact, one by one.
        let mut words: Vec<String> = facts.settings.iter().filter_map(|setting| setting.shown.clone()).collect();
        words.extend(facts.servers.iter().flat_map(|server| [server.name.clone(), server.how.clone()]));
        words.extend(facts.rules.iter().map(|rule| rule.label.clone()));
        words.extend(facts.file_notes.iter().chain(&facts.servers_notes).cloned());
        assert!(words.iter().all(|word| !word.contains("FAKE-SECRET")), "{vendor:?}: {words:?}");
    }
}

// ---- what is never done ---------------------------------------------------------------------------------------------------------------

/// What a file holds and when it was last changed.
type Held = (Vec<u8>, std::time::SystemTime);

/// Every file and folder under a path, with the bytes and the modification time of each file.
fn listing(root: &Path) -> Vec<(PathBuf, Option<Held>)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                out.push((path.clone(), None));
                stack.push(path);
            } else {
                let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
                out.push((path.clone(), Some((std::fs::read(&path).unwrap(), mtime))));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[test]
fn reading_the_files_of_every_agent_changes_no_byte_no_time_and_makes_no_folder() {
    let home = Home::new("read-only");
    home.json(".claude/settings.json", &json!({ "model": "opus" }));
    home.json(".claude.json", &json!({ "mcpServers": { "x": { "command": "npx" } } }));
    home.write(".codex/config.toml", "model = \"x\"\n");
    home.write(".config/opencode/opencode.jsonc", "// c\n{ \"model\": \"x\", }\n");
    home.json(".cursor/cli-config.json", &json!({ "approvalMode": "allowlist" }));
    home.json(".pi/agent/settings.json", &json!({ "theme": "dark" }));
    home.write("project/CLAUDE.md", "a\n");
    home.write("project/.cursor/rules/r.mdc", "a\n");
    let before = listing(home.home());
    for _ in 0..2 {
        for vendor in SEVEN {
            home.facts(vendor);
        }
    }
    assert_eq!(listing(home.home()), before, "reading the sheets' files wrote something");
    // The folder of an agent that has none is not made by being asked about.
    assert!(!home.path(".gemini").exists() && !home.path(".dsh").exists());
}

// ---- the cards ------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_cards_with_a_sheet_are_whole_and_the_cards_with_none_are_the_ones_that_have_no_sheet_of_this_kind() {
    for vendor in VendorId::ALL {
        let spec = vendor.spec();
        // Mended to the new fact: Hermes Agent is the fourth card with no sheet (omp, Grok and Droid have none either). No saved page names a file of its settings that Cursio could read or write, so
        // the card has none.
        // Mended to the new fact (the Antigravity pack, item 5): Antigravity is a card that has a sheet since this item, so the four left without one are omp, Grok,
        // Droid and Hermes Agent. Its sheet reads the keys of `settings.json` that its pages name and writes none, so the generic lines below hold for it as for the others.
        let Some(sheet) = spec.settings_sheet else {
            // Mended to the new fact (the card of Droid): its card has no sheet (`settings_sheet: None`: its pages name a settings file and three of its keys, and none was made into a sheet), as omp and Grok have none.
            // Devin has none since its card: no page that was read names a file of its settings or the keys in it.
            // Mended to the new fact (the settings sheet of Droid): Droid reads `~/.factory/settings.json` now, so it is out of the list of the cards with none.
            // Mended to the new fact (the settings sheet of Devin): Devin reads its own `config.json` now, so it is out of the list as well.
            // Mended to the new fact (the settings sheet of Hermes Agent): it has a sheet now, with no file, so omp is the one card left without one.
            assert!(matches!(vendor, VendorId::Omp), "{vendor:?} has no sheet");
            continue;
        };
        assert!(!matches!(vendor, VendorId::Omp), "{vendor:?} has one");
        // Mended to the new fact (the tail of 2026-12-06): the door of Grok keeps the chip's word, as the menu tests say (`agent_door_tests`), while its card is named Grok Build.
        let named = if matches!(vendor, VendorId::Grok) { "Grok" } else { spec.display_name };
        assert_eq!(sheet.door, format!("{named} settings"), "{vendor:?}");
        match &sheet.file {
            Some(file) => assert!(!file.names.is_empty(), "{vendor:?}"),
            // Mended to the new fact (the settings sheet of Hermes Agent): a sheet with no file has no key and nothing to count, and still names its rule files: they are files of the project and of the agent's folder, read without it.
            None => assert!(sheet.keys.is_empty() && sheet.counted.is_empty(), "{vendor:?}: nothing to read without a file"),
        }
        assert!(sheet.project_servers.is_empty() || spec.mcp_shape.is_some(), "{vendor:?}: project servers need a shape");
        let mut ids: Vec<&str> = sheet.keys.iter().map(|key| key.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), sheet.keys.len(), "{vendor:?}: a key twice");
        for key in sheet.keys {
            assert!(!key.paths.is_empty() && key.paths.iter().all(|path| !path.is_empty()), "{vendor:?} {}", key.id);
            assert!(!key.label.is_empty() && !key.about.is_empty(), "{vendor:?} {}", key.id);
            // A choice that the page writes (`Pick`) is held to the same: its written and its only-named words are one list of different values.
            let words = key.kind.words();
            if !words.is_empty() {
                let mut values: Vec<&str> = words.iter().map(|word| word.value).collect();
                values.sort_unstable();
                values.dedup();
                assert!(values.len() == words.len() && words.len() >= 2, "{vendor:?} {}", key.id);
            }
        }
        // What the card says of the servers matches what the reader will look for.
        assert_eq!(Facts::read_in(vendor, &Places::under(vendor, Path::new("/nonexistent-home")), Path::new("/nonexistent-project")).unwrap().has_servers, spec.mcp_shape.is_some());
        // The sheet is for an agent that is started by a name that the window knows.
        assert_eq!(crate::vendors::by_key(spec.key), Some(vendor));
    }
}

/// The sentences of the cards reach the screen, and `words_test` does not read the cards (they hold hook words and flags too), so the
/// sheet's own are read here for the words that a person does not read in the window.
#[test]
fn the_words_of_the_cards_are_the_windows_words() {
    for vendor in SEVEN {
        let sheet = vendor.spec().settings_sheet.expect("the agent has a sheet");
        let mut said: Vec<&str> = vec![sheet.door];
        for key in sheet.keys {
            said.extend([key.label, key.about]);
            said.extend(key.kind.words().into_iter().map(|word| word.shown));
        }
        for counted in sheet.counted {
            said.extend([counted.one, counted.many]);
        }
        for rule in sheet.rules {
            if let Rule::File { skip: Some(skip), .. } = rule {
                said.push(skip.why);
                said.extend(skip.above);
            }
        }
        for line in said {
            let low = line.to_lowercase();
            for word in ["chat", "conversation", "workspace", "machine", "repositor", "hook", "pty", "stand-in", "click to", "please", "successfully"] {
                assert!(!low.contains(word), "{vendor:?}: {line:?} says `{word}`, which the window does not");
            }
            assert!(!line.split(|letter: char| !letter.is_alphanumeric()).any(|word| word == "thread" || word == "threads"), "{vendor:?}: {line:?} says thread, the window says Thread");
        }
    }
}

#[test]
fn the_label_of_a_path_in_the_home_folder_is_a_tilde_and_one_outside_is_whole() {
    let home = Path::new("/Users/someone");
    assert_eq!(tilde_in(home, Path::new("/Users/someone/.claude/settings.json")), "~/.claude/settings.json");
    assert_eq!(tilde_in(home, home), "~");
    assert_eq!(tilde_in(home, Path::new("/opt/x/y.json")), "/opt/x/y.json");
    assert_eq!(tilde_in(Path::new(""), Path::new("/opt/x/y.json")), "/opt/x/y.json");
    // A folder that only begins with the same letters is not inside the home.
    assert_eq!(tilde_in(home, Path::new("/Users/someone-else/a")), "/Users/someone-else/a");
}
