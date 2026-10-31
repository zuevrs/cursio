# Notices

## Cursio

Cursio is under the [MIT licence](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your option.

A test version comes as it is, with no warranty. The two licences say so in full.

## Software of other people in the app

The Mac app is built from Cursio's own code and from a few hundred Rust crates, all from crates.io. Each is under its own open-source licence: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, Zlib, Unicode-3.0, CC0-1.0, 0BSD, BSL-1.0, the Unlicense or MPL-2.0, and most crates give a choice of two or more. `deny.toml` lists the licences that may be built in, and the CI job `Dependencies` (`cargo deny`) stops a crate that is under none of them.

The full text of every licence, with the name and version of each crate, is in `THIRD-PARTY-LICENSES.txt`:

- inside the app, in `Cursio.app/Contents/Resources/`;
- next to the dmg, on the page of each release.

`release/gen_notices.py` writes it from the build itself, so it does not drift from what is in the app. Run `python3 release/gen_notices.py` in the repository to write your own copy. A few crates ship their package without a licence file. For those, the file gives the standard text of the licence the crate names, with the authors its `Cargo.toml` names as the copyright line.

One licence works in its own way. `option-ext` is under MPL-2.0, which asks that the source of its own files stays available. It is in the app as published, with no change, and its source is at <https://crates.io/crates/option-ext>. (`cbindgen` is under MPL-2.0 too. It only runs while Cursio is being built and is not in the app.)

## Icons and logos

- The icons of the interface are [Lucide](https://lucide.dev) (ISC licence). They come with the `gpui-kit-assets` crate, and the licence text is in `THIRD-PARTY-LICENSES.txt`.
- The logos of other people's programs in the tabs and the sidebar (`assets/logos/`) come from [Lobe Icons](https://github.com/lobehub/lobe-icons) (MIT licence). The marks of pi and omp are taken from the sites of those programs, under the same text. The details are in `assets/logos/NOTICE`, and the text of the licence is in `assets/logos/LICENSE`. Both are in `THIRD-PARTY-LICENSES.txt` too.
- The app's own icon (`icon/`: the `AppIcon` files, `AppIcon.icon` and `icon/art/`) and the corner creature (its pictures `icon/art/mascot_dark.png` and `icon/art/mascot_light.png`, and the code of its life in `src/chat_ui/mascot/`) were made by the author of Cursio and are under the same licence as the code (MIT OR Apache-2.0).
- One font is in the app: "Symbols Nerd Font Mono" of the [Nerd Fonts](https://github.com/ryanoasis/nerd-fonts) project (`assets/fonts/`, version 3.5.1, MIT licence, put in unchanged; 2.6 MB in the binary). It has symbols only, the arrows of Powerline and the icons that prompts draw, and not one letter. A pane draws a symbol from it when the font of the pane and the fonts you named do not have it, so that a prompt shows pictures and not empty boxes on a Mac with no patched font. It is the last of those fonts, it is not installed on your Mac, and a copy that you have installed is used in its place. The notice is `assets/fonts/NOTICE` and the text of the licence `assets/fonts/LICENSE`, both in `THIRD-PARTY-LICENSES.txt` too. The glyphs in it come from icon sets of other people (Powerline, Font Awesome, Devicons, Octicons, Codicons, Material Design Icons, Weather Icons and more), each under the licence its authors gave it; the Nerd Fonts project lists them.
- The text of a pane is drawn in the fonts that are on your Mac (Menlo is the default font of the terminal), never in that font.

## Files in the source that are not in the app

`src/acp/schema/` holds two copies of the JSON schema of the [Agent Client Protocol](https://agentclientprotocol.com) (version 1, from `@agentclientprotocol/sdk` 2.1.0), unchanged. The protocol and its SDK are under the Apache License 2.0, the licence of their own repository, and the copies stay under it. Tests and the scripted build of Cursio read them to check what Cursio says to an agent; the Mac app and the headless server do not hold them (`src/acp/schema/README.md` says why and how).

## Names

Claude, Codex, Cursor, Gemini, Grok, OpenCode, Copilot and the other names of programs that Cursio starts or shows are the names of their owners, and each logo is a mark of its owner. They are shown only to say which program is meant. Cursio is an independent program. It is not made, approved or sponsored by any of those owners, and none of them has anything to do with it.
