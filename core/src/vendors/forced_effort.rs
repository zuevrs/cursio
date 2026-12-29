//! A level of effort that the agent's own settings force on every session, whatever a Thread or a flag asks (`build176_switch_keeps_the_picks`, s3; A635 and A636).
//!
//! Claude Code reads `CLAUDE_CODE_EFFORT_LEVEL` from its environment and from the `env` object of its settings files, and that level outranks the one picked in a
//! session and the `--effort` flag (Anthropic's order: the variable, the level picked in the session, the flag, the settings' own, the model's default). A person who has
//! the variable set moves the slider of a Thread, the agent goes on at the same level, and its own screen says another one than the Thread: the owner set `xhigh`, pressed
//! `Show Terminal`, read `max` there and found the Thread reset on the way back. A card that knows such a setting names it here, and the Thread says what is so
//! (`chat_options::footer_in`: the levels give way to one line that names the level and where it is set) instead of offering a choice that does nothing.
//!
//! Cursio does not try to beat that level (`fix294_claude_forced_level_respected`, A675: the owner's third time, after A635 and A656). `build196` told the adapter a level of its own through the
//! flag layer (the `_meta` of the requests that open a session) and the agent's screen through `--settings`, which overruled the person's file; he called it a bicycle, and nobody else does it
//! (the study `claude_effort` looked at the others). The file is the person's: the chip says the level in force, the menu says in one line where it is set, there is no slider, and the line that starts
//! the agent's own screen carries no level (`TerminalPicks::words_in`).
//!
//! Only the one level word is read out of a file. Nothing else of it is kept, shown, or written, and never a key: the `env` of a settings file holds the person's own.
//!
//! The same environment carries the one word that Cursio gives the Claude Code it starts, tool search (`tool_search_in`): the person's own word comes first there too, and nothing is written into a settings file.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// What a card knows of a setting that forces a level of effort.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForcedEffort {
    /// The key: the name of the variable, in the agent's environment and in the `env` object of its settings files (`CLAUDE_CODE_EFFORT_LEVEL`).
    pub key: &'static str,
    /// The levels the key takes, as the agent's own words have them. Any other word (`auto`, `unset`, none at all) forces no level.
    pub levels: &'static [&'static str],
    /// The person's own settings file, in the agent's home folder.
    pub home_file: &'static str,
    /// The settings files of the folder a Thread works in, the one that wins first (a local file wins over the project's).
    pub folder_files: &'static [&'static str],
    /// What the agent's settings are called where the words say where a level is set: `Claude` (`Set in your Claude settings`).
    pub settings_name: &'static str,
}

/// Where the level was found.
#[derive(Clone, Copy)]
enum Place {
    /// The environment that Cursio itself runs in, which every agent it starts has.
    Environment,
    /// A settings file of the agent's, the person's own or a folder's.
    Settings,
}

/// A level that is forced, and where it is set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forced {
    /// The level, in the agent's own words, in lower case (`max`).
    pub level: String,
    /// What the line under the level's name says: where it is set, in words that name no key (`Set in your Claude settings`).
    pub words: String,
}

impl ForcedEffort {
    /// The level that the card's setting forces on a Thread that works in `folder`, with the agent's home folder `home` and `environment` as the agent would find it.
    /// The first place that has the key decides, from the one that wins down: the environment, the folder's local file, the folder's own, the person's; and where
    /// what it says is no level (`auto`, `unset`, empty) the agent is forced to none. Where in doubt nothing is forced, which is how a Thread always was.
    pub fn read_with(&self, environment: Option<String>, home: &Path, folder: Option<&Path>) -> Option<Forced> {
        let found = environment.map(|word| (word, Place::Environment)).or_else(|| {
            let mut files = folder.into_iter().flat_map(|folder| self.folder_files.iter().map(move |file| folder.join(file))).chain([home.join(self.home_file)]);
            files.find_map(|path| env_word_of(&path, self.key).map(|word| (word, Place::Settings)))
        })?;
        let level = found.0.trim().to_ascii_lowercase();
        if !self.levels.contains(&level.as_str()) {
            return None;
        }
        // The words name no variable (A635, A656: «для клода конечно костыльно выглядит»): where it is set, and nothing a person has to look up.
        let words = match found.1 {
            Place::Environment => "Set in your environment".to_string(),
            Place::Settings => format!("Set in your {} settings", self.settings_name),
        };
        Some(Forced { level, words })
    }

    /// `read_with` for this computer: the agent's own variable and home folder (`home_env` first, then `default_home_rel` under the person's home), and the reading is
    /// kept for `FRESH` for the same places, because the bar asks at every frame and a settings file is not changed by a frame.
    fn read_lately(&self, home_env: Option<&str>, default_home_rel: &str, folder: Option<&Path>) -> Option<Forced> {
        let home = home_env
            .and_then(environment)
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| crate::os_paths::below(&crate::procinfo::home().unwrap_or_default(), default_home_rel));
        let key = Memo { home: home.clone(), folder: folder.map(Path::to_path_buf), environment: environment(self.key) };
        let now = Instant::now();
        if let Some(held) = MEMOS.with(|memos| memos.borrow().iter().find(|held| held.key == key && now.duration_since(held.at) < FRESH).map(|held| held.forced.clone())) {
            return held;
        }
        let forced = self.read_with(key.environment.clone(), &home, folder);
        MEMOS.with(|memos| {
            let mut memos = memos.borrow_mut();
            memos.retain(|held| held.key != key && now.duration_since(held.at) < FRESH);
            if memos.len() >= MOST_MEMOS {
                memos.remove(0);
            }
            memos.push(Held { key, at: now, forced: forced.clone() });
        });
        forced
    }
}

/// The level that the settings of the agent `who` force on a Thread that works in `cwd`: none where the agent has no card that knows such a setting, or where none is set.
pub fn forced_effort_of(who: &str, cwd: &str) -> Option<Forced> {
    forced_effort_in(super::acp_vendor(&[], who, false)?, cwd)
}

/// `forced_effort_of` for a card that the caller has found already (an engine knows its own, by its name or by the program it runs).
pub fn forced_effort_in(spec: &super::VendorSpec, cwd: &str) -> Option<Forced> {
    let card = spec.forced_effort.as_ref()?;
    let folder = (!cwd.trim().is_empty()).then(|| Path::new(cwd));
    card.read_lately(spec.config_env_vars.first().copied(), spec.default_home_rel, folder)
}

/// The name of Claude Code's tool search switch, in the environment of its program: `true`, `false`, `auto` or `auto:N`. Its own default, `auto`, defers the definitions of the tools only when they would
/// fill a tenth of the window, and the 45 tools of Cursio's own list (37 KB of JSON, about 9,000 tokens) never do, so every request of a Thread carried them all.
const TOOL_SEARCH: &str = "ENABLE_TOOL_SEARCH";

/// What the environment of a Claude Code that Cursio starts is given besides what it inherits: tool search turned on (`ENABLE_TOOL_SEARCH=true`, b5366), for the adapter of a Thread and for the agent's own
/// screen alike. The names of the tools are sent and a definition is looked up when the model needs one: measured on 2026-12-04 with Claude Code 2.1.332 the first request of a Thread fell from 118,122 bytes to
/// 54,398, and what it costs is one `ToolSearch` turn, only in a session that uses a tool of Cursio's. Only the card of Claude Code is given it, and only where the person has set no word of their own: `own` says
/// whether the name is in the environment that Cursio runs in (an empty value is theirs too). A word that the person keeps later stands without a test: the shell of a pane reads its rc files after this
/// environment is made, and Claude Code reads the `env` of its settings files after the environment it inherits. Nothing is written into the person's settings.
pub fn tool_search_in(card: Option<&super::VendorSpec>, own: &dyn Fn(&str) -> bool) -> Option<(&'static str, &'static str)> {
    let given = card?.id == super::VendorId::Claude && !own(TOOL_SEARCH);
    given.then_some((TOOL_SEARCH, "true"))
}

/// `tool_search_in` for a pane that is started with `line` typed into its shell, or with `program` in place of the shell: the Claude Code of its own screen. A pane is given it when a command of its line names
/// Claude Code (`power::agents_in`: `claude --resume`, `cd work && claude`) or its program is Claude Code's, and no other pane is, so a shell that the person types `claude` into by hand is left as it is. The line
/// of a Thread (`cursio acp`) is not asked: its engine gives its adapter the same word.
pub fn tool_search_for_pane(line: Option<&str>, program: Option<&[String]>, own: &dyn Fn(&str) -> bool) -> Option<(&'static str, &'static str)> {
    let claude = super::VendorId::Claude;
    let by_program = program.is_some_and(|words| super::power::agent_of(words) == Some(claude));
    let by_line = line.is_some_and(|line| crate::agents::form_of(line) == crate::agents::Form::Terminal && super::power::agents_in(line).contains(&claude));
    (by_program || by_line).then(|| tool_search_in(Some(claude.spec()), own)).flatten()
}

/// Whether the person has `name` in the environment that Cursio runs in, which every agent it starts inherits: the process's own, and in a test only what the test pinned (`pin_environment_in_test`), so that no
/// test reads the shell it was started from. A variable that is set and empty is theirs too.
pub fn set_in_environment(name: &str) -> bool {
    #[cfg(any(test, test_support))]
    {
        environment(name).is_some()
    }
    #[cfg(not(any(test, test_support)))]
    {
        std::env::var_os(name).is_some()
    }
}

/// What a file of the agent's settings or config holds, as JSON: none where there is no such file, it is no plain file, it is too large to be the agent's, or it is no JSON. The one
/// reader of these files, so that none is read twice a different way (`auto_nudge` asks the same files other questions).
pub(super) fn json_of(path: &Path) -> Option<serde_json::Value> {
    // A settings file is a few hundred bytes; one that is not is none of the agent's. A pipe, or a link to a device that has no end, which a project that was cloned may hold in the place of
    // `.claude/settings.json`, says a size of nothing and is no file: it is not opened, for the bar asks at every frame and a read that never came back would be the window.
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MOST_FILE {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// The word that `key` has in the `env` object of the settings file `path`: none where there is no such file, it is no JSON, or it has no such key as a word. The
/// file is read for that one value and nothing else is kept of it.
fn env_word_of(path: &Path, key: &str) -> Option<String> {
    json_of(path)?.get("env")?.get(key)?.as_str().map(str::to_string)
}

/// The most that a settings file may be to be read.
const MOST_FILE: u64 = 1 << 20;

/// How long a reading is kept for the same places and the same environment.
const FRESH: Duration = Duration::from_secs(2);

/// How many places are kept at once: a window has a few Threads, each in a folder of its own.
const MOST_MEMOS: usize = 8;

#[derive(Clone, PartialEq, Eq)]
struct Memo {
    home: PathBuf,
    folder: Option<PathBuf>,
    environment: Option<String>,
}

struct Held {
    key: Memo,
    at: Instant,
    forced: Option<Forced>,
}

thread_local! {
    static MEMOS: RefCell<Vec<Held>> = const { RefCell::new(Vec::new()) };
}

/// What the environment says of `name`: the process's own, and in a test only what the test pinned (`pin_environment_in_test`), nothing where it pinned none. A test never reads
/// the shell it was started from: a shell that Claude Code started has the variable when the person's settings have it in their `env`, and every test that draws Claude's
/// slider would then find the level forced.
pub(super) fn environment(name: &str) -> Option<String> {
    #[cfg(any(test, test_support))]
    {
        TEST_ENVIRONMENT.with(|slot| slot.borrow().clone()).unwrap_or_default().into_iter().find(|(key, _)| key == name).map(|(_, value)| value)
    }
    #[cfg(not(any(test, test_support)))]
    {
        std::env::var(name).ok()
    }
}

#[cfg(any(test, test_support))]
thread_local! {
    /// The environment of ONE test thread while an `EnvPin` is held (none: the process's own).
    static TEST_ENVIRONMENT: RefCell<Option<Vec<(String, String)>>> = const { RefCell::new(None) };
}

/// Holds the environment that `forced_effort_of` reads, on ONE test thread, at exactly `pairs`, and puts back what it was when it is dropped, also when the test
/// panics. The environment of the process is one for every test that runs at the same time, so a test takes this and never `set_var`.
#[cfg(any(test, test_support))]
pub struct EnvPin {
    prev: Option<Vec<(String, String)>>,
}

#[cfg(any(test, test_support))]
impl Drop for EnvPin {
    fn drop(&mut self) {
        let prev = self.prev.take();
        TEST_ENVIRONMENT.with(|slot| *slot.borrow_mut() = prev);
    }
}

#[cfg(any(test, test_support))]
pub fn pin_environment_in_test(pairs: &[(&str, &str)]) -> EnvPin {
    let pinned = pairs.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect();
    EnvPin { prev: TEST_ENVIRONMENT.with(|slot| slot.borrow_mut().replace(pinned)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendors::VendorId;
    use std::fs;

    const KEY: &str = "CLAUDE_CODE_EFFORT_LEVEL";

    fn claude() -> ForcedEffort {
        VendorId::Claude.spec().forced_effort.expect("Claude's card knows the setting that forces a level")
    }

    /// A folder for one run of one test, gone before it is made.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-forced-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("home")).unwrap();
        fs::create_dir_all(dir.join("project/.claude")).unwrap();
        dir
    }

    fn settings(path: &Path, env: &str) {
        fs::write(path, format!(r#"{{"model":"x","env":{env}}}"#)).unwrap();
    }

    #[test]
    fn the_variable_in_the_settings_of_the_person_forces_its_level() {
        let dir = folder("home");
        settings(&dir.join("home/settings.json"), &format!(r#"{{"{KEY}":"max","ANTHROPIC_AUTH_TOKEN":"sk-secret-1"}}"#));
        let forced = claude().read_with(None, &dir.join("home"), Some(&dir.join("project"))).expect("max is forced");
        assert_eq!(forced.level, "max");
        // MENDED to the new fact (build196 e3, rule 8): the words were `Set in your Claude settings (CLAUDE_CODE_EFFORT_LEVEL)`; they no longer name the variable.
        assert_eq!(forced.words, "Set in your Claude settings");
        // Nothing else of the file is kept: not a key, not a word of it.
        assert!(!format!("{forced:?}").contains("sk-secret"), "{forced:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_environment_is_first_then_the_folders_local_file_then_its_own_then_the_persons() {
        let dir = folder("order");
        let (home, project) = (dir.join("home"), dir.join("project"));
        settings(&home.join("settings.json"), &format!(r#"{{"{KEY}":"low"}}"#));
        assert_eq!(claude().read_with(None, &home, Some(&project)).map(|forced| forced.level), Some("low".to_string()));
        settings(&project.join(".claude/settings.json"), &format!(r#"{{"{KEY}":"medium"}}"#));
        assert_eq!(claude().read_with(None, &home, Some(&project)).map(|forced| forced.level), Some("medium".to_string()));
        settings(&project.join(".claude/settings.local.json"), &format!(r#"{{"{KEY}":"high"}}"#));
        assert_eq!(claude().read_with(None, &home, Some(&project)).map(|forced| forced.level), Some("high".to_string()));
        let env = claude().read_with(Some("xhigh".into()), &home, Some(&project)).expect("forced");
        assert_eq!(env.level, "xhigh");
        // MENDED to the new fact (build196 e3): `Set in your environment (CLAUDE_CODE_EFFORT_LEVEL)` without the variable.
        assert_eq!(env.words, "Set in your environment");
        // A Thread with no folder looks at the person's file only.
        assert_eq!(claude().read_with(None, &home, None).map(|forced| forced.level), Some("low".to_string()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_word_that_is_no_level_forces_nothing_and_hides_the_ones_below_it() {
        let dir = folder("nolevel");
        let (home, project) = (dir.join("home"), dir.join("project"));
        settings(&home.join("settings.json"), &format!(r#"{{"{KEY}":"max"}}"#));
        for word in ["auto", "unset", "", "  ", "ultrathink", "11"] {
            settings(&project.join(".claude/settings.local.json"), &format!(r#"{{"{KEY}":"{word}"}}"#));
            assert_eq!(claude().read_with(None, &home, Some(&project)), None, "{word:?}");
            assert_eq!(claude().read_with(Some(word.to_string()), &home, Some(&project)), None, "{word:?} in the environment");
        }
        // The case of a level is the person's.
        assert_eq!(claude().read_with(Some(" XHigh ".into()), &home, None).map(|forced| forced.level), Some("xhigh".to_string()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_missing_broken_or_not_an_object_forces_nothing() {
        let dir = folder("broken");
        let (home, project) = (dir.join("home"), dir.join("project"));
        assert_eq!(claude().read_with(None, &home, Some(&project)), None, "no file");
        for text in ["", "not json", "[1,2]", r#"{"env":"max"}"#, r#"{"env":{"CLAUDE_CODE_EFFORT_LEVEL":3}}"#, r#"{"env":null}"#, r#"{"model":"x"}"#] {
            fs::write(home.join("settings.json"), text).unwrap();
            assert_eq!(claude().read_with(None, &home, Some(&project)), None, "{text:?}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_agent_that_the_card_names_is_found_by_its_name_and_the_pinned_home_and_environment_are_read() {
        let dir = folder("by-name");
        let (home, project) = (dir.join("home"), dir.join("project"));
        fs::create_dir_all(home.join(".claude")).unwrap();
        settings(&home.join(".claude/settings.json"), &format!(r#"{{"{KEY}":"max"}}"#));
        let _home = crate::procinfo::pin_home_in_test(home);
        let _env = pin_environment_in_test(&[]);
        let cwd = project.to_string_lossy().into_owned();
        let forced = forced_effort_of("Claude Code", &cwd).expect("the person's file forces max");
        assert_eq!(forced.level, "max");
        // Another agent, and one the card does not know, have none.
        assert_eq!(forced_effort_of("Codex", &cwd), None);
        assert_eq!(forced_effort_of("my own agent", &cwd), None);
        // The environment that the process has wins over the file, and a variable that is no level hides it.
        let _env = pin_environment_in_test(&[(KEY, "low")]);
        assert_eq!(forced_effort_of("Claude Code", &cwd).map(|forced| (forced.level, forced.words)), Some(("low".to_string(), "Set in your environment".to_string())));
        let _env = pin_environment_in_test(&[(KEY, "auto")]);
        assert_eq!(forced_effort_of("Claude Code", &cwd), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_claudes_card_knows_such_a_setting() {
        let with: Vec<&str> = VendorId::ALL.iter().map(|id| id.spec()).filter(|card| card.forced_effort.is_some()).map(|card| card.key).collect();
        assert_eq!(with, ["claude"], "the other agents' own settings are `Seen, not mended` until each one is read for it");
        let card = claude();
        assert!(card.levels.iter().all(|level| !level.is_empty() && level.chars().all(|ch| ch.is_ascii_lowercase())) && !card.levels.contains(&"auto"));
    }

    /// The name that Claude Code reads, written out here and not taken from the constant, so that a rename of the constant cannot pass.
    const SEARCH: &str = "ENABLE_TOOL_SEARCH";

    #[test]
    fn only_the_card_of_claude_code_is_given_tool_search_and_a_word_of_the_person_stops_it() {
        let given = |id: VendorId| tool_search_in(Some(id.spec()), &|_| false);
        assert_eq!(given(VendorId::Claude), Some((SEARCH, "true")));
        let others: Vec<&str> = VendorId::ALL.iter().filter(|id| **id != VendorId::Claude && given(**id).is_some()).map(|id| id.spec().key).collect();
        assert!(others.is_empty(), "no other agent is given it: {others:?}");
        assert_eq!(tool_search_in(None, &|_| false), None, "a program that no card knows");
        // The person's word is asked by this one name, whatever it holds, and where it is there nothing is given.
        let asked = RefCell::new(Vec::new());
        let own = |name: &str| {
            asked.borrow_mut().push(name.to_string());
            name == SEARCH
        };
        assert_eq!(tool_search_in(Some(VendorId::Claude.spec()), &own), None);
        assert_eq!(*asked.borrow(), [SEARCH]);
        // Another variable of theirs is none of its business.
        assert_eq!(tool_search_in(Some(VendorId::Claude.spec()), &|name| name == KEY), Some((SEARCH, "true")));
    }

    #[test]
    fn a_pane_is_given_tool_search_when_its_line_or_its_program_is_claude_codes_and_not_otherwise() {
        let by_line = |line: &str| tool_search_for_pane(Some(line), None, &|_| false);
        for yes in ["claude", "claude\r", "claude --resume 3f2a9c", "FOO=1 claude", "cd work && claude", "cd work\nclaude --continue\n", "/opt/homebrew/bin/claude --continue"] {
            assert_eq!(by_line(yes), Some((SEARCH, "true")), "{yes:?}");
        }
        // The shell of a person who types the name by hand has no line of ours; the other agents, other programs and the line of a Thread (its engine gives its adapter the word) are not asked.
        for no in ["", "codex", "gemini --resume", "cargo test", "claude-notes", "cursio acp -- claude-agent-acp"] {
            assert_eq!(by_line(no), None, "{no:?}");
        }
        let by_program = |words: &[&str]| tool_search_for_pane(None, Some(&crate::testkit::small::strings(words)), &|_| false);
        assert_eq!(by_program(&["/opt/homebrew/bin/claude", "--continue"]), Some((SEARCH, "true")));
        assert_eq!(by_program(&["/opt/homebrew/bin/codex"]), None);
        assert_eq!(tool_search_for_pane(None, None, &|_| false), None);
        // The person's own word stops it for a pane as it does for a Thread.
        assert_eq!(tool_search_for_pane(Some("claude"), None, &|name| name == SEARCH), None);
    }

    #[test]
    fn the_agents_that_the_commands_of_a_line_name_are_read_once_each_and_in_order() {
        use crate::vendors::power::agents_in;
        assert_eq!(agents_in("claude"), [VendorId::Claude]);
        assert_eq!(agents_in("cd work && codex; claude --resume 1 && codex"), [VendorId::Codex, VendorId::Claude]);
        assert!(agents_in("cargo test && ls").is_empty());
        assert!(agents_in("").is_empty());
    }

    #[test]
    fn the_environment_of_a_test_has_only_what_the_test_pinned_and_an_empty_word_is_the_persons_too() {
        let _env = pin_environment_in_test(&[]);
        assert!(!set_in_environment(SEARCH));
        let _env = pin_environment_in_test(&[(SEARCH, "")]);
        assert!(set_in_environment(SEARCH), "a word that is set and empty is theirs");
        assert!(!set_in_environment("ENABLE_TOOL_SEARCH_OTHER"));
    }
}
