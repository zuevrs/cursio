//! The question that an agent asks is outside text, and the scan of it for the pictures it names is the first thing the card does with it. Each `![` was answered by a look for the
//! next `](` at any distance, and each `](` by a look for its `)` to the end of the line: a text of `![` run together, or of `![a](` that never closes, took the square of its size,
//! seconds for a quarter of a megabyte and minutes for a megabyte, on the thread that reads the agent.

use crate::acp::transcript::extract_pictures;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// More than this of one thread's CPU time for a text of a couple of hundred kilobytes is a fault; read in linear time it takes a few milliseconds.
const MOST: Duration = Duration::from_secs(1);

fn took(text: &str) -> (Duration, String, usize) {
    let cwd = std::env::temp_dir();
    let begun = thread_cpu_time();
    let (cleaned, pictures) = extract_pictures(text, &cwd);
    (thread_cpu_time().saturating_sub(begun), cleaned, pictures.len())
}

#[test]
fn a_text_of_picture_openers_that_name_no_picture_is_read_in_linear_time_and_left_as_it_is() {
    let shapes = [
        ("openers and one close at the end", format!("{}](x)", "![".repeat(100_000))),
        ("targets that open and never close", format!("{})", "![a](".repeat(40_000))),
        ("targets that open and close on the next line", format!("{})", "![a](\n".repeat(40_000))),
        ("words that close and never open a target", format!("{}](x)", "![a]".repeat(50_000))),
        ("targets that open inside one another", format!("{}{}", "![a](b(".repeat(30_000), ")".repeat(30_000))),
    ];
    for (what, text) in &shapes {
        let (cpu, cleaned, pictures) = took(text);
        assert!(cpu < MOST, "{what}: {cpu:?} for {} bytes", text.len());
        assert!(pictures == 0 && cleaned == *text, "{what}: a text that names no picture is left as it is ({pictures} pictures)");
    }
}

#[test]
fn a_picture_among_openers_that_never_close_is_taken_in_and_the_openers_stay() {
    let folder = crate::testkit::scratch::fresh("ask-pic-hostile").join("project (copy)");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("shot (1).png"), crate::term_images::encode_uncompressed_png(1, 1, 2, &[10, 20, 30]).unwrap()).unwrap();
    let cwd = crate::os_fs::canonical(&folder).unwrap();
    let noise = "![a](b(".repeat(20_000);
    let begun = thread_cpu_time();
    let (cleaned, pictures) = extract_pictures(&format!("{noise}\nLook: ![shot](shot (1).png) here\n{noise}\n![x](y"), &cwd);
    let cpu = thread_cpu_time().saturating_sub(begun);
    assert!(cpu < MOST, "{cpu:?} for {} bytes", cleaned.len());
    assert_eq!(pictures.iter().map(|picture| picture.alt.as_str()).collect::<Vec<_>>(), ["shot"]);
    assert!(cleaned.contains("Look:  here") || cleaned.contains("Look: here"), "the words around the picture stay: {:?}", cleaned.lines().nth(1));
    assert_eq!(cleaned.matches("![a](b(").count(), 40_000, "the openers that never closed are still words");
    assert!(cleaned.ends_with("![x](y"));
}
