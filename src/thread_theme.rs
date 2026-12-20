//! A Thread theme as one file that can be shared.
//!
//! A theme is the look of a plugin's scenes (`[[backgrounds]]`: their layers, motion and pictures) and the few choices of motion and effect that the window answers by itself. It travels as a single
//! text file that holds the scene tables and the pictures they use and nothing that runs: no code, no program, no word of access, no path of the maker's computer, no setting that is the maker's
//! own. A file that tries to carry any of that is not taken; it is never run, and what is taken is made again from typed values, so that nothing of the file's own text reaches the folder that is made.
//!
//! The pieces: `file` is the file's shape and its strict reading, `strip` takes what a picture says about its maker out of it without touching the picture, `read` looks a file over completely before
//! a byte is written anywhere, `export` makes a file from a plugin, `lost` says what a plugin does that a file cannot carry, `import` adds a file as a plugin of its own that starts off (the
//! personal-copy rules of `plugin_customize`), and `cli` is `cursio plugin theme`. A theme that is added shows among the scenes of Settings, Appearance, Thread background, switched off, and is looked at there with the window's own trial before it is turned on.

pub(crate) mod cli;
pub(crate) mod export;
pub(crate) mod file;
pub(crate) mod import;
pub(crate) mod lost;
mod manifest;
pub(crate) mod read;
pub(crate) mod refusal;
mod strip;
#[cfg(test)]
pub(crate) mod support;
#[cfg(test)]
mod exchange_tests;
