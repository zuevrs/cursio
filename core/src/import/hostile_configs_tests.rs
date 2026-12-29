//! The config of another terminal is a person's own file, written by hand over years and in any script: Lua with a quote that never closes, KDL with a
//! block that is not ended, TOML or YAML with a key of a letter of three bytes, a colour with a multi-byte letter where its hex digits go, a table of
//! keys one level too deep. Reading it for the settings and the keys that Cursio can take lists what it cannot and never panics (`mutate::run`).

use crate::testkit::mutate::{self, INPUTS};

fn corpus(files: &[&str]) -> Vec<Vec<u8>> {
    files.iter().map(|file| file.as_bytes().to_vec()).collect()
}

const WEZTERM: &[&str] = &[
    "local wezterm = require 'wezterm'\nlocal config = wezterm.config_builder()\nconfig.font = wezterm.font('JetBrains Mono')\nconfig.font_size = 13.5\nconfig.color_scheme = 'Dracula'\nconfig.window_background_opacity = 0.9\nreturn config\n",
    "return {\n  colors = { foreground = '#c0c0c0', background = '#101010', ansi = { '#000000', '#ff0000', '#00ff00', '#ffff00', '#0000ff', '#ff00ff', '#00ffff', '#ffffff' } },\n  keys = {\n    { key = 'h', mods = 'CTRL|SHIFT', action = wezterm.action.SplitHorizontal { domain = 'CurrentPaneDomain' } },\n    { key = 'w', mods = 'CMD', action = wezterm.action.CloseCurrentPane { confirm = true } },\n  },\n  leader = { key = 'a', mods = 'CTRL', timeout_milliseconds = 1000 },\n}\n",
    "config.font = wezterm.font_with_fallback { 'Fira Code', 'Noto Color Emoji' }\nconfig.window_padding = { left = 2, right = 2, top = 0, bottom = 0 }\nconfig.scrollback_lines = 10000\nconfig.enable_tab_bar = false\n",
    "config.keys = { { key = 'я', mods = 'CTRL', action = act.SendString '日本' }, { key = 'LeftArrow', mods = 'ALT', action = act.ActivatePaneDirection 'Left' } }\n--[[ a long\ncomment ]] config.font_size = \"14\"\nconfig.colors = { cursor_bg = '#é0é0é0' }\n",
    "config.font_size = 1e999\nconfig.scrollback_lines = -5\nconfig.window_background_opacity = 'x'\nconfig.colors = { ansi = {} }\nconfig.keys = {}\nconfig.keys = { {} }\nconfig.keys = { { key = '' } }\n",
];

const ZELLIJ: &[&str] = &[
    "keybinds {\n    normal {\n        bind \"Alt h\" { MoveFocus \"Left\"; }\n        bind \"Alt l\" { MoveFocus \"Right\"; }\n        bind \"Ctrl g\" { SwitchToMode \"locked\"; }\n    }\n    locked clear-defaults=true {\n        bind \"Ctrl g\" { SwitchToMode \"normal\"; }\n    }\n}\n",
    "keybinds clear-defaults=true {\n    shared_except \"locked\" {\n        bind \"Alt n\" { NewPane; }\n        bind \"Alt [\" \"Alt ]\" { GoToNextTab; }\n    }\n    pane { bind \"x\" { CloseFocus; SwitchToMode \"normal\"; } }\n}\nplugins { tab-bar { path \"tab-bar\" } }\n",
    "keybinds {\n    unbind \"Ctrl q\"\n    normal { bind \"я\" { NewTab; } bind \"日\" \"é\" { Quit; } bind \"\" { } bind { } }\n}\n",
    "keybinds {\n    normal {\n        bind \"Alt h\" { MoveFocus \"Left\"\n",
    "// a comment\n/- keybinds { }\nkeybinds r#\"raw\"# { }\nkeybinds \"x\" 1 2 3 { }\n",
];

const ALACRITTY_TOML: &[&str] = &[
    "[font]\nsize = 12.5\n[font.normal]\nfamily = \"Hack\"\nstyle = \"Regular\"\n[window]\nopacity = 0.95\npadding = { x = 4, y = 2 }\n[colors.primary]\nbackground = \"#101010\"\nforeground = \"0xc0c0c0\"\n[colors.normal]\nred = \"#ff0000\"\n",
    "[general]\nimport = [\"~/.config/alacritty/theme.toml\", \"/nonexistent/x.toml\"]\n[[keyboard.bindings]]\nkey = \"N\"\nmods = \"Control|Shift\"\naction = \"CreateNewWindow\"\n[[keyboard.bindings]]\nkey = \"я\"\nmods = \"Alt\"\nchars = \"\\u001bя\"\n",
    "[colors.primary]\nbackground = \"#é0é0é0\"\n[colors.cursor]\ncursor = \"日本語\"\n[font]\nsize = \"big\"\n[window]\nopacity = 1e99\n[scrolling]\nhistory = -1\n",
    "[font\nsize = \n[[keyboard.bindings\n= = =\n\"unclosed = 1\nkey = \"\"\"\nopen multi-line\n",
];

const ALACRITTY_YAML: &[&str] = &[
    "font:\n  size: 12.5\n  normal:\n    family: Hack\n    style: Regular\nwindow:\n  opacity: 0.95\n  padding: {x: 4, y: 2}\ncolors:\n  primary:\n    background: '0x101010'\n    foreground: \"#c0c0c0\"\n",
    "key_bindings:\n  - { key: N, mods: Control|Shift, action: SpawnNewInstance }\n  - { key: Я, mods: Alt, chars: \"\\x1bя\" }\n  - {}\n  - -\n",
    "colors:\n  primary: {background: '#é0é0é0'}\nfont: {size: ~}\nwindow: [1, 2]\n: : :\n\t- bad\n  \"unclosed: 1\n",
];

#[test]
fn a_wezterm_config_that_a_person_wrote_is_read_for_its_settings_and_keys_and_never_panics() {
    let given = mutate::run("wezterm.lua", &corpus(WEZTERM), INPUTS, 0x3e27, |input| {
        let text = String::from_utf8_lossy(input);
        let _ = super::wezterm::parse(&text);
        let _ = super::wezterm::keys(&text);
    });
    assert!(given >= INPUTS);
}

#[test]
fn a_zellij_config_that_a_person_wrote_is_read_for_its_keys_and_never_panics() {
    let given = mutate::run("zellij config.kdl", &corpus(ZELLIJ), INPUTS, 0x2e11, |input| {
        let _ = super::zellij::keys(&String::from_utf8_lossy(input));
    });
    assert!(given >= INPUTS);
}

#[test]
fn an_alacritty_config_in_toml_or_in_yaml_is_read_for_its_settings_and_keys_and_never_panics() {
    let nothing = |_: &str| None;
    let given = mutate::run("alacritty.toml", &corpus(ALACRITTY_TOML), INPUTS, 0xa1ac, |input| {
        let text = String::from_utf8_lossy(input);
        let _ = super::alacritty::parse_toml(&text, &nothing);
        let _ = super::alacritty::keys(&text);
    });
    assert!(given >= INPUTS);
    let given = mutate::run("alacritty.yml", &corpus(ALACRITTY_YAML), INPUTS, 0xa1a7, |input| {
        let text = String::from_utf8_lossy(input);
        let _ = super::alacritty::parse_yaml(&text);
        let _ = super::alacritty::keys(&text);
    });
    assert!(given >= INPUTS);
}

#[test]
fn a_config_of_a_very_long_line_or_a_deep_nest_is_read_in_a_time_that_its_size_deserves() {
    let long_lua = format!("config.font = '{}'\nconfig.keys = {}\n", "я".repeat(300_000), "{ ".repeat(20_000));
    mutate::within_cpu("a lua file of a long line and a deep nest", 1, || {
        let _ = super::wezterm::parse(&long_lua);
        let _ = super::wezterm::keys(&long_lua);
    });
    let deep_kdl = format!("keybinds {}\n", "{ normal ".repeat(20_000));
    mutate::within_cpu("a kdl file that nests twenty thousand blocks", 1, || super::zellij::keys(&deep_kdl));
    let deep_toml = format!("[font]\nsize = {}\n", "[".repeat(50_000));
    mutate::within_cpu("a toml file that nests fifty thousand brackets", 1, || super::alacritty::parse_toml(&deep_toml, &|_| None));
    let deep_yaml = format!("font: {}\n", "{a: ".repeat(30_000));
    mutate::within_cpu("a yaml file that nests thirty thousand maps", 1, || super::alacritty::parse_yaml(&deep_yaml));
}
