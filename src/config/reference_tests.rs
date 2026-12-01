//! The keys that the small things of build67 added (s1 to s3) are told in `docs/REFERENCE.md`, each in the row that a person looks in: a key of
//! the top table in a row of its own, a key of a section in the row of that section. No test held a key to its line in the reference before
//! this one: it is a new file of this pack and it holds the pack's own keys, not the whole file's (whoever adds a key is asked by
//! `pack_common.md` to add its line, as these did). A row of the reference that loses a key of the pack, or a default that the reference gives
//! and the code does not, is seen here; a key that is renamed in `config.rs` and in no other place is not.
use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// The key; where its line starts (the row of the top table that is its own, or the row of its section); what that row has to say.
const LINES: &[(&str, &str, &[&str])] = &[
    ("reduce_motion", "| `reduce_motion` |", &["`auto`", "`on`", "`off`", "Reduce motion"]),
    ("glass", "| `glass` |", &["Reduce transparency", "Increase contrast"]),
    ("swap_ctrl_cmd", "| `[terminal]` |", &["`swap_ctrl_cmd`"]),
    ("scroll_speed", "| `[terminal]` |", &["`scroll_speed`", "Option"]),
    ("smooth_scroll", "| `[terminal]` |", &["`smooth_scroll`", "by the pixel", "150 ms", "120 ms"]),
    ("overscroll", "| `[terminal]` |", &["`overscroll`", "24 points", "250 ms", "needs `smooth_scroll`"]),
    ("lens_json", "| `[terminal]` |", &["`lens_json`", "only when asked for", "keeps the line that undoes it"]),
    ("lens_stacktrace", "| `[terminal]` |", &["`lens_stacktrace`", "folds the frames of a stack trace"]),
    ("lens_long", "| `[terminal]` |", &["`lens_long`", "palette's command", "folds a long output"]),
    ("scrollbar", "| `[terminal]` |", &["`scrollbar`", "`automatic`", "`always`", "`never`", "there is history to scroll"]),
    // Mended to the NEW range (pack_zone_s04, S4-IF18): the row says 0 to 48 now, as the key does; it said 0 to 24.
    // Mended to the NEW fact (b3455, b3486, b3487): the usual room is 10 and 6 where nothing is said, and the older key has no default of its own to name.
    ("padding", "| `[terminal]` |", &["`padding`", "0 to 48", "the bottom 2 less", "6 points"]),
    ("padding_x", "| `[terminal]` |", &["`padding_x`", "`padding_y`", "where nothing is said", "is still read", "Reset padding"]),
    ("match_program_head", "| `[terminal]` |", &["`match_program_head` (on unless turned off)", "does nothing while `match_program_background` is off"]),
    ("remote_echo", "| `[terminal]` |", &["`remote_echo` (on unless turned off)", "80 ms", "dim and underlined", "password", "never in a pane on this Mac"]),
    ("cell_width", "| `[font]` |", &["`cell_width`", "80 to 130 percent", "`\"100%\"` as it always was", "middle of its cell"]),
    // MENDED to the new fact (his A1163d): the row `Force bold and italic styles` is the word `drawn` of `Bold and italic`; the key is read as it always was and the reference says which word says the same.
    ("force_styles", "| `[font]` |", &["`force_styles` (off unless turned on)", "no face of its own", "`bold_italic = \"drawn\"` says the same"]),
    ("stroke_weight", "| `[font]` |", &["`stroke_weight` (`thinner`, `normal` or `thicker`)", "the three older keys are not looked at", "`Stroke weight`"]),
    ("style", "| `[font]` |", &["`style` is the name of a face of the family", "it wins over `weight`", "`Font style`"]),
    ("thicken", "| `[font]` |", &["`thicken`", "`off`, `light` or `strong`", "a quarter or a half of a device pixel"]),
    (
        "match_program_background",
        "| `[terminal]` |",
        &["`match_program_background` (off unless asked for)", "alternate screen", "every cell of the edge", "gradient", "120 ms"],
    ),
    ("padding_colour", "| `[terminal]` |", &["`padding_colour` (`\"background\"` as it always was", "`\"extend\"`", "`\"extend-always\"`", "edge of each row", "last row", "four corners"]),
    ("selection_round", "| `[terminal]` |", &["`selection_round` (off unless asked for)", "outline of the whole selection", "square where one line lies on another"]),
    ("selection_bg", "| `[terminal]` |", &["`selection_bg` and `selection_fg`", "`\"#rrggbb\"`", "1.5 to 1", "2.5 to 1", "beside its field"]),
    ("display_p3", "| `[terminal]` |", &["`display_p3` (on unless turned off; a Mac only)", "wide Display P3 gamut", "sRGB", "`Use Display P3`", "`Disable Display P3`"]),
    ("smooth_resize", "| `[terminal]` |", &["`smooth_resize` (off unless asked for)", "stood still", "`Smooth resizing`", "`Disable smooth resizing`"]),
    ("grid_anchor", "| `[terminal]` |", &["`grid_anchor` (`top` unless", "experimental", "above the first row", "`Terminal anchoring`"]),
    ("selection_reverse", "| `[terminal]` |", &["`selection_reverse` (off unless asked for)", "reverse video", "kept for its part", "has the look's own selection"]),
    ("alt_click_moves_cursor", "| `[terminal]` |", &["`alt_click_moves_cursor` (on unless turned off)", "arrow keys", "half a second", "`Option-click moves the cursor`", "`Disable moving the cursor by a click`"]),
];

fn row(start: &str) -> &'static str {
    REFERENCE.lines().find(|line| line.starts_with(start)).unwrap_or_else(|| panic!("REFERENCE.md has no row that starts with {start}"))
}

#[test]
fn every_key_of_the_small_things_has_its_line_in_the_reference() {
    for (key, start, says) in LINES {
        let line = row(start);
        for word in *says {
            assert!(line.contains(word), "the row of {key} in REFERENCE.md does not say {word}: {line}");
        }
    }
}

#[test]
fn the_defaults_that_the_reference_gives_are_the_ones_of_an_empty_file() {
    let _script = OwnWindow::scripted();
    let config = Config::parse("").unwrap();
    assert_eq!(config.reduce_motion, ReduceMotion::Auto);
    assert!(row("| `reduce_motion` |").contains("| `\"auto\"` |"), "the default of `reduce_motion` is written in its row");
    assert_eq!(config.terminal.scroll_speed, 1.0);
    assert!(row("| `[terminal]` |").contains("(1 as it always was"), "the reference says that 1 is the speed it always had");
    assert!(!config.terminal.smooth_scroll && !config.terminal.swap_ctrl_cmd, "both are off until they are asked for");
    assert!(!config.terminal.overscroll, "and so is the pull past the ends (`build82_terminal_feel`)");
    assert!(row("| `[terminal]` |").contains("`overscroll` (off unless asked for"), "the reference says that it is off");
    assert!(config.terminal.remote_echo, "the echo at once on a pane of another computer is on until it is turned off (`build82_terminal_feel`)");
    // MENDED to the new fact (A979c): glass is off in the window of a script and of a unit test, which is what `config` is here; the row's default column is the word of a person's own window,
    // which has it on until the file says (`InterfaceStyle::UNTIL_SAID`), and the row still says what else turns it off.
    assert!(!config.glass, "glass is off in a unit test's window, and the row says what else turns it off");
    let _own = OwnWindow::now();
    assert!(Config::parse("").unwrap().glass, "and on in a person's own window");
    assert!(row("| `glass` |").contains("| `true` |"), "the default of `glass` that is written in its row is the one of a person's own window");
}
