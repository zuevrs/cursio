//! A theme file chosen by hand (`Import theme` of the Appearance page, b3521) is read for its colours whatever it is called, a look is made of it and nothing else of what it says is
//! taken, and a file that is no theme is told so and writes nothing.

use super::*;

/// A Ghostty theme: the sixteen of the palette, and the colours of the text, the cursor and the selection.
fn ghostty_theme() -> String {
    let mut text = String::new();
    for (at, shade) in ["3b4252", "bf616a", "a3be8c", "ebcb8b", "81a1c1", "b48ead", "88c0d0", "e5e9f0", "4c566a", "bf616a", "a3be8c", "ebcb8b", "81a1c1", "b48ead", "8fbcbb", "eceff4"]
        .into_iter()
        .enumerate()
    {
        text.push_str(&format!("palette = {at}=#{shade}\n"));
    }
    text.push_str("background = #2e3440\nforeground = #d8dee9\ncursor-color = #d8dee9\nselection-background = #434c5e\n");
    text
}

fn color_xml(red: &str, green: &str, blue: &str) -> String {
    format!(
        "<dict><key>Red Component</key><real>{red}</real><key>Green Component</key><real>{green}</real><key>Blue Component</key><real>{blue}</real><key>Alpha Component</key><real>1</real><key>Color Space</key><string>sRGB</string></dict>"
    )
}

/// An iTerm `.itermcolors` file: sixteen shades of one blue-green, a black background and a white text.
fn itermcolors() -> String {
    let mut body = String::new();
    for at in 0..16 {
        body.push_str(&format!("<key>Ansi {at} Color</key>{}", color_xml("0.2", "0.4", "0.6")));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>{body}<key>Background Color</key>{}<key>Foreground Color</key>{}</dict></plist>\n",
        color_xml("0", "0", "0"),
        color_xml("1", "1", "1")
    )
}

fn put(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// A theme file read and kept in the folder of looks in one go, as the window's doors do it (`choose` then `keep`, which these tests go through `read` for): the look it made.
fn bring(path: &Path, dir: &Path) -> Result<SchemeFile, String> {
    let scheme = theme_file::read(path)?;
    theme_file::keep(dir, &scheme)?;
    Ok(scheme)
}

#[test]
fn a_ghostty_theme_file_with_no_extension_is_a_look_called_what_the_file_is() {
    let dir = tests_folder("theme-file-ghostty");
    let look = theme_file::read(&put(&dir, "Nord", ghostty_theme().as_bytes())).unwrap();
    assert_eq!((look.name.as_str(), look.id.as_str()), ("Nord", "imported-ghostty-nord"));
    assert_eq!((look.bg, look.fg, look.light), ([0x2e, 0x34, 0x40], [0xd8, 0xde, 0xe9], false));
    assert_eq!((look.ansi[1], look.ansi[15], look.selection), ([0xbf, 0x61, 0x6a], [0xec, 0xef, 0xf4], [0x43, 0x4c, 0x5e]));
}

#[test]
fn a_file_with_an_iterm_property_list_in_it_is_read_as_one_whatever_it_is_called() {
    let dir = tests_folder("theme-file-iterm");
    let named = theme_file::read(&put(&dir, "Solarized Dark.itermcolors", itermcolors().as_bytes())).unwrap();
    assert_eq!((named.name.as_str(), named.id.as_str()), ("Solarized Dark", "imported-iterm-solarized-dark"));
    assert_eq!((named.bg, named.fg, named.ansi[3]), ([0, 0, 0], [255, 255, 255], [51, 102, 153]));
    // The file panel shows every file: the same bytes under a name that says nothing, and with a byte-order mark before them, are the same look.
    let bare = theme_file::read(&put(&dir, "colours.txt", itermcolors().as_bytes())).unwrap();
    assert_eq!((bare.id.as_str(), bare.bg, bare.ansi[3]), ("imported-iterm-colours", [0, 0, 0], [51, 102, 153]));
    let marked = theme_file::read(&put(&dir, "marked", &[&[0xef, 0xbb, 0xbf][..], itermcolors().as_bytes()].concat())).unwrap();
    assert_eq!((marked.id.as_str(), marked.ansi[3]), ("imported-iterm-marked", [51, 102, 153]));
}

#[test]
fn a_whole_config_that_was_chosen_by_mistake_gives_its_colours_and_the_only_thing_written_is_the_look() {
    let dir = tests_folder("theme-file-config");
    let text = format!("font-family = Fira Code\nfont-size = 20\nscrollback-limit = 5000\nkeybind = ctrl+a=copy_to_clipboard\n{}", ghostty_theme());
    let path = put(&dir, "config", text.as_bytes());
    let looks = dir.join("schemes");
    let look = bring(&path, &looks).unwrap();
    let written: Vec<_> = std::fs::read_dir(&looks).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(written, [format!("{}.toml", look.id)], "one file, the look, beside no config and no undo record");
    let file = std::fs::read_to_string(looks.join(&written[0])).unwrap();
    assert!(!file.contains("Fira") && !file.contains("5000") && !file.contains("ctrl"), "only colours are in a look: {file}");
    assert_eq!(SchemeFile::parse(&look.id, &file).unwrap(), look, "and the file reads back as the look that was made");
}

#[test]
fn a_file_with_no_colour_in_it_is_told_so_and_writes_nothing() {
    let dir = tests_folder("theme-file-none");
    let looks = dir.join("schemes");
    let path = put(&dir, "notes.txt", b"nothing to do with colours\nfont-size = 14\n");
    let why = bring(&path, &looks).unwrap_err();
    assert!(why.contains("notes.txt") && why.contains("no colours"), "{why}");
    assert!(!looks.exists(), "the folder of looks is not even made for a file that gives no look");
    let xml = put(&dir, "empty.plist", b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>Name</key><string>x</string></dict></plist>");
    assert!(bring(&xml, &looks).is_err() && !looks.exists());
}

#[test]
fn a_file_saved_as_utf16_a_folder_and_a_file_that_is_not_there_each_say_what_is_wrong() {
    let dir = tests_folder("theme-file-wrong");
    let wide: Vec<u8> = [&[0xff, 0xfe][..], &"background = #101010\n".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()].concat();
    let why = theme_file::read(&put(&dir, "wide", &wide)).unwrap_err();
    assert!(why.contains("UTF-16"), "{why}");
    let why = theme_file::read(&dir).unwrap_err();
    assert!(why.contains("is not a file"), "{why}");
    let why = theme_file::read(&dir.join("not-there")).unwrap_err();
    assert!(why.contains("not-there"), "{why}");
}

#[test]
fn the_same_file_chosen_twice_is_one_look_and_a_name_that_is_not_ascii_still_makes_an_id_the_folder_takes() {
    let dir = tests_folder("theme-file-twice");
    let looks = dir.join("schemes");
    let path = put(&dir, "Nord", ghostty_theme().as_bytes());
    let (first, second) = (bring(&path, &looks).unwrap(), bring(&path, &looks).unwrap());
    assert_eq!(first, second);
    assert_eq!(std::fs::read_dir(&looks).unwrap().count(), 1);
    // A Unix file can have a bell in its name; a Windows file cannot (the system refuses the name, error 123), so there the name with the bell is left out and the others are tried.
    for name in ["Тёмная", "日本語", "🌙", "a\u{7}b", "."].into_iter().filter(|name| cfg!(unix) || !name.chars().any(char::is_control)) {
        let look = theme_file::read(&put(&dir, &format!("{name}.conf"), ghostty_theme().as_bytes())).unwrap();
        assert!(valid_id(&look.id), "{name:?} made the id {:?}", look.id);
        assert!(!look.name.is_empty() && !look.name.chars().any(char::is_control), "{name:?} made the name {:?}", look.name);
    }
    let long = "x".repeat(200);
    let look = theme_file::read(&put(&dir, &format!("{long}.conf"), ghostty_theme().as_bytes())).unwrap();
    assert!(look.name.chars().count() <= 60 && valid_id(&look.id), "{:?} {:?}", look.name, look.id);
}
