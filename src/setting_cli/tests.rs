//! `cursio setting` (b3520): every setting of the file by its id. The list comes from the template and the places of its keys from the reader of the config, so these tests hold
//! it to both and to what Settings writes; the verbs are run on a file of their own, with the words they print and the exit they end with.

use super::*;
use crate::config::{Config, ThemeChoice};
use crate::config_edit::Pick;
use std::path::PathBuf;
use crate::testkit::small::{strings as words};

fn said(args: &[&str], file: &Path) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|word| word.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, file, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn file_in(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("setting-cli-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("config.toml")
}

fn entry(id: &str) -> Entry {
    lookup(id).unwrap_or_else(|| panic!("no setting {id}"))
}

/// The value a template line shows, as a person would type it after `set ID`.
fn typed_default(entry: &Entry) -> Vec<String> {
    match entry.default.parse::<Value>().unwrap() {
        Value::String(text) => vec![text.value().clone()],
        Value::Array(items) => vec![items.iter().filter_map(|item| item.as_str()).collect::<Vec<_>>().join(", ")],
        other => vec![shown(&other)],
    }
}

#[test]
fn the_template_is_the_list_and_the_reader_says_where_each_key_stands() {
    let all = entries();
    assert!(all.len() > 100, "the template names more than a hundred plain settings, and {} were found", all.len());
    let ids: Vec<String> = all.iter().map(Entry::id).collect();
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len(), "an id is one setting");
    assert_eq!((entry("chain_hints").kind, entry("chain_hints").default), (Kind::Bool, "true"));
    assert_eq!(entry("terminal.scrollback").kind, Kind::Int);
    assert_eq!(entry("theme").kind, Kind::Text);
    assert_eq!(entry("font.fallback").kind, Kind::List);
    assert_eq!(entry("font.line_height").kind, Kind::Float);
    assert_eq!((entry("terminal.scrollback").table, entry("terminal.scrollback").key), ("terminal", "scrollback"));
    // The template puts the keys that were added late under the header of the table that is last in the text (`[tools]`), and the reader reads them at the top of the file.
    assert_eq!(entry("chat_tools").table, "", "a key of the top, whatever header stands over its line in the template");
    assert_eq!(entry("search_threads_mb").table, "");
    assert!(lookup("tools.chat_tools").is_none(), "the reader does not read it there, so it is no setting there");
    assert_eq!(entry("tools.set").table, "tools", "and the one key of that table is in it");
    assert!(lookup("terminal.chain_hints").is_none() && lookup("chain_hints.x").is_none() && lookup("nonesuch").is_none() && lookup("").is_none());
    for id in &ids {
        for apart in ["machine.", "agents.", "forward.", "schedule.", "projects.", "plugin.", "profile.", "acp_agent."] {
            assert!(!id.starts_with(apart), "{id} stands in a list of tables or under a name of a person's own: that is an entry, not a setting");
        }
    }
}

#[test]
fn a_key_whose_reader_refuses_nothing_stays_in_the_table_that_the_template_puts_it_under() {
    // These readers take any value and answer one they do not know with the default and a line in the log, so asking the reader where they stand gets no answer.
    // MENDED to the new fact (his A1163d): `font.thicken` is not a line of the template any more. `font.stroke_weight` is the one key of how thick the strokes are, and its reader refuses a
    // word it does not know, so it is not one of these.
    for id in ["font.cell_width", "terminal.cursor_shape", "terminal.app_links", "terminal.web_links", "terminal.tab_title"] {
        assert_eq!(entry(id).id(), id);
    }
    // The tables that keep a key for each agent take a key of any name: a key is in one of them only when the template shows it under that header.
    for one in entries().iter().filter(|one| matches!(one.table, "model_stars" | "small_job_model")) {
        assert!(candidates().iter().any(|line| line.key == one.key && line.hint == one.table), "{} is in a table that takes any key, and the template does not put it there", one.id());
    }
    assert!(lookup("model_stars.cell_width").is_none() && lookup("cell_width").is_none());
}

#[test]
fn every_value_the_template_shows_is_taken_by_the_reader_when_it_is_set_by_id() {
    let mut refused: Vec<String> = Vec::new();
    for entry in entries() {
        let setting = match typed(entry, &typed_default(entry)) {
            Ok(setting) => setting,
            Err(words) => {
                refused.push(format!("{}: {words}", entry.id()));
                continue;
            }
        };
        match config_edit::apply(config::TEMPLATE, &[Change::Set { table: entry.table, key: entry.key, value: setting }]) {
            Ok(text) => {
                if let Err(error) = Config::parse(&text) {
                    refused.push(format!("{}: {error}", entry.id()));
                }
            }
            Err(words) => refused.push(format!("{}: {words}", entry.id())),
        }
    }
    assert!(refused.is_empty(), "the settings that the verb cannot write with the value the template shows for them:\n{}", refused.join("\n"));
}

#[test]
fn every_key_that_settings_writes_is_a_setting_by_id() {
    let picks = [
        Pick::Theme(ThemeChoice::Dark),
        Pick::FontSize(15.0),
        Pick::FontFamily("Monaco".to_string()),
        Pick::CopyOnSelect(false),
        Pick::OptionAsMeta(false),
        Pick::VisualBell(false),
        Pick::Suggest(false),
        Pick::TabMenu(false),
        Pick::HistoryAtOnce(false),
        Pick::HistoryFile("~/.cache/zsh/history".to_string()),
        Pick::Notifications(false),
        Pick::Scrollback(5000),
        Pick::SmoothScroll(true),
        Pick::Overscroll(true),
        Pick::ScrollSpeed(2.0),
        Pick::RemoteEcho(false),
        Pick::NotifyCommands(true),
        Pick::ChainHints(false),
        Pick::SearchThreads(true),
    ];
    let mut missing: Vec<String> = Vec::new();
    for pick in &picks {
        for change in pick.changes() {
            if let Change::Set { table, key, .. } = change
                && !entries().iter().any(|one| one.table == table && one.key == key)
            {
                missing.push(format!("{pick:?} writes {table}.{key}"));
            }
        }
    }
    assert!(missing.is_empty(), "a key that Settings writes and that the template does not name, so that no program can set it by id:\n{}", missing.join("\n"));
}

#[test]
fn set_writes_the_key_where_settings_writes_it_and_get_reads_it_back() {
    let file = file_in("set");
    let (code, out, err) = said(&["set", "chain_hints", "off"], &file);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(out.trim(), "chain_hints = false");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!Config::parse(&text).unwrap().chain_hints, "{text}");
    assert_eq!(text.lines().filter(|line| line.starts_with("chain_hints")).count(), 1, "{text}");
    assert_eq!(said(&["get", "chain_hints"], &file).1.trim(), "false");
    // The same value again writes nothing, and says so.
    let (code, out, _) = said(&["set", "chain_hints", "no"], &file);
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "chain_hints is already false");
    // A key of a table goes into the table, as a number where it is one, and a list of words as a list; a font name keeps its spaces.
    assert_eq!(said(&["set", "terminal.scrollback", "5000"], &file).0, 0);
    assert_eq!(said(&["set", "font.fallback", "Symbols Nerd Font", "Apple Color Emoji"], &file).0, 0);
    assert_eq!(said(&["set", "theme", "dark"], &file).0, 0);
    let config = Config::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(config.terminal.scrollback, 5000);
    assert_eq!(config.font.fallback.clone().unwrap_or_default(), ["Symbols Nerd Font", "Apple Color Emoji"]);
    assert_eq!(config.theme, ThemeChoice::Dark);
    assert!(!config.chain_hints, "what was set before is still set");
    // A key that the template puts under the wrong header is written at the top, where the reader reads it.
    assert_eq!(said(&["set", "search_threads_mb", "128"], &file).0, 0);
    assert_eq!(Config::parse(&std::fs::read_to_string(&file).unwrap()).unwrap().search_threads_mb(), 128);
}

#[test]
fn a_list_is_given_as_the_files_own_array_or_with_commas_or_one_entry_to_a_word() {
    let file = file_in("list-kind");
    let fallback = || Config::parse(&std::fs::read_to_string(&file).unwrap()).unwrap().font.fallback.unwrap_or_default();
    assert_eq!(said(&["set", "font.fallback", "[\"A B\", \"C\"]"], &file).0, 0);
    assert_eq!(fallback(), ["A B", "C"]);
    assert_eq!(said(&["set", "font.fallback", "A B, C D"], &file).0, 0);
    assert_eq!(fallback(), ["A B", "C D"]);
    assert_eq!(said(&["set", "font.fallback", "One", "Two"], &file).0, 0);
    assert_eq!(fallback(), ["One", "Two"]);
    assert_eq!(said(&["set", "font.fallback", "[1, 2]"], &file).0, 1, "a list of words has only words in it");
    assert_eq!(typed(&entry("font.fallback"), &words(&[""])).unwrap(), Setting::List(Vec::new()), "nothing is an empty list");
}

#[test]
fn a_setting_that_is_not_there_or_a_value_that_is_no_value_is_refused_and_nothing_is_written() {
    let file = file_in("refused");
    for (args, why) in [
        (&["set", "nonesuch", "1"][..], "no setting is called nonesuch"),
        (&["set", "chain_hints", "maybe"], "chain_hints takes yes or no"),
        (&["set", "terminal.scrollback", "many"], "terminal.scrollback takes a number"),
        (&["get", "scrollback"], "did you mean terminal.scrollback"),
        (&["get", "tools.chat_tools"], "did you mean chat_tools"),
        (&["reset", "nonesuch"], "no setting is called nonesuch"),
    ] {
        let (code, out, err) = said(args, &file);
        assert_eq!((code, out.as_str()), (1, ""), "{args:?}");
        assert!(err.contains(why), "{args:?}: {err}");
    }
    assert!(!file.exists(), "a refusal writes no file");
    // A number that the reader will not take for this key is the reader's word, and the file stays as it was.
    let start = "theme = \"dark\"\n";
    std::fs::write(&file, start).unwrap();
    let (code, _, err) = said(&["set", "terminal.scrollback", "-5"], &file);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("nothing was written"), "{err}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), start);
}

#[test]
fn words_that_are_no_command_are_a_mistake_of_the_line_and_end_with_two() {
    let file = file_in("usage");
    for args in [&[][..], &["frobnicate"], &["get"], &["set", "chain_hints"], &["--nonesuch", "list"], &["reset"], &["list", "--nonesuch"]] {
        let (code, out, err) = said(args, &file);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
        assert!(err.contains("cursio setting"), "{args:?}: {err}");
    }
    assert!(!file.exists());
}

#[test]
fn a_file_that_is_not_toml_is_said_and_never_written_over() {
    let file = file_in("mistake");
    let start = "this is = not [ toml\n";
    std::fs::write(&file, start).unwrap();
    for args in [&["list"][..], &["get", "chain_hints"], &["set", "chain_hints", "off"], &["reset", "chain_hints"]] {
        let (code, out, err) = said(args, &file);
        assert_eq!((code, out.as_str()), (1, ""), "{args:?}");
        assert!(err.contains("mistake"), "{args:?}: {err}");
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), start);
}

#[test]
fn reset_takes_the_key_out_and_leaves_the_rest_of_the_file() {
    let file = file_in("reset");
    std::fs::write(&file, "# mine\ntheme = \"dark\"\nchain_hints = false\n\n[terminal]\nscrollback = 5000\n").unwrap();
    let (code, out, _) = said(&["reset", "chain_hints"], &file);
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "chain_hints is back at its default, true");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("chain_hints"), "{text}");
    let config = Config::parse(&text).unwrap();
    assert!(config.chain_hints);
    assert_eq!((config.theme, config.terminal.scrollback), (ThemeChoice::Dark, 5000), "{text}");
    assert!(text.contains("# mine"), "what a person wrote around it stays: {text}");
    let (code, out, _) = said(&["reset", "chain_hints"], &file);
    assert_eq!((code, out.trim()), (0, "chain_hints was not set: it is at its default, true"));
}

#[test]
fn list_says_every_setting_with_what_it_is_now_and_the_json_says_whether_the_file_says_it() {
    let file = file_in("list");
    std::fs::write(&file, "chain_hints = false\n[terminal]\nscrollback = 5000\n").unwrap();
    let (code, out, _) = said(&["list", "chain_hints"], &file);
    assert_eq!((code, out.trim()), (0, "chain_hints  false"));
    let (code, out, _) = said(&["list", "--changed"], &file);
    assert_eq!(code, 0);
    assert_eq!(out.lines().count(), 2, "{out}");
    let (code, out, _) = said(&["list", "scrollback"], &file);
    assert_eq!(code, 0);
    let line_of = |id: &str| out.lines().find(|line| line.split_whitespace().next() == Some(id)).unwrap_or_else(|| panic!("no line for {id}: {out}"));
    assert!(line_of("terminal.scrollback").trim_end().ends_with("5000"), "{out}");
    assert!(line_of("terminal.scrollback_saved").trim_end().ends_with("(default)"), "{out}");
    let (code, out, _) = said(&["--json", "list"], &file);
    assert_eq!(code, 0);
    let all: Vec<Json> = serde_json::from_str(&out).unwrap();
    assert_eq!(all.len(), entries().len(), "all of them are listed");
    let hints = all.iter().find(|one| one["id"] == "chain_hints").unwrap();
    assert_eq!((hints["kind"].as_str(), hints["value"].as_bool(), hints["default"].as_bool(), hints["set"].as_bool()), (Some("bool"), Some(false), Some(true), Some(true)));
    let other = all.iter().find(|one| one["id"] == "terminal.scrollback_saved").unwrap();
    assert_eq!(other["set"], false, "a key that the file leaves out is not set");
    assert!(said(&["get", "terminal.scrollback", "--json"], &file).1.contains("\"value\": 5000"));
}

#[test]
fn set_with_json_says_what_was_written() {
    let file = file_in("set-json");
    let (code, out, _) = said(&["--json", "set", "terminal.scrollback", "7000"], &file);
    assert_eq!(code, 0);
    let said: Json = serde_json::from_str(&out).unwrap();
    assert_eq!((said["id"].as_str(), said["value"].as_i64(), said["set"].as_bool(), said["wrote"].as_bool()), (Some("terminal.scrollback"), Some(7000), Some(true), Some(true)));
}
