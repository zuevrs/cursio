//! Luau, the language of the plugins that draw in the window with no program of their own.
//!
//! The engine is `mlua` on Luau (the `luau` feature, which `gui` turns on and the session server does not: it is C++, and a plugin runs in the window and
//! nowhere else). There is no native code generation in it, so it needs no memory that may be executed.

#[cfg(test)]
mod engine_tests;
