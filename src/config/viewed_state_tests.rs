//! The files of the Changes list that a person marked as viewed are one key of the layout (`State::viewed`), and the layout is what holds
//! a person's tabs: a key that is wrong, cut or too big must cost the person that key, and nothing else of the file.

use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-viewed-state-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tick(folder: &str, path: &str, print: &str) -> ViewedTick {
    ViewedTick { folder: folder.into(), path: path.into(), print: print.into() }
}

#[test]
fn the_ticks_are_kept_in_the_layout_in_their_order_and_a_layout_with_none_has_no_key() {
    let dir = folder("kept");
    let path = dir.join("state.json");
    let state = State {
        sessions_folded: true,
        font_size: Some(15.0),
        viewed: vec![
            tick("/Users/me/my project", "docs/résumé final (2).md", "00000000000000a1"),
            tick("/Users/me/my project", "日本語/ファイル.rs", "00000000000000a2"),
            tick("/Users/me/other", "quote\"and\\slash.rs", "00000000000000a3"),
        ],
        ..State::default()
    };
    state.save_to(&path).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    assert!(written.contains("\"viewed\""), "{written}");
    assert_eq!(State::load_from(&path), state);

    let bare = folder("bare").join("state.json");
    State { sessions_folded: true, ..State::default() }.save_to(&bare).unwrap();
    assert!(!std::fs::read_to_string(&bare).unwrap().contains("viewed"));
}

#[test]
fn an_entry_that_is_not_a_tick_is_left_out_and_the_ticks_round_it_stay() {
    let text = r#"{
        "sessions_folded": true,
        "viewed": [
            {"folder": "/p", "path": "a.rs", "print": "00000000000000a1"},
            5,
            "a.rs",
            null,
            [],
            {"folder": "/p"},
            {"folder": "/p", "path": "b.rs", "print": 7},
            {"folder": 1, "path": "b.rs", "print": "00000000000000a2"},
            {"folder": "/p", "path": "c.rs", "print": "00000000000000a3", "seen_by": ["a newer build"]},
            {"folder": "/p", "path": "d.rs", "print": "00000000000000a4"}
        ]
    }"#;
    let state: State = serde_json::from_str(text).expect("an entry that is no tick does not take the layout with it");
    assert!(state.sessions_folded);
    let paths: Vec<&str> = state.viewed.iter().map(|tick| tick.path.as_str()).collect();
    assert_eq!(paths, ["a.rs", "c.rs", "d.rs"], "a field that this build does not know is no reason to leave a tick out");
}

#[test]
fn a_key_that_is_not_a_list_holds_no_ticks_and_the_rest_of_the_layout_is_read() {
    for wrong in ["null", "5", "\"viewed\"", "true", "{}", "{\"folder\": \"/p\", \"path\": \"a.rs\", \"print\": \"00000000000000a1\"}", "[[]]"] {
        let text = format!(r#"{{"sessions_folded": true, "session_names": {{"a": "b"}}, "viewed": {wrong}}}"#);
        let state: State = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{wrong}: {error}"));
        assert!(state.viewed.is_empty(), "{wrong}");
        assert!(state.sessions_folded && state.session_names.len() == 1, "{wrong}: the rest of the layout is read");
    }
}

#[test]
fn a_layout_that_a_key_of_would_not_read_is_read_without_that_key_and_the_ticks_stay() {
    // `font_size` is a number: a word there fails the layout whole, and what can be read of it (`read_what_can_be_read`) is each key alone.
    let dir = folder("alone");
    let path = dir.join("state.json");
    let text = r#"{
        "font_size": "big",
        "sessions_folded": true,
        "viewed": [{"folder": "/p", "path": "a.rs", "print": "00000000000000a1"}]
    }"#;
    std::fs::write(&path, text).unwrap();
    let state = State::load_from(&path);
    assert_eq!(state.font_size, None);
    assert!(state.sessions_folded);
    assert_eq!(state.viewed, vec![tick("/p", "a.rs", "00000000000000a1")]);
    assert_eq!(std::fs::read_to_string(dir.join("state.json.bad")).unwrap(), text, "what was left out is kept beside the layout");
}

#[test]
fn a_layout_that_is_cut_in_the_ticks_is_kept_beside_and_loads_what_was_whole_and_nothing_panics() {
    // Mended to the new fact (build107, t5, b490): this said that a layout cut in the ticks "starts clean". A text that stops in the middle of a value is now
    // closed where it was whole (`mend::close_cut`), so the flag before the cut and every tick that was whole stay, the tick that was cut does not, nothing
    // else comes of a cut file, and the cut file is still kept beside, as it was.
    let whole = State {
        sessions_folded: true,
        viewed: (0..20).map(|n| tick("/p", &format!("src/file_{n}.rs"), "00000000000000a1")).collect(),
        ..State::default()
    };
    let text = serde_json::to_string_pretty(&whole).unwrap();
    // Where each tick ends in the text: the brace that follows its fingerprint.
    let ends: Vec<usize> = text.match_indices("\"00000000000000a1\"\n    }").map(|(at, found)| at + found.len()).collect();
    assert_eq!(ends.len(), 20, "the text is what this test takes it for");
    // Cut at each place of the ticks that a crash could cut it at: in a name, between two keys, between two ticks, on a quote.
    let start = text.find("\"viewed\"").unwrap();
    for at in (start..text.len()).step_by(37) {
        let dir = folder(&format!("cut{at}"));
        let path = dir.join("state.json");
        std::fs::write(&path, &text[..at]).unwrap();
        let state = State::load_from(&path);
        let ended = ends.iter().filter(|end| **end <= at).count();
        assert!(state.sessions_folded, "cut at {at}: the flag that was whole before the cut stays");
        assert_eq!(state.viewed, whole.viewed[..ended].to_vec(), "cut at {at}: the ticks that were whole stay, in their order, and the one that was cut is left out");
        assert_eq!(State { sessions_folded: false, viewed: Vec::new(), ..state }, State::default(), "cut at {at}: nothing else comes of a cut file");
        assert_eq!(std::fs::read_to_string(dir.join("state.json.bad")).unwrap(), &text[..at], "cut at {at}: the cut file is kept");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn fifty_thousand_ticks_in_a_layout_are_read_as_the_newest_two_thousand_and_the_layout_stays_small() {
    // About 3 MB of text, which is under the most that a layout is read at (`STATE_MOST_BYTES`): the load writes what it read at once
    // (`restoring`), and a write of fifty thousand ticks would be a layout that the next start moves aside.
    let dir = folder("many");
    let path = dir.join("state.json");
    let ticks: Vec<String> = (0..50_000).map(|n| format!(r#"{{"folder":"/p","path":"f{n}","print":"{n:016x}"}}"#)).collect();
    let text = format!(r#"{{"sessions_folded": true, "viewed": [{}]}}"#, ticks.join(","));
    assert!((text.len() as u64) < STATE_MOST_BYTES, "{}", text.len());
    std::fs::write(&path, &text).unwrap();
    let state = State::load_from(&path);
    assert!(state.sessions_folded);
    assert_eq!(state.viewed.len(), VIEWED_MOST);
    assert_eq!(state.viewed.first().map(|tick| tick.path.as_str()), Some("f48000"), "the oldest go first");
    assert_eq!(state.viewed.last().map(|tick| tick.path.as_str()), Some("f49999"));
    assert!(!dir.join("state.json.bad").exists());
    let written = std::fs::metadata(&path).unwrap().len();
    assert!(written < (VIEWED_MOST_BYTES as u64), "the file that the load wrote is {written} bytes");
}

#[test]
fn a_name_that_cannot_be_a_tick_is_left_out_of_the_layout_and_the_rest_stays() {
    let long = "x".repeat(VIEWED_MOST_NAME + 1);
    let longest = "y".repeat(VIEWED_MOST_NAME);
    let text = serde_json::json!({
        "sessions_folded": true,
        "viewed": [
            {"folder": "/p", "path": "a.rs", "print": "00000000000000a1"},
            {"folder": "/p", "path": long, "print": "00000000000000a2"},
            {"folder": "", "path": "b.rs", "print": "00000000000000a3"},
            {"folder": "/p", "path": "line\nbreak.rs", "print": "00000000000000a4"},
            {"folder": "/p", "path": "tab\there.rs", "print": "00000000000000a5"},
            {"folder": "/p", "path": "bell\u{7}.rs", "print": "00000000000000a6"},
            {"folder": "/p", "path": "next\u{85}line.rs", "print": "00000000000000a7"},
            {"folder": "/p", "path": longest, "print": "00000000000000a8"},
            {"folder": "/p", "path": "名前 with spaces.rs", "print": "00000000000000a9"},
        ],
    })
    .to_string();
    let state: State = serde_json::from_str(&text).unwrap();
    assert!(state.sessions_folded);
    let prints: Vec<&str> = state.viewed.iter().map(|tick| tick.print.as_str()).collect();
    assert_eq!(prints, ["00000000000000a1", "00000000000000a8", "00000000000000a9"]);
}

#[test]
fn the_ticks_take_no_more_of_the_layout_than_the_most_even_when_every_name_is_as_long_as_it_can_be() {
    // Two thousand ticks of names of 1,024 bytes, which are quotes that the file writes as two bytes each: each tick is about four
    // kilobytes, and the layout that is written is the one that has the most that fit.
    let name = |n: usize| format!("\"{}{n:08}", "\"".repeat(VIEWED_MOST_NAME / 2 - 5));
    let ticks: Vec<serde_json::Value> = (0..VIEWED_MOST)
        .map(|n| serde_json::json!({"folder": name(n), "path": name(n), "print": format!("{n:016x}")}))
        .collect();
    assert!(ticks.iter().all(|tick| tick["path"].as_str().is_some_and(viewed_name_fits)));
    let text = serde_json::json!({"sessions_folded": true, "viewed": ticks}).to_string();
    let state: State = serde_json::from_str(&text).unwrap();
    assert!(state.viewed.len() < VIEWED_MOST, "{} of them fit", state.viewed.len());
    assert!(!state.viewed.is_empty());
    assert_eq!(state.viewed.last().map(|tick| tick.print.clone()), Some(format!("{:016x}", VIEWED_MOST - 1)), "the newest stay");
    let written = serde_json::to_string_pretty(&state).unwrap().len();
    let without = serde_json::to_string_pretty(&State { viewed: Vec::new(), ..state.clone() }).unwrap().len();
    assert!(written - without <= VIEWED_MOST_BYTES, "{} bytes of the layout for the ticks", written - without);
    assert!(written < (STATE_MOST_BYTES as usize) / 2, "the layout is still far from being moved aside");
}

#[test]
fn what_the_ticks_weigh_is_never_less_than_what_the_layout_writes_for_them() {
    for (folder, path) in [("/p", "a.rs"), ("/Users/me/my project", "docs/résumé final (2).md"), ("/q\"uote", "back\\slash\"q.rs"), ("日本語", "ファイル.rs")] {
        let tick = ViewedTick { folder: folder.into(), path: path.into(), print: "00000000000000a1".into() };
        let state = State { viewed: vec![tick.clone(), tick], ..State::default() };
        let (one, two) = (
            serde_json::to_string_pretty(&State { viewed: state.viewed[..1].to_vec(), ..State::default() }).unwrap().len(),
            serde_json::to_string_pretty(&state).unwrap().len(),
        );
        assert!(two - one <= viewed_weight(folder, path), "{folder} {path}: written {} for a weight of {}", two - one, viewed_weight(folder, path));
    }
}
