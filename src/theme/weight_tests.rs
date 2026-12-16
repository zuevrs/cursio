//! The weight of a label that is meant to be Medium (`theme::medium`): the number a family is asked for, and that no label of the window names the raw 500
//! again. What face a number reaches is the font library's and cannot be told by the text system of a test, so the choice of the number is tested on the
//! faces that a text system answered with, and the window itself is looked at, in a picture of a Mac, where the faces are real.

use super::weight::{number_for, REACHING, USUAL};
use gpui_kit::FontId;
use std::path::{Path, PathBuf};

#[test]
fn a_family_that_has_a_medium_face_is_asked_for_the_number_that_reaches_it_and_one_that_has_none_is_asked_for_500() {
    let (regular, medium, semibold, bold) = (FontId(1), FontId(2), FontId(3), FontId(4));
    // The system's own family, Helvetica Neue and Avenir Next: the number above 500 reaches a face that is neither the Regular nor the Semibold.
    assert_eq!(number_for(regular, medium, semibold), REACHING);
    assert_eq!(number_for(regular, medium, bold), REACHING, "a family with a Medium and no Semibold answers a Semibold request with its Bold");
    // Arial, Verdana, Menlo and the like: the number above 500 reaches the Bold, the one that a Semibold request reaches too.
    assert_eq!(number_for(regular, bold, bold), USUAL, "without a Medium face the request is answered by the Bold, and Regular is the better of the two");
    // Gill Sans: the face above 500 is its Semibold.
    assert_eq!(number_for(regular, semibold, semibold), USUAL);
    // Monaco has the one face, and so has any family that the text system could not tell apart.
    assert_eq!(number_for(regular, regular, regular), USUAL);
}

#[test]
fn the_number_that_reaches_medium_is_above_the_500_that_is_drawn_in_regular_and_below_the_530_the_font_library_reads_medium_as() {
    assert!(REACHING > 500 && REACHING <= 530, "{REACHING}: a number from 531 reaches Semibold and 500 reaches Regular");
    assert_eq!(USUAL, 500);
}

#[test]
fn a_pc_keeps_the_usual_500_in_every_family() {
    if cfg!(target_os = "macos") {
        return;
    }
    assert_eq!(super::medium(), gpui_kit::FontWeight::MEDIUM);
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_weight_of_a_terminal_font_is_asked_as_it_stands_and_only_the_500_goes_the_way_of_a_label_to_the_medium_face(cx: &mut gpui_kit::TestAppContext) {
    cx.update(|cx| {
        let family = gpui_kit::SharedString::from("Terminal Stand-in Mono");
        let system = cx.text_system();
        for number in [100_u16, 300, 400, 600, 700, 900] {
            assert_eq!(super::terminal_weight(number, &family, system), gpui_kit::FontWeight(f32::from(number)), "{number} is asked as it is written");
        }
        // The text system of a test tells no two faces apart, so this family has no Medium face and the 500 stays the 500; a family of a Mac is looked at in a picture.
        assert_eq!(super::terminal_weight(500, &family, system), gpui_kit::FontWeight(500.0));
    });
}

/// The sources of the program, with their names under the root of the tree.
fn sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
    let root = crate::testkit::tree::root();
    let mut paths = Vec::new();
    walk(&root.join("src"), &mut paths);
    paths
        .into_iter()
        .map(|path| (path.strip_prefix(root).expect("under the root").to_string_lossy().replace('\\', "/"), std::fs::read_to_string(&path).expect("a source")))
        .collect()
}

/// What in a line of code asks the text system for Medium by its number, or by the component library's name for it.
const RAW: [&str; 3] = ["FontWeight::MEDIUM", "font_medium()", "FontWeight(500"];

#[test]
fn no_label_of_the_window_asks_for_the_raw_medium_weight() {
    let mut found = Vec::new();
    for (name, text) in sources() {
        if name == "src/theme/weight.rs" || name == "src/theme/weight_tests.rs" {
            continue;
        }
        for (ix, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if RAW.iter().any(|raw| code.contains(raw)) {
                found.push(format!("{name}:{}", ix + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "the number 500 is drawn in Regular on a Mac, so a label that is meant to be Medium asks for `crate::theme::medium()` (or `medium_in(family, text_system)` in a family of its own): {found:?}"
    );
}
