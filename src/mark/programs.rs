//! The programs of a terminal that have a picture of their own (build101 t1: `tmux`, `kubectl`, `cargo` ...): the table of the names they
//! are run by and the glyph each is told by, the drawings of those glyphs, and how the name in front of a pane is read.
//!
//! The pictures are ours, files of `assets/icons/` on the grid of the rest (`assets`): metaphors a person knows at a glance (a window cut in panes for a
//! multiplexer, a ship's wheel for the cluster tools, a key for a remote shell), never a program's own logo, which is another person's mark.
//! They are drawn in the colour of the text, so the tile's own tint is what paints them, in Dark and in Light. An agent is never in the
//! table: its mark belongs to the pane and `head_tile` keeps it whatever runs in front, and no name below is an agent's binary or key.
//!
//! A program that has no row here is the prompt, as it always was; the table is exact on purpose (`make` is the hammer, `makeinfo` is not).

use super::Glyph;

/// A window cut in panes: the multiplexers.
pub const PANES: &str = "cursio/program-panes.svg";
/// A ship's wheel: what steers a cluster.
pub const HELM: &str = "cursio/program-helm.svg";
/// Blocks that are put together: infrastructure as code.
pub const BLOCKS: &str = "cursio/program-blocks.svg";
/// A box with ribs, as ships carry them: containers.
pub const CONTAINER: &str = "cursio/program-container.svg";
/// A snake with its head up: Python.
pub const SNAKE: &str = "cursio/program-snake.svg";
/// A key: the remote shell, and `curl`.
pub const KEY: &str = "cursio/program-key.svg";
/// Six arms from one point: Nix.
pub const SNOWFLAKE: &str = "cursio/program-snowflake.svg";
/// The letter Z, as one stroke: Zig.
pub const ZIGZAG: &str = "cursio/program-zigzag.svg";
/// A hammer: what builds.
pub const HAMMER: &str = "cursio/program-hammer.svg";
/// A cut stone: Ruby.
pub const GEM: &str = "cursio/program-gem.svg";
/// Three bars of different height: the monitors of the machine.
pub const BARS: &str = "cursio/program-bars.svg";
/// A crate: Rust's way of shipping code.
pub const CRATE: &str = "cursio/program-crate.svg";

/// The drawings: files of `assets/icons/` in the family of `assets::ICONS` (the 24 grid, round ends, no fill, no weight of their own: `assets`
/// chains this list in and `framed` puts `ICON_STROKE` on each; `icons_are_in_the_family_of_the_rest` pins it). The sources are in
/// `assets/icons/SOURCES.tsv`. Each is simple enough to be read at 12 points, which is 12 pixels on a 1x screen and 24 on a 2x one: nothing
/// finer than a stroke apart from the next.
pub(crate) const ICONS: &[(&str, &str)] = &[
    // A frame, cut by a line down the middle and by one more across its right half.
    ("cursio/program-panes.svg", include_str!("../../assets/icons/program-panes.svg")),
    // A ring with six spokes, which are the handles of a wheel.
    ("cursio/program-helm.svg", include_str!("../../assets/icons/program-helm.svg")),
    // Two blocks one above the other and a third beside them, one step down.
    ("cursio/program-blocks.svg", include_str!("../../assets/icons/program-blocks.svg")),
    // A long box with two ribs.
    ("cursio/program-container.svg", include_str!("../../assets/icons/program-container.svg")),
    // A body in two bends that ends in a head with an eye (drawn by hand on the set's grid: the set has no such picture).
    ("cursio/program-snake.svg", include_str!("../../assets/icons/program-snake.svg")),
    // The bow, the shaft and a tooth.
    ("cursio/program-key.svg", include_str!("../../assets/icons/program-key.svg")),
    // Lines through one point.
    ("cursio/program-snowflake.svg", include_str!("../../assets/icons/program-snowflake.svg")),
    // The top bar, the diagonal and the bottom bar of a Z (drawn by hand on the set's grid).
    ("cursio/program-zigzag.svg", include_str!("../../assets/icons/program-zigzag.svg")),
    // A head across the end of a handle.
    ("cursio/program-hammer.svg", include_str!("../../assets/icons/program-hammer.svg")),
    // A stone with a flat top, cut to a point.
    ("cursio/program-gem.svg", include_str!("../../assets/icons/program-gem.svg")),
    // Three bars on a line.
    ("cursio/program-bars.svg", include_str!("../../assets/icons/program-bars.svg")),
    // A box.
    ("cursio/program-crate.svg", include_str!("../../assets/icons/program-crate.svg")),
];

/// The programs, by the name they are run by (lower case, no directory: `program_of` says it so). One glyph stands for the family
/// of a tool, as `git` stands for `lazygit` and `tig`. Exact names only, so that a name which merely begins with one of them
/// (`makeinfo`, `sshd`, `tmuxinator`, `cargo-watch`) is not mistaken for it.
const PROGRAMS: &[(&str, Glyph)] = &[
    ("tmux", Glyph::Panes),
    ("zellij", Glyph::Panes),
    ("screen", Glyph::Panes),
    ("byobu", Glyph::Panes),
    ("kubectl", Glyph::Helm),
    ("k9s", Glyph::Helm),
    ("helm", Glyph::Helm),
    ("minikube", Glyph::Helm),
    ("terraform", Glyph::Blocks),
    ("tofu", Glyph::Blocks),
    ("terragrunt", Glyph::Blocks),
    ("docker", Glyph::Container),
    ("docker-compose", Glyph::Container),
    ("podman", Glyph::Container),
    ("lazydocker", Glyph::Container),
    ("python", Glyph::Snake),
    ("ipython", Glyph::Snake),
    ("pip", Glyph::Snake),
    ("pipx", Glyph::Snake),
    ("ssh", Glyph::Key),
    ("mosh", Glyph::Key),
    ("sftp", Glyph::Key),
    // `curl` reaches a computer over the network as they do: the key is the nearest picture the table has (b4166).
    ("curl", Glyph::Key),
    ("nix", Glyph::Snowflake),
    ("nix-shell", Glyph::Snowflake),
    ("nix-build", Glyph::Snowflake),
    ("nix-env", Glyph::Snowflake),
    ("nixos-rebuild", Glyph::Snowflake),
    ("zig", Glyph::Zigzag),
    ("make", Glyph::Hammer),
    ("gmake", Glyph::Hammer),
    ("cmake", Glyph::Hammer),
    ("ninja", Glyph::Hammer),
    ("ruby", Glyph::Gem),
    ("irb", Glyph::Gem),
    ("bundle", Glyph::Gem),
    ("rake", Glyph::Gem),
    ("rails", Glyph::Gem),
    ("gem", Glyph::Gem),
    ("htop", Glyph::Bars),
    ("top", Glyph::Bars),
    ("btop", Glyph::Bars),
    ("btm", Glyph::Bars),
    ("glances", Glyph::Bars),
    ("atop", Glyph::Bars),
    ("cargo", Glyph::Crate),
    ("rustc", Glyph::Crate),
    ("rustup", Glyph::Crate),
];

/// Names that come with a version (`python3`, `python3.12`, `pip3.11`, `ruby3.3`): the program's own name and then digits and dots.
const VERSIONED: &[&str] = &["python", "pip", "ruby"];

/// Programs that run another program and are no program of the tab's: what follows them is. `sudo kubectl get pods` is a cluster tool
/// at work, and the pane that shows `sudo` shows the tool it runs.
const WRAPPERS: &[&str] = &["sudo", "doas", "env", "time", "nice", "nohup", "command", "exec", "caffeinate"];

/// No program has a name longer than a file may have; a text of more than this is not one, and is not read.
const MOST_NAME: usize = 1024;

/// The last part of a path, without the dash that a login shell's name begins with, in lower case: how a name is told apart from
/// another (`/usr/local/bin/Kubectl` and `kubectl` are one).
fn base(word: &str) -> String {
    let word = word.trim_start_matches('-');
    crate::os_paths::last_part(word).to_ascii_lowercase()
}

/// A `NAME=value` setting that stands before a program on a command line.
fn is_setting(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| !name.is_empty() && name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_'))
}

/// The word and the rest of the text after it, with the blanks that were between them taken off.
fn first_word(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start();
    if text.is_empty() {
        return None;
    }
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    Some((&text[..end], text[end..].trim_start()))
}

/// The program that a name in front of a pane is about, as the table spells it. A name is read as it is typed (a path, a capital, a
/// space round it, a login shell's dash) and, when it begins with a wrapper (`sudo`, `env FOO=1`, `time`), by the program the wrapper
/// runs: the wrapper's own options and the settings before the program are skipped, but an option that takes a value is not understood
/// (`sudo -u root tmux` is `root`, which no table has: the prompt, never a wrong picture). Nothing left after the wrappers is no program.
pub(super) fn program_of(text: &str) -> String {
    let text = text.trim();
    if text.len() > MOST_NAME {
        return String::new();
    }
    let mut rest = text;
    let mut wrapped = false;
    while let Some((word, after)) = first_word(rest) {
        if !WRAPPERS.contains(&base(word).as_str()) {
            break;
        }
        wrapped = true;
        // The wrapper's options and the settings come before what it runs.
        rest = after;
        while let Some((next, tail)) = first_word(rest) {
            if !(next.starts_with('-') || is_setting(next)) {
                break;
            }
            rest = tail;
        }
    }
    // Behind a wrapper the line goes on with the program's own arguments; with none in front, the text is the name, as it always was.
    if wrapped { first_word(rest).map_or_else(String::new, |(program, _)| base(program)) } else { base(rest) }
}

/// The glyph of a program by its name (`program_of` has put it right), when the table has one: its row, or a name that is a row's with
/// a version after it, or a script that one of them runs (`friendly_name` calls a program that runs a script by the script).
pub(super) fn glyph_of(name: &str) -> Option<Glyph> {
    let row = |name: &str| PROGRAMS.iter().find(|(known, _)| *known == name).map(|(_, glyph)| *glyph);
    if let Some(glyph) = row(name) {
        return Some(glyph);
    }
    let bare = name.trim_end_matches(|ch: char| ch.is_ascii_digit() || ch == '.');
    if bare.len() < name.len() && VERSIONED.contains(&bare) {
        return row(bare);
    }
    match name {
        script if script.ends_with(".py") => Some(Glyph::Snake),
        script if script.ends_with(".rb") => Some(Glyph::Gem),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_read_as_it_is_typed_and_by_the_program_a_wrapper_runs() {
        for (said, want) in [
            ("tmux", "tmux"),
            (" Kubectl ", "kubectl"),
            ("/usr/local/bin/KUBECTL", "kubectl"),
            ("./tmux", "tmux"),
            ("-tmux", "tmux"),
            ("sudo kubectl get pods", "kubectl"),
            ("sudo -E make", "make"),
            ("env FOO=1 BAR=2 python3 x.py", "python3"),
            ("env -i make", "make"),
            ("time cargo build", "cargo"),
            ("sudo env FOO=1 time /opt/bin/Cargo", "cargo"),
            ("sudo sudo kubectl", "kubectl"),
            ("  sudo\tnice   make  ", "make"),
            // Nothing runs after the wrappers, or what is said is no name.
            ("sudo", ""),
            ("sudo -n", ""),
            ("env FOO=1", ""),
            ("sudo sudo sudo", ""),
            ("", ""),
            ("   ", ""),
            ("tmux/", ""),
        ] {
            assert_eq!(program_of(said), want, "{said:?}");
        }
        // A wrapper is only a wrapper at the front: a program that has one of the names later is not read through it.
        assert_eq!(program_of("make sudo"), "make sudo");
        assert_eq!(program_of("sudoku"), "sudoku");
        assert_eq!(program_of("timer"), "timer");
        assert_eq!(program_of("envy kubectl"), "envy kubectl");
    }

    #[test]
    fn a_text_that_no_program_is_called_by_is_not_read() {
        let huge = format!("sudo {}", "kubectl ".repeat(10_000));
        assert_eq!(program_of(&huge), "");
        let long = "a".repeat(MOST_NAME + 1);
        assert_eq!(program_of(&long), "");
        assert_eq!(glyph_of(&program_of(&long)), None);
        let many_wrappers = "sudo ".repeat(200);
        assert_eq!(program_of(&many_wrappers), "");
    }

    #[test]
    fn the_table_is_exact_a_version_follows_only_the_names_that_have_one_and_a_script_is_told_by_its_ending() {
        for (name, glyph) in [("tmux", Glyph::Panes), ("kubectl", Glyph::Helm), ("python", Glyph::Snake), ("cargo", Glyph::Crate), ("nix-shell", Glyph::Snowflake)] {
            assert_eq!(glyph_of(name), Some(glyph), "{name}");
        }
        for name in ["python3", "python3.12", "python2.7", "python3.12.1", "pip3", "pip3.11", "ruby3.3"] {
            assert!(glyph_of(name).is_some(), "{name} is a program and its version");
        }
        // A name that only begins with one of them is not it, and a number after a name that has no versions is not a version.
        for name in ["makeinfo", "makefile", "sshd", "ssh-keygen", "ssh-add", "tmuxinator", "dockerd", "zigbee2mqtt", "cargo-watch", "rubymine", "topgrade", "stop", "go", "gopls", "make2", "tmux3", "python3x", "python-config", "pythonista", "3.12", "."] {
            assert_eq!(glyph_of(name), None, "{name}");
        }
        assert_eq!(glyph_of("deploy.py"), Some(Glyph::Snake));
        assert_eq!(glyph_of("tasks.rb"), Some(Glyph::Gem));
        assert_eq!(glyph_of("pyc"), None);
        assert_eq!(glyph_of("deploy.pyc"), None);
    }

    #[test]
    fn no_name_is_twice_in_the_table_and_none_is_an_agents() {
        let mut seen = std::collections::HashSet::new();
        for (name, _) in PROGRAMS {
            assert!(seen.insert(*name), "{name} is in the table twice");
            assert_eq!(*name, name.to_ascii_lowercase(), "{name} is not written as `program_of` says it");
            assert!(!name.contains('/') && !name.contains(char::is_whitespace) && !name.starts_with('-'), "{name}");
            // An agent keeps its own mark; a name it goes by here would take it away.
            assert!(crate::vendors::by_binary(name).is_none(), "{name} is an agent's binary");
            assert!(crate::vendors::by_key(name).is_none(), "{name} is an agent's key or name");
            assert!(!WRAPPERS.contains(name), "{name} is a wrapper, which is read through");
        }
    }

    #[test]
    fn every_glyph_of_the_table_is_drawn_and_every_drawing_is_used() {
        let used: std::collections::HashSet<&str> = PROGRAMS.iter().map(|(_, glyph)| glyph.path()).collect();
        for (path, _) in ICONS {
            assert!(used.contains(path), "{path} is drawn and no program has it");
        }
        for path in used {
            assert!(ICONS.iter().any(|(drawn, _)| *drawn == path), "{path} has no drawing");
        }
        assert_eq!(ICONS.len(), 12, "a dozen pictures");
    }

    /// The same frame as every icon of the window (`assets`' own family test cannot see this list): the 24 grid, an outline at the weight of the
    /// family with round ends, nothing filled, and no two drawings alike. (Until build136 each said `stroke-width="2"` in its own file; the weight
    /// is now put on by `assets::framed` and a file says none, so this reads what the window draws, which is what `Assets::load` gives.)
    #[test]
    fn icons_are_in_the_family_of_the_rest() {
        use gpui_kit::AssetSource;
        let mut bodies = std::collections::HashSet::new();
        for (path, file) in ICONS {
            assert!(path.starts_with("cursio/program-") && path.ends_with(".svg"), "{path}");
            assert!(!file.contains("stroke-width"), "{path} names a weight of its own: the frame says it once");
            let svg = crate::assets::Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not drawn"));
            let svg = std::str::from_utf8(&svg).unwrap();
            assert!(svg.contains(r#"viewBox="0 0 24 24""#), "{path} is not on the 24 grid");
            assert!(svg.contains(r#"fill="none""#) && svg.contains(&format!(r#"stroke-width="{}""#, crate::assets::ICON_STROKE)), "{path} is not an outline of the family's weight");
            assert!(svg.contains(r#"stroke-linecap="round""#) && svg.contains(r#"stroke-linejoin="round""#), "{path} has square ends");
            assert!(svg.contains(r#"stroke="currentColor""#) && !svg.contains("fill=\"currentColor\""), "{path} is painted by the tile's ink, as an outline");
            assert!(bodies.insert(*file), "{path} is a copy of another");
        }
    }
}
