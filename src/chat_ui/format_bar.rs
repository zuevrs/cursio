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

/// How many groups the commands stand in (`Action::group`); the button that opens the rest is a group of its own, after them.
pub(crate) const GROUPS: usize = 3;

/// A button of the bar: a command, or the one that opens the commands that the bar has no button for (`rest`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Button {
    Do(Action),
    More,
}

/// What a script calls the button that opens the rest, and what the keyboard's stop on it is called.
pub(crate) const MORE_ID: &str = "chat-format-more";

/// What the menu of the rest is called: a line of it is called by this and the short name of its command (`Action::short`).
pub(crate) const MENU_ID: &str = "chat-format-more-menu";

impl Button {
    /// What a script calls it, and what the keyboard's stop on it is called.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Button::Do(action) => action.id(),
            Button::More => MORE_ID,
        }
    }

    /// The group that it stands in: a hairline is drawn between two groups.
    pub(crate) fn group(self) -> usize {
        match self {
            Button::Do(action) => action.group(),
            Button::More => GROUPS,
        }
    }
}

impl Action {
    /// Its name without what every button of the bar has in front of it: the end of the name of its line in the menu of the rest.
    pub(crate) fn short(self) -> &'static str {
        self.id().trim_start_matches("chat-format-")
    }
}

/// The commands that have a button of their own on the bar: the marks that the words of one line are most often given, and for words of several lines the marks and the two
/// blocks that are about lines. All the others are in the menu of the rest (`rest`).
pub(crate) fn direct(lines: bool) -> [Action; 4] {
    if lines {
        [Action::Bold, Action::Italic, Action::Quote, Action::CodeBlock]
    } else {
        [Action::Bold, Action::Italic, Action::Code, Action::Link]
    }
}

/// How wide the bar is with these buttons, in design points: its room round the buttons, the buttons, and a hairline with room on each side of it between two groups.
pub(crate) fn width(buttons: &[Button]) -> f32 {
    let hairlines = buttons.windows(2).filter(|pair| pair[0].group() != pair[1].group()).count() as f32;
    2.0 * selection::BAR_PAD + buttons.len() as f32 * controls::ICON_BUTTON + hairlines * (1.0 + 2.0 * selection::HAIR_GAP)
}

/// How high the bar is, in design points.
pub(crate) fn height() -> f32 {
    2.0 * selection::BAR_PAD + controls::ICON_BUTTON
}

/// The buttons of the bar for words of one line, or of several (`lines`), in a pane that has `room` design points for it (none where the pane is not known yet): the commands that
/// have a button of their own, and the button of the rest after them. A pane that is too narrow gives up the buttons from the last one; the commands of those are in the menu of
/// the rest, which always stays, so that no command is out of reach.
pub(crate) fn buttons(lines: bool, room: Option<f32>) -> Vec<Button> {
    let mut shown: Vec<Button> = direct(lines).into_iter().map(Button::Do).chain([Button::More]).collect();
    if let Some(room) = room {
        while shown.len() > 2 && width(&shown) > room {
            shown.remove(shown.len() - 2);
        }
    }
    shown
}

/// The commands that the menu of the rest holds: every command that `shown` has no button for, in the order of the full row. The link is not among them for words of several lines:
/// a link takes the words of one line.
pub(crate) fn rest(lines: bool, shown: &[Button]) -> Vec<Action> {
    Action::ALL.into_iter().filter(|action| !shown.contains(&Button::Do(*action)) && !(lines && *action == Action::Link)).collect()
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

/// The place of a bar `bar` (wide, high) for `words`, in a pane that is `pane` wide (none where it is not known yet), keeping `margin` from its edges and `gap` from what it
/// stands over. Its middle is over the middle of the words. Where the field has things over it that the bar may stand over (`over`: the tops of the row over the field of an empty Thread and
/// of the card, the highest first) the bar stands over the first that has the room, outside the field, whatever line the words are on: over the words it would cover the lines of the
/// draft that stand above them, and in a field of one line it would stand on the card's own edge. Where none has the room (a window that is low, or a card that is high) it stands over
/// the words, and under them where the room above does not hold it either.
pub(crate) fn place(words: Words, bar: (f32, f32), pane: Option<(f32, f32)>, margin: f32, gap: f32, over: &[f32]) -> Place {
    let (wide, high) = bar;
    let left = selection::left_edge(words.centre - wide / 2.0, wide, pane, margin);
    for &top in over {
        let foot = top.min(words.top) - gap;
        if foot - high >= margin {
            return Place { left, line: foot, below: false };
        }
    }
    if words.top - gap - high >= margin {
        Place { left, line: words.top - gap, below: false }
    } else {
        Place { left, line: words.bottom + gap, below: true }
    }
}
