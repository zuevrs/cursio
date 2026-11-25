//! The fourth pass of `night_restore_old_state`, for `config.toml`: the keys that went and the one that changed its meaning since
//! `restore_config3_tests` (`agent_page`, `padding`), and every key of the settings given a word of a newer build, or a word of the wrong
//! kind: it costs that key, and what else the file says is used.

use super::*;

/// The file of the build that had the page of one agent in Settings, Agents: it has `agent_page`, which a later build took away.
const AGENT_PAGE: &str = include_str!("fixtures/config_258e7533.toml");
/// The file of the builds before the room round a pane's text was two numbers: `padding` is the room.
const OLDER_PADDING: &str = include_str!("fixtures/config_04b70b32.toml");

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-restore-config4-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `text` as the config file of a folder of its own, loaded as the window loads it.
fn load(name: &str, text: &str) -> (Config, Option<String>) {
    let dir = folder(name);
    let path = dir.join("config.toml");
    std::fs::write(&path, text).unwrap();
    let loaded = Config::load_from(&path);
    let _ = std::fs::remove_dir_all(dir);
    loaded
}

#[test]
fn the_key_that_a_later_build_took_away_is_read_as_no_key_and_the_rest_of_the_file_is_used() {
    for (what, text) in [("as it is", AGENT_PAGE.to_string()), ("with the line ends of Windows", AGENT_PAGE.replace('\n', "\r\n"))] {
        let (config, problem) = load("agent-page", &text);
        assert_eq!(problem, None, "{what}: a key that is gone was told as a mistake");
        assert_eq!((config.check_updates, config.language, config.terminal.scrollback), (Some(true), Language::Ru, 5000), "{what}");
        assert_eq!((config.notifications.banner_buttons, config.machines.len()), (false, 1), "{what}");
    }
    // The key is the same word of the same kind that the build had, and a word of another kind for a key that is not read is no mistake either.
    for word in ["\"on\"", "7", "[1, 2]"] {
        let (config, problem) = load("agent-page-word", &AGENT_PAGE.replace("agent_page = true", &format!("agent_page = {word}")));
        assert_eq!(problem, None, "agent_page = {word}");
        assert_eq!(config.check_updates, Some(true), "agent_page = {word}");
    }
}

#[test]
fn the_older_padding_keeps_what_that_key_always_gave_and_the_two_numbers_that_came_after_it_win() {
    let room = |config: &Config| (config.terminal.room_x(), config.terminal.room_y());
    for (what, text) in [("a number with a point", OLDER_PADDING.to_string()), ("a whole number", OLDER_PADDING.replace("14.0", "14"))] {
        let (config, problem) = load("older-padding", &text);
        assert_eq!(problem, None, "{what}");
        // 14 at the sides, and 2 less under the last row, as that key always gave.
        assert_eq!(room(&config), (14.0, 12.0), "{what}");
        assert!(config.terminal.room_is_changed(), "{what}");
        assert_eq!(config.terminal.scrollback, 5000, "{what}");
    }
    // What came after says the room as it says it, where it says it: the bottom follows the older number where `padding_y` is not said.
    assert_eq!(room(&load("padding-x", &format!("{OLDER_PADDING}padding_x = 20\n")).0), (20.0, 12.0));
    assert_eq!(room(&load("padding-both", &format!("{OLDER_PADDING}padding_x = 20\npadding_y = 3\n")).0), (20.0, 3.0));
    // A file that says none of the three has the usual room, which is not a changed one.
    let (usual, problem) = load("padding-none", "check_updates = true\n");
    assert_eq!((problem, room(&usual), usual.terminal.room_is_changed()), (None, (PADDING_USUAL, PADDING_Y_USUAL), false));
    // A word where the number is costs the key, and the room is the usual one, with the rest of the file used.
    let (spoilt, problem) = load("padding-word", "[terminal]\npadding = \"wide\"\nscrollback = 5000\n");
    let problem = problem.expect("a word where a number is was not told");
    assert!(problem.contains("terminal.padding") && !problem.contains('\n'), "{problem}");
    assert_eq!((room(&spoilt), spoilt.terminal.scrollback), ((PADDING_USUAL, PADDING_Y_USUAL), 5000));
    // The numbers that are no numbers of a room (`inf` and `nan` are numbers in TOML) are the usual room as well, and the file is not told wrong.
    for number in ["inf", "-inf", "nan"] {
        let (config, problem) = load("padding-not-a-number", &format!("[terminal]\npadding = {number}\n"));
        assert_eq!((problem, room(&config)), (None, (PADDING_USUAL, PADDING_Y_USUAL)), "padding = {number}");
    }
}

// ---- every key of the settings ----

/// A key as the template of the settings shows it, commented out: the table it is in (none at the top), the key, and its value as the template spells it.
struct Said {
    table: String,
    key: String,
    value: toml::Value,
}

impl Said {
    /// The key as the reader of the file says it when it leaves the value out: `terminal.scrollback`.
    fn path(&self) -> String {
        if self.table.is_empty() { self.key.clone() } else { format!("{}.{}", self.table, self.key) }
    }
}

/// Every key that the template of the settings shows once, with the value that it shows: the lines of the template that are a key and one value that TOML reads by itself
/// (a list that goes over lines, and the tables of a list, are not one key each).
fn keys_of_the_template() -> Vec<Said> {
    let text = template();
    let mut said: Vec<Said> = Vec::new();
    let mut table = String::new();
    let mut of_a_list = false;
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("# ") else { continue };
        if let Some(name) = rest.strip_prefix('[').and_then(|name| name.strip_suffix(']')) {
            of_a_list = name.starts_with('[');
            table = name.to_string();
            continue;
        }
        let Some((key, value)) = rest.split_once(" = ") else { continue };
        if of_a_list || key.is_empty() || !key.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_') {
            continue;
        }
        let Ok(mut alone) = toml::from_str::<toml::Table>(&format!("value = {value}\n")) else { continue };
        let Some(value) = alone.remove("value") else { continue };
        if said.iter().any(|one| one.table == table && one.key == key) {
            continue;
        }
        said.push(Said { table: table.clone(), key: key.to_string(), value });
    }
    said
}

/// The table of `path` (`rail`, `a.b`) in `root`, made where it is not there: none where something that is no table is in the way.
fn table_at<'a>(root: &'a mut toml::Table, path: &str) -> Option<&'a mut toml::Table> {
    let mut at = root;
    for part in path.split('.') {
        at = at.entry(part).or_insert_with(|| toml::Value::Table(toml::Table::new())).as_table_mut()?;
    }
    Some(at)
}

/// A file that says every key of `said` once, with `put` as the word of the key that it is for.
fn file_of(said: &[Said], put: Option<(&Said, toml::Value)>) -> String {
    let mut root = toml::Table::new();
    for one in said {
        let value = match &put {
            Some((spoilt, word)) if std::ptr::eq(*spoilt, one) => word.clone(),
            _ => one.value.clone(),
        };
        if one.table.is_empty() {
            root.entry(one.key.clone()).or_insert(value);
        } else if let Some(table) = table_at(&mut root, &one.table) {
            table.entry(one.key.clone()).or_insert(value);
        }
    }
    toml::to_string(&root).expect("a table of values is a file")
}

/// A word that is no word of the kind that `value` is: the key is read as the kind it takes, and this is the other.
fn of_another_kind(value: &toml::Value) -> toml::Value {
    match value {
        toml::Value::String(_) => toml::Value::Integer(7),
        _ => toml::Value::String("zzz".to_string()),
    }
}

/// What the file was made of, and the reading of it: the keys that were left out, by their paths. The whole file given up is told as a key of its own.
fn left_out_of(text: &str) -> Result<(Config, Vec<String>), String> {
    match Config::parse_keeping_the_good_keys(text) {
        Ok((config, left)) => Ok((config, left.into_iter().map(|one| one.key).collect())),
        Err(error) => Err(error.message().to_string()),
    }
}

#[test]
fn the_template_says_hundreds_of_keys_and_the_file_that_says_them_all_is_read() {
    let said = keys_of_the_template();
    assert!(said.len() > 150, "the template says {} keys: the lines of it were not read as keys", said.len());
    let (_, left) = left_out_of(&file_of(&said, None)).expect("the file that says every key of the template is given up");
    // What the template shows is what a person can write, so each value that it shows is one that is read.
    assert!(left.is_empty(), "the template shows words that are left out when they are written: {left:?}");
}

#[test]
fn a_word_of_the_wrong_kind_for_any_key_of_the_settings_costs_that_key_and_nothing_else() {
    let said = keys_of_the_template();
    let (_, already) = left_out_of(&file_of(&said, None)).expect("the file that says every key of the template is given up");
    let mut failures: Vec<String> = Vec::new();
    for one in &said {
        let path = one.path();
        for (what, word) in [("a word of another kind", of_another_kind(&one.value)), ("a word that no build knows", toml::Value::String("zzz-the-word-of-a-newer-build".to_string()))] {
            let text = file_of(&said, Some((one, word)));
            match left_out_of(&text) {
                Err(error) => failures.push(format!("{path}, {what}: the whole file is given up: {error}")),
                Ok((_, left)) => {
                    let more: Vec<&String> = left.iter().filter(|key| **key != path && !already.contains(key)).collect();
                    if !more.is_empty() {
                        failures.push(format!("{path}, {what}: it cost {more:?} as well"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} of {} keys: {}", failures.len(), said.len(), failures.join("\n"));
}

#[test]
fn a_key_of_a_newer_build_in_any_table_of_the_settings_is_no_reason_to_read_anything_else_another_way() {
    let said = keys_of_the_template();
    let text = file_of(&said, None);
    let (baseline, already) = left_out_of(&text).expect("the file that says every key of the template is given up");
    let root: toml::Table = toml::from_str(&text).unwrap();
    let tables: Vec<String> = root.iter().filter(|(_, value)| value.is_table()).map(|(name, _)| name.clone()).collect();
    // The key that no build reads is put at the top and in the tables `names`. A table that holds a list of what the person names (a model, an agent) takes it as one more of those, with a
    // word of the kind of the others: that one is read, and is no word of a newer build. Any other table is of a kind of its own, and a key that no build reads must leave it alone.
    let with_the_key = |names: &[&String]| -> String {
        let mut root = root.clone();
        root.insert("zzz_key_of_a_newer_build".to_string(), toml::Value::Integer(1));
        for name in names {
            let table = root.get_mut(name.as_str()).and_then(toml::Value::as_table_mut).unwrap();
            let like_the_others = table.values().next().cloned().unwrap_or(toml::Value::Integer(1));
            table.insert("zzz_key_of_a_newer_build".to_string(), like_the_others);
        }
        toml::to_string(&root).unwrap()
    };
    let mut named: Vec<&String> = Vec::new();
    for name in &tables {
        let (config, left) = left_out_of(&with_the_key(&[name])).unwrap_or_else(|error| panic!("{name}: a key that no build reads gave the file up: {error}"));
        assert_eq!(left, already, "{name}: a key that no build reads cost a key that is read");
        if config != baseline {
            named.push(name);
        }
    }
    assert!(named.len() <= 8, "{} of {} tables read a key that no build knows: {named:?}", named.len(), tables.len());
    let plain: Vec<&String> = tables.iter().filter(|name| !named.contains(name)).collect();
    let (config, left) = left_out_of(&with_the_key(&plain)).expect("a key that no build reads gave the file up");
    assert_eq!(left, already, "a key that no build reads cost a key that is read");
    assert!(config == baseline, "a key that no build reads changed what the file says");
}
