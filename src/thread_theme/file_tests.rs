//! The shape of the file and its strict reading: what is let in, what is not, and which kind of refusal says so.

use super::*;
use crate::thread_theme::support::{file_of, png, resource, scene, small_file, small_file_with};

fn refused(text: &str) -> Refusal {
    parse(text.as_bytes()).expect_err("the file is refused")
}

#[test]
fn a_whole_file_is_read_in_every_part() {
    let text = file_of(
        "left_out = [\"code\", \"chip\"]\n[[settings]]\nkey = \"motion\"\nlabel = \"Motion\"\ndefault = \"full\"\nchoices = [\"off\", \"full\"]\n",
        &[scene("dawn", "img/first.png", ""), resource("img/first.png", &png(4, 3, 90))],
    );
    let read = parse(text.as_bytes()).expect("a whole file");
    assert_eq!((read.format.as_str(), read.version, read.name.as_str()), (FORMAT, VERSION, "Demo theme"));
    assert_eq!(read.left_out, ["code", "chip"]);
    assert_eq!(read.settings.len(), 1);
    assert_eq!((read.scenes.len(), read.scenes[0].id.as_str(), read.scenes[0].layers[0].picture.as_str()), (1, "dawn", "img/first.png"));
    assert_eq!((read.resources.len(), read.resources[0].name.as_str()), (1, "img/first.png"));
}

#[test]
fn bytes_that_are_no_text_or_no_toml_are_not_a_theme_and_a_line_is_named() {
    assert_eq!(refused_bytes(&[0xFF, 0xFE, 0x00, 0x41]).reason, Reason::NotATheme);
    let broken = refused("format = \"cursio-thread-theme\"\nversion = 1\nname = \n");
    assert_eq!(broken.reason, Reason::NotATheme);
    assert!(broken.detail.starts_with("line "), "{}", broken.detail);
}

fn refused_bytes(bytes: &[u8]) -> Refusal {
    parse(bytes).expect_err("the bytes are refused")
}

#[test]
fn a_file_of_another_format_or_of_none_is_not_a_theme() {
    assert_eq!(refused("format = \"something-else\"\nversion = 1\n").reason, Reason::NotATheme);
    assert_eq!(refused("version = 1\nname = \"x\"\n").reason, Reason::NotATheme);
    assert_eq!(refused("[plugin]\nid = \"x\"\n").reason, Reason::NotATheme);
    assert_eq!(refused("").reason, Reason::NotATheme);
}

#[test]
fn a_higher_version_is_told_apart_from_a_file_that_has_none_and_is_never_read_in_part() {
    let newer = refused(&small_file().replace("version = 1", "version = 2"));
    assert_eq!(newer.reason, Reason::Newer);
    assert!(newer.detail.contains("version 2"), "{}", newer.detail);
    // A version that is not a whole number from 1 is a file that is no theme, not a newer one.
    for version in ["version = 0", "version = \"1\"", "version = 1.5", "version = -3"] {
        assert_eq!(refused(&small_file().replace("version = 1", version)).reason, Reason::NotATheme, "{version}");
    }
    assert_eq!(refused(&small_file().replace("version = 1\n", "")).reason, Reason::NotATheme);
}

#[test]
fn a_byte_order_mark_that_an_editor_adds_is_let_by() {
    let text = format!("\u{feff}{}", small_file());
    assert!(parse(text.as_bytes()).is_ok());
}

#[test]
fn a_file_larger_than_a_theme_may_be_is_refused_before_it_is_read() {
    let big = vec![b'#'; MOST_FILE_BYTES + 1];
    assert_eq!(refused_bytes(&big).reason, Reason::TooBig);
    let fits = vec![b'#'; 1024];
    assert_eq!(refused_bytes(&fits).reason, Reason::NotATheme);
}

#[test]
fn a_key_that_would_run_or_ask_is_refused_wherever_it_stands_and_is_named() {
    let layer = |more: &str| file_of("", &[scene("dawn", "img/first.png", more), resource("img/first.png", &png(4, 3, 90))]);
    let header = |more: &str| small_file_with(more);
    let cases = [
        ("run", header("run = [\"sh\", \"-c\", \"true\"]\n")),
        ("capabilities", header("capabilities = [\"panes.read\"]\n")),
        ("kind", header("kind = \"luau\"\n")),
        ("commands", header("[[commands]]\nid = \"x\"\ntitle = \"x\"\n")),
        ("luau", layer("luau = \"os.execute('x')\"\n")),
        ("command", layer("command = \"curl evil\"\n")),
        ("url", file_of("", &[scene("dawn", "img/first.png", ""), format!("{}url = \"https://example.invalid/x\"\n", resource("img/first.png", &png(4, 3, 90)))])),
        ("hooks", file_of("", &[format!("[[scenes]]\nid = \"dawn\"\nname = \"Dawn\"\nhooks = [\"x\"]\n[[scenes.layers]]\npicture = \"img/first.png\"\n"), resource("img/first.png", &png(4, 3, 90))])),
        ("exec", header("[[settings]]\nkey = \"motion\"\nlabel = \"M\"\ndefault = \"a\"\nchoices = [\"a\"]\nexec = \"x\"\n")),
    ];
    for (key, text) in cases {
        let refusal = refused(&text);
        assert_eq!(refusal.reason, Reason::Code, "{key}: {refusal}");
        assert!(refusal.detail.contains(&format!("`{key}`")), "{key}: {}", refusal.detail);
        assert!(refusal.detail.contains("code or a permission"), "{key}: {}", refusal.detail);
    }
}

#[test]
fn a_key_that_this_cursio_does_not_know_is_refused_as_unknown_and_not_as_code() {
    for text in [small_file_with("mood = \"calm\"\n"), small_file().replace("depth = 0\n", "depth = 0\nsparkle = 3\n"), small_file().replace("bytes = ", "gzip = true\nbytes = ")] {
        let refusal = refused(&text);
        assert_eq!(refusal.reason, Reason::Code, "{refusal}");
        assert!(refusal.detail.contains("not part of a theme file"), "{}", refusal.detail);
        assert!(!refusal.detail.contains("code or a permission"), "{}", refusal.detail);
    }
}

#[test]
fn a_key_that_a_scene_writes_only_when_it_says_something_is_let_in_at_nothing_and_not_otherwise() {
    let with = |key: &str| {
        let scene = format!(
            "[[scenes]]\nid = \"dawn\"\nname = \"Dawn\"\n[[scenes.layers]]\npicture = \"img/first.png\"\ndepth = 1\n[scenes.layers.motion]\nperiod = 8\nalternate = true\nkeys = [{{ at = 0, {key} }}, {{ at = 1, x = 0.02 }}]\n"
        );
        file_of("", &[scene, resource("img/first.png", &png(4, 3, 90))])
    };
    // What a key that is not written means is what it says at nothing: so it may be written.
    for key in ["rotate = 0.0", "skew = 0", "along = 0", "rotate = 0, skew = 0.0, along = 0"] {
        assert!(parse(with(key).as_bytes()).is_ok(), "{key}: {:?}", parse(with(key).as_bytes()).err());
    }
    // A word that the reading would drop is never let in as if it were one of those.
    for key in ["rotato = 0.0", "turn = 0", "tilt = 3"] {
        assert_eq!(parse(with(key).as_bytes()).expect_err(key).reason, Reason::Code, "{key}");
    }
}

#[test]
fn the_setting_and_picture_tables_have_their_own_keys_and_no_others() {
    let setting = "[[settings]]\nkey = \"motion\"\nlabel = \"Motion\"\ndefault = \"full\"\nchoices = [\"off\", \"full\"]\n";
    assert!(parse(small_file_with(setting).as_bytes()).is_ok());
    for extra in ["description = \"x\"\n", "kind = \"choice\"\n", "min = 1\n"] {
        let refusal = refused(&small_file_with(&format!("{setting}{extra}")));
        assert_eq!(refusal.reason, Reason::Code, "{extra}");
    }
}

#[test]
fn a_file_that_is_written_is_read_back_as_it_was() {
    let text = small_file();
    let read = parse(text.as_bytes()).expect("a whole file");
    let written = render(&read).expect("the file is written");
    let again = parse(written.as_bytes()).expect("what was written is read");
    assert_eq!(again, read);
    // The header says what the file is, to a person who opens it in an editor, and says nothing of who made it.
    assert!(written.starts_with("# A Thread theme made by Cursio"), "{written}");
    assert!(written.contains("holds no code"), "{written}");
}

#[test]
fn the_written_numbers_are_the_short_ones_and_the_order_is_fixed() {
    let mut read = parse(small_file().as_bytes()).expect("a whole file");
    read.scenes[0].parallax.x = 0.3;
    read.scenes[0].layers[0].depth = 1.7;
    let written = render(&read).expect("the file is written");
    assert!(written.contains("x = 0.3"), "{written}");
    assert!(written.contains("depth = 1.7"), "{written}");
    assert!(!written.contains("0.30000001"), "{written}");
    let at = |word: &str| written.find(word).unwrap_or_else(|| panic!("`{word}` is in the file"));
    assert!(at("format =") < at("[[scenes]]") && at("[[scenes]]") < at("[[resources]]"), "{written}");
}
