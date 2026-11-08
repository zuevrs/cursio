//! The tables that the plugin host keeps (`plugins/approved.json`, a plugin's `kv.json`): one that cannot be read is read as an empty
//! table, and the save that comes next would take it away with whatever it held, so it is kept as `NAME.json.bad` first (as
//! `accounts.json`, `thread-usage.json` and `state.json` are). Every file is in a folder of the test's own.

use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-plugin-kept-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn one(key: &str, value: i64) -> BTreeMap<String, Value> {
    BTreeMap::from([(key.to_string(), Value::from(value))])
}

/// The folder of a plugin with `text` as its `kv.json`.
fn plugin_with_kv(name: &str, text: &str) -> (PathBuf, PathBuf) {
    let dir = folder(name);
    let path = plugin_kv_path(&dir, "notes");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

#[test]
fn a_kv_file_that_was_cut_is_kept_as_kv_json_bad_when_the_next_save_replaces_it() {
    let cut = "{\"draft\": \"what the plugin saved a moment ago\", \"count\": 12, \"nex";
    let (dir, path) = plugin_with_kv("kv-cut", cut);
    assert!(load_plugin_kv(&dir, "notes").is_empty(), "a file that was cut was read as data");
    save_plugin_kv(&dir, "notes", &one("count", 1)).unwrap();
    let bad = path.with_extension("json.bad");
    assert_eq!(std::fs::read_to_string(&bad).unwrap(), cut, "what was cut is not kept as it was");
    assert_eq!(load_plugin_kv(&dir, "notes"), one("count", 1));
    // A second file that cannot be read replaces the copy: there is never a pile.
    std::fs::write(&path, "[1, 2").unwrap();
    save_plugin_kv(&dir, "notes", &one("count", 2)).unwrap();
    assert_eq!(std::fs::read_to_string(&bad).unwrap(), "[1, 2");
    assert_eq!(entries(path.parent().unwrap()), ["kv.json", "kv.json.bad"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn what_could_not_be_read_is_kept_for_the_person_alone_and_is_on_the_disk_before_the_save_takes_its_place() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let (dir, path) = plugin_with_kv("kv-private", "{\"draft\": ");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    let before = crate::atomic_file::kit::synced_here();
    save_plugin_kv(&dir, "notes", &one("count", 1)).unwrap();
    let copy = path.with_extension("json.bad");
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "{\"draft\": ");
    assert_eq!(std::fs::metadata(&copy).unwrap().permissions().mode() & 0o777, 0o600, "the copy is the person's alone, whoever could read the file");
    assert_eq!(crate::atomic_file::kit::synced_here() - before, 2, "the copy and then the table are each on the disk once, in that order");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_kv_file_with_nothing_in_it_or_one_that_reads_leaves_no_copy() {
    for (name, text) in [("empty", ""), ("blank", " \n\t\n"), ("whole", "{\"count\": 7}")] {
        let (dir, path) = plugin_with_kv(&format!("kv-{name}"), text);
        save_plugin_kv(&dir, "notes", &one("count", 1)).unwrap();
        assert_eq!(entries(path.parent().unwrap()), ["kv.json"], "{name}: a copy was made of a file that held nothing lost");
        assert_eq!(load_plugin_kv(&dir, "notes"), one("count", 1), "{name}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn an_approvals_file_that_was_cut_is_kept_as_approved_json_bad_and_the_plugin_asks_again() {
    let dir = folder("approved-cut");
    let path = ApprovalStore::path(&dir);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let cut = "{\"plugins\": {\"linear-tasks\": {\"sha256\": \"3f2a9c\", \"approved_at\": 17600000";
    std::fs::write(&path, cut).unwrap();
    let mut store = ApprovalStore::load(&dir);
    assert!(!store.is_approved("linear-tasks", Some("3f2a9c"), None), "an approval was read out of a file that was cut");
    store.approve("other", "aa11", "test", 1);
    store.save(&dir).unwrap();
    assert_eq!(std::fs::read_to_string(path.with_extension("json.bad")).unwrap(), cut, "what was cut is not kept as it was");
    assert!(ApprovalStore::load(&dir).is_approved("other", Some("aa11"), None));
    assert_eq!(entries(path.parent().unwrap()), ["approved.json", "approved.json.bad"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_approvals_file_with_nothing_in_it_or_one_that_reads_leaves_no_copy() {
    for (name, text) in [("empty", ""), ("blank", "\n"), ("whole", "{\"plugins\": {}}")] {
        let dir = folder(&format!("approved-{name}"));
        let path = ApprovalStore::path(&dir);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        let mut store = ApprovalStore::load(&dir);
        store.approve("p", "bb22", "test", 1);
        store.save(&dir).unwrap();
        assert_eq!(entries(path.parent().unwrap()), ["approved.json"], "{name}: a copy was made of a file that held nothing lost");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
