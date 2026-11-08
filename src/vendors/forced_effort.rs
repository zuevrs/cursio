//! A level of effort that the agent's own settings force on every session, whatever a Thread or a flag asks (`build176_switch_keeps_the_picks`, s3; A635 and A636).
//!
//! Claude Code reads `CLAUDE_CODE_EFFORT_LEVEL` from its environment and from the `env` object of its settings files, and that level outranks the one picked in a
//! session and the `--effort` flag (Anthropic's order: the variable, the level picked in the session, the flag, the settings' own, the model's default). A person who has
//! the variable set moves the slider of a Thread, the agent goes on at the same level, and its own screen says another one than the Thread: the owner set `xhigh`, pressed
//! `Show Terminal`, read `max` there and found the Thread reset on the way back. A card that knows such a setting names it here, and the Thread says what is so
//! (`chat_options::footer_in`: the levels give way to one line that names the level and where it is set) instead of offering a choice that does nothing.
//!
//! Only the one level word is read out of a file. Nothing else of it is kept, shown, or written, and never a key: the `env` of a settings file holds the person's own.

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
    /// The door that the agent's adapter has for a level that is told when a session is opened, where it has one: a Thread's pick then outranks the level that is forced.
    pub door: Option<LevelDoor>,
    /// The flag with which the agent's own screen takes a settings document on its command line (Claude's `--settings`), whose `env` is the flag layer: it outranks the person's files, which
    /// the level's own flag does not. Where they force a level the pick is told in that document under `key` (`TerminalPicks::words_in`); None: the card's flag for the level is all there is.
    pub settings_flag: Option<&'static str>,
}

/// The door that an adapter has for the level of a session (`build196_claude_pick_beats_forced`). The requests that open a session or go back to one (`session/new`, `load`, `resume`,
/// `fork`) carry the agent's own settings in their `_meta`, and the settings of that layer outrank the person's file and every other way to say a level; an adapter that reads them starts
/// its program again, with the history kept, when a session that is asked for again has other ones (`.par/ref/claude_effort/`). The card says which adapter, from which version of it, and
/// where in `_meta` the settings stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelDoor {
    /// A word of the adapter's own name, as `initialize` says it in `agentInfo.name` (`claude-agent-acp`).
    pub adapter: &'static str,
    /// The first version of the adapter that reads the settings of `_meta` (`0.99.0`). An older one is sent none.
    pub since: &'static str,
    /// The keys, from `_meta` down, to the object that holds the environment that the agent's program is started with (`claudeCode`, `options`, `settings`, `env`).
    pub env_at: &'static [&'static str],
    /// The choice of the adapter's levels that is no level of the person's (`default`), and the word that the key takes for no level at all (`unset`): a pick of that choice is told as it.
    pub own_choice: &'static str,
    pub no_level: &'static str,
}

impl LevelDoor {
    /// Whether the adapter that said `name` and `version` of itself in `initialize` has the door. A version that does not read as numbers shuts it: where in doubt nothing is told.
    pub fn opens_for(&self, name: &str, version: &str) -> bool {
        name.contains(self.adapter) && matches!((version_of(version), version_of(self.since)), (Some(have), Some(first)) if have >= first)
    }

    /// The `_meta` that tells `level` (in the words of `key`) through the door.
    pub fn meta(&self, key: &str, level: &str) -> serde_json::Value {
        let mut inner = serde_json::Value::Object(serde_json::Map::from_iter([(key.to_string(), serde_json::Value::String(level.to_string()))]));
        for step in self.env_at.iter().rev() {
            inner = serde_json::Value::Object(serde_json::Map::from_iter([((*step).to_string(), inner)]));
        }
        inner
    }

    /// The word that the key is told for the choice `value` of the adapter's levels: the agent's own choice is no level.
    pub fn word_for<'a>(&'a self, value: &'a str) -> &'a str {
        if value.eq_ignore_ascii_case(self.own_choice) { self.no_level } else { value }
    }

    /// The choice of the adapter's levels that a word of the key stands for: no level is the agent's own choice.
    pub fn choice_for<'a>(&'a self, word: &'a str) -> &'a str {
        if word.eq_ignore_ascii_case(self.no_level) { self.own_choice } else { word }
    }
}

/// A version as three numbers (`0.99.0`; a part that has more than its digits, as `1-beta`, is read up to them, and a missing one is 0), or none where a part has no digits.
fn version_of(text: &str) -> Option<[u64; 3]> {
    let mut parts = text.trim().trim_start_matches('v').split('.');
    let mut version = [0u64; 3];
    for slot in &mut version {
        let digits: String = parts.next().unwrap_or("0").chars().take_while(char::is_ascii_digit).collect();
        *slot = digits.parse().ok()?;
    }
    Some(version)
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
    /// What the line under the level's name says: where it is set, and by which key.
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
            .unwrap_or_else(|| crate::procinfo::home().unwrap_or_default().join(default_home_rel));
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

/// The word that `key` has in the `env` object of the settings file `path`: none where there is no such file, it is no JSON, or it has no such key as a word. The
/// file is read for that one value and nothing else is kept of it.
fn env_word_of(path: &Path, key: &str) -> Option<String> {
    // A settings file is a few hundred bytes; one that is not is none of the agent's.
    if std::fs::metadata(path).ok()?.len() > MOST_FILE {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    json.get("env")?.get(key)?.as_str().map(str::to_string)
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
fn environment(name: &str) -> Option<String> {
    #[cfg(test)]
    {
        TEST_ENVIRONMENT.with(|slot| slot.borrow().clone()).unwrap_or_default().into_iter().find(|(key, _)| key == name).map(|(_, value)| value)
    }
    #[cfg(not(test))]
    {
        std::env::var(name).ok()
    }
}

#[cfg(test)]
thread_local! {
    /// The environment of ONE test thread while an `EnvPin` is held (none: the process's own).
    static TEST_ENVIRONMENT: RefCell<Option<Vec<(String, String)>>> = const { RefCell::new(None) };
}

/// Holds the environment that `forced_effort_of` reads, on ONE test thread, at exactly `pairs`, and puts back what it was when it is dropped, also when the test
/// panics. The environment of the process is one for every test that runs at the same time, so a test takes this and never `set_var`.
#[cfg(test)]
pub(crate) struct EnvPin {
    prev: Option<Vec<(String, String)>>,
}

#[cfg(test)]
impl Drop for EnvPin {
    fn drop(&mut self) {
        let prev = self.prev.take();
        TEST_ENVIRONMENT.with(|slot| *slot.borrow_mut() = prev);
    }
}

#[cfg(test)]
pub(crate) fn pin_environment_in_test(pairs: &[(&str, &str)]) -> EnvPin {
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
}
