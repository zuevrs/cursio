//! The keys of the wheel, `[terminal] scroll_speed` and `smooth_scroll` (b270) and the pull past the ends, `overscroll` (build82): what the file may
//! say, what a pane is given of it, and the template that names them. Nothing said is what the wheel has always done.

use super::*;

#[test]
fn a_pane_that_was_never_told_otherwise_scrolls_as_it_always_did() {
    let terminal = Config::default().terminal;
    assert_eq!((terminal.scroll_speed, terminal.smooth_scroll, terminal.overscroll), (1.0, false, false));
    let parsed = Config::parse("").unwrap().terminal;
    assert_eq!((parsed.scroll_speed, parsed.smooth_scroll, parsed.overscroll), (1.0, false, false));
    // The other keys of the table keep their own words when these are the only ones said.
    let told = Config::parse("[terminal]\nscroll_speed = 2\nsmooth_scroll = true\noverscroll = true").unwrap().terminal;
    assert_eq!((told.scroll_speed, told.smooth_scroll, told.overscroll), (2.0, true, true));
    assert_eq!(told.scrollback, 10_000);
    assert!(told.option_as_meta);
}

#[test]
fn the_speed_is_a_number_held_to_a_quarter_and_five_times_what_the_wheel_does() {
    for (said, kept) in [("0.5", 0.5), ("1", 1.0), ("2.5", 2.5), ("5", 5.0), ("0.25", 0.25), ("0", 0.25), ("-3", 0.25), ("0.1", 0.25), ("9", 5.0), ("1e30", 5.0)] {
        let config = Config::parse(&format!("[terminal]\nscroll_speed = {said}")).unwrap();
        assert_eq!(config.terminal.scroll_speed, kept, "scroll_speed = {said}");
    }
    // `inf` and `nan` are numbers in TOML and are not a speed: the usual one.
    for said in ["inf", "-inf", "nan"] {
        let config = Config::parse(&format!("[terminal]\nscroll_speed = {said}")).unwrap();
        assert_eq!(config.terminal.scroll_speed, 1.0, "scroll_speed = {said}");
    }
    assert!(Config::parse("[terminal]\nscroll_speed = \"fast\"").is_err(), "a word is not a speed");
    assert!(Config::parse("[terminal]\nsmooth_scroll = \"yes\"").is_err(), "a word is not a yes or a no");
    assert_eq!(scroll_speed_of(1.0), 1.0);
    assert_eq!(scroll_speed_of(SCROLL_SPEED_RANGE.0 - 0.01), SCROLL_SPEED_RANGE.0);
    assert_eq!(scroll_speed_of(SCROLL_SPEED_RANGE.1 + 0.01), SCROLL_SPEED_RANGE.1);
}

#[test]
fn the_template_names_the_keys_at_their_defaults_and_they_read_back_as_they_are() {
    for line in ["# scroll_speed = 1.0", "# smooth_scroll = false", "# overscroll = false"] {
        assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    }
    let said: String = TEMPLATE
        .lines()
        .filter(|line| line.starts_with("# scroll_speed") || line.starts_with("# smooth_scroll") || line.starts_with("# overscroll"))
        .map(|line| format!("{}\n", &line[2..]))
        .collect();
    let config = Config::parse(&format!("[terminal]\n{said}")).unwrap();
    assert_eq!((config.terminal.scroll_speed, config.terminal.smooth_scroll, config.terminal.overscroll), (1.0, false, false));
    // All are in the table that is about the pane, after the keys that came before them.
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [terminal]") < at("# scroll_speed") && at("# scrollback_saved") < at("# scroll_speed") && at("# overscroll") < at("# [window]"));
    assert!(at("# smooth_scroll") < at("# overscroll"), "the pull is told after the smooth scrolling it needs");
}
