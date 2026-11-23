//! What the commands of the field's formatting are, the keys that run them, and where the bar that offers them stands over the words. The words they put in
//! are `prompt_marks.rs`; what puts them on the field and draws the bar is `view_format.rs`.

use gpui_kit::Keystroke;

use super::prompt_marks::{Block, Mark};
use super::selection;
use crate::assets;
use crate::controls;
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

    /// The keys that run it, as a tooltip says them in the words of this system: the same chords as `for_press` reads, so that no key is said that is not bound.
    pub(crate) fn keys(self) -> Option<String> {
        self.chord(crate::keymap::windows::windows_keys()).map(|chord| chord.glyphs())
    }

    /// Which of the bar's three groups it stands in: the marks and the link, the lists, the blocks.
    pub(crate) fn group(self) -> usize {
        match self {
            Action::Bold | Action::Italic | Action::Underline | Action::Strike | Action::Code | Action::Link => 0,
            Action::Ordered | Action::Bullet => 1,
            Action::Quote | Action::CodeBlock => 2,
        }
    }

    /// What a script calls its button, and what the keyboard's stop on it is called.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Action::Bold => "chat-format-bold",
            Action::Italic => "chat-format-italic",
            Action::Underline => "chat-format-underline",
            Action::Strike => "chat-format-strike",
            Action::Code => "chat-format-code",
            Action::Link => "chat-format-link",
            Action::Ordered => "chat-format-ordered",
            Action::Bullet => "chat-format-bullet",
            Action::Quote => "chat-format-quote",
            Action::CodeBlock => "chat-format-codeblock",
        }
    }

    /// What its button says when it is rested on; the link's says that it takes the link away while the words are in one (`on`).
    pub(crate) fn label(self, on: bool) -> &'static str {
        match self {
            Action::Bold => tr!("Bold"),
            Action::Italic => tr!("Italic"),
            Action::Underline => tr!("Underline"),
            Action::Strike => tr!("Strikethrough"),
            Action::Code => tr!("Inline code"),
            Action::Link if on => tr!("Unlink"),
            Action::Link => tr!("Link"),
            Action::Ordered => tr!("Ordered list"),
            Action::Bullet => tr!("Bullet list"),
            Action::Quote => tr!("Blockquote"),
            Action::CodeBlock => tr!("Code block"),
        }
    }

    /// The picture on its button.
    pub(crate) fn icon(self) -> &'static str {
        match self {
            Action::Bold => assets::BOLD,
            Action::Italic => assets::ITALIC,
            Action::Underline => assets::UNDERLINE,
            Action::Strike => assets::STRIKETHROUGH,
            Action::Code => assets::CODE,
            Action::Link => assets::LINK,
            Action::Ordered => assets::LIST_ORDERED,
            Action::Bullet => assets::LIST,
            Action::Quote => assets::QUOTE,
            Action::CodeBlock => assets::CODE_BLOCK,
        }
    }
}

/// How far the bar stands from the words that it is over, in design points.
pub(crate) const GAP: f32 = super::S2;

/// How many groups the bar has in all.
pub(crate) const GROUPS: usize = 3;

/// How wide the bar is with its first `groups` groups, in design points: its room round the buttons, the buttons, and a hairline with room on each side of it between two groups.
pub(crate) fn width(groups: usize) -> f32 {
    let buttons = Action::ALL.iter().filter(|action| action.group() < groups).count() as f32;
    let hairlines = groups.saturating_sub(1) as f32;
    2.0 * selection::BAR_PAD + buttons * controls::ICON_BUTTON + hairlines * (1.0 + 2.0 * selection::HAIR_GAP)
}

/// How high the bar is, in design points.
pub(crate) fn height() -> f32 {
    2.0 * selection::BAR_PAD + controls::ICON_BUTTON
}

/// How many groups a pane that has `room` design points for the bar holds (all of them where the pane is not known yet): the last ones are given up first, down to the
/// marks, which are what a selection of words is mostly for. The keys of the lists stay where there is no room for their buttons.
pub(crate) fn groups_in(room: Option<f32>) -> usize {
    match room {
        None => GROUPS,
        Some(room) => (1..=GROUPS).rev().find(|groups| width(*groups) <= room).unwrap_or(1),
    }
}

/// Where the selected words stand in the window, in its points: the middle of them, and the top and the bottom of their lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Words {
    pub(crate) centre: f32,
    pub(crate) top: f32,
    pub(crate) bottom: f32,
}

/// Where the bar stands, in the window's points: the left edge, and the line that it is on, which is its foot when it is over the words and its head when it is under them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub(crate) left: f32,
    pub(crate) line: f32,
    pub(crate) below: bool,
}

/// The place of a bar `bar` (wide, high) over `words`, in a pane that is `pane` wide (none where it is not known yet), keeping `margin` from its edges and `gap` from the
/// words. It stands over them, and under them where the room above does not hold it.
pub(crate) fn place(words: Words, bar: (f32, f32), pane: Option<(f32, f32)>, margin: f32, gap: f32) -> Place {
    let (wide, high) = bar;
    let left = selection::left_edge(words.centre - wide / 2.0, wide, pane, margin);
    if words.top - gap - high >= margin {
        Place { left, line: words.top - gap, below: false }
    } else {
        Place { left, line: words.bottom + gap, below: true }
    }
}
