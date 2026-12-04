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
    hooks_of(&World::under(home, None), VendorId::Codex.spec(), &[VendorId::Codex], &mut out, &mut notes);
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
    format!("[hooks.state.\"{}:{snake}:{entry_at}:{hook_at}\"]\ntrusted_hash = \"{hash}\"\n{extra}\n", real.display())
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
    hooks_of(&World::under(&home, None), VendorId::Claude.spec(), &[VendorId::Claude], &mut out, &mut notes);
    let claude: Vec<&str> = out.iter().filter(|entry| entry.source == Source::Own).map(|entry| entry.note.as_str()).collect();
    assert_eq!(claude, ["1 program of yours"], "only Codex asks to be told which hooks to trust: {out:?}");
}
