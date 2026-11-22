//! What the commands of the field's formatting are, and the keys that run them. The words they put in are `prompt_marks.rs`; what puts them on the
//! field is `view_format.rs`.

use gpui_kit::Keystroke;

use super::prompt_marks::{Block, Mark};
use crate::keymap::chord::Chord;
use crate::keymap::edit::same_key;

/// One command of the field's formatting, in the order a bar lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Action {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    Link,
    Ordered,
    Bullet,
    Quote,
    CodeBlock,
}

impl Action {
    pub(crate) const ALL: [Action; 10] =
        [Action::Bold, Action::Italic, Action::Underline, Action::Strike, Action::Code, Action::Link, Action::Ordered, Action::Bullet, Action::Quote, Action::CodeBlock];

    /// The mark that the command puts on the words, when it is one of the marks.
    pub(crate) fn mark(self) -> Option<Mark> {
        match self {
            Action::Bold => Some(Mark::Bold),
            Action::Italic => Some(Mark::Italic),
            Action::Underline => Some(Mark::Underline),
            Action::Strike => Some(Mark::Strike),
            Action::Code => Some(Mark::Code),
            _ => None,
        }
    }

    /// The block that the command puts the lines in, when it is one of the blocks.
    pub(crate) fn block(self) -> Option<Block> {
        match self {
            Action::Ordered => Some(Block::Ordered),
            Action::Bullet => Some(Block::Bullet),
            Action::Quote => Some(Block::Quote),
            Action::CodeBlock => Some(Block::Code),
            _ => None,
        }
    }

    /// The chord that runs it in the window of a Mac, or of a PC (`pc`), where it has one. Bold, code, the quote and the block of code have none: the window
    /// has those chords for Files, Changes, finding a file and the Changes tab (`⌘B`, `⌘E`, `⇧⌘B`, `⌥⌘C`), and the field does not take them over. A PC has
    /// none for underline either, because `Ctrl+U` is the field's own (it clears the line before the caret), and none for strike, because `Ctrl+Shift+X`
    /// is the window's switch between the Thread and the Terminal. The link has none: it needs an address, which a bar's button asks the clipboard for.
    pub(crate) fn chord(self, pc: bool) -> Option<Chord> {
        let (mac, windows) = match self {
            Action::Italic => ("cmd-i", Some("ctrl-i")),
            Action::Underline => ("cmd-u", None),
            Action::Strike => ("cmd-shift-x", None),
            Action::Ordered => ("cmd-shift-7", Some("ctrl-shift-7")),
            Action::Bullet => ("cmd-shift-8", Some("ctrl-shift-8")),
            _ => return None,
        };
        Chord::parse(if pc { windows? } else { mac })
    }

    /// The command that a press of keys runs, for the window of a Mac or of a PC (`pc`). A sign that Shift makes arrives as the sign itself with no Shift held
    /// (`cmd-&` for Shift, Command and 7), and the table writes it with Shift (`cmd-shift-7`): they are the one key (`same_key`), and either is the command's.
    pub(crate) fn for_press(press: &Keystroke, pc: bool) -> Option<Action> {
        let heard = same_key(&Chord::new(crate::keymap::edit::mods_of(press), &press.key));
        Action::ALL.into_iter().find(|action| action.chord(pc).is_some_and(|chord| same_key(&chord) == heard))
    }
}
