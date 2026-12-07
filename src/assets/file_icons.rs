//! The pictures of the file types (`files_list::types`): one file in `assets/file_icons/` for each, on the 24 grid and in the family of `assets/icons/` (the root says
//! only the ink and the ends, a shape says only where it is, `assets::framed` puts the size and `ICON_STROKE` on when a picture is asked for).
//!
//! Three kinds of picture, told apart at a glance (the sources are in `assets/file_icons/SOURCES.tsv`):
//! - `lang-*`: a rounded square with the letters of a language in it (`RS`, `GO`, `TSX`), or a plain logo where the free set has one (Python, Java, Dart, the shell's prompt).
//!   The square says "code you run or compile".
//! - `fmt-*`: a page with the letters of a format along its foot (`PDF`, `ZIP`, `MD`). The page says "a document, a record or a file made by a program".
//! - `thing-*`: a picture of what the file is (a key, a record, a note of music, a gear for a build).
//!
//! The rounded square, the page, the logos and the things are Hugeicons' free set (Stroke Rounded, MIT; `assets/icons/LICENSE`); the letters are drawn here from straight
//! lines and arcs on the same grid.
//!
//! Two or three letters cannot be read at 12 points, the size beside a name in a Thread. A language whose square has more than one letter has a second picture for that size
//! (`lang-rust-small`: the same square with its first letter, as big as the square lets it be), and `small` says which; a page with letters takes the picture of its family there
//! (`files_list::types::small_picture`). Each name is one constant (`LANG_RUST`) made together with its file and its place in `ICONS`, so a picture that is named has its
//! file, and a file in the table is named: the folder and the table are checked against each other by the tests below.

/// Makes, for each `IDENT => "name"`, the constant `IDENT` (the path `cursio/file/name.svg`) and the row of `ICONS` that carries the text of `assets/file_icons/name.svg`.
macro_rules! pictures {
    ($($ident:ident => $name:literal,)* ; small $($small:literal,)*) => {
        $(pub const $ident: &str = concat!("cursio/file/", $name, ".svg");)*

        /// Every picture of the file types, as (path, text), the small ones last; `assets::Assets` answers for them and frames them when they are loaded.
        pub(crate) const ICONS: &[(&str, &str)] = &[
            $((concat!("cursio/file/", $name, ".svg"), include_str!(concat!("../../assets/file_icons/", $name, ".svg"))),)*
            $((concat!("cursio/file/", $small, "-small.svg"), include_str!(concat!("../../assets/file_icons/", $small, "-small.svg"))),)*
        ];

        /// The pictures that have a small one, as (the picture, its small one).
        const SMALL: &[(&str, &str)] = &[
            $((concat!("cursio/file/", $small, ".svg"), concat!("cursio/file/", $small, "-small.svg")),)*
        ];
    };
}

/// The picture to draw in place of `path` at 12 points, where it has one: the same square with one letter.
pub fn small(path: &str) -> Option<&'static str> {
    SMALL.iter().find(|(full, _)| *full == path).map(|(_, small)| *small)
}

pictures! {
    LANG_RUST => "lang-rust",
    LANG_PYTHON => "lang-python",
    LANG_JS => "lang-js",
    LANG_JSX => "lang-jsx",
    LANG_TS => "lang-ts",
    LANG_TSX => "lang-tsx",
    LANG_GO => "lang-go",
    LANG_SWIFT => "lang-swift",
    LANG_KOTLIN => "lang-kotlin",
    LANG_JAVA => "lang-java",
    LANG_C => "lang-c",
    LANG_HEADER => "lang-header",
    LANG_CPP => "lang-cpp",
    LANG_CSHARP => "lang-csharp",
    LANG_FSHARP => "lang-fsharp",
    LANG_OBJC => "lang-objc",
    LANG_RUBY => "lang-ruby",
    LANG_PHP => "lang-php",
    LANG_PERL => "lang-perl",
    LANG_LUA => "lang-lua",
    LANG_ELIXIR => "lang-elixir",
    LANG_ERLANG => "lang-erlang",
    LANG_HASKELL => "lang-haskell",
    LANG_OCAML => "lang-ocaml",
    LANG_CLOJURE => "lang-clojure",
    LANG_SCALA => "lang-scala",
    LANG_GROOVY => "lang-groovy",
    LANG_DART => "lang-dart",
    LANG_R => "lang-r",
    LANG_JULIA => "lang-julia",
    LANG_ZIG => "lang-zig",
    LANG_NIM => "lang-nim",
    LANG_SOLIDITY => "lang-solidity",
    LANG_ASM => "lang-asm",
    LANG_WAT => "lang-wat",
    LANG_SQL => "lang-sql",
    LANG_GRAPHQL => "lang-graphql",
    LANG_PROTO => "lang-proto",
    LANG_TERRAFORM => "lang-terraform",
    LANG_NIX => "lang-nix",
    LANG_SHADER => "lang-shader",
    LANG_SHELL => "lang-shell",
    LANG_POWERSHELL => "lang-powershell",
    LANG_BATCH => "lang-batch",
    LANG_VUE => "lang-vue",
    LANG_SVELTE => "lang-svelte",
    LANG_ASTRO => "lang-astro",
    LANG_VIM => "lang-vim",

    FMT_PDF => "fmt-pdf",
    FMT_DOC => "fmt-doc",
    FMT_XLS => "fmt-xls",
    FMT_PPT => "fmt-ppt",
    FMT_CSV => "fmt-csv",
    FMT_TXT => "fmt-txt",
    FMT_MD => "fmt-md",
    FMT_MDX => "fmt-mdx",
    FMT_LOG => "fmt-log",
    FMT_TEX => "fmt-tex",
    FMT_HTML => "fmt-html",
    FMT_CSS => "fmt-css",
    FMT_SCSS => "fmt-scss",
    FMT_SASS => "fmt-sass",
    FMT_LESS => "fmt-less",
    FMT_XML => "fmt-xml",
    FMT_YAML => "fmt-yaml",
    FMT_JSON => "fmt-json",
    FMT_TOML => "fmt-toml",
    FMT_ENV => "fmt-env",
    FMT_IPYNB => "fmt-ipynb",
    FMT_ZIP => "fmt-zip",
    FMT_RAR => "fmt-rar",
    FMT_7Z => "fmt-7z",
    FMT_TAR => "fmt-tar",
    FMT_SVG => "fmt-svg",
    FMT_GIF => "fmt-gif",
    FMT_JPG => "fmt-jpg",
    FMT_PNG => "fmt-png",
    FMT_WEBP => "fmt-webp",
    FMT_TIFF => "fmt-tiff",
    FMT_RAW => "fmt-raw",
    FMT_ICO => "fmt-ico",
    FMT_PSD => "fmt-psd",
    FMT_AI => "fmt-ai",
    FMT_SRT => "fmt-srt",

    THING_DATABASE => "thing-database",
    THING_KEY => "thing-key",
    THING_CERTIFICATE => "thing-certificate",
    THING_AUDIO => "thing-audio",
    THING_VIDEO => "thing-video",
    THING_FONT => "thing-font",
    THING_MODEL => "thing-model",
    THING_DISC => "thing-disc",
    THING_PACKAGE => "thing-package",
    THING_JAR => "thing-jar",
    THING_BINARY => "thing-binary",
    THING_GIT => "thing-git",
    THING_NPM => "thing-npm",
    THING_SETTINGS => "thing-settings",
    THING_BUILD => "thing-build",
    THING_DIFF => "thing-diff",
    THING_HISTORY => "thing-history",
    THING_NOTES => "thing-notes",
    THING_BOOK => "thing-book",
    THING_LICENSE => "thing-license",
    THING_CONTAINER => "thing-container",
    THING_ARCHIVE => "thing-archive",
    THING_DIAGRAM => "thing-diagram",
    ;
    small "lang-rust", "lang-js", "lang-jsx", "lang-ts", "lang-tsx", "lang-go", "lang-swift", "lang-kotlin", "lang-cpp", "lang-csharp", "lang-fsharp", "lang-objc",
    "lang-ruby", "lang-php", "lang-perl", "lang-lua", "lang-elixir", "lang-erlang", "lang-haskell", "lang-ocaml", "lang-clojure", "lang-scala", "lang-groovy",
    "lang-dart", "lang-julia", "lang-zig", "lang-nim", "lang-solidity", "lang-asm", "lang-wat", "lang-sql", "lang-graphql", "lang-proto", "lang-terraform", "lang-nix",
    "lang-shader", "lang-powershell", "lang-batch", "lang-vue", "lang-svelte", "lang-astro", "lang-vim",
}

#[cfg(test)]
mod tests {
    use super::super::lint_tests::{faults_of_file, faults_of_name};
    use super::*;
    use std::collections::BTreeSet;
    use std::fs;

    fn folder() -> std::path::PathBuf {
        crate::testkit::tree::root().join("assets/file_icons")
    }

    /// The stems of the files in the folder.
    fn files() -> BTreeSet<String> {
        fs::read_dir(folder())
            .unwrap_or_else(|why| panic!("{} is not there: {why}", folder().display()))
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|extension| extension == "svg"))
            .filter_map(|path| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
            .collect()
    }

    fn stem_of(path: &str) -> &str {
        path.strip_prefix("cursio/file/").and_then(|rest| rest.strip_suffix(".svg")).unwrap_or_else(|| panic!("{path} is not a picture of the file types"))
    }

    #[test]
    fn the_folder_and_the_table_hold_the_same_pictures() {
        let tabled: BTreeSet<String> = ICONS.iter().map(|(path, _)| stem_of(path).to_string()).collect();
        assert_eq!(tabled.len(), ICONS.len(), "a picture is in the table twice");
        assert_eq!(tabled, files(), "the files of assets/file_icons/ and the entries of the table differ");
        assert!(ICONS.len() >= 90, "the table of pictures was cut short: {}", ICONS.len());
    }

    #[test]
    fn every_picture_is_a_plain_drawing_in_the_family_of_the_icons() {
        let mut faults = Vec::new();
        for (path, svg) in ICONS {
            let stem = stem_of(path);
            faults.extend(faults_of_file(stem, svg));
            faults.extend(faults_of_name(stem));
            assert!(!svg.contains("stroke-width") && !svg.contains("fill=\"currentColor\""), "{stem} says a weight or a fill of its own");
        }
        assert!(faults.is_empty(), "{faults:#?}");
    }

    #[test]
    fn the_window_draws_each_picture_framed_like_the_rest() {
        use gpui_kit::AssetSource;
        for (path, _) in ICONS {
            let bytes = crate::assets::Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not drawn"));
            let text = String::from_utf8(bytes.into_owned()).unwrap();
            assert!(text.contains(&format!("stroke-width=\"{}\"", crate::assets::ICON_STROKE)) && text.contains("width=\"24\" height=\"24\""), "{path} is not framed");
        }
        let listed = crate::assets::Assets.list("cursio/file/").unwrap();
        assert!(ICONS.iter().all(|(path, _)| listed.iter().any(|name| name.as_ref() == *path)), "a picture of the table is not listed");
    }

    /// What SOURCES.tsv says each file is made from, by file name.
    fn sources() -> std::collections::BTreeMap<&'static str, (&'static str, &'static str)> {
        include_str!("../../assets/file_icons/SOURCES.tsv").lines().skip(1).filter_map(|line| line.split_once('\t')).filter_map(|(file, rest)| rest.split_once('\t').map(|(origin, from)| (file, (origin, from)))).collect()
    }

    #[test]
    fn a_small_picture_is_one_letter_in_the_square_of_a_picture_that_has_more_and_nothing_else_has_one() {
        let sources = sources();
        let paths: BTreeSet<&str> = ICONS.iter().map(|(path, _)| *path).collect();
        for (full, little) in SMALL {
            assert!(paths.contains(full) && paths.contains(little), "{full} and {little} are both pictures of the table");
            assert_eq!(small(full), Some(*little));
            let (full_file, little_file) = (format!("{}.svg", stem_of(full)), format!("{}.svg", stem_of(little)));
            let (_, letters) = sources[full_file.as_str()];
            let (origin, letter) = sources[little_file.as_str()];
            assert!(letters.len() >= 2 && origin == "lettered" && letter.len() == 1, "{full}: `{letters}` has a small picture of `{letter}`");
        }
        let with_a_small: BTreeSet<&str> = SMALL.iter().map(|(full, _)| *full).collect();
        for (path, _) in ICONS {
            let (stem, file) = (stem_of(path), format!("{}.svg", stem_of(path)));
            let (origin, letters) = sources[file.as_str()];
            let is_small = stem.ends_with("-small");
            let wants_one = stem.starts_with("lang-") && !is_small && origin == "lettered" && letters.len() >= 2;
            assert_eq!(with_a_small.contains(path), wants_one, "{stem}: a language square with two letters or more has a small picture, and nothing else has");
        }
        assert_eq!(small("cursio/file/lang-python.svg"), None, "a logo is read at 12 points as it is");
        assert_eq!(small("cursio/file/fmt-pdf.svg"), None, "a page takes the picture of its family, which is not in this table");
    }

    #[test]
    fn the_sources_table_says_where_every_picture_came_from() {
        let table = include_str!("../../assets/file_icons/SOURCES.tsv");
        let mut lines = table.lines();
        assert_eq!(lines.next(), Some("file\torigin\tfrom"), "the table's header");
        let files = files();
        let mut seen = BTreeSet::new();
        for line in lines {
            let cells: Vec<&str> = line.split('\t').collect();
            assert_eq!(cells.len(), 3, "{line:?} has not three cells");
            let (file, origin, from) = (cells[0], cells[1], cells[2]);
            assert!(seen.insert(file.to_string()), "{file} is in the table twice");
            assert!(file.ends_with(".svg") && files.contains(file.trim_end_matches(".svg")), "{file} is in the table and has no file");
            match origin {
                "free" => {
                    assert!(from.ends_with(".svg") && from != "-", "{file} says it came from `{from}`: a file of the set");
                    assert!(faults_of_name(from).is_empty(), "{file} from {from}");
                }
                "lettered" => assert!(!from.is_empty() && from.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || "+#".contains(ch)), "{file}: the letters `{from}`"),
                other => panic!("{file}: the origin `{other}` is neither free nor lettered"),
            }
        }
        let unlisted: Vec<&String> = files.iter().filter(|stem| !seen.contains(&format!("{stem}.svg"))).collect();
        assert!(unlisted.is_empty(), "a picture that SOURCES.tsv does not say the origin of: {unlisted:?}");
    }
}
