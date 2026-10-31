//! The readers of keys (`tmux`, `zellij`, `kitty`, `herdr`, and the `keys` of WezTerm, Alacritty, Ghostty and iTerm2): each terminal's typical file
//! read for what each key comes to, the hostile files that every reader must meet in the same way, and (where the keymap is) that what the readers
//! write is what the keymap reads. The fixtures are the files in `key_fixtures/`, written for these tests; no text of another program's is copied.

use super::keys::MOST_KEYS;
use super::*;

const TMUX: &str = include_str!("key_fixtures/tmux.conf");
const ZELLIJ: &str = include_str!("key_fixtures/zellij.kdl");
const KITTY: &str = include_str!("key_fixtures/kitty.conf");
const HERDR: &str = include_str!("key_fixtures/herdr.toml");
const WEZTERM: &str = include_str!("key_fixtures/wezterm.lua");
const ALACRITTY_TOML: &str = include_str!("key_fixtures/alacritty.toml");
const ALACRITTY_YAML: &str = include_str!("key_fixtures/alacritty.yml");
const GHOSTTY: &str = include_str!("key_fixtures/ghostty.conf");
const ITERM: &str = include_str!("key_fixtures/iterm.plist");

fn tmux(text: &str) -> KeyRead {
    tmux::keys(text)
}
fn zellij(text: &str) -> KeyRead {
    zellij::keys(text)
}
fn kitty(text: &str) -> KeyRead {
    kitty::keys(text)
}
fn herdr(text: &str) -> KeyRead {
    herdr::keys(text)
}
fn wezterm(text: &str) -> KeyRead {
    wezterm::keys(text)
}
fn alacritty(text: &str) -> KeyRead {
    alacritty::keys(text)
}
fn ghostty(text: &str) -> KeyRead {
    ghostty::keys(text)
}
fn iterm(text: &str) -> KeyRead {
    plist::keys_iterm(text).unwrap_or_default()
}

/// A reader of keys: the text of a file in, the plan out.
type Reader = fn(&str) -> KeyRead;

/// Every reader, by the name of its terminal.
fn readers() -> Vec<(&'static str, Reader)> {
    let all: [(&'static str, Reader); 8] = [
        ("tmux", tmux),
        ("zellij", zellij),
        ("kitty", kitty),
        ("herdr", herdr),
        ("wezterm", wezterm),
        ("alacritty", alacritty),
        ("ghostty", ghostty),
        ("iterm", iterm),
    ];
    all.to_vec()
}

/// The plan for the key as the file wrote it.
fn plan<'a>(read: &'a KeyRead, key: &str) -> &'a KeyPlan {
    read.plans.iter().find(|plan| plan.found.key == key).unwrap_or_else(|| panic!("no plan for {key:?} in {:?}", read.plans.iter().map(|plan| &plan.found.key).collect::<Vec<_>>()))
}

/// The line that the plan gives, and the command it is for.
fn mapped(read: &KeyRead, key: &str) -> (String, &'static str) {
    let one = plan(read, key);
    (one.line.clone().unwrap_or_else(|| panic!("{key:?} has no line: {:?}", one.why)), one.ours.expect("a line has a command"))
}

fn why<'a>(read: &'a KeyRead, key: &str) -> &'a str {
    let one = plan(read, key);
    assert!(one.line.is_none() && one.ours.is_none(), "{key:?} has a line: {one:?}");
    one.why.as_deref().unwrap_or_else(|| panic!("{key:?} has no reason"))
}

/// What the readers must always hold for a plan.
fn well_formed(name: &str, read: &KeyRead) {
    for one in &read.plans {
        assert_eq!(one.line.is_some(), one.ours.is_some(), "{name}: a line and a command go together: {one:?}");
        assert_eq!(one.why.is_some(), one.line.is_none(), "{name}: a reason is for a key with no line: {one:?}");
        assert!(!one.found.key.is_empty(), "{name}: the key is told: {one:?}");
        assert!(unicode_segmentation::UnicodeSegmentation::graphemes(one.found.key.as_str(), true).count() <= 61, "{name}: the key is cut to what a row shows: {one:?}");
        assert!(one.found.does.chars().count() <= 130, "{name}: what it does is cut: {one:?}");
    }
    assert!(read.plans.len() <= MOST_KEYS, "{name}: {} keys", read.plans.len());
}

// ---- a typical file of each terminal ---------------------------------------------------------------------------------------

#[test]
fn tmux_keys_come_with_the_prefix_the_file_gives() {
    let read = tmux(TMUX);
    well_formed("tmux", &read);
    assert_eq!((read.mapped(), read.left()), (17, 4), "{:#?}", read.plans);
    assert_eq!(read.prefix.as_ref().and_then(|prefix| prefix.word.as_deref()), Some("ctrl-a"));
    assert_eq!(mapped(&read, "C-a c"), ("prefix c".to_string(), "new-tab"));
    assert_eq!(mapped(&read, "C-a &"), ("prefix &".to_string(), "close-tab"));
    assert_eq!(mapped(&read, "C-a n"), ("prefix n".to_string(), "next-tab"));
    assert_eq!(mapped(&read, "C-a p"), ("prefix p".to_string(), "previous-tab"));
    assert_eq!(mapped(&read, "C-a \""), ("prefix \"".to_string(), "split-down"), "tmux's -v is a line across, the new pane below");
    assert_eq!(mapped(&read, "C-a %"), ("prefix %".to_string(), "split-right"));
    assert_eq!(mapped(&read, "C-a x"), ("prefix x".to_string(), "close-pane"));
    assert_eq!(mapped(&read, "C-a z"), ("prefix z".to_string(), "zoom-pane"));
    assert_eq!(mapped(&read, "C-a h").1, "focus-pane-left");
    assert_eq!(mapped(&read, "C-a j").1, "focus-pane-down");
    assert_eq!(mapped(&read, "C-a k").1, "focus-pane-up");
    assert_eq!(mapped(&read, "C-a l").1, "focus-pane-right");
    assert_eq!(mapped(&read, "C-a H"), ("prefix shift-h".to_string(), "resize-pane-left"), "a capital letter is Shift");
    assert_eq!(mapped(&read, "C-a 1"), ("prefix 1".to_string(), "tab-1"), "base-index 1 makes window 1 the first tab");
    assert_eq!(mapped(&read, "C-a ,"), ("prefix ,".to_string(), "rename-tab"));
    assert_eq!(mapped(&read, "M-Left"), ("alt-left".to_string(), "previous-tab"), "a key with no prefix is a chord of its own");
    assert_eq!(mapped(&read, "M-Right"), ("alt-right".to_string(), "next-tab"));
    assert!(why(&read, "C-a C-a").contains("prefix"), "send-prefix is listed");
    assert!(why(&read, "C-a r").contains("source-file"));
    assert!(why(&read, "v").contains("copy mode"));
    assert!(why(&read, "C-a o").contains("display-popup"));
}

#[test]
fn zellij_keys_of_the_normal_mode_come_and_the_keys_of_other_modes_are_listed() {
    let read = zellij(ZELLIJ);
    well_formed("zellij", &read);
    assert_eq!((read.mapped(), read.left()), (14, 3), "{:#?}", read.plans);
    assert_eq!(mapped(&read, "Alt t"), ("alt-t".to_string(), "new-tab"));
    assert_eq!(mapped(&read, "Alt w").1, "close-tab");
    assert_eq!(mapped(&read, "Alt ]"), ("alt-]".to_string(), "next-tab"));
    assert_eq!(mapped(&read, "Alt [").1, "previous-tab");
    assert_eq!(mapped(&read, "Alt h"), ("alt-h".to_string(), "focus-pane-left"));
    assert_eq!(mapped(&read, "Alt Left"), ("alt-left".to_string(), "focus-pane-left"), "one bind of two keys is two plans");
    assert_eq!(mapped(&read, "Alt l").1, "focus-pane-right");
    assert_eq!(mapped(&read, "Alt 1"), ("alt-1".to_string(), "tab-1"));
    assert_eq!(mapped(&read, "Alt f").1, "zoom-pane");
    assert_eq!(mapped(&read, "Alt d").1, "split-down");
    assert_eq!(mapped(&read, "Alt r").1, "split-right");
    assert_eq!(mapped(&read, "Alt x"), ("alt-x".to_string(), "close-pane"), "an action and then a return to the normal mode is that action");
    assert_eq!(mapped(&read, "Alt p").1, "pop-out-pane");
    assert_eq!(mapped(&read, "Alt u").1, "move-tab-left", "a shared_except block that does not name normal reaches it");
    assert!(why(&read, "Alt n").contains("room"), "NewPane with no side is listed: zellij puts it where there is room");
    assert!(read.plans.iter().all(|one| one.found.key != "Alt z"), "a node that /- takes out is not read");
    assert_eq!(read.plans.iter().filter(|one| one.found.key == "Ctrl g").count(), 2, "the key of the normal mode and the key of the locked mode are two");
    assert!(read.plans.iter().any(|one| one.why.as_deref().is_some_and(|why| why.contains("locked mode"))));
    assert!(read.notes.iter().any(|note| note.contains("clears zellij's own keys")), "{:?}", read.notes);
}

#[test]
fn kitty_keys_come_and_a_sequence_of_two_is_the_prefix_and_a_key() {
    let read = kitty(KITTY);
    well_formed("kitty", &read);
    assert_eq!((read.mapped(), read.left()), (12, 5), "{:#?}", read.plans);
    assert_eq!(read.prefix.as_ref().and_then(|prefix| prefix.word.as_deref()), Some("ctrl-a"));
    assert_eq!(mapped(&read, "cmd+t"), ("cmd-t".to_string(), "new-tab"));
    assert_eq!(mapped(&read, "cmd+w").1, "close-tab");
    assert_eq!(mapped(&read, "cmd+shift+]"), ("cmd-shift-]".to_string(), "next-tab"));
    assert_eq!(mapped(&read, "cmd+shift+[").1, "previous-tab");
    assert_eq!(mapped(&read, "cmd+1"), ("cmd-1".to_string(), "tab-1"));
    assert_eq!(mapped(&read, "kitty_mod+enter"), ("ctrl-shift-enter".to_string(), "split-right"), "kitty_mod is ctrl+shift unless the file says");
    assert_eq!(mapped(&read, "kitty_mod+minus"), ("ctrl-shift--".to_string(), "split-down"));
    assert_eq!(mapped(&read, "kitty_mod+h"), ("ctrl-shift-h".to_string(), "focus-pane-left"));
    assert_eq!(mapped(&read, "ctrl+a>c"), ("prefix c".to_string(), "new-tab"));
    assert_eq!(mapped(&read, "ctrl+a>n").1, "next-tab");
    assert_eq!(mapped(&read, "ctrl+a>x").1, "close-pane");
    assert_eq!(mapped(&read, "cmd+equal"), ("cmd-=".to_string(), "bigger-text"));
    assert!(why(&read, "kitty_mod+f5").contains("load_config_file"));
    assert!(why(&read, "super+n").contains("window of its own"));
    assert!(why(&read, "hyper+a").contains("Hyper"));
    assert!(why(&read, "cmd+k").contains("clear_terminal"));
    assert!(why(&read, "ctrl+h").contains("rule"), "a key of --when-focus-on is listed");
}

#[test]
fn herdr_keys_come_as_the_notes_of_the_format_describe_them() {
    let read = herdr(HERDR);
    well_formed("herdr", &read);
    assert_eq!((read.mapped(), read.left()), (5, 4), "{:#?}", read.plans);
    assert_eq!(read.prefix.as_ref().and_then(|prefix| prefix.word.as_deref()), Some("ctrl-b"), "the first of the prefixes is read");
    assert!(read.notes.iter().any(|note| note.contains("several keys")), "{:?}", read.notes);
    assert_eq!(mapped(&read, "prefix+c"), ("prefix c".to_string(), "new-tab"));
    assert_eq!(mapped(&read, "prefix+&").1, "close-tab");
    assert_eq!(mapped(&read, "alt+]"), ("alt-]".to_string(), "next-tab"));
    assert_eq!(mapped(&read, "alt+h").1, "focus-pane-left");
    assert_eq!(mapped(&read, "prefix+3"), ("prefix 3".to_string(), "tab-3"));
    assert!(why(&read, "prefix+v").contains("which side"), "a split whose side the file does not say is listed");
    assert!(why(&read, "prefix+-").contains("which side"));
    assert!(why(&read, "prefix+w").contains("workspace_picker"));
    assert!(why(&read, "prefix+g").contains("program"));
}

#[test]
fn wezterm_keys_come_as_far_as_they_are_written_out() {
    let read = wezterm(WEZTERM);
    well_formed("wezterm", &read);
    assert_eq!((read.mapped(), read.left()), (7, 6), "{:#?}", read.plans);
    assert_eq!(read.prefix.as_ref().and_then(|prefix| prefix.word.as_deref()), Some("ctrl-a"), "the leader is the prefix");
    assert_eq!(mapped(&read, "CMD + t"), ("cmd-t".to_string(), "new-tab"));
    assert_eq!(mapped(&read, "CMD + w").1, "close-tab");
    assert_eq!(mapped(&read, "CMD + ALT + LeftArrow"), ("alt-cmd-left".to_string(), "focus-pane-left"));
    assert_eq!(mapped(&read, "CMD + 1"), ("cmd-1".to_string(), "tab-1"), "WezTerm counts its tabs from 0");
    assert_eq!(mapped(&read, "LEADER + SHIFT + |"), ("prefix shift-\\".to_string(), "split-right"), "SplitHorizontal is a pane to the right");
    assert_eq!(mapped(&read, "LEADER + -"), ("prefix -".to_string(), "split-down"));
    assert_eq!(mapped(&read, "LEADER + z"), ("prefix z".to_string(), "zoom-pane"));
    assert!(why(&read, "CMD + CTRL + f").contains("ToggleFullScreen"), "a bare action name is read");
    assert!(why(&read, "CTRL + T").contains("capital"));
    assert!(why(&read, "CMD + k").contains("more than one"));
    assert!(why(&read, "CMD + q").contains("computed"));
    assert!(why(&read, "CMD + n").contains("window"), "a table.insert is read");
    assert!(why(&read, "CTRL + SHIFT + v").contains("inside an if"));
    assert!(read.plans.iter().all(|one| one.found.key != "CMD + SHIFT + p"), "DisableDefaultAssignment takes a key away");
    assert!(read.plans.iter().all(|one| one.found.key != "CMD + y"), "a comment is not read");
}

#[test]
fn alacritty_keys_come_from_the_toml_and_from_the_older_yaml() {
    let read = alacritty(ALACRITTY_TOML);
    well_formed("alacritty", &read);
    assert_eq!((read.mapped(), read.left()), (4, 4), "{:#?}", read.plans);
    assert_eq!(mapped(&read, "V + Command"), ("cmd-v".to_string(), "paste"));
    assert_eq!(mapped(&read, "C + Command"), ("cmd-c".to_string(), "copy"));
    assert_eq!(mapped(&read, "Equals + Command"), ("cmd-=".to_string(), "bigger-text"));
    assert_eq!(mapped(&read, "F + Control + Shift"), ("ctrl-shift-f".to_string(), "find"), "a mode that says not in Vi or Search is no condition");
    assert!(why(&read, "N + Command").contains("CreateNewWindow"));
    assert!(why(&read, "K + Command").contains("text"));
    assert!(why(&read, "Space + Control + Shift").contains("ToggleViMode"));
    assert!(why(&read, "Return + Command").contains("program"));
    assert!(read.plans.iter().all(|one| one.found.key != "Q + Command"), "the action None takes a key away");
    let yaml = alacritty(ALACRITTY_YAML);
    well_formed("alacritty.yml", &yaml);
    assert_eq!((yaml.mapped(), yaml.left()), (3, 2), "{:#?}", yaml.plans);
    assert_eq!(mapped(&yaml, "V + Command"), ("cmd-v".to_string(), "paste"));
    assert_eq!(mapped(&yaml, "C + Command").1, "copy", "a binding in blocks of lines is read as one in braces is");
    assert_eq!(mapped(&yaml, "Minus + Command"), ("cmd--".to_string(), "smaller-text"));
    assert!(why(&yaml, "N + Command").contains("CreateNewWindow"));
}

#[test]
fn ghostty_keys_come_with_their_sequences_and_their_unbinds() {
    let read = ghostty(GHOSTTY);
    well_formed("ghostty", &read);
    assert_eq!((read.mapped(), read.left()), (12, 3), "{:#?}", read.plans);
    assert_eq!(read.prefix.as_ref().and_then(|prefix| prefix.word.as_deref()), Some("ctrl-a"));
    assert_eq!(mapped(&read, "cmd+t"), ("cmd-t".to_string(), "new-tab"));
    assert_eq!(mapped(&read, "cmd+w"), ("cmd-w".to_string(), "close-pane"), "close_surface is a pane");
    assert_eq!(mapped(&read, "cmd+shift+]").1, "next-tab");
    assert_eq!(mapped(&read, "cmd+shift+left_bracket"), ("cmd-shift-[".to_string(), "previous-tab"));
    assert_eq!(mapped(&read, "cmd+d"), ("cmd-d".to_string(), "split-right"));
    assert_eq!(mapped(&read, "cmd+shift+d").1, "split-down");
    assert_eq!(mapped(&read, "cmd+alt+left"), ("alt-cmd-left".to_string(), "focus-pane-left"));
    assert_eq!(mapped(&read, "cmd+shift+enter").1, "zoom-pane");
    assert_eq!(mapped(&read, "ctrl+="), ("ctrl-=".to_string(), "bigger-text"), "the equals sign is a key as well as the sign that parts the action");
    assert_eq!(mapped(&read, "cmd+3"), ("cmd-3".to_string(), "tab-3"));
    assert_eq!(mapped(&read, "ctrl+a>c"), ("prefix c".to_string(), "new-tab"));
    assert_eq!(mapped(&read, "ctrl+a>n").1, "next-tab");
    assert!(why(&read, "global:cmd+grave_accent").contains("every program"));
    assert!(why(&read, "cmd+k").contains("text"));
    assert!(why(&read, "cmd+n").contains("new_window"));
    assert!(read.plans.iter().all(|one| one.found.key != "cmd+q"), "unbind takes a key away");
}

#[test]
fn iterm2_keys_come_from_the_global_map_and_the_profile_over_it() {
    let read = iterm(ITERM);
    well_formed("iterm", &read);
    assert_eq!((read.mapped(), read.left()), (6, 3), "{:#?}", read.plans);
    assert_eq!(mapped(&read, "alt-cmd-left"), ("alt-cmd-left".to_string(), "focus-pane-left"), "every flag of the entry is kept: alt and cmd");
    assert_eq!(mapped(&read, "cmd-shift-]"), ("cmd-shift-]".to_string(), "move-tab-right"), "the key is told unshifted: a closing brace with Shift is a square bracket and Shift");
    assert_eq!(mapped(&read, "cmd-d"), ("cmd-d".to_string(), "split-right"), "split vertically is side by side");
    assert_eq!(mapped(&read, "cmd-shift-d"), ("cmd-shift-d".to_string(), "split-down"));
    assert_eq!(mapped(&read, "cmd-f").1, "find");
    assert_eq!(mapped(&read, "alt-right"), ("alt-right".to_string(), "focus-pane-right"), "the flags of the number pad and the keycode after them are not read");
    assert!(why(&read, "cmd-t").contains("window of its own"), "the profile's entry is over the global one");
    assert!(why(&read, "ctrl-l").contains("types text"));
    assert!(why(&read, "cmd-1").contains("do not agree"), "numbers 0 to 3 are listed and never guessed");
}

// ---- what every reader must meet in the same way ---------------------------------------------------------------------------

#[test]
fn an_empty_file_has_no_keys_in_any_reader() {
    for (name, read) in readers() {
        for text in ["", "\n\n", "   \t\n"] {
            let got = read(text);
            assert!(got.is_empty(), "{name}: {text:?} gave {got:?}");
            assert!(got.notes.is_empty(), "{name}: {:?}", got.notes);
        }
    }
}

/// A file with more keys than a person has: lines that each name a key of their own, in the words of each terminal.
fn flood(name: &str, count: usize) -> String {
    let mut text = String::new();
    match name {
        "tmux" => (0..count).for_each(|at| text.push_str(&format!("bind k{at} new-window\n"))),
        "kitty" => (0..count).for_each(|at| text.push_str(&format!("map ctrl+k{at} new_tab\n"))),
        "ghostty" => (0..count).for_each(|at| text.push_str(&format!("keybind = cmd+k{at}=new_tab\n"))),
        "zellij" => {
            text.push_str("keybinds {\nnormal {\n");
            (0..count).for_each(|at| text.push_str(&format!("bind \"Alt k{at}\" {{ NewTab; }}\n")));
            text.push_str("}\n}\n");
        }
        "wezterm" => {
            text.push_str("config.keys = {\n");
            (0..count).for_each(|at| text.push_str(&format!("{{ key = 'k{at}', mods = 'CMD', action = act.SpawnTab 'CurrentPaneDomain' }},\n")));
            text.push_str("}\n");
        }
        "alacritty" => (0..count).for_each(|at| text.push_str(&format!("[[keyboard.bindings]]\nkey = \"K{at}\"\nmods = \"Command\"\naction = \"Paste\"\n"))),
        "herdr" => {
            text.push_str("[keys]\n");
            (0..count).for_each(|at| text.push_str(&format!("action_{at} = \"alt+k{at}\"\n")));
        }
        _ => {
            text.push_str("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>GlobalKeyMap</key><dict>");
            (0..count).for_each(|at| text.push_str(&format!("<key>0x{:x}-0x100000</key><dict><key>Action</key><integer>27</integer></dict>", 0x100 + at)));
            text.push_str("</dict></dict></plist>");
        }
    }
    text
}

#[test]
fn a_file_with_more_keys_than_a_person_has_is_cut_and_says_so() {
    for (name, read) in readers() {
        let got = read(&flood(name, 3000));
        well_formed(name, &got);
        assert_eq!(got.plans.len(), MOST_KEYS, "{name}: {} keys", got.plans.len());
        assert!(got.notes.iter().any(|note| note.contains("500")), "{name}: {:?}", got.notes);
    }
}

#[test]
fn a_file_of_five_megabytes_is_met_whatever_it_holds() {
    let one_line = "x".repeat(5 * 1024 * 1024);
    let many_lines = "bind c new-window # a binding of tmux, of kitty, of anyone\n".repeat(5 * 1024 * 1024 / 59);
    let braces = "{".repeat(5 * 1024 * 1024);
    for (name, read) in readers() {
        for text in [&one_line, &many_lines, &braces] {
            let started = std::time::Instant::now();
            let got = read(text);
            well_formed(name, &got);
            assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(60)), "{name} took {:?}", started.elapsed());
        }
    }
    let long_line = tmux(&format!("bind c new-window {}\nbind n next-window\n", "x".repeat(5000)));
    assert_eq!(long_line.plans.len(), 1, "a line of more than 4096 bytes is not read and the next one is");
    assert!(long_line.notes.iter().any(|note| note.contains("longer")), "{:?}", long_line.notes);
}

#[test]
fn a_binding_is_one_when_the_file_gives_it_twice_and_the_later_one_wins() {
    let cases: [(&str, Reader, &str, &str, &str); 6] = [
        ("tmux", tmux, "bind c new-window\nbind c kill-window\n", "C-b c", "close-tab"),
        ("kitty", kitty, "map ctrl+t new_tab\nmap ctrl+t close_tab\n", "ctrl+t", "close-tab"),
        ("ghostty", ghostty, "keybind = cmd+t=new_tab\nkeybind = cmd+t=close_tab\n", "cmd+t", "close-tab"),
        ("zellij", zellij, "keybinds { normal { bind \"Alt t\" { NewTab; }\nbind \"Alt t\" { CloseTab; } } }", "Alt t", "close-tab"),
        (
            "wezterm",
            wezterm,
            "config.keys = { { key = 't', mods = 'CMD', action = act.SpawnTab 'CurrentPaneDomain' }, { key = 't', mods = 'CMD', action = act.CloseCurrentTab } }",
            "CMD + t",
            "close-tab",
        ),
        (
            "alacritty",
            alacritty,
            "[[keyboard.bindings]]\nkey = \"T\"\nmods = \"Command\"\naction = \"Paste\"\n[[keyboard.bindings]]\nkey = \"T\"\nmods = \"Command\"\naction = \"Copy\"\n",
            "T + Command",
            "copy",
        ),
    ];
    for (name, read, text, key, command) in cases {
        let got = read(text);
        assert_eq!(got.plans.len(), 1, "{name}: {:?}", got.plans);
        assert_eq!(plan(&got, key).ours, Some(command), "{name}");
    }
    // A key taken away after it was bound is not bound.
    for (name, read, text) in [
        ("tmux", tmux as fn(&str) -> KeyRead, "bind c new-window\nunbind c\n"),
        ("kitty", kitty, "map ctrl+t new_tab\nmap ctrl+t no_op\n"),
        ("ghostty", ghostty, "keybind = cmd+t=new_tab\nkeybind = cmd+t=unbind\n"),
        ("zellij", zellij, "keybinds { normal { bind \"Alt t\" { NewTab; }\nunbind \"Alt t\" } }"),
        ("alacritty", alacritty, "[[keyboard.bindings]]\nkey = \"T\"\nmods = \"Command\"\naction = \"Paste\"\n[[keyboard.bindings]]\nkey = \"T\"\nmods = \"Command\"\naction = \"None\"\n"),
    ] {
        assert!(read(text).plans.is_empty(), "{name}");
    }
}

#[test]
fn a_modifier_cursio_has_is_read_and_one_it_lacks_is_listed() {
    // `super` is Command on a Mac, in every terminal that has the word.
    assert_eq!(mapped(&kitty("map super+t new_tab"), "super+t").0, "cmd-t");
    assert_eq!(mapped(&ghostty("keybind = super+t=new_tab"), "super+t").0, "cmd-t");
    assert_eq!(mapped(&zellij("keybinds { normal { bind \"Super t\" { NewTab; } } }"), "Super t").0, "cmd-t");
    assert_eq!(mapped(&herdr("[keys]\nnew_tab = \"super+t\""), "super+t").0, "cmd-t");
    assert_eq!(mapped(&wezterm("config.keys = { { key = 't', mods = 'SUPER', action = act.SpawnTab 'CurrentPaneDomain' } }"), "SUPER + t").0, "cmd-t");
    assert_eq!(mapped(&alacritty("[[keyboard.bindings]]\nkey = \"T\"\nmods = \"Super\"\naction = \"Paste\""), "T + Super").0, "cmd-t");
    // `hyper` is a key that Cursio has none of.
    assert!(why(&kitty("map hyper+t new_tab"), "hyper+t").contains("Hyper"));
    assert!(why(&ghostty("keybind = hyper+t=new_tab"), "hyper+t").contains("Hyper"));
    assert!(why(&wezterm("config.keys = { { key = 't', mods = 'HYPER', action = act.SpawnTab 'CurrentPaneDomain' } }"), "HYPER + t").contains("Hyper"));
    assert!(why(&zellij("keybinds { normal { bind \"Hyper t\" { NewTab; } } }"), "Hyper t").contains("Hyper"));
    // A key with no Command, Control or Option would be taken from every program in a pane.
    assert!(why(&kitty("map shift+t new_tab"), "shift+t").contains("every program"));
    assert!(why(&ghostty("keybind = t=new_tab"), "t").contains("every program"));
    // A modifier that is a state and not a key.
    assert!(why(&kitty("map caps_lock+t new_tab"), "caps_lock+t").contains("caps_lock"));
}

#[test]
fn the_tmux_prefix_is_listed_and_mapped_only_where_cursio_has_a_prefix() {
    let own = tmux("set -g prefix C-a\nbind c new-window\n");
    assert_eq!(own.prefix.as_ref().map(|prefix| (prefix.found.key.as_str(), prefix.word.as_deref())), Some(("C-a", Some("ctrl-a"))));
    assert_eq!(mapped(&own, "C-a c").0, "prefix c");
    let default = tmux("bind c new-window\n");
    assert_eq!(default.prefix.as_ref().and_then(|prefix| prefix.word.as_deref()), Some("ctrl-b"), "tmux's own prefix when the file says none");
    let none_used = tmux("bind -n M-1 select-window -t :1\n");
    assert!(none_used.prefix.is_none(), "a file with no key after the prefix has no prefix to bring");
    assert_eq!(mapped(&none_used, "M-1").0, "alt-1");
    let off = tmux("set -g prefix None\nbind c new-window\n");
    assert!(off.prefix.is_none());
    assert!(why(&off, "prefix c").contains("prefix off"), "{:?}", off.plans);
    let odd = tmux("set -g prefix C-Fancy\nbind c new-window\n");
    assert!(odd.prefix.as_ref().is_some_and(|prefix| prefix.word.is_none() && prefix.why.is_some()), "{:?}", odd.prefix);
    assert!(odd.plans.iter().all(|one| !one.is_mapped()), "a key after a prefix that is not a key cannot be pressed: {:?}", odd.plans);
    let second = tmux("set -g prefix2 C-s\n");
    assert!(why(&second, "C-s").contains("second prefix"));
    // Keys of the prefix table that follow another first key than the most used are not given.
    let two = kitty("map ctrl+a>c new_tab\nmap ctrl+a>n next_tab\nmap ctrl+b>x close_window\n");
    assert_eq!(two.prefix.as_ref().and_then(|prefix| prefix.word.as_deref()), Some("ctrl-a"));
    assert!(why(&two, "ctrl+b>x").contains("one prefix"));
}

#[test]
fn a_key_of_another_layout_is_the_key_as_it_is_typed() {
    assert_eq!(mapped(&kitty("map cmd+\u{f6} new_tab"), "cmd+\u{f6}").0, "cmd-\u{f6}");
    assert_eq!(mapped(&ghostty("keybind = cmd+\u{439}=new_tab"), "cmd+\u{439}").0, "cmd-\u{439}");
    assert_eq!(mapped(&tmux("bind \u{439} new-window"), "C-b \u{439}").0, "prefix \u{439}");
    assert_eq!(mapped(&zellij("keybinds { normal { bind \"Alt \u{e7}\" { NewTab; } } }"), "Alt \u{e7}").0, "alt-\u{e7}");
    // A key that is more than one character (a letter with its accent made of two, a flag, a family) is told whole as a reason, and never cut in the middle.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    for (name, read, text) in [
        ("tmux", tmux as fn(&str) -> KeyRead, format!("bind {family} new-window")),
        ("kitty", kitty, format!("map cmd+{family} new_tab")),
        ("ghostty", ghostty, format!("keybind = cmd+{family}=new_tab")),
    ] {
        let got = read(&text);
        assert_eq!(got.plans.len(), 1, "{name}");
        assert!(got.plans[0].why.as_deref().is_some_and(|why| why.contains("no key called")), "{name}: {:?}", got.plans[0]);
        assert!(got.plans[0].found.key.contains(family), "{name}: {:?}", got.plans[0]);
    }
    // A long key is cut between whole clusters.
    let long = family.repeat(100);
    let got = kitty(&format!("map cmd+{long} new_tab"));
    let key = got.plans[0].found.key.trim_end_matches('\u{2026}');
    assert!(unicode_segmentation::UnicodeSegmentation::graphemes(key.trim_start_matches("cmd+"), true).all(|cluster| cluster == family), "{key:?}");
}

#[test]
fn a_comment_that_looks_like_a_binding_is_not_one() {
    assert!(tmux("# bind c new-window\n   # bind n next-window\n").plans.is_empty());
    assert!(kitty("# map cmd+t new_tab\n").plans.is_empty());
    assert!(ghostty("# keybind = cmd+t=new_tab\n").plans.is_empty());
    assert!(zellij("keybinds { normal {\n// bind \"Alt t\" { NewTab; }\n/* bind \"Alt w\" {\n CloseTab; } */\n} }").plans.is_empty());
    assert!(wezterm("config.keys = {\n-- { key = 't', mods = 'CMD', action = act.SpawnTab 'CurrentPaneDomain' },\n--[[ { key = 'w', mods = 'CMD', action = act.CloseCurrentTab }, ]]\n}").plans.is_empty());
    assert!(herdr("[keys]\n# new_tab = \"prefix+c\"\n").plans.is_empty());
    assert!(alacritty("# [[keyboard.bindings]]\n# key = \"V\"\n").plans.is_empty());
    assert!(tmux("set -g status-left '#[fg=red] bind c new-window'\n").plans.is_empty(), "a word of another command is not a binding");
    // A hash that is not at the start of a word is part of the word.
    assert_eq!(tmux("bind c send-keys 'a#b'\n").plans.len(), 1);
}

#[test]
fn a_binding_of_the_mouse_and_a_key_table_are_listed_and_not_mapped() {
    let read = tmux("bind -n MouseDown1Pane select-pane -t =\nbind -T mytable x kill-pane\nbind -n WheelUpPane copy-mode\n");
    assert_eq!(read.mapped(), 0, "{:#?}", read.plans);
    assert!(why(&read, "MouseDown1Pane").contains("mouse"));
    assert!(why(&read, "x").contains("key table"));
}

#[test]
fn a_binding_of_more_than_one_command_is_listed_except_the_pair_that_moves_a_tab() {
    let read = tmux("bind c new-window \\; split-window\nbind < swap-window -t -1 \\; select-window -t -1\nbind > swap-window -t +1 \\; select-window -t +1\n");
    assert!(why(&read, "C-b c").contains("more than one"), "{:#?}", read.plans);
    assert_eq!(mapped(&read, "C-b <"), ("prefix <".to_string(), "move-tab-left"));
    assert_eq!(mapped(&read, "C-b >").1, "move-tab-right");
}

#[test]
fn every_reader_keeps_its_plans_well_formed_on_junk() {
    let junk = [
        "bind",
        "bind -",
        "bind -T",
        "bind c",
        "map",
        "map ctrl+",
        "map ++ new_tab",
        "keybind =",
        "keybind = =",
        "keybind = ctrl+==",
        "keybinds {",
        "keybinds { normal { bind { } } }",
        "keybinds { normal { bind \"\" { NewTab; } } }",
        "config.keys = {",
        "config.keys = { { key = , mods = } }",
        "config.keys = { { } }",
        "table.insert(config.keys",
        "[keys]\nprefix = 5\nnew_tab = 7",
        "[[keyboard.bindings]]\nkey = 1",
        "key_bindings:\n  - { key: , mods: ",
        "\u{0}\u{1}\u{2}",
    ];
    for (name, read) in readers() {
        for text in junk {
            well_formed(name, &read(text));
        }
    }
}

// ---- what the readers write is what the keymap reads ------------------------------------------------------------------------

#[cfg(feature = "gui")]
mod with_the_keymap {
    use super::*;
    use crate::keymap::edit::Token;
    use crate::keymap::table::ROWS;

    fn everything() -> Vec<(&'static str, KeyRead)> {
        vec![
            ("tmux", tmux(TMUX)),
            ("zellij", zellij(ZELLIJ)),
            ("kitty", kitty(KITTY)),
            ("herdr", herdr(HERDR)),
            ("wezterm", wezterm(WEZTERM)),
            ("alacritty", alacritty(ALACRITTY_TOML)),
            ("alacritty.yml", alacritty(ALACRITTY_YAML)),
            ("ghostty", ghostty(GHOSTTY)),
            ("iterm", iterm(ITERM)),
        ]
    }

    fn rebindable(id: &str) -> bool {
        ROWS.iter().any(|row| row.id == id && row.rebindable)
    }

    #[test]
    fn every_word_a_reader_gives_is_a_key_that_the_keymap_reads_back_as_it_is() {
        for (name, read) in everything() {
            assert!(read.mapped() > 0, "{name}");
            for one in read.plans.iter().filter(|one| one.is_mapped()) {
                let word = one.line.as_deref().unwrap_or_default();
                let token = Token::parse(word).unwrap_or_else(|| panic!("{name}: {word:?} is no key of the keymap ({one:?})"));
                assert_eq!(token.unparse(), word, "{name}: the keymap writes {word:?} another way");
                let id = one.ours.unwrap_or_default();
                assert!(rebindable(id), "{name}: {id} is not a command that can be rebound ({one:?})");
            }
            for prefix in read.prefix.iter().filter_map(|prefix| prefix.word.as_deref()) {
                assert_eq!(Token::parse(prefix).map(|token| token.unparse()).as_deref(), Some(prefix), "{name}: the prefix {prefix:?}");
            }
        }
    }

    #[test]
    fn every_command_in_a_table_of_words_is_one_that_can_be_rebound() {
        let tables: [(&str, &[super::super::keys::Rule]); 7] = [
            ("tmux", tmux::RULES),
            ("zellij", zellij::RULES),
            ("kitty", kitty::RULES),
            ("herdr", herdr::RULES),
            ("wezterm", wezterm::KEY_RULES),
            ("alacritty", alacritty::KEY_RULES),
            ("ghostty", ghostty::KEY_RULES),
        ];
        for (name, table) in tables {
            for rule in table {
                assert!(rebindable(rule.ours), "{name}: {} is not a command that can be rebound ({})", rule.ours, rule.theirs);
            }
        }
        for action in plist::ITERM_ACTIONS {
            if let Some(id) = action.ours {
                assert!(rebindable(id), "iterm: {id} ({})", action.name);
            }
        }
        for id in super::super::keys::TAB_IDS {
            assert!(rebindable(id), "{id}");
        }
    }
}
