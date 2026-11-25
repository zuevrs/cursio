//! Claude Code's one-time dialog "Make auto mode your default permission mode?" and the flag that keeps what Cursio types from answering it
//! (`fix305_claude_auto_nudge_guard`): which lines that start a session are given `--settings` with the person's own mode, and which go out as they are.
//!
//! Every row stands in a home of its own (`ThrowawayHome`) with the files that it says, so nothing of whoever runs the test is read. A row begins from the state in
//! which the dialog comes (a mode other than `auto` in `settings.json`, a global config that has done its onboarding and never said it saw the dialog, no folder
//! settings) and names only what it changes.

use super::auto_nudge::{guarded, shell_safe_word};
#[cfg(windows)]
use super::auto_nudge::settings_file;
use super::forced_effort::pin_environment_in_test;
use crate::testkit::home::ThrowawayHome;
use std::fs;
use std::path::Path;

/// The flag for `mode`, as it stands on a line.
fn flag(mode: &str) -> String {
    format!(r#"--settings '{{"permissions":{{"defaultMode":"{mode}"}}}}'"#)
}

/// What a line that `flag(mode)` is on is on Windows: the same mode as the file of Cursio's own that holds it, named as one word (`original` when the data folder of the test is at a
/// path that no word can name, which gives no flag).
fn on_windows(becomes: &str, original: &str) -> String {
    let mut line = becomes.to_string();
    for mode in ["acceptEdits", "plan", "bypassPermissions", "default"] {
        if line.contains(&flag(mode)) {
            let file = crate::config::data_dir().join("claude-settings").join(format!("claude-default-mode-{mode}.json"));
            let Some(word) = shell_safe_word(&file) else { return original.to_string() };
            line = line.replace(&flag(mode), &format!("--settings {word}"));
        }
    }
    line
}

/// A `settings.json` of the person's that has `mode` (JSON text: a word with its quotes, or another kind of value) for `permissions.defaultMode`.
fn settings_with(mode: &str) -> String {
    format!(r#"{{"model":"opus","permissions":{{"allow":["Bash(ls:*)"],"defaultMode":{mode}}}}}"#)
}

/// The global config of a Claude Code that has been started a dozen times: onboarding done, the dialog never seen (the shape of the real check).
const NEW: &str = r#"{"hasCompletedOnboarding":true,"numStartups":12,"theme":"dark"}"#;
/// The same after the dialog was answered once.
const SEEN: &str = r#"{"hasCompletedOnboarding":true,"numStartups":12,"hasSeenAutoDefaultNudge":true}"#;

struct Row {
    why: &'static str,
    /// What `~/.claude/settings.json` and `~/.claude.json` hold; none: there is no such file.
    settings: Option<String>,
    config: Option<String>,
    /// The folder of the pane: files under its `.claude/`, by name. None: the pane has no folder of its own.
    folder: Option<Vec<(&'static str, String)>>,
    /// The pane starts in the person's home itself.
    folder_is_home: bool,
    /// A folder that `CLAUDE_CONFIG_DIR` names, with the two files that it holds (`settings.json` and `.claude.json`). None: the variable is not set.
    named: Option<(Option<String>, Option<String>)>,
    line: &'static str,
    /// The line that goes out; none: it goes out as it is.
    becomes: Option<String>,
}

fn row(why: &'static str, line: &'static str) -> Row {
    Row {
        why,
        settings: Some(settings_with(r#""acceptEdits""#)),
        config: Some(NEW.to_string()),
        folder: None,
        folder_is_home: false,
        named: None,
        line,
        becomes: None,
    }
}

impl Row {
    fn settings(mut self, text: &str) -> Row {
        self.settings = Some(text.to_string());
        self
    }

    fn mode(self, mode: &str) -> Row {
        self.settings(&settings_with(mode))
    }

    fn no_settings(mut self) -> Row {
        self.settings = None;
        self
    }

    fn config(mut self, text: &str) -> Row {
        self.config = Some(text.to_string());
        self
    }

    fn no_config(mut self) -> Row {
        self.config = None;
        self
    }

    /// The pane starts in a folder that has these files under `.claude/` (none: it has no settings of its own).
    fn folder(mut self, files: &[(&'static str, &str)]) -> Row {
        self.folder = Some(files.iter().map(|(name, text)| (*name, text.to_string())).collect());
        self
    }

    fn in_home(mut self) -> Row {
        self.folder_is_home = true;
        self
    }

    fn named(mut self, settings: Option<&str>, config: Option<&str>) -> Row {
        self.named = Some((settings.map(str::to_string), config.map(str::to_string)));
        self
    }

    fn goes(mut self, line: String) -> Row {
        self.becomes = Some(line);
        self
    }

    /// The line that this row's pane is typed.
    fn typed(&self) -> String {
        let home = ThrowawayHome::new("auto-nudge");
        let put = |path: &Path, text: &str| {
            fs::create_dir_all(path.parent().expect("a file has a folder")).expect("a folder for the test's file");
            fs::write(path, text).expect("a file of the test's own");
        };
        if let Some(text) = &self.settings {
            put(&home.path().join(".claude/settings.json"), text);
        }
        if let Some(text) = &self.config {
            put(&home.path().join(".claude.json"), text);
        }
        let named = home.path().join("named-config");
        let mut environment = Vec::new();
        if let Some((settings, config)) = &self.named {
            fs::create_dir_all(&named).expect("the named folder");
            if let Some(text) = settings {
                put(&named.join("settings.json"), text);
            }
            if let Some(text) = config {
                put(&named.join(".claude.json"), text);
            }
            environment.push(("CLAUDE_CONFIG_DIR", named.to_str().expect("a path that is text")));
        }
        let _environment = pin_environment_in_test(&environment);
        let work = home.path().join("work");
        let folder = if self.folder_is_home {
            Some(home.path().to_string_lossy().into_owned())
        } else {
            self.folder.as_ref().map(|files| {
                fs::create_dir_all(&work).expect("the pane's folder");
                for (name, text) in files {
                    put(&work.join(".claude").join(name), text);
                }
                work.to_string_lossy().into_owned()
            })
        };
        guarded(self.line.to_string(), folder.as_deref())
    }
}

#[test]
fn a_claude_start_is_given_the_persons_own_mode_in_a_flag_only_where_the_dialog_could_come_and_every_other_line_goes_out_as_it_is() {
    let accept = flag("acceptEdits");
    let rows = vec![
        // What the person's files say.
        row("the person's settings set no mode", "claude\r").settings(r#"{"model":"opus","permissions":{"allow":["Bash(ls:*)"]}}"#),
        row("there is no settings file", "claude\r").no_settings(),
        row("acceptEdits and a config that never saw the dialog: the bare start", "claude\r").goes(format!("claude {accept}\r")),
        row("the flag stands right after the program, before the picks and the session", "claude --model opus --effort xhigh --resume abc-1\r")
            .goes(format!("claude {accept} --model opus --effort xhigh --resume abc-1\r")),
        row("a prompt on the line is a prompt, whatever its words", "claude 'update the docs'\r").goes(format!("claude {accept} 'update the docs'\r")),
        row("a line with no end of line (a split's input) is the same", "claude --continue").goes(format!("claude {accept} --continue")),
        row("a path to the program is the program", "/usr/local/bin/claude --continue\r").goes(format!("/usr/local/bin/claude {accept} --continue\r")),
        row("a variable before the program stays before it", "FOO=1 claude --resume abc-1\r").goes(format!("FOO=1 claude {accept} --resume abc-1\r")),
        row("plan is the person's own mode and goes as it is", "claude\r").mode(r#""plan""#).goes(format!("claude {}\r", flag("plan"))),
        row("so is bypassPermissions", "claude\r").mode(r#""bypassPermissions""#).goes(format!("claude {}\r", flag("bypassPermissions"))),
        row("so is default", "claude\r").mode(r#""default""#).goes(format!("claude {}\r", flag("default"))),
        row("auto is no mode to hold: the dialog is not asked of a person who has it", "claude\r").mode(r#""auto""#),
        row("a mode that is not a plain word is none", "claude\r").mode(r#""accept Edits""#),
        row("not even one that would end the quotes", "claude\r").mode(r#""a'; reboot; '""#),
        row("an empty mode", "claude\r").mode(r#""""#),
        row("a mode that is no word", "claude\r").mode("3"),
        // What the global config says.
        row("the dialog was seen", "claude\r").config(SEEN),
        row("it said it was not", "claude\r").config(r#"{"hasCompletedOnboarding":true,"hasSeenAutoDefaultNudge":false}"#).goes(format!("claude {accept}\r")),
        row("a config with no onboarding in it still says the dialog was not seen", "claude\r").config("{}").goes(format!("claude {accept}\r")),
        row("there is no global config: the agent was never started, and no dialog comes", "claude\r").no_config(),
        row("a settings file that is no JSON gives no flag", "claude\r").settings("not json"),
        row("nor does a settings file that is not an object", "claude\r").settings("[1,2]"),
        row("a global config that is no JSON gives none", "claude\r").config("{not json"),
        // What the line says.
        row("its own --settings is the person's", "claude --settings /tmp/own.json --resume abc-1\r"),
        row("its own --settings with an equals sign", "claude --settings={\"model\":\"x\"}\r"),
        row("its own --permission-mode outranks the file already", "claude --permission-mode plan\r"),
        row("with an equals sign", "claude --permission-mode=plan --resume abc-1\r"),
        row("--dangerously-skip-permissions is a mode of its own", "claude --dangerously-skip-permissions\r"),
        row("--setting-sources says which files count, and the flag would add one more", "claude --setting-sources project\r"),
        row("--restricted ignores the person's files", "claude --restricted\r"),
        row("--safe-mode ignores them too", "claude --safe-mode\r"),
        row("a print is no session to sit at", "claude -p 'hello'\r"),
        row("nor is --print", "claude --print 'hello'\r"),
        row("a command of the program that is not a session: mcp", "claude mcp list\r"),
        row("doctor", "claude doctor\r"),
        row("update", "claude update\r"),
        row("auth", "claude auth login\r"),
        row("a line that is more than one command", "cd src && claude\r"),
        row("a line with a pipe", "claude | tee out.txt\r"),
        row("a line that runs the program through another", "env FOO=1 claude\r"),
        row("a folder for the agent's files named by the line itself is not read here", "CLAUDE_CONFIG_DIR=/tmp/elsewhere claude\r"),
        row("a Thread (the adapter asks no such thing)", "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp@0.112.0\r"),
        row("another agent", "codex resume abc-1\r"),
        row("a program that only has the name in it", "my-claude --resume abc-1\r"),
        row("a shell", "zsh\r"),
        // What the folder says: a flag outranks a project's own settings, so a folder that sets a mode keeps it, and the dialog is not asked there anyway.
        row("the folder has settings that set no mode", "claude\r").folder(&[("settings.json", r#"{"permissions":{"allow":["Bash(ls:*)"]}}"#)]).goes(format!("claude {accept}\r")),
        row("the folder has none", "claude\r").folder(&[]).goes(format!("claude {accept}\r")),
        row("the folder's settings set a mode", "claude\r").folder(&[("settings.json", r#"{"permissions":{"defaultMode":"plan"}}"#)]),
        row("the folder's local settings set one", "claude\r").folder(&[("settings.local.json", r#"{"permissions":{"defaultMode":"acceptEdits"}}"#)]),
        row("the folder's settings cannot be read", "claude\r").folder(&[("settings.json", "not json")]),
        row("the pane starts in the home, where `.claude/settings.json` is the person's own file and no project's", "claude\r").in_home().goes(format!("claude {accept}\r")),
        // Where the agent keeps its files: the folder that the environment names, and nothing of the home.
        row("a named folder is the one that is read: its mode", "claude\r").named(Some(&settings_with(r#""plan""#)), Some(NEW)).goes(format!("claude {}\r", flag("plan"))),
        row("its config says the dialog was seen, whatever the home's says", "claude\r").named(Some(&settings_with(r#""plan""#)), Some(SEEN)),
        row("it has no settings, whatever the home's say", "claude\r").named(None, Some(NEW)),
        row("it has no config, whatever the home's says", "claude\r").named(Some(&settings_with(r#""plan""#)), None),
        row("a named folder whose files cannot be read", "claude\r").named(Some("not json"), Some(NEW)),
        row("the folder's settings are not the named folder's own", "claude\r")
            .named(Some(&settings_with(r#""plan""#)), Some(NEW))
            .folder(&[("settings.json", r#"{"permissions":{"defaultMode":"acceptEdits"}}"#)]),
    ];
    for row in rows {
        let line = row.typed();
        // MENDED to the new fact (b2819): a Windows shell reads the quotes of the inline flag another way than a POSIX shell, and `guarded` added none there, so every line went out as it
        // was. It adds the flag there too, with the same mode in a settings file of Cursio's own that the flag names.
        let wanted = match (&row.becomes, cfg!(windows)) {
            (None, _) => row.line.to_string(),
            (Some(becomes), false) => becomes.clone(),
            (Some(becomes), true) => on_windows(becomes, row.line),
        };
        assert_eq!(line, wanted, "{}", row.why);
    }
}

#[test]
fn a_line_that_was_given_the_flag_is_not_given_it_again() {
    let home = ThrowawayHome::new("auto-nudge-twice");
    fs::create_dir_all(home.path().join(".claude")).unwrap();
    fs::write(home.path().join(".claude/settings.json"), settings_with(r#""acceptEdits""#)).unwrap();
    fs::write(home.path().join(".claude.json"), NEW).unwrap();
    let _environment = pin_environment_in_test(&[]);
    let once = guarded("claude --resume abc-1\r".to_string(), None);
    // On Windows the flag names the file of Cursio's own that holds the mode (b2819: the line went out as it was there).
    let with_flag = format!("claude {} --resume abc-1\r", flag("acceptEdits"));
    let wanted = if cfg!(windows) { on_windows(&with_flag, "claude --resume abc-1\r") } else { with_flag };
    assert_eq!(once, wanted);
    assert_eq!(guarded(once.clone(), None), once, "the same line again is the same line");
}

/// A path is ONE word for every shell that a pane may run or it is none: bare when every sign is plain, in double quotes when it has spaces as well, with slashes for backslashes
/// (a bare backslash is an escape to a POSIX shell); a sign that PowerShell, cmd or a POSIX shell reads for itself gives no word, and so no flag.
#[test]
fn a_path_is_one_word_that_every_shell_reads_as_it_stands_or_it_is_none() {
    let word = |path: &str| shell_safe_word(Path::new(path));
    assert_eq!(word(r"C:\Users\anna\AppData\Local\cursio\claude-settings\a.json").as_deref(), Some("C:/Users/anna/AppData/Local/cursio/claude-settings/a.json"));
    assert_eq!(word(r"C:\Users\Anna Smith\AppData\Local\cursio\a.json").as_deref(), Some(r#""C:/Users/Anna Smith/AppData/Local/cursio/a.json""#));
    assert_eq!(word(r"C:\Users\ANNSMI~1\AppData\Local\Temp\a.json").as_deref(), Some("C:/Users/ANNSMI~1/AppData/Local/Temp/a.json"), "a short name has a tilde in the middle of it");
    assert_eq!(word("C:/Users/\u{418}\u{432}\u{430}\u{43d}/a.json").as_deref(), Some("C:/Users/\u{418}\u{432}\u{430}\u{43d}/a.json"), "letters of any alphabet are plain");
    assert_eq!(word("/home/me/.local/share/cursio/a.json").as_deref(), Some("/home/me/.local/share/cursio/a.json"));
    assert_eq!(word(r"C:\Users\anna_smith\AppData\Local\cursio\claude_settings\a_b.json").as_deref(), Some("C:/Users/anna_smith/AppData/Local/cursio/claude_settings/a_b.json"), "an underscore is plain");
    for read_for_itself in ["$", "`", "%", "!", "'", "\"", "&", ";", "(", ")", "^", ",", "|", "<", ">", "{", "$(", "*", "?", "#", "@", "=", "\t", "\n"] {
        let path = format!(r"C:\Users\an{read_for_itself}na\AppData\Local\cursio\a.json");
        assert_eq!(word(&path), None, "{path:?}");
    }
    assert_eq!(word(""), None, "no path is no word");
}

/// On Windows the flag names a file of Cursio's own with the mode in it; the person's own files are not written, and a file that was changed since is made right again. (A mode that no
/// other test uses: the data folder of the tests is one for all of them, and they run side by side.)
#[cfg(windows)]
#[test]
fn on_windows_the_flag_names_a_file_of_cursio_that_holds_the_mode_and_nothing_of_the_persons_is_written() {
    let home = ThrowawayHome::new("auto-nudge-file");
    let settings = home.path().join(".claude/settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let mine = settings_with(r#""dontAsk""#);
    fs::write(&settings, &mine).unwrap();
    fs::write(home.path().join(".claude.json"), NEW).unwrap();
    let _environment = pin_environment_in_test(&[]);
    let file = settings_file("dontAsk").expect("the data folder of a test can be written");
    let _ = fs::remove_file(&file);
    let word = shell_safe_word(&file).expect("the data folder of the test is at a path that one word names");
    let line = guarded("claude --resume abc-1\r".to_string(), None);
    assert_eq!(line, format!("claude --settings {word} --resume abc-1\r"));
    assert!(!line.contains('\''), "no single quote: cmd has none");
    let text = "{\"permissions\":{\"defaultMode\":\"dontAsk\"}}\n";
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    assert_eq!(fs::read_to_string(&settings).unwrap(), mine, "the person's own settings are not written");
    assert_eq!(fs::read_to_string(home.path().join(".claude.json")).unwrap(), NEW, "nor is the global config");
    // What someone changed in it is made right at the next start, so that the flag always means the mode that was asked for.
    fs::write(&file, "{}").unwrap();
    assert_eq!(guarded("claude\r".to_string(), None), format!("claude --settings {word}\r"));
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    // A line that is not given the flag makes no file.
    let _ = fs::remove_file(&file);
    assert_eq!(guarded("codex resume abc-1\r".to_string(), None), "codex resume abc-1\r");
    assert!(!file.exists());
}