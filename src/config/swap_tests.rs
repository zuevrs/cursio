//! The key `[terminal] swap_ctrl_cmd` (b268): off unless the file says it is on, read from the table of the panes, and named in the template
//! next to `option_as_meta`, which is the other key that is about the modifiers of a pane.

use super::*;

#[test]
fn the_swap_is_off_unless_the_file_says_it_is_on() {
    assert!(!Config::default().terminal.swap_ctrl_cmd);
    assert!(!Config::parse("").unwrap().terminal.swap_ctrl_cmd);
    assert!(!Config::parse("[terminal]\nscrollback = 500").unwrap().terminal.swap_ctrl_cmd);
    let told = Config::parse("[terminal]\nswap_ctrl_cmd = true\noption_as_meta = false").unwrap().terminal;
    assert!(told.swap_ctrl_cmd);
    assert!(!told.option_as_meta, "the key beside it is its own");
    assert!(!Config::parse("[terminal]\nswap_ctrl_cmd = false").unwrap().terminal.swap_ctrl_cmd);
    assert!(Config::parse("[terminal]\nswap_ctrl_cmd = \"yes\"").is_err(), "a word is not a yes or a no");
}

#[test]
fn the_template_names_the_key_at_its_default_beside_option_as_meta() {
    assert_eq!(TEMPLATE.lines().filter(|line| *line == "# swap_ctrl_cmd = false").count(), 1);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# option_as_meta") < at("# swap_ctrl_cmd") && at("# swap_ctrl_cmd") < at("# visual_bell"), "it is in the table of the panes, by the Option key");
    let line = TEMPLATE.lines().find(|line| line.starts_with("# swap_ctrl_cmd")).map(|line| format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert!(!Config::parse(&line).unwrap().terminal.swap_ctrl_cmd, "the line says what is already so");
}
