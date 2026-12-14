use super::*;

/// How long a stand-in is given to answer. A program that has never run before is looked at by the system's security software one
/// at a time over the whole Mac (about 0.15 s each: thirty fresh scripts started together took 4.5 s for the last), and the gate runs
/// hundreds of tests that start one, so the 3 s that a person's window waits is hit under load (`left: None, right: Some("claude 2.1.0")`).
/// The test asks what the stand-ins say and not how soon they start: the time is one that load does not reach, and a stand-in that
/// never answers still ends the test.
#[cfg(unix)]
const STAND_IN_WITHIN: Duration = Duration::from_secs(60);

#[cfg(unix)]
fn temp_roster_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-roster-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(unix)]
fn write_exec(dir: &Path, name: &str, body: &str) -> PathBuf {
    crate::testkit::stage::executable(&dir.join(name), format!("#!/bin/sh\n{body}\n"))
}

#[cfg(unix)]
#[test]
fn agent_roster_lists_all_nine_agents_with_version_form_sign_in_and_models() {
    // Mended to the new fact (the card of Droid): the roster lists every card, ten now; the name of the test says nine.
    let root = temp_roster_dir("full");
    let bin = root.join("bin");
    let home = root.join("home");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(home.join(".omp").join("agent")).unwrap();
    std::fs::create_dir_all(home.join(".gemini")).unwrap();

    // Stand-in `claude`: answers `--version` and says `loggedIn: false` for `auth status`.
    write_exec(
        &bin,
        "claude",
        "if [ \"$1\" = \"--version\" ]; then echo 'claude 2.1.0'; exit 0; fi\n\
         if [ \"$1\" = \"auth\" ] && [ \"$2\" = \"status\" ]; then printf '{\\n  \"loggedIn\": false\\n}\\n'; exit 0; fi\n\
         exit 0",
    );
    // Stand-in `codex`: answers `--version` and says `Logged in` for `login status`.
    write_exec(
        &bin,
        "codex",
        "if [ \"$1\" = \"--version\" ]; then echo 'codex 0.99.0'; exit 0; fi\n\
         if [ \"$1\" = \"login\" ] && [ \"$2\" = \"status\" ]; then echo 'Logged in using ChatGPT'; exit 0; fi\n\
         exit 0",
    );
    // Stand-in `npx` so `claude` and `codex` open as Thread unless configured otherwise.
    write_exec(&bin, "npx", "echo '10.0.0'");
    // Stand-in `omp` with a local model config in `~/.omp/agent/config.yml`.
    write_exec(&bin, "omp", "if [ \"$1\" = \"--version\" ]; then echo 'omp 1.4.2'; fi");
    std::fs::write(
        home.join(".omp").join("agent").join("config.yml"),
        "modelRoles:\n  default: anthropic/claude-sonnet-4-5\n  smol: openai/gpt-4.1-mini\n",
    )
    .unwrap();
    // Gemini credential file in `home`, with something in it; and pi's `auth.json` as pi writes it at its first start, when nobody has
    // signed in (`{}` is no sign-in).
    std::fs::write(home.join(".gemini").join("oauth_creds.json"), r#"{"stand_in":"0123456789012345678901234"}"#).unwrap();
    std::fs::create_dir_all(home.join(".pi").join("agent")).unwrap();
    std::fs::write(home.join(".pi").join("agent").join("auth.json"), "{}").unwrap();

    let config = Config {
        own_screen_agents: vec!["claude".to_string()],
        ..Default::default()
    };

    let roster = agent_roster_in(&config, std::slice::from_ref(&bin), Some(&home), STAND_IN_WITHIN);
    // Mended to the new fact: Hermes Agent is the eleventh card, so the roster has eleven and it comes last.
    // Mended to the new fact: Antigravity is the twelfth card, so the roster has twelve and it comes last.
    // Mended to the new fact: Devin is the thirteenth card, so the roster has thirteen and it comes last.
    assert_eq!(roster.len(), 13);
    let ids: Vec<&str> = roster.iter().map(|entry| entry.id.as_str()).collect();
    assert_eq!(
        ids,
        ["claude", "codex", "omp", "pi", "cursor", "opencode", "gemini", "grok", "dsh", "droid", "hermes", "antigravity", "devin"]
    );

    let by_id = |id: &str| roster.iter().find(|entry| entry.id == id).unwrap();

    let claude = by_id("claude");
    assert!(claude.installed);
    assert_eq!(claude.version.as_deref(), Some("claude 2.1.0"));
    assert_eq!(claude.opens, "Terminal", "own_screen_agents forces claude to Terminal");
    assert_eq!(claude.signed_in, "no");
    assert_eq!(claude.models, None);

    let codex = by_id("codex");
    assert!(codex.installed);
    assert_eq!(codex.version.as_deref(), Some("codex 0.99.0"));
    assert_eq!(codex.opens, "Thread");
    assert_eq!(codex.signed_in, "yes");
    assert_eq!(codex.models, None);

    let omp = by_id("omp");
    assert!(omp.installed);
    assert_eq!(omp.version.as_deref(), Some("omp 1.4.2"));
    assert_eq!(omp.opens, "Thread");
    assert_eq!(omp.signed_in, "unknown");
    assert_eq!(
        omp.models.as_deref(),
        Some(&["anthropic/claude-sonnet-4-5".to_string(), "openai/gpt-4.1-mini".to_string()][..])
    );

    let gemini = by_id("gemini");
    assert!(!gemini.installed);
    assert_eq!(gemini.version, None);
    assert_eq!(gemini.opens, "Thread");
    assert_eq!(gemini.signed_in, "yes");
    assert_eq!(gemini.models, None);

    let pi = by_id("pi");
    assert_eq!(pi.signed_in, "unknown", "a file of `{{}}` says nothing: not yes, and not no either");

    let grok = by_id("grok");
    assert!(!grok.installed);
    assert_eq!(grok.opens, "Thread");

    // Droid is a card too: listed whether or not its program is there, opened as a Thread where it is (its card has a line for one), and nothing of it is known
    // that no page says (no model list, and no way to ask whether it is signed in).
    let droid = by_id("droid");
    assert!(!droid.installed);
    assert_eq!((droid.version.clone(), droid.opens, droid.signed_in, droid.models.clone()), (None, "Thread", "unknown", None));

    // Antigravity is the twelfth card: its program is not there, it opens in a Thread (as every card that is not installed says it would), and nothing is read of a
    // sign-in that no page says where it is kept (its token is in the system keyring).
    let antigravity = by_id("antigravity");
    assert!(!antigravity.installed);
    assert_eq!((antigravity.command.as_str(), antigravity.name.as_str()), ("agy", "Antigravity"));
    assert_eq!((antigravity.opens, antigravity.signed_in), ("Thread", "unknown"));
    assert_eq!(antigravity.models, None);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn terminal_model_flag_is_present_only_where_the_cli_has_one() {
    use crate::vendors::VendorId::*;
    for vendor in [Claude, Codex, Omp, Pi, Cursor, Gemini, Grok, Antigravity, Devin] {
        assert_eq!(terminal_model_flag(vendor), Some("--model"), "{vendor:?}");
    }
    assert_eq!(terminal_model_flag(Dsh), None);
    // Mended to the new fact: OpenCode has the flag only where its program is read as the 1 line, and nothing is read of it here until a test says so.
    assert_eq!(terminal_model_flag(OpenCode), None);
    let _one = crate::vendors::opencode::forced(crate::vendors::opencode::Line::One);
    assert_eq!(terminal_model_flag(OpenCode), Some("--model"));
}
