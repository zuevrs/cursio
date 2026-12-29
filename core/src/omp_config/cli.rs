//! `cursio omp-config`: read, set and reset the settings of `omp` from the command line.
//!
//! Works here or on another computer (`--machine NAME`), and for a specific account profile
//! folder (`--profile DIR`, passed as `PI_CODING_AGENT_DIR`). With `--json`, prints one line
//! of JSON (`{"ok":true,...}` on exit 0, `{"ok":false,"error":{"kind":...},"message":...}` on
//! exit 1, or `"kind":"usage"` on exit 2).

use super::*;
use serde_json::{Map, Value};

pub const USAGE: &str = "\
usage: cursio omp-config [--machine NAME] [--profile DIR] [--json] VERB ...

  list [--tab TAB]            all visible settings (or one tab's), joined from `omp config list`
  get ID                      one setting's current value, kind and description
  set ID VALUE...             validate and set a scalar setting (`boolean`, `number`, choice, `string`)
  reset ID                    reset a setting to omp's default

--profile DIR sets PI_CODING_AGENT_DIR so omp reads and writes that profile's config.yml;
--machine NAME runs the command on another computer over ssh; --json prints one line of JSON.
";

#[derive(Debug)]
enum Told {
    Usage(String),
    Failed(Error),
}

impl From<Error> for Told {
    fn from(error: Error) -> Self {
        Told::Failed(error)
    }
}

struct Said {
    json: Value,
    text: String,
}

struct Line {
    words: Vec<String>,
    literal: Vec<String>,
}

impl Line {
    fn new(args: &[String]) -> Self {
        let cut = args.iter().position(|arg| arg == "--").unwrap_or(args.len());
        Line {
            words: args[..cut].to_vec(),
            literal: args.get(cut + 1..).unwrap_or(&[]).to_vec(),
        }
    }

    fn flag(&mut self, name: &str) -> bool {
        let before = self.words.len();
        self.words.retain(|word| word != name);
        self.words.len() != before
    }

    fn values(&mut self, name: &str) -> Result<Vec<String>, Told> {
        let mut found = Vec::new();
        let joined = format!("{name}=");
        while let Some(at) = self
            .words
            .iter()
            .position(|word| word == name || word.starts_with(&joined))
        {
            let word = self.words.remove(at);
            match word.strip_prefix(&joined) {
                Some(value) => found.push(value.to_string()),
                None if at < self.words.len() => found.push(self.words.remove(at)),
                None => return Err(Told::Usage(format!("{name} needs a value"))),
            }
        }
        Ok(found)
    }

    fn value(&mut self, name: &str) -> Result<Option<String>, Told> {
        Ok(self.values(name)?.pop())
    }

    fn rest(self) -> Result<Vec<String>, Told> {
        if let Some(word) = self
            .words
            .iter()
            .find(|word| word.starts_with('-') && word.len() > 1)
        {
            return Err(Told::Usage(format!("not an option of this: {word}")));
        }
        Ok(self.words.into_iter().chain(self.literal).collect())
    }
}

fn format_value(value: Option<&Value>, redacted: bool) -> String {
    if redacted {
        return "********".to_string();
    }
    match value {
        None | Some(Value::Null) => "undefined".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

fn format_list_text(settings: &[Setting]) -> String {
    let mut out = String::new();
    let mut current_tab = "";
    for setting in settings {
        if setting.tab != current_tab {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&format!("[{}]\n", setting.tab));
            current_tab = &setting.tab;
        }
        out.push_str(&format!(
            "  {} = {}\n",
            setting.id,
            format_value(setting.value.as_ref(), setting.redacted)
        ));
    }
    out
}

fn execute_with(runner: &dyn Runner, mut line: Line) -> Result<Said, Told> {
    let tab_filter = line.value("--tab")?;
    let words = line.rest()?;
    let Some((verb, rest)) = words.split_first() else {
        return Err(Told::Usage(
            "name a verb: list, get, set or reset".to_string(),
        ));
    };

    match verb.as_str() {
        "list" => {
            if !rest.is_empty() {
                return Err(Told::Usage("list takes no arguments (use --tab TAB)".to_string()));
            }
            let mut parsed = list(runner)?;
            if let Some(tab) = tab_filter {
                parsed.settings.retain(|s| s.tab == tab);
            }
            let text = format_list_text(&parsed.settings);
            let mut body = Map::new();
            body.insert("ok".into(), Value::Bool(true));
            body.insert(
                "settings".into(),
                serde_json::to_value(&parsed.settings).unwrap_or(Value::Array(Vec::new())),
            );
            body.insert("skipped".into(), Value::from(parsed.skipped));
            Ok(Said {
                json: Value::Object(body),
                text,
            })
        }
        "get" => {
            if tab_filter.is_some() {
                return Err(Told::Usage("--tab is only for list".to_string()));
            }
            let [id] = rest else {
                return Err(Told::Usage("get needs one setting ID".to_string()));
            };
            let got = get(runner, id)?;
            let text = format!(
                "{} = {}\n",
                got.key,
                format_value(got.value.as_ref(), got.redacted)
            );
            let mut body = Map::new();
            body.insert("ok".into(), Value::Bool(true));
            body.insert("setting".into(), serde_json::to_value(&got).unwrap_or(Value::Null));
            Ok(Said {
                json: Value::Object(body),
                text,
            })
        }
        "set" => {
            if tab_filter.is_some() {
                return Err(Told::Usage("--tab is only for list".to_string()));
            }
            let Some((id, value_words)) = rest.split_first() else {
                return Err(Told::Usage("set needs a setting ID and a value".to_string()));
            };
            if value_words.is_empty() {
                return Err(Told::Usage(format!("set {id} needs a value")));
            }
            let value_text = value_words.join(" ");
            let parsed = list(runner)?;
            let setting = parsed
                .settings
                .into_iter()
                .find(|s| s.id == *id)
                .unwrap_or(Setting {
                    id: id.clone(),
                    tab: String::new(),
                    kind: Kind::Text,
                    value: Some(Value::String(String::new())),
                    redacted: false,
                    description: String::new(),
                });
            let saved = set(runner, &setting, &value_text)?;
            let mut text = format!("{} = {}\n", id, format_value(saved.value.as_ref(), false));
            if let Some(layer) = &saved.overridden_by {
                text.push_str(&format!("(currently overridden by {layer})\n"));
            }
            let mut body = Map::new();
            body.insert("ok".into(), Value::Bool(true));
            body.insert("key".into(), Value::String(id.clone()));
            if let Some(val) = &saved.value {
                body.insert("value".into(), val.clone());
            }
            if let Some(layer) = &saved.overridden_by {
                body.insert("overridden_by".into(), Value::String(layer.clone()));
            }
            Ok(Said {
                json: Value::Object(body),
                text,
            })
        }
        "reset" => {
            if tab_filter.is_some() {
                return Err(Told::Usage("--tab is only for list".to_string()));
            }
            let [id] = rest else {
                return Err(Told::Usage("reset needs one setting ID".to_string()));
            };
            let saved = reset(runner, id)?;
            let text = format!("{} = {}\n", id, format_value(saved.value.as_ref(), saved.value.is_none()));
            let mut body = Map::new();
            body.insert("ok".into(), Value::Bool(true));
            body.insert("key".into(), Value::String(id.clone()));
            if let Some(val) = &saved.value {
                body.insert("value".into(), val.clone());
            }
            Ok(Said {
                json: Value::Object(body),
                text,
            })
        }
        other => Err(Told::Usage(format!("not something to do: {other}"))),
    }
}

fn execute(args: &[String]) -> Result<Said, Told> {
    let mut line = Line::new(args);
    let _ = line.flag("--json");
    let machine_name = line.value("--machine")?;
    let profile = line.value("--profile")?;

    let mut env = Vec::new();
    if let Some(dir) = profile {
        let trimmed = dir.trim();
        if trimmed.is_empty() {
            return Err(Told::Usage("--profile needs a directory".to_string()));
        }
        env.push(("PI_CODING_AGENT_DIR".to_string(), trimmed.to_string()));
    }

    if let Some(name) = machine_name {
        let (config, _) = crate::config::Config::load();
        let machine = crate::control::find_machine(&config, &name).map_err(Told::Usage)?;
        let runner = Remote::new(machine, env);
        execute_with(&runner, line)
    } else {
        let runner = Local::new(env);
        execute_with(&runner, line)
    }
}

/// Runs the CLI logic and returns `(exit_code, stdout, stderr)`.
pub fn answer(args: &[String]) -> (i32, String, String) {
    let json = args
        .iter()
        .take_while(|arg| *arg != "--")
        .any(|arg| arg == "--json");
    if args
        .first()
        .is_some_and(|arg| matches!(arg.as_str(), "help" | "-h"))
        || args.iter().take_while(|arg| *arg != "--").any(|arg| arg == "--help")
    {
        return (0, USAGE.to_string(), String::new());
    }
    match execute(args) {
        Ok(said) if json => (0, format!("{}\n", said.json), String::new()),
        Ok(said) => (0, said.text, String::new()),
        Err(Told::Failed(error)) if json => {
            let body = serde_json::json!({
                "ok": false,
                "error": { "kind": error.kind() },
                "message": error.message(),
            });
            (1, format!("{body}\n"), String::new())
        }
        Err(Told::Failed(error)) => (1, String::new(), format!("cursio omp-config: {error}\n")),
        Err(Told::Usage(message)) if json => {
            let body = serde_json::json!({
                "ok": false,
                "error": { "kind": "usage" },
                "message": message,
            });
            (2, format!("{body}\n"), String::new())
        }
        Err(Told::Usage(message)) => (
            2,
            String::new(),
            format!("cursio omp-config: {message}\n\n{USAGE}"),
        ),
    }
}

/// Entry point for `cursio omp-config ...`.
pub fn command(args: &[String]) -> i32 {
    let (code, out, err) = answer(args);
    print!("{out}");
    eprint!("{err}");
    code
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::super::tests::StandIn;
    #[cfg(unix)]
    use super::*;

    #[cfg(unix)]
    fn words(slice: &[&str]) -> Vec<String> {
        slice.iter().map(|s| (*s).to_string()).collect()
    }

    #[cfg(unix)]
    fn run_cli_with_stand_in(stand_in: &StandIn, profile: Option<&str>, cli_words: &[&str]) -> (i32, String, String) {
        let mut line = Line::new(&words(cli_words));
        let json = line.flag("--json");
        let _ = line.value("--profile");
        let mut env = Vec::new();
        if let Some(dir) = profile {
            env.push(("PI_CODING_AGENT_DIR".to_string(), dir.to_string()));
        }
        let runner = Local::with_program(&stand_in.bin, env);
        match execute_with(&runner, line) {
            Ok(said) if json => (0, format!("{}\n", said.json), String::new()),
            Ok(said) => (0, said.text, String::new()),
            Err(Told::Failed(error)) if json => {
                let body = serde_json::json!({
                    "ok": false,
                    "error": { "kind": error.kind() },
                    "message": error.message(),
                });
                (1, format!("{body}\n"), String::new())
            }
            Err(Told::Failed(error)) => (1, String::new(), format!("cursio omp-config: {error}\n")),
            Err(Told::Usage(message)) if json => {
                let body = serde_json::json!({
                    "ok": false,
                    "error": { "kind": "usage" },
                    "message": message,
                });
                (2, format!("{body}\n"), String::new())
            }
            Err(Told::Usage(message)) => (2, String::new(), format!("cursio omp-config: {message}\n\n{USAGE}")),
        }
    }

    #[cfg(unix)]
    #[test]
    fn cli_end_to_end_json_and_human_with_stand_in() {
        let stand_in = StandIn::new("cli");

        let (code, out, err) = run_cli_with_stand_in(&stand_in, Some("/tmp/prof-a"), &["--json", "list", "--tab", "appearance"]);
        assert_eq!(code, 0, "{err}");
        let v: Value = serde_json::from_str(&out).expect("json");
        assert_eq!(v["ok"], Value::Bool(true));
        assert_eq!(v["skipped"], Value::from(1));
        assert_eq!(v["settings"].as_array().unwrap().len(), 6);
        assert_eq!(
            std::fs::read_to_string(&stand_in.env_file).unwrap(),
            "/tmp/prof-a"
        );

        let (code, out, _) = run_cli_with_stand_in(&stand_in, None, &["list", "--tab", "tasks"]);
        assert_eq!(code, 0);
        assert!(out.contains("[tasks]\n  todo.enabled = true\n"), "{out}");

        let (code, out, _) = run_cli_with_stand_in(&stand_in, None, &["--json", "set", "colorBlindMode", "true"]);
        assert_eq!(code, 0);
        let v: Value = serde_json::from_str(&out).expect("json");
        assert_eq!(v["ok"], Value::Bool(true));
        assert_eq!(v["value"], Value::Bool(true));
        assert_eq!(v["overridden_by"], Value::String("project".into()));

        let (code, out, _) = run_cli_with_stand_in(&stand_in, None, &["--json", "set", "symbolPreset", "nonsense"]);
        assert_eq!(code, 1);
        let v: Value = serde_json::from_str(&out).expect("json");
        assert_eq!(v["ok"], Value::Bool(false));
        assert_eq!(v["error"]["kind"], Value::String("invalid".into()));

        let (code, out, _) = run_cli_with_stand_in(&stand_in, None, &["--json", " get_bad "]);
        assert_eq!(code, 2);
        let v: Value = serde_json::from_str(&out).expect("json");
        assert_eq!(v["error"]["kind"], Value::String("usage".into()));
    }
}

#[cfg(test)]
mod double_dash_tests;
