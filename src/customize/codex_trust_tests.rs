//! The hooks of Codex in the Customize view: Codex runs only the hooks that it was told to trust in its own `/hooks`, and a hook that is new or was changed since is skipped with no word in a
//! Thread, so the cell says which events have such a program. The rule is `codex_hooks::trust_of` and it holds for an entry that is not Cursio's: a real run of Codex's screen wrote the table
//! that these cases write, with the hash of such an entry and the real path of the file in its key. Stand-in homes with a `hooks.json` and a `config.toml` of this run's own, no real agent.

use super::*;
use crate::testkit::scratch::Scratch;
use serde_json::{Value, json};

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// What the cell lists as the person's own hooks of Codex in the home: each event with its note, in the order of the file.
fn notes_of(home: &Path) -> Vec<(String, String)> {
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    hooks_of(&World::under(home, None), VendorId::Codex.spec(), &[VendorId::Codex], &mut out, &mut notes, &mut Vec::new());
    assert!(notes.is_empty(), "{notes:?}");
    out.into_iter().filter(|entry| entry.source == Source::Own).map(|entry| (entry.name, entry.note)).collect()
}

fn said(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(event, note)| (event.to_string(), note.to_string())).collect()
}

fn hook(command: &str) -> Value {
    json!({"type": "command", "command": command})
}

/// The table that Codex keeps once it was told to trust the hook `hook_at` of the entry `entry_at` of `event` (`snake` is how its keys write the event), under the real path of the file.
fn told(hooks: &Path, event: &str, snake: &str, entry: &Value, entry_at: usize, hook_at: usize, extra: &str) -> String {
    let real = crate::os_fs::canonical(hooks).unwrap();
    let hash = crate::codex_hooks::hash_of(event, entry, &entry["hooks"][hook_at]);
    // The key is a string of TOML in quotes, where each `\` of a Windows path is written twice, as Codex writes it.
    let key = real.display().to_string().replace('\\', "\\\\");
    format!("[hooks.state.\"{key}:{snake}:{entry_at}:{hook_at}\"]\ntrusted_hash = \"{hash}\"\n{extra}\n")
}

const NEW_ONE: &str = "1 program of yours, not trusted: Codex skips it until /hooks";

#[test]
fn an_event_with_programs_that_codex_was_never_told_to_trust_says_that_it_skips_them_and_cursios_own_hook_is_not_one() {
    let place = Scratch::new("customize-codex-trust-new");
    let home = place.create().join("home");
    let file = json!({"hooks": {
        "Stop": [{"hooks": [hook("a"), hook("b")]}],
        "UserPromptSubmit": [{"hooks": [{"type": "command", "command": "sh -c 'echo fired'", "timeout": 10}]}],
        "SessionStart": [{"hooks": [crate::vendors::codex::codex_hook()]}],
    }});
    put(&home.join(".codex/hooks.json"), &file.to_string());
    assert_eq!(
        notes_of(&home),
        said(&[("Stop", "2 programs of yours, 2 not trusted: Codex skips them until /hooks"), ("UserPromptSubmit", NEW_ONE)]),
        "with no config nothing was trusted; an event that only Cursio's own hook is on is not the person's, trusted or not"
    );
}

#[test]
fn a_hook_that_was_trusted_is_not_said_to_be_skipped_and_one_that_changed_since_or_was_added_is() {
    let place = Scratch::new("customize-codex-trust-mixed");
    let home = place.create().join("home");
    let hooks = home.join(".codex/hooks.json");
    let submit = json!({"hooks": [hook("log-prompt")]});
    let stop = json!({"hooks": [hook("notify"), hook("clean-up")]});
    let before = json!({"matcher": "Bash", "hooks": [hook("check-before")]});
    let after = json!({"hooks": [hook("format-after")]});
    // The person changed what runs before a tool since it was trusted, and added a second program to Stop.
    let changed = json!({"matcher": "Bash", "hooks": [hook("check-before --strict")]});
    put(
        &hooks,
        &json!({"hooks": {"UserPromptSubmit": [submit.clone()], "Stop": [stop.clone()], "PreToolUse": [changed], "PostToolUse": [after.clone()]}}).to_string(),
    );
    let table = [
        told(&hooks, "UserPromptSubmit", "user_prompt_submit", &submit, 0, 0, ""),
        told(&hooks, "Stop", "stop", &stop, 0, 0, ""),
        told(&hooks, "PreToolUse", "pre_tool_use", &before, 0, 0, ""),
        told(&hooks, "PostToolUse", "post_tool_use", &after, 0, 0, "enabled = false"),
    ]
    .join("\n");
    put(&home.join(".codex/config.toml"), &table);
    assert_eq!(
        notes_of(&home),
        // The events come in the order of the file, which is the order they were written in above.
        said(&[
            ("UserPromptSubmit", "1 program of yours"),
            ("Stop", "2 programs of yours, 1 not trusted: Codex skips it until /hooks"),
            ("PreToolUse", NEW_ONE),
            ("PostToolUse", "1 program of yours"),
        ]),
        "one that was trusted says nothing, one trusted and then turned off is the person's own choice, one changed since and one never told are skipped"
    );
}

#[test]
fn a_config_that_cannot_be_read_says_nothing_of_trust_and_another_agents_hooks_never_do() {
    let place = Scratch::new("customize-codex-trust-damaged");
    let home = place.create().join("home");
    let file = json!({"hooks": {"Stop": [{"hooks": [hook("notify")]}]}}).to_string();
    put(&home.join(".codex/hooks.json"), &file);
    put(&home.join(".codex/config.toml"), "[hooks.state\ntrusted_hash = \"sha256:not-closed\n");
    assert_eq!(notes_of(&home), said(&[("Stop", "1 program of yours")]), "a file that cannot be told is not read as an empty one");

    let (mut out, mut notes) = (Vec::new(), Vec::new());
    put(&home.join(".claude/settings.json"), &file);
    hooks_of(&World::under(&home, None), VendorId::Claude.spec(), &[VendorId::Claude], &mut out, &mut notes, &mut Vec::new());
    let claude: Vec<&str> = out.iter().filter(|entry| entry.source == Source::Own).map(|entry| entry.note.as_str()).collect();
    assert_eq!(claude, ["1 program of yours"], "only Codex asks to be told which hooks to trust: {out:?}");
}

// ---- the card that asks a person to trust them ----------------------------------------------------------------------------------------

use crate::codex_hooks::Trust;
use crate::vendors::codex::{Trusted, codex_trust_hooks};

/// What the card lists for the home: the programs that Codex skips, as the read keeps them.
fn to_trust(home: &Path) -> Vec<HookToTrust> {
    let (mut out, mut notes, mut trust) = (Vec::new(), Vec::new(), Vec::new());
    hooks_of(&World::under(home, None), VendorId::Codex.spec(), &[VendorId::Codex], &mut out, &mut notes, &mut trust);
    trust
}

#[test]
fn the_card_lists_each_program_that_codex_skips_with_its_command_its_key_under_the_real_path_and_the_hash_it_would_be_told() {
    let place = Scratch::new("customize-codex-trust-list");
    let home = place.create().join("home");
    let hooks = home.join(".codex/hooks.json");
    let submit = json!({"hooks": [{"type": "command", "command": "sh -c 'echo fired >> /tmp/log'", "timeout": 10}]});
    let before = json!({"matcher": "Bash", "hooks": [hook("check-before --strict")]});
    let stale = json!({"matcher": "Bash", "hooks": [hook("check-before")]});
    let trusted = json!({"hooks": [hook("log-end")]});
    put(
        &hooks,
        &json!({"hooks": {
            "UserPromptSubmit": [submit.clone()],
            "PreToolUse": [before.clone()],
            "Stop": [trusted.clone()],
            "SessionStart": [{"hooks": [crate::vendors::codex::codex_hook()]}],
        }})
        .to_string(),
    );
    // The group of PreToolUse was trusted when it said `check-before`: it was changed since. Stop was trusted as it stands.
    let table = [told(&hooks, "PreToolUse", "pre_tool_use", &stale, 0, 0, ""), told(&hooks, "Stop", "stop", &trusted, 0, 0, "")].join("\n");
    put(&home.join(".codex/config.toml"), &table);
    let found = to_trust(&home);
    let real = crate::os_fs::canonical(&hooks).unwrap();
    let described: Vec<(&str, &str, Trust)> = found.iter().map(|one| (one.skipped.event.as_str(), one.skipped.command.as_str(), one.skipped.trust)).collect();
    assert_eq!(
        described,
        [("UserPromptSubmit", "sh -c 'echo fired >> /tmp/log'", Trust::Not), ("PreToolUse", "check-before --strict", Trust::Changed)],
        "in the order of the file; what was trusted and Cursio's own hook are not listed"
    );
    assert_eq!(found[0].skipped.key, format!("{}:user_prompt_submit:0:0", real.display()), "Codex keys a file by its real path");
    assert_eq!(found[0].skipped.hash, crate::codex_hooks::hash_of("UserPromptSubmit", &submit, &submit["hooks"][0]));
    assert_eq!((found[0].file.clone(), found[0].config.clone()), (hooks, home.join(".codex/config.toml")));
}

#[test]
fn another_agents_hooks_are_never_listed_for_trust() {
    let place = Scratch::new("customize-codex-trust-claude");
    let home = place.create().join("home");
    put(&home.join(".claude/settings.json"), &json!({"hooks": {"Stop": [{"hooks": [hook("notify")]}]}}).to_string());
    let (mut out, mut notes, mut trust) = (Vec::new(), Vec::new(), Vec::new());
    hooks_of(&World::under(&home, None), VendorId::Claude.spec(), &[VendorId::Claude], &mut out, &mut notes, &mut trust);
    assert!(trust.is_empty(), "{trust:?}");
}

#[test]
fn a_press_of_trust_tells_codex_to_trust_what_was_shown_and_changes_nothing_else_of_its_config() {
    let place = Scratch::new("customize-codex-trust-press");
    let home = place.create().join("home");
    let hooks = home.join(".codex/hooks.json");
    let config = home.join(".codex/config.toml");
    let (first, second) = (json!({"hooks": [hook("log-prompt")]}), json!({"hooks": [hook("notify")]}));
    put(&hooks, &json!({"hooks": {"UserPromptSubmit": [first.clone()], "Stop": [second.clone()]}}).to_string());
    let before = "model = \"o3\"\n\n[projects.\"/work\"]\ntrust_level = \"trusted\"\n";
    put(&config, before);
    let shown = to_trust(&home);
    assert_eq!(shown.len(), 2);
    let asked = vec![(shown[0].skipped.key.clone(), shown[0].skipped.hash.clone())];
    assert_eq!(codex_trust_hooks(&hooks, &config, &asked), Ok(Trusted { told: 1, gone: 0 }));
    let text = std::fs::read_to_string(&config).unwrap();
    assert!(text.starts_with(before), "what was in the config stays as it was: {text}");
    let table = told(&hooks, "UserPromptSubmit", "user_prompt_submit", &first, 0, 0, "");
    assert!(text.contains(table.trim()), "Codex's own table for the hook, with the hash that was shown: {text}");
    let left: Vec<String> = to_trust(&home).into_iter().map(|one| one.skipped.event).collect();
    assert_eq!(left, ["Stop"], "the other program is still skipped");
    assert_eq!(std::fs::read_to_string(crate::install::backup_path(&config)).unwrap(), before, "the copy beside it is the config as the person had it");
}

#[test]
fn a_hook_that_is_not_what_it_was_shown_as_is_left_alone_and_counted() {
    let place = Scratch::new("customize-codex-trust-stale");
    let home = place.create().join("home");
    let hooks = home.join(".codex/hooks.json");
    let config = home.join(".codex/config.toml");
    put(&hooks, &json!({"hooks": {"Stop": [{"hooks": [hook("notify")]}]}}).to_string());
    put(&config, "model = \"o3\"\n");
    let shown = to_trust(&home).remove(0);
    // The person changes the program after the card was drawn, and presses Trust on what was drawn.
    put(&hooks, &json!({"hooks": {"Stop": [{"hooks": [hook("notify --loud")]}]}}).to_string());
    let asked = vec![(shown.skipped.key.clone(), shown.skipped.hash.clone()), ("/nowhere/hooks.json:stop:0:0".to_string(), "sha256:0".to_string())];
    assert_eq!(codex_trust_hooks(&hooks, &config, &asked), Ok(Trusted { told: 0, gone: 2 }));
    assert_eq!(std::fs::read_to_string(&config).unwrap(), "model = \"o3\"\n", "nothing was written");
    assert!(!crate::install::backup_path(&config).exists(), "and no copy was made for it");
}

#[test]
fn a_config_that_cannot_be_read_is_not_written() {
    let place = Scratch::new("customize-codex-trust-damaged-press");
    let home = place.create().join("home");
    let hooks = home.join(".codex/hooks.json");
    let config = home.join(".codex/config.toml");
    put(&hooks, &json!({"hooks": {"Stop": [{"hooks": [hook("notify")]}]}}).to_string());
    put(&config, "model = \"o3\"\n");
    let shown = to_trust(&home).remove(0);
    put(&config, "[hooks.state\n");
    let done = codex_trust_hooks(&hooks, &config, &[(shown.skipped.key, shown.skipped.hash)]);
    assert!(done.is_err(), "{done:?}");
    assert_eq!(std::fs::read_to_string(&config).unwrap(), "[hooks.state\n");
}
