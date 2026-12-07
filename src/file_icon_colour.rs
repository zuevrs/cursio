//! The colour of the icon of a file by what the file is (`file_icons = "colour"`, `build148`, his answer `file_icons`: one setting, `Calm` by
//! default). The glyph is the picture of the file's type that the Files tree draws (`files_list::icon_of`); only its ink changes, and only in `Colour`.
//! A type has the hue of its family, which is the row's (`files_list::types`: the picture says which type, the hue only what it is for, so that
//! twenty hues serve a hundred and twenty pictures); a name that no row has is told by this table, which the editor reads too. A file that has no hue
//! (a type nobody asked for) keeps the quiet ink of its row, so the setting never paints a glyph for no reason a person can see.
//!
//! A hue is a fact about the type of the file and is the same on every scheme. ONE function, `tint`, takes it to the scheme: the hue is given the
//! lightness that its family reads at, and that lightness is moved in small steps, no more than `MOST_STEPS`, until the glyph is `LEAST` to 1
//! on the fill of the Files panel. A hue that needed more steps than that on some scheme fails the test of this file and is mended in the table,
//! not by a hand-made colour for that scheme.

use crate::design::{self, Tone};
use crate::theme::{self, Appearance, Theme};
use gpui_kit::{Hsla, hsla};

/// What a file or a folder is, as far as the colour of its icon goes: sixteen types of files, and four folders told by their names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `.rs`, `Cargo.toml`.
    Rust,
    /// `.py`, `pyproject.toml`, `requirements.txt`.
    Python,
    /// JavaScript and TypeScript, `package.json`, `tsconfig.json`.
    Script,
    /// JSON, YAML and TOML: the files that hold settings and data.
    Data,
    /// `.md` and its kin.
    Markdown,
    /// HTML, CSS and what compiles to them.
    Web,
    /// Shell scripts, `Dockerfile`, `Makefile`.
    Shell,
    /// `.swift`.
    Swift,
    /// `.go`, `go.mod`.
    Go,
    /// C and C++, and their headers.
    C,
    /// Java, Kotlin, Scala and Gradle.
    Jvm,
    /// Pictures.
    Image,
    /// Archives and disk images.
    Archive,
    /// What a package manager writes to pin the versions it found (`Cargo.lock`, `package-lock.json`, `yarn.lock`).
    Lock,
    /// A dotfile with no type of its own (`.gitignore`, `.env`, `.editorconfig`).
    Dotfile,
    /// Plain text: `.txt`, `README`, `LICENSE`.
    Text,
    /// A folder called `src`.
    Src,
    /// A folder called `docs`.
    Docs,
    /// A folder called `tests`.
    Tests,
    /// A folder called `assets`.
    Assets,
}

/// How far one step of `tint` moves the lightness.
const STEP: f32 = 0.04;

/// The most steps `tint` takes to make a hue read: a hue that needs more is a hue that the table gives the wrong lightness on that family.
const MOST_STEPS: usize = 7;

/// What the glyph is held to against the fill of the panel: 3 to 1, what a mark that is worth drawing is asked (the ring of the keyboard, the dot
/// of a state). It is a picture and no words, so it is not asked the 4.5 of words.
const LEAST: f32 = 3.0;

/// The lightness a hue starts at on a dark scheme and on a light one, before `tint` moves it: light enough to stand out on a dark panel and deep
/// enough to stand out on a pale one, as the colours of a Project are (`theme::project_inks`).
const DARK_START: f32 = 0.68;
const LIGHT_START: f32 = 0.38;

impl Kind {
    /// Every kind there is, in the order of the enum.
    #[cfg(test)]
    pub const ALL: [Kind; 20] = [
        Kind::Rust,
        Kind::Python,
        Kind::Script,
        Kind::Data,
        Kind::Markdown,
        Kind::Web,
        Kind::Shell,
        Kind::Swift,
        Kind::Go,
        Kind::C,
        Kind::Jvm,
        Kind::Image,
        Kind::Archive,
        Kind::Lock,
        Kind::Dotfile,
        Kind::Text,
        Kind::Src,
        Kind::Docs,
        Kind::Tests,
        Kind::Assets,
    ];

    /// The hue of the kind in degrees and how much of it there is (its saturation). The hues are spread round the wheel so that no two of the
    /// languages that stand side by side in a project (Rust, Python, Script, Shell) are taken for one another; the kinds that are not a language
    /// are quieter, so that a language is the first thing the eye finds in a list.
    fn paint(self) -> (f32, f32) {
        match self {
            Kind::Rust => (18.0, 0.78),
            Kind::Swift => (352.0, 0.74),
            Kind::Script => (48.0, 0.86),
            Kind::Data => (88.0, 0.52),
            Kind::Shell => (136.0, 0.56),
            Kind::Go => (176.0, 0.66),
            Kind::Markdown => (197.0, 0.76),
            Kind::Python => (216.0, 0.66),
            Kind::C => (246.0, 0.56),
            Kind::Jvm => (268.0, 0.56),
            Kind::Image => (288.0, 0.56),
            Kind::Web => (316.0, 0.56),
            Kind::Archive => (30.0, 0.46),
            Kind::Lock => (46.0, 0.30),
            Kind::Dotfile => (210.0, 0.14),
            Kind::Text => (160.0, 0.22),
            Kind::Src => (150.0, 0.52),
            Kind::Docs => (203.0, 0.68),
            Kind::Tests => (6.0, 0.62),
            Kind::Assets => (292.0, 0.52),
        }
    }

    /// What `name` is, if this table has a hue for it. `name` is a file's name or a path that ends in one (the Changes list is given paths); a
    /// folder is told by its name only, and a file by its own name first (`Cargo.toml`, `Dockerfile`) and then by its extension, in any case.
    /// A type that is not here is `None`, and its glyph keeps the ink of its row.
    pub fn of(name: &str, dir: bool) -> Option<Kind> {
        let name = crate::os_paths::name_of(name).to_ascii_lowercase();
        if dir {
            return match name.as_str() {
                "src" => Some(Kind::Src),
                "docs" => Some(Kind::Docs),
                "tests" => Some(Kind::Tests),
                "assets" => Some(Kind::Assets),
                _ => None,
            };
        }
        if let Some(kind) = by_name(&name) {
            return Some(kind);
        }
        // A name that starts with a dot has no extension of its own where that dot is the only one: `.gitignore` is a dotfile, `.eslintrc.json` is data.
        match name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty()) {
            Some((_, extension)) => by_extension(extension).or_else(|| name.starts_with('.').then_some(Kind::Dotfile)),
            None if name.starts_with('.') => Some(Kind::Dotfile),
            None => by_stem(&name),
        }
    }
}

/// The names that tell what a file is by themselves, whatever their extension says (or when they have none).
fn by_name(name: &str) -> Option<Kind> {
    if name.ends_with(".lock") || name.ends_with(".lockb") || name.ends_with("-lock.json") || name.ends_with("-lock.yaml") || name == "go.sum" {
        return Some(Kind::Lock);
    }
    match name {
        "cargo.toml" | "rust-toolchain" | "rust-toolchain.toml" => Some(Kind::Rust),
        "package.json" | "tsconfig.json" => Some(Kind::Script),
        "pyproject.toml" | "requirements.txt" => Some(Kind::Python),
        "go.mod" => Some(Kind::Go),
        "dockerfile" | "containerfile" | "makefile" | "gnumakefile" | "justfile" => Some(Kind::Shell),
        _ => None,
    }
}

/// What a file with no dot in its name is, by the word it starts with: the files that a project keeps beside its code and calls by one word.
fn by_stem(name: &str) -> Option<Kind> {
    ["readme", "license", "licence", "copying", "notice", "authors", "changelog", "contributing"]
        .iter()
        .any(|stem| name.starts_with(stem))
        .then_some(Kind::Text)
}

/// What a file is by its extension (already in lower case).
fn by_extension(extension: &str) -> Option<Kind> {
    Some(match extension {
        "rs" => Kind::Rust,
        "py" | "pyi" | "pyw" => Kind::Python,
        "js" | "mjs" | "cjs" | "jsx" | "ts" | "mts" | "cts" | "tsx" => Kind::Script,
        "json" | "jsonc" | "json5" | "yaml" | "yml" | "toml" => Kind::Data,
        "md" | "markdown" | "mdx" => Kind::Markdown,
        "html" | "htm" | "css" | "scss" | "sass" | "less" | "vue" | "svelte" => Kind::Web,
        "sh" | "bash" | "zsh" | "fish" => Kind::Shell,
        "swift" => Kind::Swift,
        "go" => Kind::Go,
        "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" | "m" | "mm" => Kind::C,
        "java" | "kt" | "kts" | "scala" | "gradle" => Kind::Jvm,
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "ico" | "icns" | "bmp" | "tif" | "tiff" | "avif" | "heic" => Kind::Image,
        "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "dmg" | "jar" => Kind::Archive,
        "lock" | "lockb" => Kind::Lock,
        "txt" | "rst" | "adoc" | "org" | "log" | "rtf" => Kind::Text,
        _ => return None,
    })
}

/// The fill the glyph is held to: the panel of the Files, taken as the solid tone it is on a window that is not glass (`Tone::Raised`). On the
/// Glass the panel is that tone with the desktop showing faintly through it, and the glyph is held to the tone itself, as a decoration is: the
/// words of the panel are the ones that are held to the worst desktop (`Theme::glassy_with`), and a hue that was moved for a desktop that is
/// white behind a dark look would be no hue.
fn ground_of(theme: &Theme) -> Hsla {
    design::fill(theme, Tone::Raised)
}

/// The ink of `kind` on this scheme: its hue and its saturation as the table has them, with the lightness of the scheme's family moved a
/// step at a time, no more than `MOST_STEPS` of them, towards the end that is farther from the panel (light on a dark scheme, deep on a light
/// one) until it reads `LEAST` to 1 on the fill of the Files panel. A hue that does not read in that many steps is returned as far as it got.
pub fn tint(kind: Kind, theme: &Theme) -> Hsla {
    let (hue, saturation) = kind.paint();
    let ground = ground_of(theme);
    let (start, direction) = if theme.appearance == Appearance::Dark { (DARK_START, 1.0) } else { (LIGHT_START, -1.0) };
    let mut ink = hsla(hue / 360.0, saturation, start, 1.0);
    for step in 1..=MOST_STEPS {
        if theme::contrast(ink, ground) >= LEAST {
            break;
        }
        ink.l = (start + direction * STEP * step as f32).clamp(0.0, 1.0);
    }
    ink
}

/// The family of hue of the icon of the file or the folder called `name`: for a file the one that its type has in `files_list::types` (its picture is
/// the type, the hue only the family it belongs to), and `Kind::of` for a file that no row has and for a folder.
pub fn kind_of(name: &str, dir: bool) -> Option<Kind> {
    if dir {
        return Kind::of(name, true);
    }
    match crate::files_list::types::find(name) {
        Some(row) => Some(row.hue),
        None => Kind::of(name, false),
    }
}

/// The colour of the icon of the file or the folder called `name`, or `None` where the glyph keeps the ink of its row.
pub fn ink(name: &str, dir: bool, theme: &Theme) -> Option<Hsla> {
    kind_of(name, dir).map(|kind| tint(kind, theme))
}

#[cfg(test)]
mod tests;
