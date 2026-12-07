//! The lookup of a file's type and the table it reads: the order a name is read in, that no key is in two rows, that every picture is a real file and every file
//! of `assets/file_icons/` is used, and that a hue the colour table already gave a language is the one the row has.

use super::*;
use crate::config::FileIcons;
use crate::theme::{Appearance, Theme};
use gpui_kit::AssetSource;
use std::collections::HashSet;

fn name_of(file: &str) -> Option<&'static str> {
    find(file).map(|row| row.name)
}

#[test]
fn a_file_is_told_by_its_whole_name_before_its_extension() {
    assert_eq!(name_of("Cargo.toml"), Some("Cargo manifest"));
    assert_eq!(name_of("deps.toml"), Some("TOML"));
    assert_eq!(name_of("package.json"), Some("Node manifest"));
    assert_eq!(name_of("data.json"), Some("JSON"));
    assert_eq!(name_of("pnpm-lock.yaml"), Some("Lock file"));
    assert_eq!(name_of("settings.yaml"), Some("YAML"));
    assert_eq!(name_of("Dockerfile"), Some("Container"));
    assert_eq!(name_of("Makefile"), Some("Build script"));
    assert_eq!(name_of("LICENSE"), Some("Licence"));
    assert_eq!(name_of("README"), Some("Readme"));
}

#[test]
fn a_dotfile_is_told_by_its_first_word_and_a_dotfile_with_no_row_is_not_told() {
    assert_eq!(name_of(".env"), Some("Environment"));
    assert_eq!(name_of(".env.local"), Some("Environment"));
    assert_eq!(name_of(".env.production.example"), Some("Environment"));
    assert_eq!(name_of(".eslintrc.json"), Some("Settings"));
    assert_eq!(name_of(".bashrc"), Some("Shell"));
    assert_eq!(name_of(".gitignore"), Some("Git"));
    assert_eq!(name_of(".DS_Store"), None, "what a disk keeps for itself has no picture of its own");
    assert_eq!(name_of(".unknownrc"), None);
    assert_eq!(name_of(".config.unknown"), Some("Settings"), "`config` is a word of its own as a dotfile's first");
}

#[test]
fn what_follows_each_dot_is_read_longest_first_and_the_last_word_is_the_fallback() {
    assert_eq!(name_of("app.gradle.kts"), Some("Java build"), "two words are one key and win over the last word");
    assert_eq!(name_of("main.kts"), Some("Kotlin"));
    assert_eq!(name_of("a.b.c.rs"), Some("Rust"));
    assert_eq!(name_of("backup.tar.gz"), Some("Tarball"));
    assert_eq!(name_of("notes.pdf.txt"), Some("Plain text"), "the last word says what it is, not the one before");
    assert_eq!(name_of("rust"), None, "a name with no dot is not an extension");
}

#[test]
fn the_case_of_a_name_never_matters_and_a_path_is_told_by_its_last_part() {
    assert_eq!(name_of("MAIN.RS"), Some("Rust"));
    assert_eq!(name_of("CARGO.TOML"), Some("Cargo manifest"));
    assert_eq!(name_of("src/deep/Main.Rs"), Some("Rust"));
    assert_eq!(name_of("src/main.rs/"), Some("Rust"), "a path that ends in a separator is told by what is before it");
    assert_eq!(name_of("src.rs/Makefile"), Some("Build script"), "a folder's name is not the file's");
    assert_eq!(name_of("docs/Paper.Pdf"), Some("PDF"));
}

#[test]
fn a_name_no_row_has_is_none_and_nothing_panics_on_odd_names() {
    for name in ["", ".", "..", "...", "noextension", "weird.", "a.unknown", "a.b.unknown", ".unknown", "/", "dir/"] {
        assert!(find(name).is_none(), "{name:?} has no type");
    }
    for name in ["отчёт 📊.rs", "🇷🇺 flags.md", "דוח שנתי.md", "e\u{301}.rs", "a b c.toml", "İ.RS"] {
        let _ = find(name);
    }
    assert_eq!(name_of("отчёт 📊.rs"), Some("Rust"));
    assert_eq!(name_of("a b c.toml"), Some("TOML"));
    assert_eq!(name_of(&format!("{}.rs", "й".repeat(50_000))), Some("Rust"));
    assert!(find(&"x".repeat(100_000)).is_none());
}

#[test]
fn a_key_is_written_the_way_the_lookup_makes_a_name_and_is_in_one_row_only() {
    let (mut names, mut extensions) = (HashSet::new(), HashSet::new());
    for row in ROWS {
        assert!(!row.name.is_empty() && !row.names.is_empty() | !row.extensions.is_empty(), "{} has no key", row.name);
        for key in row.names {
            assert_eq!(*key, key.to_ascii_lowercase(), "{key}: names are in lower case, as the lookup makes them");
            assert!(!key.is_empty() && !key.contains('/'), "{key} is a name and not a place");
            assert!(names.insert(*key), "{key} is the name of two rows");
        }
        for key in row.extensions {
            assert_eq!(*key, key.to_ascii_lowercase(), "{key}: extensions are in lower case");
            assert!(!key.is_empty() && !key.starts_with('.') && !key.contains('/'), "{key}: an extension has no dot before it");
            assert!(extensions.insert(*key), "{key} is the extension of two rows");
        }
    }
    assert!(ROWS.len() > 100, "the table is about a hundred and thirty types");
}

#[test]
fn every_row_has_a_picture_that_is_drawn_and_every_picture_of_the_folder_is_the_picture_of_a_row() {
    let mut shown = HashSet::new();
    for row in ROWS {
        let drawn = crate::assets::Assets.load(row.picture).unwrap();
        assert!(drawn.is_some(), "{}: {} is not a picture the window has", row.name, row.picture);
        shown.insert(row.picture);
    }
    for (path, _) in pic::ICONS {
        // A small picture is the one of a row's picture at 12 points: the row says the full one.
        let full = path.strip_suffix("-small.svg").map(|stem| format!("{stem}.svg"));
        assert!(shown.contains(path) || full.is_some_and(|full| shown.contains(full.as_str())), "{path} is in assets/file_icons/ and no row says it");
    }
}

#[test]
fn a_hue_the_colour_table_already_gave_a_file_is_the_hue_of_its_row() {
    for row in ROWS {
        for extension in row.extensions {
            let file = format!("x.{extension}");
            if let Some(told) = Hue::of(&file, false) {
                assert_eq!(row.hue, told, "{file}: the row `{}` and the colour table say two hues", row.name);
            }
        }
    }
}

#[test]
fn the_ink_of_a_file_is_the_tint_of_its_rows_hue_and_a_file_with_no_row_is_told_as_it_was() {
    let theme = Theme::new(Appearance::Dark);
    let tint = |hue| crate::file_icon_colour::tint(hue, &theme);
    assert_eq!(crate::files_list::icon_ink(FileIcons::Colour, "app.rb", false, &theme), tint(Hue::Swift));
    assert_eq!(crate::files_list::icon_ink(FileIcons::Colour, "deploy.pdf", false, &theme), tint(Hue::Docs));
    assert_eq!(crate::files_list::icon_ink(FileIcons::Colour, "tool.py", false, &theme), tint(Hue::Python));
    // A name that no row has and the colour table has not either keeps the ink of the row.
    assert_eq!(crate::files_list::icon_ink(FileIcons::Colour, "a.unknown", false, &theme), theme.text_faint);
    // A file that only the colour table knows (it tells a dotfile with a word that no row has as a dotfile) is still told.
    assert_eq!(crate::files_list::icon_ink(FileIcons::Colour, ".unknownrc", false, &theme), tint(Hue::Dotfile));
    // A folder is told by the old table and never by a row: a folder named like a file has the folder's ink.
    assert_eq!(crate::files_list::icon_ink(FileIcons::Colour, "main.rs", true, &theme), theme.text_dim);
    assert_eq!(crate::files_list::icon_ink(FileIcons::Colour, "docs", true, &theme), tint(Hue::Docs));
    // In Calm the type is the picture and the ink is the quiet one, for every row.
    for row in ROWS {
        let name = row.names.first().map(|name| name.to_string()).unwrap_or_else(|| format!("x.{}", row.extensions[0]));
        assert_eq!(crate::files_list::icon_ink(FileIcons::Calm, &name, false, &theme), theme.text_faint, "{name}");
    }
}

#[test]
fn a_type_with_no_row_has_the_picture_of_its_family_and_a_folder_never_has_a_rows() {
    use crate::assets;
    assert_eq!(crate::files_list::icon_of("a.unknown", false, false), assets::FILE);
    assert_eq!(crate::files_list::icon_of("noextension", false, false), assets::FILE);
    assert_eq!(crate::files_list::icon_of("init.el", false, false), assets::FILE_CODE, "a family keeps the extensions that no row has");
    assert_eq!(crate::files_list::icon_of(".unknownrc", false, false), assets::FILE_CONFIG, "a dotfile that nothing knows keeps the family of dotfiles");
    assert_eq!(crate::files_list::icon_of("main.rs", true, false), assets::FOLDER, "a folder named like a file is a folder");
    for row in ROWS {
        let name = row.names.first().map(|name| name.to_string()).unwrap_or_else(|| format!("x.{}", row.extensions[0]));
        assert_eq!(crate::files_list::icon_of(&name, false, false), row.picture, "{name}");
    }
}

#[test]
fn at_the_small_size_a_picture_with_letters_has_one_letter_or_none_and_the_rest_is_as_it_is() {
    use crate::assets;
    for row in ROWS {
        let small = small_picture(row);
        let stem = row.picture.trim_start_matches("cursio/file/");
        if stem.starts_with("fmt-") {
            assert!(!small.starts_with("cursio/file/fmt-"), "{}: a page with letters is a page of its family at 12 points, not {small}", row.name);
        }
        if let Some(little) = pic::small(row.picture) {
            assert_eq!(small, little, "{}", row.name);
        } else if !stem.starts_with("fmt-") {
            assert_eq!(small, row.picture, "{}: a picture without letters is the same at 12 points", row.name);
        }
    }
    assert_eq!(crate::files_list::icon_small_of("main.rs", false), pic::small(pic::LANG_RUST).unwrap());
    assert_eq!(crate::files_list::icon_small_of("a.png", false), assets::FILE_IMAGE);
    assert_eq!(crate::files_list::icon_small_of("a.csv", false), assets::FILE_TABLE);
    assert_eq!(crate::files_list::icon_small_of("Cargo.lock", false), crate::files_list::icon_of("Cargo.lock", false, false));
    assert_eq!(crate::files_list::icon_small_of("a.unknown", false), assets::FILE);
    assert_eq!(crate::files_list::icon_small_of("main.rs", true), assets::FOLDER, "a folder is a folder at any size");
}

#[test]
fn a_page_that_names_a_format_is_worn_by_files_of_that_format_only() {
    let picture = |file: &str| find(file).map(|row| row.picture);
    for (file, not) in [("a.avif", "a.webp"), ("a.heic", "a.webp"), ("a.sass", "a.scss"), ("a.styl", "a.less"), ("a.eps", "a.ai"), ("a.gz", "a.tar"), ("a.xz", "a.tar"), ("a.zst", "a.zip")] {
        assert_ne!(picture(file), picture(not), "{file} is not {not}");
    }
    assert_eq!(name_of("db.sql.gz"), Some("Compressed"), "a file that is compressed and not packed is not told as a tarball");
    assert_eq!(name_of("backup.tar.xz"), Some("Tarball"));
    assert_eq!(name_of("a.avif"), Some("Image"));
    assert_eq!(name_of("Dockerfile.dev"), Some("Container"));
    assert_eq!(name_of("Jenkinsfile"), Some("Groovy"));
    assert_eq!(name_of("model.safetensors"), Some("Binary data"));
}
