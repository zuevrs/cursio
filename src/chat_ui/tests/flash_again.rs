//! The frames files that a run of the scenes wrote (`SCENE.frames.jsonl`, by `flashes stop OUT frames FILE` or by a window test with `CURSIO_FLASH_DIR`) read again by the detector as it is
//! now: two runs are compared by one detector, and a run that was made before the detector was changed is told again by the new one, with no run of the scenes. It reads a folder that
//! the person names, so it does nothing in a run of the suite.

use crate::chat_ui::flash_frames::{Frame, ListFacts, Place, find, jsonl, watched};
use std::collections::BTreeMap;
use std::path::Path;

/// The frames of one file: a line each, as `frames_jsonl` writes them.
fn frames_of(text: &str) -> Vec<Frame> {
    let number = |value: Option<&serde_json::Value>| value.and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let value: serde_json::Value = serde_json::from_str(line).expect("a line of a frames file is JSON");
            let places = value["places"]
                .as_object()
                .map(|map| {
                    map.iter()
                        .filter(|(name, _)| watched(name))
                        .filter_map(|(name, place)| {
                            let place = place.as_array()?;
                            Some((name.clone(), Place { x: number(place.first()), y: number(place.get(1)), w: number(place.get(2)), h: number(place.get(3)), opacity: number(place.get(4)) }))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let list = value["list"].as_object().map(|list| ListFacts {
                follows: list.get("follows").and_then(serde_json::Value::as_bool).unwrap_or(false),
                hands: list.get("hands").and_then(serde_json::Value::as_u64).unwrap_or(0) as u32,
                viewport_top: number(list.get("top")),
                viewport: number(list.get("viewport")),
                content: number(list.get("content")),
            });
            Frame { n: value["n"].as_u64().unwrap_or(0), ms: value["ms"].as_u64().unwrap_or(0), places, list, note: value["note"].as_str().map(str::to_string) }
        })
        .collect()
}

/// What kind of row an element was, as the findings of the first reading said (the frames file does not keep it).
fn kinds_of(findings: &Path) -> BTreeMap<String, &'static str> {
    let mut kinds = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(findings) else { return kinds };
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        if let (Some(element), Some(row)) = (value["element"].as_str(), value["row"].as_str()) {
            kinds.entry(element.to_string()).or_insert_with(|| &*Box::leak(row.to_string().into_boxed_str()));
        }
    }
    kinds
}

#[test]
fn the_frames_of_two_lines_are_read_as_the_places_they_say() {
    let text = concat!(
        "{\"n\":1,\"ms\":16,\"list\":{\"follows\":true,\"hands\":0,\"top\":83.0,\"viewport\":581.0,\"content\":1124.0},\"places\":{\"thread-row-1.0\":[37.0,78.0,926.0,40.0,1.0],\"tab-1\":[0.0,0.0,1.0,1.0,1.0]},\"note\":null}\n",
        "\n",
        "{\"n\":2,\"ms\":32,\"list\":null,\"places\":{},\"note\":\"in view\"}\n"
    );
    let frames = frames_of(text);
    assert_eq!(frames.len(), 2, "a blank line is no frame");
    assert_eq!(frames[0].places.len(), 1, "a name that is not the Thread's own is left out: {:?}", frames[0].places);
    assert_eq!(frames[0].places["thread-row-1.0"], Place::at(37.0, 78.0, 926.0, 40.0));
    assert_eq!((frames[0].n, frames[0].ms), (1, 16));
    assert_eq!(frames[0].list.map(|list| (list.follows, list.viewport, list.content)), Some((true, 581.0, 1124.0)));
    assert_eq!(frames[1].list, None);
    assert_eq!(frames[1].note.as_deref(), Some("in view"));
}

#[test]
// Reads the folder that CURSIO_FLASH_AGAIN names and writes the findings into CURSIO_FLASH_AGAIN_OUT; with the variable unset it does nothing, so it needs no `ignore`.
fn the_frames_files_of_a_folder_are_read_again() {
    let Ok(folder) = std::env::var("CURSIO_FLASH_AGAIN") else { return };
    let out = std::env::var("CURSIO_FLASH_AGAIN_OUT").unwrap_or_else(|_| format!("{folder}/again"));
    std::fs::create_dir_all(&out).expect("the folder for the findings");
    let mut scenes = 0;
    for entry in std::fs::read_dir(&folder).expect("the folder of the frames files").flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(scene) = name.strip_suffix(".frames.jsonl") else { continue };
        let frames = frames_of(&std::fs::read_to_string(entry.path()).expect("a frames file"));
        let found = find(&frames);
        let kinds = kinds_of(&Path::new(&folder).join(format!("{scene}.jsonl")));
        std::fs::write(Path::new(&out).join(format!("{scene}.jsonl")), jsonl(&found, &kinds)).expect("the findings file");
        std::fs::copy(entry.path(), Path::new(&out).join(&name)).expect("the frames file");
        println!("again {scene}: {} frames, {} findings", frames.len(), found.len());
        scenes += 1;
    }
    println!("again: {scenes} scenes read from {folder} into {out}");
}
