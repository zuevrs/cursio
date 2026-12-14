//! The line that updates a copy of an agent follows the way the copy came (`came_by`, `line_for`): a table of places with every link followed for the agents that have a line, and the places that links lead into.
//! No test here runs a line.

use super::*;
use crate::update_check::way::{came_by, Came};
use crate::vendors::VendorId::{self, Antigravity, Claude, Codex, Devin, Droid, Gemini, Omp, OpenCode, Pi};

/// The place of a program with every link followed, the agent it belongs to, and the line that updates it (none: no line of the card does, and the row is the Terminal's).
const TABLE: &[(VendorId, &str, Option<&str>)] = &[
    (Pi, "/Users/me/.local/bin/pi", Some("pi update --self")),
    (Pi, "/opt/homebrew/lib/node_modules/@earendil-works/pi-coding-agent/dist/cli.js", Some("npm install -g @earendil-works/pi-coding-agent")),
    (Pi, "/opt/homebrew/Cellar/pi/0.9.1/bin/pi", None),
    (Codex, "/Users/me/.local/bin/codex", Some("codex update")),
    (Codex, "/Users/me/.nvm/versions/node/v22.1.0/lib/node_modules/@openai/codex/bin/codex.js", Some("npm install -g @openai/codex")),
    (Codex, "/opt/homebrew/Caskroom/codex/0.5.0/codex", None),
    (OpenCode, "/Users/me/.opencode/bin/opencode", Some("opencode upgrade")),
    (OpenCode, "/usr/local/lib/node_modules/opencode-ai/bin/opencode", Some("npm install -g opencode-ai")),
    (OpenCode, "/opt/homebrew/Cellar/opencode/1.2.3/bin/opencode", None),
    (Claude, "/Users/me/.local/share/claude/versions/2.1.337", Some("claude update")),
    (Claude, "/opt/homebrew/lib/node_modules/@anthropic-ai/claude-code/cli.js", Some("npm install -g @anthropic-ai/claude-code")),
    (Claude, "/opt/homebrew/Caskroom/claude-code/2.1.337/claude", None),
    // Gemini's own line is npm's, so a copy of its own installer and a copy of npm's get the same one; a copy of Homebrew's gets brew's.
    (Gemini, "/Users/me/.local/bin/gemini", Some("npm install -g @google/gemini-cli")),
    (Gemini, "/opt/homebrew/lib/node_modules/@google/gemini-cli/dist/index.js", Some("npm install -g @google/gemini-cli")),
    (Gemini, "/opt/homebrew/Cellar/gemini-cli/0.72.1/libexec/bin/gemini", Some("brew upgrade gemini-cli")),
    // omp is a package of bun's: what stands under bun's own folder is its own, and a copy that npm put somewhere is one that no line of its card reaches.
    (Omp, "/Users/me/.bun/install/global/node_modules/@oh-my-pi/pi-coding-agent/src/cli.ts", Some("omp update")),
    (Omp, "/Users/me/.local/bin/omp", Some("omp update")),
    (Omp, "/opt/homebrew/lib/node_modules/@oh-my-pi/pi-coding-agent/src/cli.ts", None),
    (Droid, "/Users/me/.local/bin/droid", Some("droid update")),
    (Droid, "/opt/homebrew/Cellar/droid/0.4.2/bin/droid", None),
    (Antigravity, "/Users/me/.local/bin/agy", Some("agy update")),
    (Antigravity, "/opt/homebrew/Caskroom/antigravity/1.0.0/agy", None),
    // The folders of pnpm and yarn hold their packages under a `node_modules` of their own: npm's line would put a second copy beside them, so the card's own line is the way there.
    (Pi, "/Users/me/Library/pnpm/global/5/node_modules/.pnpm/@earendil-works+pi-coding-agent@0.9.1/node_modules/@earendil-works/pi-coding-agent/dist/cli.js", Some("pi update --self")),
    (Codex, "/Users/me/.config/yarn/global/node_modules/@openai/codex/bin/codex.js", Some("codex update")),
    // A cask keeps its `--cask` where the card's way with brew has one.
    (Devin, "/opt/homebrew/Caskroom/devin-cli/2.0.1/devin", Some("brew upgrade --cask devin-cli")),
];

#[test]
fn the_line_that_updates_a_copy_is_the_one_of_the_way_it_came() {
    for (vendor, place, line) in TABLE {
        let came = came_by(Path::new(place));
        assert_eq!(line_for(vendor.spec(), came).as_deref(), *line, "{} at {place}", vendor.spec().key);
    }
}

#[test]
fn a_copy_of_the_agents_own_installer_is_given_the_cards_own_update_line_for_every_card() {
    for vendor in crate::testkit::vendors::all() {
        let spec = vendor.spec();
        assert_eq!(line_for(spec, Came::Own).as_deref(), spec.update_line, "{}", spec.key);
    }
}

#[test]
fn no_line_is_made_up_for_a_way_that_a_card_has_no_line_for() {
    // A card that installs by curl alone has no line of Homebrew's or npm's; the copy of either is the Terminal's, and nothing is run in its place.
    for vendor in [Droid, Antigravity] {
        assert_eq!(line_for(vendor.spec(), Came::Homebrew), None, "{}", vendor.spec().key);
        assert_eq!(line_for(vendor.spec(), Came::Npm), None, "{}", vendor.spec().key);
    }
}

#[cfg(unix)]
#[test]
fn a_link_is_followed_before_the_way_is_read() {
    use std::os::unix::fs::symlink;
    let scratch = crate::testkit::scratch::Scratch::new("came-by-link");
    let root = scratch.create().to_path_buf();
    let (npm, cask, own) = (root.join("lib/node_modules/@earendil-works/pi/bin"), root.join("Caskroom/claude-code/2.1.337"), root.join(".local/bin"));
    for dir in [npm.clone(), cask.clone(), own.clone(), root.join("bin")] {
        std::fs::create_dir_all(dir).expect("a folder of the throw-away computer");
    }
    for program in [npm.join("pi"), cask.join("claude"), own.join("droid")] {
        std::fs::write(program, "#!/bin/sh\n").expect("a program");
    }
    // A link in `bin` says nothing of the way: what it leads to does (Homebrew's prefix holds links to both).
    symlink(npm.join("pi"), root.join("bin/pi")).expect("a link to npm's copy");
    symlink(cask.join("claude"), root.join("bin/claude")).expect("a link to the cask's");
    assert_eq!(came_of(&root.join("bin/pi")), Came::Npm);
    assert_eq!(came_of(&root.join("bin/claude")), Came::Homebrew);
    assert_eq!(came_of(&own.join("droid")), Came::Own);
    assert_eq!(came_of(&root.join("bin/not-there")), Came::Own, "a program that cannot be looked at is judged by the place it was given");
}

#[cfg(unix)]
#[test]
fn a_copy_of_homebrews_is_one_rule_for_the_way_it_came_and_for_the_check_that_holds_back_an_npm_line() {
    use std::os::unix::fs::symlink;
    let scratch = crate::testkit::scratch::Scratch::new("brew-one-rule");
    let root = scratch.create().to_path_buf();
    // A stand-in program in each kind of place, and the way that its place says it came.
    let places = [
        ("a Cellar", root.join("Cellar/pi/0.9.1/bin"), "pi", Came::Homebrew),
        ("a Caskroom", root.join("Caskroom/claude-code/2.1.337"), "claude", Came::Homebrew),
        ("npm's own", root.join("lib/node_modules/@earendil-works/pi/bin"), "pi", Came::Npm),
        ("the agent's own installer", root.join(".local/bin"), "droid", Came::Own),
        ("the folders of bun", root.join(".bun/install/global/node_modules/@oh-my-pi/pi-coding-agent/src"), "omp", Came::Own),
    ];
    std::fs::create_dir_all(root.join("bin")).expect("a folder of the throw-away computer");
    for (n, (what, folder, name, came)) in places.into_iter().enumerate() {
        std::fs::create_dir_all(&folder).expect("a folder of the throw-away computer");
        let program = folder.join(name);
        std::fs::write(&program, "#!/bin/sh\n").expect("a program");
        // The program itself, and a link to it in a `bin` that says nothing of the way.
        let link = root.join("bin").join(format!("{name}-{n}"));
        symlink(&program, &link).expect("a link to the program");
        for place in [program, link] {
            assert_eq!(came_of(&place), came, "{what}: {place:?}");
            assert_eq!(is_from_brew(&place), came == Came::Homebrew, "{what}: the check that holds back an npm line asks what `came_of` does: {place:?}");
        }
    }
}
