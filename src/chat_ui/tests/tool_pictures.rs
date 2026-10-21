//! The pictures that a tool sent, in the card of its row: which line of the card is a picture and which are words, and how big the
//! thumbnail of a picture is. What the window draws of them is `window_tests/tool_pictures.rs`.

use super::*;
use crate::chat_ui::pictures::{carries, picture_line, split_pictures, tool_box};

const SHOT: &str = "file:///var/folders/ab/cd_ef/T/cursio-images/image-0123456789abcdef.png";

#[test]
fn a_line_that_is_only_a_picture_of_a_file_is_a_picture_and_every_other_line_is_words() {
    // How the engine writes a picture that a tool sent (`acp::transcript::picture_text`), with the room round it that a line may have.
    assert_eq!(picture_line(&format!("![image]({SHOT})")), Some(SHOT));
    assert_eq!(picture_line(&format!("  ![image]({SHOT})\t")), Some(SHOT));
    // Another word for it is the same picture.
    assert_eq!(picture_line("![Calculator](file:///tmp/a%20b.png)"), Some("file:///tmp/a%20b.png"));
    assert_eq!(picture_line("![](file:///tmp/a.png)"), Some("file:///tmp/a.png"));
    // What is more than the picture, or less, or another kind of address, stays a line of words.
    for words in [
        "",
        "[image]",
        "![image]",
        "![image]()",
        "![image](",
        "image: file:///tmp/a.png",
        "file:///tmp/a.png",
        "see ![image](file:///tmp/a.png)",
        "![image](file:///tmp/a.png) and more",
        "![image](file:///tmp/a.png)![image](file:///tmp/b.png)",
        "![image](https://example.com/a.png)",
        "![image](data:image/png;base64,iVBORw0KGgo=)",
        "![image](/tmp/a.png)",
        "![image](file:///tmp/a b.png)",
        "![image](file:///tmp/a(1).png)",
        "![a]b](file:///tmp/a.png)",
        "![[image]](file:///tmp/a.png)",
    ] {
        assert_eq!(picture_line(words), None, "{words:?} is words");
    }
}

#[test]
fn the_pictures_of_a_card_are_taken_out_of_its_lines_and_the_other_lines_keep_their_order() {
    let lines = vec![
        Detail::Output("screenshot of window 12".into()),
        Detail::Output(format!("![image]({SHOT})")),
        Detail::File("src/main.rs".into()),
        Detail::Output("![image](file:///tmp/b.png)".into()),
        Detail::Output("288x376".into()),
        Detail::Exit(1),
    ];
    assert!(carries(&lines));
    let (pictures, words) = split_pictures(&lines);
    assert_eq!(pictures, vec![SHOT, "file:///tmp/b.png"], "the addresses, in the order they came");
    assert_eq!(
        words,
        vec![Detail::Output("screenshot of window 12".into()), Detail::File("src/main.rs".into()), Detail::Output("288x376".into()), Detail::Exit(1)],
        "no line of words is lost, moved or read as a picture"
    );
    // A card with no picture is none of it, and gives its lines back as they were.
    let plain = vec![Detail::Output("ok".into()), Detail::Added("![image](file:///tmp/a.png)".into())];
    assert!(!carries(&plain), "only a line of what the tool printed can be a picture");
    let (pictures, words) = split_pictures(&plain);
    assert!(pictures.is_empty());
    assert_eq!(words, plain);
    assert!(!carries(&[]));
}

#[test]
fn a_thumbnail_is_as_big_as_the_picture_up_to_200_points_high_a_hand_at_the_least_and_never_a_strip_of_thousands() {
    // Small enough, it is drawn as it is.
    assert_eq!(tool_box((160, 100)), (160.0, 1.6));
    // A screenshot of a whole screen is scaled to 200 high and its width goes with it.
    let (width, ratio) = tool_box((2880, 1800));
    assert!((width - 320.0).abs() < 1e-3 && (ratio - 1.6).abs() < 1e-5, "{width} {ratio}");
    // So is one of a window that is taller than it is wide.
    let (width, ratio) = tool_box((576, 752));
    assert!((width - 200.0 * 576.0 / 752.0).abs() < 1e-2 && (ratio - 576.0 / 752.0).abs() < 1e-5, "{width} {ratio}");
    // A picture that is smaller than a hand is given a hand to be pressed on, in its own proportions where those are sane.
    let (width, ratio) = tool_box((1, 1));
    assert!(width >= crate::controls::HIT && (ratio - 1.0).abs() < 1e-6, "{width} {ratio}");
    // A header that said nothing is still a box that can be laid out.
    let (width, ratio) = tool_box((0, 0));
    assert!(width >= crate::controls::HIT && ratio > 0.0, "{width} {ratio}");
    // A strip keeps the proportions that a box may have (a quarter to eight), and the picture is fitted into it.
    let (width, ratio) = tool_box((2, 1000));
    assert!((ratio - 0.25).abs() < 1e-6 && (width - 50.0).abs() < 1e-3, "{width} {ratio}");
    let (width, ratio) = tool_box((4000, 20));
    assert!((ratio - 8.0).abs() < 1e-6 && width <= 8.0 * 200.0 + 1e-3, "{width} {ratio}");
}
