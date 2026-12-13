//! What a person types, pastes and puts through an input method into the field of a Thread, put through input that is hard on it: texts of odd shapes (clusters of several characters, a mark with nothing before it, a NUL, an
//! escape, a lone return), texts of a megabyte, a composition that is cancelled or begun over selected words, and words that are more than a message can hold. Each file is about one way in; what a restart gives back of
//! the words is the same rule for all of them.

use super::*;

mod draft_big_words;
mod hostile_keys;
mod hostile_paste;
mod hostile_size;
