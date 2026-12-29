//! A theme, a colour file or a config that is saved as UTF-16 says so (t5 of `build103_rex_p3a_moving_in_keys_and_agent`; the hunt's b491). Read as UTF-8 it
//! was letters with NUL bytes between them: every key and colour of it was lost, and what came back was a look that read as "nothing found".

use super::key_files::read_keys;
use super::*;

/// The bytes of `text` as UTF-16, little-endian, with the byte-order mark that Windows editors write.
fn utf16_le(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

/// The same, big-endian.
fn utf16_be(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFE, 0xFF];
    bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
    bytes
}

fn without_the_mark(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes.drain(..2);
    bytes
}

const THEME: &str = "background = #2e3440\nforeground = #d8dee9\n";

#[test]
fn a_mark_of_either_order_says_utf16() {
    assert_eq!(wide_words(&utf16_le(THEME)), Some(UTF16_WORDS));
    assert_eq!(wide_words(&utf16_be(THEME)), Some(UTF16_WORDS));
    assert_eq!(UTF16_WORDS, "the file is saved as UTF-16, Cursio reads UTF-8");
}

#[test]
fn utf16_with_no_mark_is_known_by_its_nul_bytes() {
    assert_eq!(wide_words(&without_the_mark(utf16_le(THEME))), Some(UTF16_WORDS));
    assert_eq!(wide_words(&without_the_mark(utf16_be(THEME))), Some(UTF16_WORDS));
    // A config that mixes some other letters in with its English keeps enough NUL bytes.
    assert_eq!(wide_words(&without_the_mark(utf16_le("font-family = \"JetBrains Mono\"\ntheme = нордическая\n"))), Some(UTF16_WORDS));
}

#[test]
fn a_file_that_is_all_nul_bytes_or_has_a_utf32_mark_is_not_read_either() {
    assert_eq!(wide_words(&[0u8; 64]), Some(UTF16_WORDS));
    let mut thirty_two = vec![0xFF, 0xFE, 0x00, 0x00];
    thirty_two.extend(THEME.chars().flat_map(|ch| (ch as u32).to_le_bytes()));
    assert_eq!(wide_words(&thirty_two), Some("the file is saved as UTF-32, Cursio reads UTF-8"));
    let mut big_end = vec![0x00, 0x00, 0xFE, 0xFF];
    big_end.extend(THEME.chars().flat_map(|ch| (ch as u32).to_be_bytes()));
    assert_eq!(wide_words(&big_end), Some("the file is saved as UTF-32, Cursio reads UTF-8"));
}

#[test]
fn text_that_is_utf8_is_never_taken_for_it() {
    for text in ["", "a", "abc", THEME, "тема = нордическая\n", "title = \"ключ 键 🇷🇺 👨‍👩‍👧 é\"\n", "\u{feff}theme = nord\n"] {
        assert_eq!(wide_words(text.as_bytes()), None, "{text:?}");
    }
    // One stray NUL in a page of text is a damaged file, not a wide one: it is read as before.
    let mut damaged = "font-size = 12\n".repeat(300).into_bytes();
    damaged[100] = 0;
    assert_eq!(wide_words(&damaged), None);
    // A mark of UTF-8 is nothing to be told of.
    let mut with_mark = vec![0xEF, 0xBB, 0xBF];
    with_mark.extend(THEME.as_bytes());
    assert_eq!(wide_words(&with_mark), None);
}

#[test]
fn only_the_head_of_a_big_file_is_looked_at() {
    let mut text = THEME.repeat(200_000).into_bytes();
    assert!(text.len() > 4_000_000);
    assert_eq!(wide_words(&text), None);
    text.extend(vec![0u8; 8_000_000]);
    assert_eq!(wide_words(&text), None, "NUL bytes far past the first page are not what saved the file");
}

#[test]
fn the_line_names_the_file_and_the_cause_and_nothing_else() {
    let line = wide_line(Path::new("/home/a/.config/ghostty/themes/nord"), &utf16_le(THEME)).unwrap();
    assert_eq!(line, "cannot read /home/a/.config/ghostty/themes/nord: the file is saved as UTF-16, Cursio reads UTF-8");
    assert!(wide_line(Path::new("/x"), THEME.as_bytes()).is_none());
}

#[test]
fn a_config_saved_as_utf16_is_turned_away_with_the_line_for_each_terminal() {
    let home = tests_folder("wide-config");
    let config = home.join("config");
    std::fs::write(&config, utf16_le("font-size = 14\ntheme = nord\n")).unwrap();
    for source in [Source::Ghostty, Source::WezTerm, Source::Alacritty] {
        let said = load(source, &config, &home).unwrap_err();
        assert_eq!(said, format!("cannot read {}: the file is saved as UTF-16, Cursio reads UTF-8", config.display()));
        assert!(!said.contains('\0') && !said.contains('\u{fffd}'), "{said:?}");
    }
}

#[test]
fn a_ghostty_theme_saved_as_utf16_says_why_and_brings_no_colours() {
    let home = tests_folder("wide-ghostty-theme");
    let folder = home.join(".config/ghostty");
    std::fs::create_dir_all(folder.join("themes")).unwrap();
    let config = folder.join("config");
    std::fs::write(&config, "font-size = 13\ntheme = nord\n").unwrap();
    std::fs::write(folder.join("themes/nord"), utf16_le(THEME)).unwrap();
    let imported = load(Source::Ghostty, &config, &home).unwrap();
    assert!(imported.colours.is_none(), "a file that was not read brings nothing");
    assert_eq!(imported.font_size, Some(13.0), "the rest of the config is still read");
    let skips: Vec<_> = imported.skipped.iter().filter(|skip| skip.what == "theme \"nord\"").collect();
    assert_eq!(skips.len(), 1, "{:?}", imported.skipped);
    assert!(skips[0].why.ends_with("the file is saved as UTF-16, Cursio reads UTF-8"), "{}", skips[0].why);
    // The path as a person of the machine reads it: `/` between the folders on a Unix, `\` on Windows, and there no `\\?\` in front of the drive.
    let theme = Path::new("themes").join("nord");
    assert!(skips[0].why.contains(&theme.display().to_string()), "{}", skips[0].why);
    assert!(!skips[0].why.contains(r"\\?\"), "the line is read by a person: {}", skips[0].why);
    assert!(!skips[0].why.contains("not in a theme folder"), "the file is there, and the line must not say it is not: {}", skips[0].why);
}

#[test]
fn a_ghostty_theme_that_is_utf8_is_read_as_it_was() {
    let home = tests_folder("wide-ghostty-theme-ok");
    let folder = home.join(".config/ghostty");
    std::fs::create_dir_all(folder.join("themes")).unwrap();
    let config = folder.join("config");
    std::fs::write(&config, "theme = nord\n").unwrap();
    std::fs::write(folder.join("themes/nord"), THEME).unwrap();
    let imported = load(Source::Ghostty, &config, &home).unwrap();
    assert!(imported.colours.is_some());
    assert_eq!(imported.palette_name.as_deref(), Some("nord"));
    assert!(imported.skipped.iter().all(|skip| skip.what != "theme \"nord\""), "{:?}", imported.skipped);
}

#[test]
fn an_alacritty_colour_file_saved_as_utf16_says_why() {
    let home = tests_folder("wide-alacritty-import");
    let folder = home.join(".config/alacritty");
    std::fs::create_dir_all(&folder).unwrap();
    let config = folder.join("alacritty.toml");
    std::fs::write(&config, "import = [\"~/.config/alacritty/nord.toml\"]\n[font]\nsize = 11\n").unwrap();
    std::fs::write(folder.join("nord.toml"), utf16_le("[colors.primary]\nbackground = \"#2e3440\"\nforeground = \"#d8dee9\"\n")).unwrap();
    let imported = load(Source::Alacritty, &config, &home).unwrap();
    assert!(imported.colours.is_none());
    assert_eq!(imported.font_size, Some(11.0));
    let skips: Vec<_> = imported.skipped.iter().filter(|skip| skip.what == "import ~/.config/alacritty/nord.toml").collect();
    assert_eq!(skips.len(), 1, "{:?}", imported.skipped);
    assert!(skips[0].why.ends_with("the file is saved as UTF-16, Cursio reads UTF-8"), "{}", skips[0].why);
    assert!(!skips[0].why.contains("is not there"), "{}", skips[0].why);
}

#[test]
fn an_iterm_colour_file_saved_as_utf16_says_why_and_not_that_it_is_no_property_list() {
    let home = tests_folder("wide-iterm");
    let file = home.join("Nord.itermcolors");
    std::fs::write(&file, utf16_le("<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n<plist version=\"1.0\"><dict></dict></plist>\n")).unwrap();
    let said = load(Source::Iterm, &file, &home).unwrap_err();
    assert_eq!(said, format!("cannot read {}: the file is saved as UTF-16, Cursio reads UTF-8", file.display()));
    let keys = read_keys(KeySource::Iterm, &file).unwrap_err();
    assert_eq!(keys, said);
}

#[test]
fn a_file_of_keys_saved_as_utf16_says_why_and_one_that_is_utf8_with_a_mark_still_reads() {
    let home = tests_folder("wide-keys");
    let file = home.join("tmux.conf");
    std::fs::write(&file, utf16_le("bind c new-window\n")).unwrap();
    let said = read_keys(KeySource::Tmux, &file).unwrap_err();
    assert_eq!(said, format!("cannot read {}: the file is saved as UTF-16, Cursio reads UTF-8", file.display()));
    std::fs::write(&file, "\u{feff}bind c new-window\n").unwrap();
    let read = read_keys(KeySource::Tmux, &file).unwrap();
    assert!(!read.is_empty(), "a mark of UTF-8 is not in the way");
}

#[test]
fn the_files_of_five_megabytes_and_of_nothing_are_still_answered() {
    let home = tests_folder("wide-sizes");
    let file = home.join("config");
    std::fs::write(&file, b"").unwrap();
    assert!(load(Source::Ghostty, &file, &home).is_ok(), "an empty file is an empty read and not a wide one");
    std::fs::write(&file, vec![0u8; 5_000_000]).unwrap();
    assert!(load(Source::Ghostty, &file, &home).unwrap_err().ends_with("the file is saved as UTF-16, Cursio reads UTF-8"));
    std::fs::write(&file, "font-size = 12\n".repeat(330_000)).unwrap();
    assert!(load(Source::Ghostty, &file, &home).is_ok(), "five megabytes of text is read");
}
