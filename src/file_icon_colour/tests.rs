//! The table of the colours of a file's icon: that every hue reads on every scheme (the one test that holds the whole table), and which name is
//! which kind. Run the first with `-- --nocapture` for the worst of its numbers.

use super::*;
use crate::theme::schemes;

/// How many steps of `STEP` the lightness of `ink` is from where its family starts.
fn steps_of(ink: Hsla, theme: &Theme) -> usize {
    let start = if theme.appearance == Appearance::Dark { DARK_START } else { LIGHT_START };
    ((ink.l - start).abs() / STEP).round() as usize
}

#[test]
fn every_kind_reads_three_to_one_on_the_panel_of_every_scheme_in_a_few_steps_and_keeps_its_hue() {
    assert!(schemes::all().len() >= 16, "the sixteen schemes of the picker are all held");
    let (mut worst, mut worst_at, mut most) = (f32::MAX, String::new(), (0, String::new()));
    for scheme in schemes::all() {
        for glass in [false, true] {
            let plain = Theme::from_scheme(scheme);
            let theme = if glass { plain.glassy() } else { plain };
            let ground = design::fill(&theme, Tone::Raised);
            for kind in Kind::ALL {
                let at = format!("{kind:?} on {}{}", scheme.id, if glass { " (glass)" } else { "" });
                let ink = tint(kind, &theme);
                let read = theme::contrast(ink, ground);
                assert!(read >= LEAST, "{at} reads {read:.2} to 1 on the panel, under {LEAST}");
                if read < worst {
                    (worst, worst_at) = (read, at.clone());
                }
                // Only the lightness moves: the hue and the saturation are the table's own, and it moves away from the panel and never past
                // the steps that are allowed.
                let (hue, saturation) = kind.paint();
                assert!((ink.h * 360.0 - hue).abs() < 0.01 && (ink.s - saturation).abs() < 1e-4 && ink.a == 1.0, "{at}: {ink:?}");
                let start = if theme.appearance == Appearance::Dark { DARK_START } else { LIGHT_START };
                let away = if theme.appearance == Appearance::Dark { ink.l >= start - 1e-4 } else { ink.l <= start + 1e-4 };
                assert!(away, "{at} moved towards the panel: {ink:?}");
                let steps = steps_of(ink, &theme);
                assert!(steps <= MOST_STEPS, "{at} took {steps} steps, and {MOST_STEPS} are allowed");
                if steps > most.0 {
                    most = (steps, at);
                }
            }
        }
    }
    eprintln!("file icon colours: worst contrast {worst:.2} to 1 ({worst_at}); most steps {} ({})", most.0, most.1);
}

#[test]
fn the_twenty_kinds_have_twenty_colours_on_a_scheme() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let inks: Vec<Hsla> = Kind::ALL.iter().map(|kind| tint(*kind, &theme)).collect();
        for (a, first) in inks.iter().enumerate() {
            for (b, second) in inks.iter().enumerate().skip(a + 1) {
                assert_ne!(first, second, "{:?} and {:?} are one colour", Kind::ALL[a], Kind::ALL[b]);
            }
        }
    }
}

#[test]
fn a_file_is_told_by_its_own_name_then_by_its_extension_and_a_type_nobody_asked_for_has_no_hue() {
    let files = [
        ("main.rs", Kind::Rust),
        ("Cargo.toml", Kind::Rust),
        ("Cargo.lock", Kind::Lock),
        ("package.json", Kind::Script),
        ("package-lock.json", Kind::Lock),
        ("yarn.lock", Kind::Lock),
        ("bun.lockb", Kind::Lock),
        ("go.sum", Kind::Lock),
        ("go.mod", Kind::Go),
        ("main.go", Kind::Go),
        ("Dockerfile", Kind::Shell),
        ("Makefile", Kind::Shell),
        ("run.sh", Kind::Shell),
        (".gitignore", Kind::Dotfile),
        (".env", Kind::Dotfile),
        (".env.local", Kind::Dotfile),
        (".eslintrc.json", Kind::Data),
        ("settings.yaml", Kind::Data),
        ("README", Kind::Text),
        ("README.md", Kind::Markdown),
        ("LICENSE", Kind::Text),
        ("LICENSE-MIT", Kind::Text),
        ("notes.txt", Kind::Text),
        ("notes.md", Kind::Markdown),
        ("tool.py", Kind::Python),
        ("pyproject.toml", Kind::Python),
        ("app.tsx", Kind::Script),
        ("index.html", Kind::Web),
        ("style.CSS", Kind::Web),
        ("App.swift", Kind::Swift),
        ("lib.cpp", Kind::C),
        ("Main.kt", Kind::Jvm),
        ("logo.PNG", Kind::Image),
        ("backup.tar.gz", Kind::Archive),
        // A path says its file by its last part, as the Changes list gives them.
        ("src/deep/lib.RS", Kind::Rust),
    ];
    for (name, kind) in files {
        assert_eq!(Kind::of(name, false), Some(kind), "{name}");
    }
    for name in ["data.bin", "program", "a.unknown", "Gemfile", "src", "docs", "tests", "assets"] {
        assert_eq!(Kind::of(name, false), None, "{name} is a file that nobody asked a hue for");
    }
}

#[test]
fn a_folder_has_a_hue_by_one_of_four_names_and_never_by_what_its_name_ends_in() {
    for (name, kind) in [("src", Kind::Src), ("docs", Kind::Docs), ("tests", Kind::Tests), ("assets", Kind::Assets), ("SRC", Kind::Src), ("app/src/", Kind::Src)] {
        assert_eq!(Kind::of(name, true), Some(kind), "{name}");
    }
    for name in ["target", ".github", "node_modules", "lib", "doc", "test", "main.rs", "Cargo.toml", ".gitignore"] {
        assert_eq!(Kind::of(name, true), None, "the folder {name} keeps the ink of its row");
    }
}

#[test]
fn ink_is_the_tint_of_a_kind_that_has_one_and_nothing_for_one_that_has_none() {
    let theme = Theme::new(Appearance::Dark);
    assert_eq!(ink("main.rs", false, &theme), Some(tint(Kind::Rust, &theme)));
    assert_eq!(ink("src", true, &theme), Some(tint(Kind::Src, &theme)));
    assert_eq!(ink("data.xyz", false, &theme), None);
    assert_eq!(ink("target", true, &theme), None);
}
