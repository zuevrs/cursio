use super::*;
use crate::find_kit::{Matcher, Options};
use gpui_kit::component::text::TextViewMotion;
use gpui_kit::RenderOnce;
use crate::design::{Form, Shaped};
use super::code_pick::Pickable;
use super::find_lights::{Lights, LitView, lit_lines, part_lights, share};

/// How much more light the lighter of two colours has than the darker, as the web counts contrast: 1 for none, 21 for black on
/// white. What is written in `ink` is laid over `ground` first when it lets some through.
pub(super) fn contrast(ink: gpui_kit::Hsla, ground: gpui_kit::Hsla) -> f32 {
    let (ink, ground) = (ink.to_rgb(), ground.to_rgb());
    let a = ink.a;
    let (r, g, b) = (ink.r * a + ground.r * (1.0 - a), ink.g * a + ground.g * (1.0 - a), ink.b * a + ground.b * (1.0 - a));
    let line = |part: f32| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
    let light = |r: f32, g: f32, b: f32| 0.2126 * line(r) + 0.7152 * line(g) + 0.0722 * line(b);
    let (ink, ground) = (light(r, g, b), light(ground.r, ground.g, ground.b));
    (ink.max(ground) + 0.05) / (ink.min(ground) + 0.05)
}

/// What the words of the conversation are read on, as one colour: the background of the pane that the chat lies in, which is the
/// terminal's in every scheme (`Theme::derive` lays the card in it). Cursio's own two looks used to have a grey of their own here,
/// and that grey was not the colour of the pane around it: what was filled with it (the field, a block, the foot of the list) showed
/// as a band against the rest of the conversation.
pub(super) fn pane(theme: Theme) -> gpui_kit::Hsla {
    crate::theme::to_hsla(theme.term.bg)
}

/// What every block of the Thread is filled with: the body of code, a table, a command, the rows of a file, a diff and the diff of a permission. It is ONE surface, one step above the pane, and
/// it is the fill of the card that closes an answer (`thread_card::Seat::Turn`: the pane with a hair of the text over it in a dark look, the paper in a light one), so a block and that card are
/// one family. Before it a block of code was 5 per cent of the text over the pane, a table 4, a command 2 and a diff sunk under the pane, and four greys stood side by side in one answer.
/// Solid. What stands in a block on it (the head row of a table, a diff's lines) is a tint over this and never another grey.
pub(super) fn block_ground(theme: Theme) -> gpui_kit::Hsla {
    thread_card::Seat::Turn.ground(theme)
}

/// The hairline round a block that is filled to its sides (a tool's printed lines, a diff, a tree), the one edge of every block (`thread_card::Seat::Turn.edge`): a layer of its own over the
/// rows, with the card's corner and nothing in it, and it takes no room. A box's own edge (`Surface::edged`) is painted UNDER what the box holds, and a row that has a tint of its own covers
/// it where it touches the side; this layer is painted last. A block that stands inside a card of its own and touches its edge (the files of a turn) has no rim: one line, never two where a box
/// stands in a box. One that stands in a card with room round it (the diff of a permission) has it, with the corner that a block inside a padded card has (`rim_in`).
pub(super) fn rim(theme: Theme) -> Div {
    rim_in(theme, Form::Card)
}

/// `rim`, with the corner of `form`: the block that it is laid over has the corner of its holder less the room between them.
pub(super) fn rim_in(theme: Theme, form: Form) -> Div {
    div().absolute().top_0().left_0().right_0().bottom_0().shaped(form).edged(thread_card::Seat::Turn.edge(theme))
}

/// How much of the diff's green or red a line that was added or taken away has over the block's surface, as an alpha tint: 12 per cent, for the diff in a block of code, in a card of a change and in
/// the card of a permission alike (they were 12, 16 and 18).
pub(super) const DIFF_TINT: f32 = 0.12;

/// What a card in the pane is filled with (what the user said, the files that a turn changed, the plan above the field): the one card of the
/// Thread, which is the box of the user's own words (`user_box::ground`: the Card tone of the design in a dark look, the paper in a light one).
/// It had a step of its own, one more than the box's, and in a light look it was 1.01 to 1 of the pane. Solid.
pub(super) fn card_ground(theme: Theme) -> gpui_kit::Hsla {
    user_box::ground(&theme)
}

/// What the well of what a command printed, the lines of a diff and a file that was read is filled with: the block's one surface (`block_ground`). It was the `Sunken` tone, darker than the pane,
/// a grey of its own. Solid.
pub(super) fn well_ground(theme: Theme) -> gpui_kit::Hsla {
    block_ground(theme)
}

/// The colours of the code in a block, fitted to the ground that the block is filled with, in every scheme: that ground is the pane's,
/// whose colour is the scheme's own, so no palette that was measured on a grey of its own can be right for it.
pub(super) fn code_palette(theme: Theme) -> highlight::Palette {
    highlight::palette_on(&theme, block_ground(theme))
}

/// The colours that what is drawn about going back to a session (`chat_states`) is set in.
pub(super) fn look_of(theme: Theme) -> chat_states::Look {
    chat_states::Look { theme, dim: dim(theme), red: red(theme) }
}

/// The least contrast that small words need to be read, as the web counts it.
pub(super) const READABLE: f32 = 4.5;

/// `ink` where it can be read on the pane, and the theme's text where it cannot.
pub(super) fn legible(ink: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Hsla {
    if contrast(ink, pane(theme)) >= READABLE { ink } else { theme.text }
}

/// How much of the main words' grey number the quiet words of a Thread keep at the least: three quarters (0.74). It is Cursor's second ink, which is 183 to 186 of 255 over its dark pane, where the small words of
/// our cards (`Worked for 1s`, the head of a card, `Review`) stood at 166 to 170 (b2307, measured in the Glass of the owner's settings: the quiet words of a Thread were 0.68 to 0.70 of the main words' number).
pub(super) const QUIET_AT_LEAST: f32 = 0.74;

/// Where `ink` stands on the scale of its look, as a person sees it laid over `ground`: sRGB's own number of its grey (0 to 255), counted from black in a dark look and from white in a light one, so that a bigger
/// number is always a louder ink. It is the measure that the ladder of the greys is counted by (`theme::ink_ladder_tests`), here for the choice of the quiet words.
fn level(ink: gpui_kit::Hsla, ground: gpui_kit::Hsla, dark: bool) -> f32 {
    let rgb = crate::theme::over(ink, ground).to_rgb();
    let luma = 255.0 * (0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b);
    if dark { luma } else { 255.0 - luma }
}

/// The colour of the quiet words (what is said under and beside the rows): the dim text of the theme where it can be read, and its
/// plain text where it cannot, and never under `QUIET_AT_LEAST` of the main words' grey number over the pane as the screen has it. The faint text of the theme is for marks and rules, never for words.
pub(super) fn dim(theme: Theme) -> gpui_kit::Hsla {
    // They are also set on the chips, pills and user cards (the pane with a little of the text over it), which is the harder ground in some schemes
    // (Solarized Dark reads 4.2 to 1 there): the dim text moves towards the plain text by as little as makes it readable on all of them.
    let (pane, chip, pill) = (pane(theme), over(mix(theme.chip, theme.text, 0.07), pane(theme)), over(theme.pill_active, pane(theme)));
    // The card of what the user said and the well of what a tool printed are grounds that words are quiet on as well.
    let (card, well) = (card_ground(theme), well_ground(theme));
    let reads = |ink: gpui_kit::Hsla| {
        [pane, chip, pill, card, well].into_iter().all(|ground| contrast(ink, ground) >= READABLE)
    };
    // The second grey of the ladder, which is Cursor's second ink: the quiet words stand at `QUIET_AT_LEAST` of the main words' number over the pane as the screen has it (over a typical desktop where the look is the Glass, the
    // way `theme::ink_ladder_tests` counts it), the same measure on a dark look and on a light one. The steps are a twentieth of the way from the dim text to the text, so that the first one that stands there does not
    // overshoot the aim of the ladder (`DIM_AIM`, 0.64 to 0.76) by more than a step.
    let dark = theme.appearance == crate::theme::Appearance::Dark;
    let screen = if theme.glass { theme.pane_over(theme.held_desktop(crate::theme::typical_desktop())) } else { pane };
    let wanted = QUIET_AT_LEAST * level(theme.text, screen, dark);
    (0..=20).map(|step| mix(theme.text_dim, theme.text, step as f32 / 20.0)).find(|ink| reads(*ink) && level(*ink, screen, dark) >= wanted).unwrap_or(theme.text)
}

/// What a fill that lets some of the ground through comes to over `ground`: the card that is tinted by `tone.opacity(0.07)` is
/// `over(tone.opacity(0.07), pane(theme))`.
pub(super) fn over(top: gpui_kit::Hsla, ground: gpui_kit::Hsla) -> gpui_kit::Hsla {
    mix(ground, gpui_kit::Hsla { a: 1.0, ..top }, top.a)
}

/// A word in `ink` on `ground`: `ink` itself where it can be read there, and else moved towards the text of the theme by as little as
/// makes it so. A colour that carries words (the warning, the accent, the red of a failure) keeps its hue as far as its ground lets
/// it, and is only deeper in the light theme and paler in the dark one.
pub(super) fn legible_on(ink: gpui_kit::Hsla, ground: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Hsla {
    if contrast(ink, ground) >= READABLE {
        return ink;
    }
    (1..=10).map(|step| mix(ink, theme.text, step as f32 / 10.0)).find(|tried| contrast(*tried, ground) >= READABLE).unwrap_or(theme.text)
}

/// How much of its tone a card that says something is tinted by.
pub(super) const CARD_TINT: f32 = 0.07;

/// The red of a failure and the green of a change that was made, as words on the pane.
pub(super) fn red(theme: Theme) -> gpui_kit::Hsla {
    legible_on(theme.danger, pane(theme), theme)
}

pub(super) fn green(theme: Theme) -> gpui_kit::Hsla {
    legible_on(theme.ok, pane(theme), theme)
}

/// Cursor's green of a line that was added (`--cursor-added`) and its red of one that was taken away (`--cursor-removed`), the two colours that the figures of a change are set in (`figure_mark`).
const CURSOR_ADDED: u32 = 0x41cb7e;
const CURSOR_REMOVED: u32 = 0xff6161;

/// The colour that the figure of a change is set in, before it is fitted to the ground it stands on: Cursor's own green and red (`CURSOR_ADDED`, `CURSOR_REMOVED`) where the person has chosen no colours
/// of a change, and what the setting `diff_colours` chose where they have (`Theme::diff_add`, `diff_del`). The figures are the green and the red of the work that a line says it did; the `ok` and the
/// `danger` of a look are the marks of a state (a dot, a badge) and were never those.
pub(super) fn figure_mark(theme: Theme, added: bool) -> gpui_kit::Hsla {
    match (theme.diff_chosen(), added) {
        (true, true) => theme.diff_add(),
        (true, false) => theme.diff_del(),
        (false, true) => gpui_kit::rgb(CURSOR_ADDED).into(),
        (false, false) => gpui_kit::rgb(CURSOR_REMOVED).into(),
    }
}

/// The colour of the `+` of a count of lines, as words on the pane: the green of a line that was added (`figure_mark`), moved towards the text only as far as it takes to read.
pub(super) fn diff_plus(theme: Theme) -> gpui_kit::Hsla {
    legible_on(figure_mark(theme, true), pane(theme), theme)
}

/// The colour of the minus of a count of lines, as words on the pane: the red of a line that was taken away (`figure_mark`), moved towards the text only as far as it takes to read.
pub(super) fn diff_minus(theme: Theme) -> gpui_kit::Hsla {
    legible_on(figure_mark(theme, false), pane(theme), theme)
}

/// What the field is, as one colour: its fill over the pane (`Theme::field_ground`, which the ring of the keyboard is held to 3 : 1 on
/// too, so that the theme's surface and this one are one definition). What is written in the field and on its pills is read on it.
pub(super) fn field_ground(theme: Theme) -> gpui_kit::Hsla {
    theme.field_ground()
}

// ---- what the agent says ----------------------------------------------------------------------

/// A part of what the agent said, as it is set. The library sets Markdown well enough for paragraphs, tables and rules, and not
/// well enough for what is looked at most: a heading that is more than bold, a list that stands in from the text with its markers
/// quiet, a quotation with its bar, a block of code with a head and a line that does not wrap. So the text is cut into these parts,
/// the library sets the paragraphs of each and the rest is set here.
#[derive(Clone, Debug, PartialEq, Hash)]
pub(super) enum Block {
    /// Paragraphs, and whatever else the library sets.
    Prose(String),
    /// A heading of this level (1 to 6).
    Heading(u8, String),
    /// Lines of code between fences, with the language that the opening fence names (empty when it names none).
    Code { lang: String, code: String },
    /// A quotation, without the marks that make it one.
    Quote(String),
    /// A list: each of its items, one after the other, whatever the depth.
    List(Vec<Bullet>),
    /// A call that a model printed as words and did not make (`printed_call`): its lines as they were printed.
    Call(String),
    /// A thematic break (`---`, `***`, `___` on a line of its own): one hairline across the answer.
    Rule,
    /// A fold (`<details>`, see `folds`): its summary, whether its tag said `open`, and what stands inside it, as the blocks of an answer.
    Fold { summary: String, open: bool, body: Vec<Block> },
}

/// One item of a list: how far in it stands (0 for the first level), what stands before it (a dot, or `3.` as it was written) and
/// what it says, which may go on over lines.
#[derive(Clone, Debug, PartialEq, Hash)]
pub(super) struct Bullet {
    pub(super) depth: usize,
    pub(super) marker: String,
    pub(super) text: String,
}

#[derive(Clone, Debug)]
pub(super) struct SharedBullet {
    pub(super) depth: usize,
    pub(super) marker: SharedString,
    pub(super) text: SharedString,
}

#[derive(Clone, Debug)]
pub(super) enum SharedBlock {
    Prose(SharedString),
    Heading(u8, SharedString),
    Code { lang: String, code: String },
    Quote(SharedString),
    List(Arc<[SharedBullet]>),
    Call(SharedString),
    Rule,
    /// A fold (`folds`): the words of its head, whether its tag said `open`, and the blocks inside it.
    Fold { summary: SharedString, open: bool, body: Arc<[SharedBlock]> },
}

impl SharedBlock {
    pub(super) fn from_block(block: Block) -> Self {
        match block {
            Block::Prose(words) => Self::Prose(SharedString::from(words)),
            Block::Heading(level, words) => Self::Heading(level, SharedString::from(words)),
            Block::Code { lang, code } => Self::Code { lang, code },
            Block::Quote(words) => Self::Quote(SharedString::from(words)),
            Block::Call(words) => Self::Call(SharedString::from(words)),
            Block::Rule => Self::Rule,
            Block::Fold { summary, open, body } => Self::Fold { summary: SharedString::from(summary), open, body: body.into_iter().map(Self::from_block).collect::<Vec<_>>().into() },
            Block::List(bullets) => Self::List(
                bullets
                    .into_iter()
                    .map(|b| SharedBullet {
                        depth: b.depth,
                        marker: SharedString::from(b.marker),
                        text: SharedString::from(b.text),
                    })
                    .collect::<Vec<_>>()
                    .into(),
            ),
        }
    }

    pub(super) fn matches_block(&self, block: &Block) -> bool {
        match (self, block) {
            (Self::Prose(a), Block::Prose(b)) => a.as_ref() == b.as_str(),
            (Self::Heading(la, a), Block::Heading(lb, b)) => la == lb && a.as_ref() == b.as_str(),
            (Self::Code { lang: la, code: ca }, Block::Code { lang: lb, code: cb }) => la == lb && ca == cb,
            (Self::Quote(a), Block::Quote(b)) => a.as_ref() == b.as_str(),
            (Self::Call(a), Block::Call(b)) => a.as_ref() == b.as_str(),
            (Self::Rule, Block::Rule) => true,
            (Self::Fold { summary: sa, open: oa, body: ba }, Block::Fold { summary: sb, open: ob, body: bb }) => {
                sa.as_ref() == sb.as_str() && oa == ob && ba.len() == bb.len() && ba.iter().zip(bb).all(|(a, b)| a.matches_block(b))
            }
            (Self::List(a), Block::List(b)) => {
                a.len() == b.len()
                    && a.iter().zip(b).all(|(sa, sb)| {
                        sa.depth == sb.depth
                            && sa.marker.as_ref() == sb.marker.as_str()
                            && sa.text.as_ref() == sb.text.as_str()
                    })
            }
            _ => false,
        }
    }

    /// Whether the words of this part say what `matcher` asks (the find bar's switches are in it: capitals, a whole word, a pattern).
    pub(super) fn says(&self, matcher: &Matcher) -> bool {
        match self {
            Self::Prose(words) | Self::Heading(_, words) | Self::Quote(words) => matcher.says(&chat_msgs::plain_of(words.as_ref())),
            Self::Code { code, .. } => matcher.says(code),
            Self::Call(words) => matcher.says(words.as_ref()),
            Self::Rule => false,
            Self::Fold { summary, body, .. } => {
                matcher.says(&chat_msgs::plain_of(summary.as_ref())) || body.iter().any(|block| block.says(matcher))
            }
            Self::List(items) => items.iter().any(|b| matcher.says(&chat_msgs::plain_of(b.text.as_ref()))),
        }
    }

    /// The texts of this block that the window lights the words of, in the order that it draws them (`Site`): the words of a paragraph, a heading, a quotation and each item of a list, the lines of a
    /// block of code that is drawn as lines, a call printed as words, and what stands in a fold (its summary is no view of the library's: it is not lit).
    pub(super) fn sites(&self, out: &mut Vec<Site>) {
        let words = |text: &str| Site { words: Arc::from(chat_msgs::plain_seen(text)), code: false };
        match self {
            Self::Prose(text) | Self::Heading(_, text) | Self::Quote(text) => out.push(words(text.as_ref())),
            Self::List(items) => out.extend(items.iter().map(|item| words(item.text.as_ref()))),
            Self::Code { lang, code } => {
                if lit_code(lang, code) {
                    out.push(Site { words: Arc::from(code.as_str()), code: true });
                }
            }
            Self::Call(text) => out.push(Site { words: Arc::from(text.as_ref()), code: true }),
            Self::Fold { body, .. } => body.iter().for_each(|block| block.sites(out)),
            Self::Rule => {}
        }
    }

    /// How many places of the words this block has where the window lights them (`sites`).
    pub(super) fn count(&self, matcher: &Matcher) -> usize {
        let mut sites = Vec::new();
        self.sites(&mut sites);
        sites.iter().map(|site| site.count(matcher)).sum()
    }
}

/// A text of an answer in which the window lights the words that the find looks for: `words` are the words as the view draws them, and `code` says that they are the lines of a block of code, each lit by
/// itself.
#[derive(Clone, Debug)]
pub(super) struct Site {
    pub(super) words: Arc<str>,
    pub(super) code: bool,
}

impl Site {
    /// How many places of the words this text has.
    pub(super) fn count(&self, matcher: &Matcher) -> usize {
        if self.code { super::find_lights::count_lines(&self.words, matcher) } else { matcher.count_places(&self.words) }
    }
}

/// Whether a block of code is drawn as lines of code, which the find lights: a diagram, a picture, a page or a formula that is typeset is a card of its own (`visual`, `math_draw`), and its words are not lit.
pub(super) fn lit_code(lang: &str, code: &str) -> bool {
    visual::Visual::of_fence(lang).is_none() && !lang.trim().eq_ignore_ascii_case("visual") && !(lang == "math" && math_draw::typesets(code))
}

/// The texts of an answer in which the window lights the words, as its blocks are drawn (`ensure_said` cuts them so): the find counts the places in them.
pub(super) fn answer_sites(text: &str) -> Arc<[Site]> {
    let raw = blocks_held(text, false);
    let cut_len = row_blocks_count(&raw);
    let split = cut_len > 1 && (cut_len > SPLIT_BLOCKS || text.len() > SPLIT_BYTES);
    let raw = if split { row_blocks_from(raw) } else { raw };
    let mut sites = Vec::new();
    for block in raw {
        SharedBlock::from_block(block).sites(&mut sites);
    }
    sites.into()
}

/// The first part of an answer that says the plain words `query` (a search of the window's brought the Thread to it): the part to light, or the
/// first where none does.
#[cfg(test)]
pub(super) fn first_matching_part(blocks: &[SharedBlock], query: &str) -> usize {
    nth_matching_part(blocks, query, 0)
}

/// The `nth` part of an answer (from 0) that says the plain words `query`: the same as `first_matching_part` where `nth` is 0.
pub(super) fn nth_matching_part(blocks: &[SharedBlock], query: &str, nth: usize) -> usize {
    let query = query.trim();
    if query.is_empty() {
        return 0;
    }
    nth_part_matching(blocks, &Matcher::new(query, Options::default()), nth)
}

/// The first part of an answer that says what `matcher` asks: the part that the find lights, or the first where none does.
pub(super) fn first_part_matching(blocks: &[SharedBlock], matcher: &Matcher) -> usize {
    nth_part_matching(blocks, matcher, 0)
}

/// The `nth` part of an answer (from 0) that says what `matcher` asks: the last one where fewer say it, and the first part where none does. A passage that stands in a paragraph that the
/// answer says more than once is the part that says it for the `nth` time, and not always the first.
pub(super) fn nth_part_matching(blocks: &[SharedBlock], matcher: &Matcher, nth: usize) -> usize {
    let mut seen = 0;
    let mut last = None;
    for (at, block) in blocks.iter().enumerate() {
        if block.says(matcher) {
            if seen == nth {
                return at;
            }
            last = Some(at);
            seen += 1;
        }
    }
    last.unwrap_or(0)
}

/// How many blocks or bytes an answer may have before each block is given a row of its own in the list: a short answer fits in one
/// screen and draws in under a millisecond as a single row (keeping its hover group, find ring and cross-block mouse selection whole),
/// while a longer answer is virtualized block by block so only the blocks in sight are laid out and painted.
pub(super) const SPLIT_BLOCKS: usize = 12;
pub(super) const SPLIT_BYTES: usize = 1_200;

/// The last question that `nth_part_with` was asked (the words, how they are read and which of the parts that say them) and the part that it answered.
type FirstHit = Option<((String, Options, usize), usize)>;

/// The key that `place_counts` was last asked with (`Lights::key`) and the places that it answered.
type PlacesAsked = (u64, Arc<[usize]>);

#[derive(Clone, Debug)]
pub(super) struct CachedSaid {
    pub(super) len: usize,
    pub(super) hash: u64,
    /// Whether the answer was still being said when this was made (`SaidStore::held`), and whether the whole answer
    /// was longer than `SPLIT_BYTES`: with `len`, what the draw of a row asks of an entry before it takes it as
    /// the answer's (`said_for_draw`).
    held: bool,
    long: bool,
    pub(super) split: bool,
    /// How many rows the text that this was made for has by its blocks (`row_blocks_count`), cut into rows or not.
    pub(super) cut_len: usize,
    /// How many blocks the one row of the answer held when this build cut it into a row for each block for the first time: the first of the new rows are those blocks, and what comes
    /// after them is new to the list. None for any other build.
    pub(super) first_cut_of: Option<usize>,
    pub(super) ends_open: bool,
    pub(super) blocks: Arc<[SharedBlock]>,
    pub(super) block_sigs: Arc<[u64]>,
    /// The last question that `first_part_with` was asked and its answer: the row of each part asks it in each frame while a find is open.
    first_hit: Arc<std::sync::Mutex<FirstHit>>,
    /// The last way of reading the words that `place_counts` was asked for (`Lights::key`) and what it answered.
    places: Arc<std::sync::Mutex<Option<PlacesAsked>>>,
}

impl CachedSaid {
    /// `first_part_matching` of this answer for the words `query`, read as `options` say, asked once for each: an answer of a thousand parts has a row
    /// for each of them, each row asks in each frame which part holds the word that is looked for, and the question reads the whole answer (b476).
    pub(super) fn first_part_with(&self, query: &str, options: Options) -> usize {
        self.nth_part_with(query, options, 0)
    }

    /// The same for the `nth` part that says the words (`nth_part_matching`), which is how a passage of an answer that says a paragraph twice is told from the other one.
    pub(super) fn nth_part_with(&self, query: &str, options: Options, nth: usize) -> usize {
        let mut last = self.first_hit.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        match last.as_ref() {
            Some(((asked, how, which), part)) if asked == query && *how == options && *which == nth => *part,
            _ => {
                let part = if query.is_empty() { 0 } else { nth_part_matching(&self.blocks, &Matcher::new(query, options), nth) };
                *last = Some(((query.to_string(), options, nth), part));
                part
            }
        }
    }

    /// How many places of the words each block of this answer has (`SharedBlock::count`), asked once for each way of reading the words: an answer that is a row for each of its parts asks in each frame
    /// where the place that is looked at is, and the question reads the whole answer.
    pub(super) fn place_counts(&self, lights: &Lights) -> Arc<[usize]> {
        let mut last = self.places.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        match last.as_ref() {
            Some((key, counts)) if *key == lights.key => counts.clone(),
            _ => {
                let counts: Arc<[usize]> = self.blocks.iter().map(|block| block.count(&lights.matcher)).collect::<Vec<_>>().into();
                *last = Some((lights.key, counts.clone()));
                counts
            }
        }
    }
}

/// What the blocks of the answers are cached in, and how much of the answer that is being written is in view (`reveal`): the cut is read where
/// the blocks are made, so that the rows, their parts, their signatures and the words that are drawn all go by the same part of the text.
pub(super) trait SaidStore {
    fn map(&self) -> &RefCell<HashMap<usize, CachedSaid>>;

    /// The item that is paced and how many bytes of its text are in view; none when no answer is.
    fn cut(&self) -> Option<(usize, usize)> {
        None
    }

    /// The item whose answer is being written (the last item of a turn that is at work): its text is not whole, and its last line may be the
    /// beginning of a word that is not there yet.
    fn writing(&self) -> Option<usize> {
        None
    }

    /// Whether the answer of item `ix` is still being said, whether it is paced or not: a last line of it that has no end and may begin a printed
    /// call is held back (`blocks_held`), and drawn when it is longer, so that it does not change from words to a block while it comes.
    fn held(&self, ix: usize) -> bool {
        self.writing() == Some(ix) || matches!(self.cut(), Some((paced, _)) if paced == ix)
    }

    /// The part of `text`, the answer of item `ix`, that is in view.
    fn shown<'a>(&self, ix: usize, text: &'a str) -> &'a str {
        match self.cut() {
            Some((paced, bytes)) if paced == ix && bytes < text.len() && text.is_char_boundary(bytes) => &text[..bytes],
            _ => text,
        }
    }
}

impl SaidStore for RefCell<HashMap<usize, CachedSaid>> {
    fn map(&self) -> &RefCell<HashMap<usize, CachedSaid>> {
        self
    }
}

/// The cache of the blocks of the answers of a Thread, with the cut of the one that is paced.
#[derive(Default)]
pub(super) struct SaidCache {
    map: RefCell<HashMap<usize, CachedSaid>>,
    cut: std::cell::Cell<Option<(usize, usize)>>,
    writing: std::cell::Cell<Option<usize>>,
}

impl SaidCache {
    pub(super) fn set_cut(&self, cut: Option<(usize, usize)>) {
        self.cut.set(cut);
    }

    /// Says which item's answer is being written, none when no answer is (`SaidStore::writing`).
    pub(super) fn set_writing(&self, writing: Option<usize>) {
        self.writing.set(writing);
    }

    /// How many blocks the one row of the answer of item `ix` held when the answer was cut into a row for each block, if the last time its rows were made was the time it was
    /// (`CachedSaid::first_cut_of`).
    pub(super) fn first_cut_of(&self, ix: usize) -> Option<usize> {
        self.map.borrow().get(&ix).and_then(|cached| cached.first_cut_of)
    }
}

impl SaidStore for SaidCache {
    fn map(&self) -> &RefCell<HashMap<usize, CachedSaid>> {
        &self.map
    }

    fn cut(&self) -> Option<(usize, usize)> {
        self.cut.get()
    }

    fn writing(&self) -> Option<usize> {
        self.writing.get()
    }
}

impl std::ops::Deref for SaidCache {
    type Target = RefCell<HashMap<usize, CachedSaid>>;

    fn deref(&self) -> &Self::Target {
        &self.map
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RowEntry {
    pub(super) ix: usize,
    pub(super) part: usize,
    pub(super) parts_len: usize,
    pub(super) sig: u64,
}

impl RowEntry {
    pub(super) fn same_layout(self, other: Self) -> bool {
        self.ix == other.ix
            && self.part == other.part
            && (self.part + 1 == self.parts_len) == (other.part + 1 == other.parts_len)
            && self.sig == other.sig
    }
}

#[cfg(test)]
thread_local! {
    /// How many bytes of the words of answers were read to know an entry of the cache again (`ensure_said`,
    /// `ensure_split_said`): a test takes it before and after some frames to see that the draw of the rows of a long
    /// answer read none of it again (`said_for_draw`).
    pub(super) static READ_FOR_ENTRY: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts what is read to know an entry again, for the test that watches it.
#[cfg(test)]
fn reading(len: usize) {
    READ_FOR_ENTRY.with(|read| read.set(read.get() + len));
}

#[cfg(not(test))]
fn reading(_len: usize) {}

pub(super) fn hash_of<T: Hash + ?Sized>(value: &T) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// The mark that says a cached build (`CachedSaid::hash`) was made of these words, read as they are read now (`hold`
/// and `long` say how). The answer that is being said is asked about in each frame and with each piece of it that
/// comes, and the standard hasher (SipHash, about a gigabyte and a half in a second) spent a tenth of the window's
/// thread on one that had grown to a few hundred kilobytes. This one reads thirty-two bytes a step, in four runs
/// that do not wait for one another, and a byte that changes anywhere in the words changes it.
#[cfg(test)]
pub(super) fn words_hash(text: &str, hold: bool, long: bool) -> u64 {
    let (held, done) = words_hashes(text, long);
    if hold { held } else { done }
}

/// `words_hash` for an answer that is being written and for one that is done, in this order. They differ in the last step only, so one read of the words makes both: the mark of an answer
/// that stops being written is known as the mark of the same words, with no second read.
pub(super) fn words_hashes(text: &str, long: bool) -> (u64, u64) {
    const FIRST: u64 = 0x9E37_79B9_7F4A_7C15;
    const SECOND: u64 = 0xC2B2_AE3D_27D4_EB4F;
    let fold = |run: u64, word: u64| {
        let run = (run ^ word).wrapping_mul(FIRST);
        run ^ (run >> 29)
    };
    let word_at = |bytes: &[u8], at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().expect("eight bytes"));
    let mut runs = [FIRST, SECOND, FIRST.rotate_left(17), SECOND.rotate_left(31)];
    let mut steps = text.as_bytes().chunks_exact(32);
    for step in &mut steps {
        for (n, run) in runs.iter_mut().enumerate() {
            *run = fold(*run, word_at(step, n * 8));
        }
    }
    // What is left of the end, in words of eight bytes, the last of them padded with nothing.
    let mut last = 0u64;
    for rest in steps.remainder().chunks(8) {
        let mut word = [0u8; 8];
        word[..rest.len()].copy_from_slice(rest);
        last = fold(last, u64::from_le_bytes(word));
    }
    let mut mark = runs[0] ^ runs[1].rotate_left(13) ^ runs[2].rotate_left(29) ^ runs[3].rotate_left(43);
    mark = fold(mark, last);
    let with_state = |hold: bool| fold(mark, ((text.len() as u64) << 2) | (u64::from(hold) << 1) | u64::from(long));
    (with_state(true), with_state(false))
}

/// How many rows the paragraphs of `words` are at the least: one for each, and a paragraph of more than a piece (`MOST_PIECE`) is as many as
/// the pieces that its length makes (`row_blocks_from` cuts it so). A paragraph is the lines between two blank ones.
fn prose_paragraphs_count(words: &str) -> usize {
    let rows_of = |bytes: usize| 1 + bytes.saturating_sub(1) / MOST_PIECE;
    let mut count = 0;
    // The bytes of the paragraph that is being read, when one is.
    let mut open: Option<usize> = None;
    for line in words.lines() {
        if line.trim().is_empty() {
            count += open.take().map_or(0, rows_of);
        } else {
            open = Some(open.map_or(line.len(), |bytes| bytes + 1 + line.len()));
        }
    }
    count + open.map_or(0, rows_of)
}

fn row_blocks_count(raw: &[Block]) -> usize {
    raw.iter()
        .map(|block| match block {
            Block::Prose(words) => prose_paragraphs_count(words),
            _ => 1,
        })
        .sum()
}

/// Whether `text`, the part of an answer that is in view, may be cut into a row for each block. `long` is that the whole answer, and not only what is in view of it, is more than `SPLIT_BYTES`.
pub(super) fn might_split_said(text: &str, long: bool) -> bool {
    if long {
        // A text with no line end in it is one paragraph, which is more than one row when it is more than a piece (b476).
        return text.len() > MOST_PIECE || text.contains('\n');
    }
    let mut max_blocks = 0usize;
    let mut fence: Option<(u8, usize)> = None;
    for line in text.lines() {
        let trimmed = line.trim_start_matches(' ');
        if let Some((mark, flen)) = fence {
            let close_trimmed = line.trim();
            if close_trimmed.len() >= flen && close_trimmed.bytes().all(|b| b == mark) {
                fence = None;
            }
            continue;
        }
        if trimmed.trim().is_empty() {
            continue;
        }
        let bytes = trimmed.as_bytes();
        if matches!(bytes.first(), Some(b'`' | b'~')) {
            let mark = bytes[0];
            let flen = bytes.iter().take_while(|&&b| b == mark).count();
            if flen >= 3 && !(mark == b'`' && bytes[flen..].contains(&b'`')) {
                fence = Some((mark, flen));
                max_blocks += 1;
                if max_blocks > SPLIT_BLOCKS {
                    return true;
                }
                continue;
            }
        }
        max_blocks += 1;
        if max_blocks > SPLIT_BLOCKS {
            return true;
        }
    }
    false
}

fn finish_cached_said(
    cache: &RefCell<HashMap<usize, CachedSaid>>,
    ix: usize,
    text: &str,
    (hash, held, long): (u64, bool, bool),
    split: bool,
    cut_len: usize,
    raw: Vec<Block>,
) -> CachedSaid {
    let (len, ends_open) = (text.len(), visual::ends_open(text));
    let prev = cache.borrow().get(&ix).cloned();
    // The build that cuts an answer into a row for each block for the first time knows how many blocks the one row of it held: that many of the new rows were in view before.
    let first_cut_of = prev.as_ref().filter(|prev| split && !prev.split).map(|prev| prev.cut_len);
    let mut shared = Vec::with_capacity(raw.len());
    let mut sigs = Vec::with_capacity(raw.len());
    for (at, block) in raw.into_iter().enumerate() {
        let sig = hash_of(&block);
        if let Some((prev_block, prev_sig)) = prev
            .as_ref()
            .and_then(|p| p.blocks.get(at).zip(p.block_sigs.get(at).copied()))
            .filter(|(prev_block, prev_sig)| *prev_sig == sig && prev_block.matches_block(&block))
        {
            shared.push(prev_block.clone());
            sigs.push(prev_sig);
        } else {
            shared.push(SharedBlock::from_block(block));
            sigs.push(sig);
        }
    }
    let entry = CachedSaid {
        len,
        hash,
        held,
        long,
        split,
        cut_len,
        first_cut_of,
        ends_open,
        blocks: shared.into(),
        block_sigs: sigs.into(),
        first_hit: Default::default(),
        places: Default::default(),
    };
    cache.borrow_mut().insert(ix, entry.clone());
    entry
}

#[cfg(test)]
thread_local! {
    /// The tools that count what a big message costs turn this on to have the cut of an answer that stops being written made again, as it was before it was spared (`cut_that_holds`), in the
    /// same binary and the same run as the cost with the sparing. Nothing else does. A window is one thread.
    pub(super) static NO_REUSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the tools ask for no sparing (`NO_REUSE`).
#[cfg(test)]
fn spares_nothing() -> bool {
    NO_REUSE.with(std::cell::Cell::get)
}

#[cfg(not(test))]
fn spares_nothing() -> bool {
    false
}

/// Whether being written or not changes nothing in the cut of these words: no mark is open at their end for `mend_stream` to close, no line of marks that would be half the end of a block of
/// code is the last, and no last line begins with an angle bracket that may open a call (`printed_call::parts`). Then `blocks_held` is given the same words and the same answer in either state.
fn holds_nothing_back(text: &str) -> bool {
    let last = &text[text.rfind('\n').map_or(0, |at| at + 1)..];
    (!text.contains('<') || !last.contains('<')) && without_half_a_fence(text).len() == text.len() && mend_stream::mend(text).is_none()
}

/// The entry of the answer of item `ix` made for these words when it was in the other state (being written, or done), as the entry for the state that it is in now: the words are the very ones
/// (`hashes` are their marks for the two states, `held` is the state asked for) and `holds_nothing_back`, so the cut that stands is the cut that the words make now. An answer that stops being
/// written when its turn ends or is stopped has the same words as the last time it was cut, and an answer of five megabytes took a tenth of a second to cut them again for it.
fn cut_that_holds(cache: &RefCell<HashMap<usize, CachedSaid>>, ix: usize, text: &str, (held, long): (bool, bool), hashes: (u64, u64)) -> Option<CachedSaid> {
    if spares_nothing() {
        return None;
    }
    let before = cache.borrow().get(&ix).filter(|before| before.held != held && before.long == long && before.len == text.len()).cloned()?;
    let then = if before.held { hashes.0 } else { hashes.1 };
    if before.hash != then || !holds_nothing_back(text) {
        return None;
    }
    let hash = if held { hashes.0 } else { hashes.1 };
    let entry = CachedSaid { held, hash, first_cut_of: None, first_hit: Default::default(), places: Default::default(), ..before };
    cache.borrow_mut().insert(ix, entry.clone());
    Some(entry)
}

pub(super) fn ensure_split_said(cache: &impl SaidStore, ix: usize, text: &str) -> Option<CachedSaid> {
    // The answer that is being written is cut into blocks as far as it is in view, and no further (`reveal`). Whether it is cut into a row for each is for the whole of it: an answer that
    // is longer than a row holds is in rows from its second block on, and not from the step of the pace that takes what is in view over `SPLIT_BYTES`, which took all that the step added in
    // one frame and the row that was there with it.
    let hold = cache.held(ix);
    let long = text.len() > SPLIT_BYTES;
    let text = cache.shown(ix, text);
    let cache = cache.map();
    if !might_split_said(text, long) {
        return None;
    }
    let len = text.len();
    reading(len);
    let hashes = words_hashes(text, long);
    let hash = if hold { hashes.0 } else { hashes.1 };
    if let Some(found) = cache.borrow().get(&ix).filter(|c| c.len == len && c.hash == hash) {
        return found.split.then(|| found.clone());
    }
    if let Some(same) = cut_that_holds(cache, ix, text, (hold, long), hashes) {
        return same.split.then_some(same);
    }
    let mended = if hold { mend_stream::mend(text) } else { None };
    let raw = blocks_held(mended.as_deref().unwrap_or(text), hold);
    let cut_len = row_blocks_count(&raw);
    let split = cut_len > 1 && (cut_len > SPLIT_BLOCKS || long);
    if !split {
        return None;
    }
    let cut = row_blocks_from(raw);
    Some(finish_cached_said(cache, ix, text, (hash, hold, long), true, cut_len, cut))
}

pub(super) fn ensure_said(cache: &impl SaidStore, ix: usize, text: &str) -> CachedSaid {
    let hold = cache.held(ix);
    let long = text.len() > SPLIT_BYTES;
    let text = cache.shown(ix, text);
    let cache = cache.map();
    let len = text.len();
    reading(len);
    let hashes = words_hashes(text, long);
    let hash = if hold { hashes.0 } else { hashes.1 };
    if let Some(found) = cache.borrow().get(&ix).filter(|c| c.len == len && c.hash == hash) {
        return found.clone();
    }
    if let Some(same) = cut_that_holds(cache, ix, text, (hold, long), hashes) {
        return same;
    }
    // The answer that is still being said may stop inside a mark: the view is given the text with the marks that are open closed (b2042). The cache is keyed by
    // the text as it is, and what is stored is never this.
    let mended = if hold { mend_stream::mend(text) } else { None };
    let raw = blocks_held(mended.as_deref().unwrap_or(text), hold);
    let cut_len = row_blocks_count(&raw);
    let split = cut_len > 1 && (cut_len > SPLIT_BLOCKS || long);
    let raw = if split { row_blocks_from(raw) } else { raw };
    finish_cached_said(cache, ix, text, (hash, hold, long), split, cut_len, raw)
}

/// The blocks of an answer for the draw of one of its rows. The rows were made from the entry when the Thread was
/// last told what changed (`ensure_split_said` read the text then), so a draw takes the entry that stands for the
/// text of this length in this state and reads the text again only where there is none. `ensure_said` hashed all of
/// the answer for each row that was drawn, and an answer of five megabytes is some twenty thousand rows: the frames
/// that drew the first of them held the window for many seconds.
pub(super) fn said_for_draw(cache: &impl SaidStore, ix: usize, text: &str) -> CachedSaid {
    let (hold, long) = (cache.held(ix), text.len() > SPLIT_BYTES);
    let len = cache.shown(ix, text).len();
    let found = cache.map().borrow().get(&ix).filter(|c| c.len == len && c.held == hold && c.long == long).cloned();
    found.unwrap_or_else(|| ensure_said(cache, ix, text))
}

pub(super) fn build_rows_range(
    log: &chat::ChatLog,
    slots: &[Slot],
    sigs: &[u64],
    from: usize,
    range: std::ops::Range<usize>,
    last_footer: Option<usize>,
    said_blocks: &impl SaidStore,
) -> Vec<RowEntry> {
    let mut out = Vec::with_capacity(range.len());
    let start = range.start.max(from).min(log.items.len());
    let end = range.end.min(log.items.len());
    // Whether the agent is quiet is asked once for the rows: it is what says that the last turn that was told again from a session is over.
    let idle = !crate::chat_msgs::Now::of(log).busy;
    for ix in start..end {
        if crate::chat_states::is_ended_item(&log.items, ix) {
            continue;
        }
        let item = &log.items[ix];
        let slot = slots.get(ix).copied().unwrap_or(Slot::ALONE);
        let item_sig = sigs.get(ix - from).copied().unwrap_or(0);
        if let Item::Said(text) = item
            && matches!(slot.shown, Shown::Plain)
            // An answer that a plugin draws is one row, whole (`message_book`): the tree places its blocks, which the rows of a long answer would stand apart.
            && super::message_book::offer(log, ix, true).is_none()
            && let Some(cached) = ensure_split_said(said_blocks, ix, text)
        {
            let parts_len = cached.blocks.len();
            let writing = log.working.is_some() && ix + 1 == log.items.len();
            let closes_last = closes_last_turn(&log.items, log.history, last_footer, idle, ix);
            for (part, &block_sig) in cached.block_sigs.iter().enumerate() {
                let is_first = part == 0;
                let is_last = part + 1 == parts_len;
                let mut hasher = DefaultHasher::new();
                block_sig.hash(&mut hasher);
                if is_first {
                    (slot.head, slot.gap.to_bits(), slot.shown, slot.fresh).hash(&mut hasher);
                }
                if is_last {
                    (writing && cached.ends_open, closes_last, log.working.is_some(), slot.over).hash(&mut hasher);
                }
                out.push(RowEntry {
                    ix,
                    part,
                    parts_len,
                    sig: hasher.finish(),
                });
            }
            continue;
        }
        // What is in view of the answer that is being written is part of what the row is: it is measured again when more of it is shown.
        let sig = match said_blocks.cut() {
            Some((paced, bytes)) if paced == ix => hash_of(&(item_sig, bytes)),
            _ => item_sig,
        };
        // An answer that is being said holds back the beginning of a tag at its end: when it is done the row is drawn of all of its words, and is measured again.
        let sig = if matches!(item, Item::Said(_)) && said_blocks.held(ix) { hash_of(&(sig, true)) } else { sig };
        out.push(RowEntry {
            ix,
            part: 0,
            parts_len: 1,
            sig,
        });
    }
    out
}

/// The fence that a line opens, and the language it names: three or more backticks or tildes, with spaces before them (`code_fence::open`, the rule that what is copied and what is exported read too).
pub(super) fn fence_open(line: &str) -> Option<(String, String)> {
    let fence = crate::code_fence::open(line)?;
    Some((fence.mark.to_string().repeat(fence.size), fence.rest.split_whitespace().next().unwrap_or_default().to_string()))
}

/// Whether the line ends the block of code that the fence opened: the same mark, at least as many, and nothing after it (`code_fence::closes`).
pub(super) fn fence_close(line: &str, fence: &str) -> bool {
    fence.chars().next().is_some_and(|mark| crate::code_fence::closes(line, mark, fence.len()))
}

/// The level and the words of a heading that stands on a line (`## Words`), without the hashes at either end.
pub(super) fn heading_of(line: &str) -> Option<(u8, String)> {
    let line = line.trim_start_matches(' ');
    let level = line.chars().take_while(|ch| *ch == '#').count();
    let rest = line[level..].strip_prefix(' ')?;
    ((1..=6).contains(&level) && !rest.trim().is_empty()).then(|| (level as u8, without_closing_hashes(rest.trim()).to_string()))
}

/// The words of a heading without its closing hashes: a run of `#` at the end that has a blank before it (`## Words ##`). A `#` that is stuck to the word before it is a letter of it (`C#`, `F#`),
/// and a heading that is only hashes has no words.
fn without_closing_hashes(words: &str) -> &str {
    let bare = words.trim_end_matches('#');
    if bare.len() == words.len() || bare.is_empty() || bare.ends_with([' ', '\t']) { bare.trim_end() } else { words }
}

/// A line of a block of code without the room that the fence which opened the block stands in: up to `room` spaces from its start and nothing else, so that a line that stands further in keeps the
/// rest of its way in and one that stands further out (which CommonMark allows) loses only the spaces that it has.
fn unindented(line: &str, room: usize) -> &str {
    &line[line.bytes().take_while(|byte| *byte == b' ').count().min(room)..]
}

/// How many spaces a line begins with, and what is after them.
pub(super) fn indented(line: &str) -> (usize, &str) {
    let rest = line.trim_start_matches(' ');
    (line.len() - rest.len(), rest)
}

/// The marker of a list item and its words, when the line is one: `-`, `*` or `+`, or a number and `.` or `)`, and a space.
pub(super) fn item_of(line: &str) -> Option<(String, &str)> {
    let (_, rest) = indented(line);
    let bullet = |mark: char| rest.strip_prefix(mark).and_then(|after| after.strip_prefix(' ')).map(|words| ("\u{2022}".to_string(), words));
    if let Some(found) = bullet('-').or_else(|| bullet('*')).or_else(|| bullet('+')) {
        return Some(found);
    }
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if (1..=9).contains(&digits) {
        let (number, after) = rest.split_at(digits);
        let mark = after.chars().next().filter(|ch| matches!(ch, '.' | ')'))?;
        let words = after[1..].strip_prefix(' ')?;
        return Some((format!("{number}{mark}"), words));
    }
    None
}

/// The box of a task that the words of an item begin with: `[ ]` is one that is open, `[x]` and `[X]` one that is done, and a blank or
/// the end of the words comes after it. What a list of tasks is written with; the box is a character (`\u{2610}`, `\u{2611}`) and the
/// words after it are what is left. A `[x]` anywhere else in an item is what it says.
pub(super) fn task_box(words: &str) -> Option<(char, &str)> {
    let boxed = match words.get(..3)? {
        "[ ]" => '\u{2610}',
        "[x]" | "[X]" => '\u{2611}',
        _ => return None,
    };
    let rest = &words[3..];
    (rest.is_empty() || rest.starts_with(' ')).then(|| (boxed, rest.trim_start()))
}

/// Whether this marker of an item is the box of a task (see `task_item`).
pub(super) fn is_task_box(marker: &str) -> bool {
    matches!(marker, "\u{2610}" | "\u{2611}")
}

/// The marker and the words of an item, with the box of a task for its marker where it begins with one: the box takes the place of a
/// bullet, and stands before the words of a numbered item, which keeps its number. An item that is no task is as it was.
pub(super) fn task_item(marker: String, words: &str) -> (String, String) {
    match task_box(words) {
        Some((boxed, rest)) if marker.ends_with(['.', ')']) => (marker, format!("{boxed} {rest}").trim_end().to_string()),
        Some((boxed, rest)) => (boxed.to_string(), rest.to_string()),
        None => (marker, words.to_string()),
    }
}

/// The words of a line of a quotation, without its mark; none when the line is not one.
pub(super) fn quoted(line: &str) -> Option<&str> {
    let (spaces, rest) = indented(line);
    let after = rest.strip_prefix('>').filter(|_| spaces <= 3)?;
    Some(after.strip_prefix(' ').unwrap_or(after))
}

/// The kinds of a GitHub alert, as the name that stands in the marker (`[!NOTE]`, written here in lower case: the case of a marker is not read)
/// and the word that the quotation shows in its place.
const ALERTS: [(&str, &str); 5] = [
    ("note", tr_const!("Note")),
    ("tip", tr_const!("Tip")),
    ("important", tr_const!("Important")),
    ("warning", tr_const!("Warning")),
    ("caution", tr_const!("Caution")),
];

/// The words of a quotation with the marker of an alert at the start of its first line (`[!NOTE]`, in any case) made the bold word of its
/// kind (`**Note**`), and none when it begins with no marker. That is all of an alert that the Thread draws: the quotation stays one, with its
/// bar. Only a blank or the end of the line may follow the marker (`[!NOTE](link)` is a link, `[!NOTE][1]` a reference), and a marker that
/// stands further along a line, or on a later line, is words like any others.
pub(super) fn alert_worded(words: &str) -> Option<String> {
    let (kind, after) = words.strip_prefix("[!")?.split_once(']')?;
    if !(after.is_empty() || after.starts_with([' ', '\t', '\n'])) {
        return None;
    }
    let (_, word) = ALERTS.into_iter().find(|(name, _)| kind.eq_ignore_ascii_case(name))?;
    Some(format!("**{}**{after}", tr!(word)))
}

/// How many container marks (a quotation's `>`, an item's `-` `*` `+`, `3.` or `3)`) may stand in front of the words of one line
/// and be left to the library to nest. It reads a line of them in a time that grows with the square of their number (4 KB of
/// `- - - ...` is a third of a second, 16 KB is five seconds, on the thread that draws), and a page that a model quotes can hold
/// such a line, so what is past the eighth is set as plain text.
pub(super) const MOST_MARKS: usize = 8;

/// The most bytes of text that one text view is handed (see `pieces`): the library's time must stay a bound for what no container
/// makes slow either (`*a*a*a ...` grows in the same way).
pub(super) const MOST_PIECE: usize = 16 << 10;

/// Where in `line` the first mark that is past `allowed` of them begins, when there is one: the marks at the front of the line, with
/// no more than a code block's room between them (more than four columns is not a nesting), each a `>`, a `-` `*` `+` before a blank,
/// or one to nine digits with a `.` or `)` before a blank. The place is that of the character that makes it a mark (the dot of `3.`).
/// A tab goes to the next stop of four columns, as it does for the library, so what a tab leaves between two marks depends on the column it stands in (`- \t- ` leaves three).
pub(super) fn first_mark_past(line: &str, allowed: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    let blank = |at: usize| bytes.get(at).is_none_or(|byte| matches!(byte, b' ' | b'\t'));
    let (mut at, mut seen, mut column) = (0, 0, 0);
    loop {
        let from = column;
        while let Some(byte) = bytes.get(at).filter(|byte| matches!(byte, b' ' | b'\t')) {
            column += if *byte == b'\t' { 4 - column % 4 } else { 1 };
            at += 1;
        }
        let room = column - from;
        let begins = at;
        let mark = match bytes.get(at) {
            Some(b'>') => at,
            Some(b'-' | b'*' | b'+') if blank(at + 1) => at,
            Some(digit) if digit.is_ascii_digit() => {
                let end = at + bytes[at..].iter().take_while(|byte| byte.is_ascii_digit()).count();
                if end - at > 9 || !matches!(bytes.get(end), Some(b'.' | b')')) || !blank(end + 1) {
                    return None;
                }
                end
            }
            _ => return None,
        };
        if room > 4 {
            return None;
        }
        if seen == allowed {
            return Some(mark);
        }
        seen += 1;
        column += mark + 1 - begins;
        at = mark + 1;
    }
}

/// A line with the marks that are past `MOST_MARKS` set as plain text: the first of them has a backslash before it (`\-`, `\>`,
/// `3\.`), which the library reads as the character itself, and what follows it is words in the middle of a line, where it reads
/// no mark. `taken` is how many marks were cut from the front of the line already (the `>` of a quotation's line, the `-` of an item).
pub(super) fn marks_capped(line: &str, taken: usize) -> std::borrow::Cow<'_, str> {
    match first_mark_past(line, MOST_MARKS.saturating_sub(taken)) {
        Some(at) => std::borrow::Cow::Owned(format!("{}\\{}", &line[..at], &line[at..])),
        None => std::borrow::Cow::Borrowed(line),
    }
}

/// Every line of a text, capped as `marks_capped` does, for what goes to the library without being cut into parts first. The rows
/// of a table that have no pipe at the start get one here (`with_leading_pipes`), as they do in `blocks`: it is the way of a thought.
pub(super) fn capped_lines(text: &str) -> String {
    with_leading_pipes(text).lines().map(|line| marks_capped(line, 0)).collect::<Vec<_>>().join("\n")
}

/// `text` with every line that begins with more marks than `MOST_MARKS` capped as `marks_capped` caps it, for the words that come to the library by a way that `blocks` did not
/// cut first: a plan, a note, the page of a file, what a program of the Terminal draws as Markdown. A line ends at a lone carriage return too, as the library reads it (`str::lines`
/// does not end one there, and a run of marks after such a return went by the cap), and every line end is kept as it was. A line in a block of code is capped like the rest, since
/// the cap must hold for whatever the library takes for words: no one writes nine marks at the front of a line of code. Where no line is past the cap the very text is given back.
pub(crate) fn marks_tamed(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.split(['\n', '\r']).any(|line| first_mark_past(line, MOST_MARKS).is_some()) {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 16);
    for piece in text.split_inclusive(['\n', '\r']) {
        let line = piece.trim_end_matches(['\n', '\r']);
        out.push_str(&marks_capped(line, 0));
        out.push_str(&piece[line.len()..]);
    }
    std::borrow::Cow::Owned(out)
}

/// A text in pieces of at most `MOST_PIECE` bytes, to be handed to the library one at a time, or to be a row each (`row_blocks_from`). A piece
/// ends where a line does: at the last blank line of its second half when it has one (the library puts a gap there anyway), else at its last
/// line end, else (a line longer than a piece) after its last space, else at the last whole cluster; in none of them inside a span of code or
/// a link, or so that the next piece begins with what makes a block of it (`piece_cut`, b476). What is shorter than a piece is one.
pub(super) fn pieces(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while rest.len() > MOST_PIECE {
        let (piece, tail) = rest.split_at(super::piece_cut::piece_end(rest, MOST_PIECE));
        out.push(piece);
        rest = tail;
    }
    out.push(rest);
    out
}

/// What the agent said, cut into the parts that are set one way each (see `Block`). A block of code that is not closed (it is still
/// being said) goes to the end of the text.
///
/// The rows of a table that have no pipe at the start are given one before the text is cut (`with_leading_pipes`): the library keeps
/// such a table only when a row begins with a plain word, and the cutting here takes a row that begins with a list mark, a quotation
/// mark or a fence out of the table before the library sees it. What is cut out as a quotation or an item is mended again on its own,
/// since a table that stands in it begins a line later than the marks that were cut.
pub(super) fn blocks(text: &str) -> Vec<Block> {
    blocks_held(text, false)
}

/// `blocks` for an answer that may still be being said (`hold`): a printed call is read first and is a block of its own however it came out
/// (`printed_call::parts`), and the last line, when it has no end yet and may or may not begin a call (`<`, `<|`, `<t`), is not drawn until it is longer,
/// so that what is drawn does not change from words to a block while it comes. The same for the beginning of the line that closes a block of code (`without_half_a_fence`), so that
/// the block does not grow by a line of marks and lose it again. An answer that is done keeps every character of its words.
pub(super) fn blocks_held(text: &str, hold: bool) -> Vec<Block> {
    let text = if hold { without_half_a_fence(text) } else { text };
    if !text.contains('<') {
        return words_blocks(text);
    }
    let mut out = Vec::new();
    for part in printed_call::parts(text, hold) {
        match part {
            printed_call::Part::Words(range) => out.extend(words_blocks(&text[range])),
            printed_call::Part::Call(lines) => out.push(Block::Call(lines)),
        }
    }
    out
}

/// The text without the beginning of the line that would close the block of code that it ends in: a last line, with no end yet, of nothing but the mark of the fence that is open and fewer of
/// them than the fence has. Such a line is a line of code until its last mark comes and the block is closed, so a block that was drawn with it grew by a line of marks for as many cuts as the
/// fence has marks short of the end, and lost the line again at the last (b4776). A last line that has an end, and one that has anything but the mark in it, stay as they are.
fn without_half_a_fence(text: &str) -> &str {
    let (head, last) = text.split_at(text.rfind('\n').map_or(0, |at| at + 1));
    // Only a last line of nothing but one kind of mark, or of nothing but spaces, can be half a fence: for any other the lines before it are not read (a line with an end is not one, and the
    // text is as it was). An answer of five megabytes was read line by line for it in each cut.
    let marks = last.trim();
    if last.is_empty() || !(marks.is_empty() || marks.chars().all(|ch| ch == '`') || marks.chars().all(|ch| ch == '~')) {
        return text;
    }
    let mut open: Option<String> = None;
    for line in head.lines() {
        open = match open {
            Some(fence) if fence_close(line, &fence) => None,
            Some(fence) => Some(fence),
            None => fence_open(line).map(|(fence, _)| fence),
        };
    }
    let Some(fence) = open else { return text };
    let (marks, mark) = (last.trim(), fence.chars().next().unwrap_or('`'));
    if marks.len() < fence.len() && marks.chars().all(|ch| ch == mark) { head } else { text }
}

/// Whether a line is a thematic break of Markdown: three or more of the same one of `-`, `*` and `_`, with nothing
/// between them but spaces, and at most three spaces before the first. `* * *` and `- - -` are rules and not the items of a list.
fn is_rule(line: &str) -> bool {
    let line = line.trim_end();
    let body = line.trim_start();
    let lead = &line[..line.len() - body.len()];
    if lead.len() > 3 || lead.contains('\t') {
        return false;
    }
    let mut marks = body.chars().filter(|c| !matches!(c, ' ' | '\t'));
    let Some(first) = marks.next().filter(|c| matches!(c, '-' | '*' | '_')) else {
        return false;
    };
    let mut count = 1;
    for mark in marks {
        if mark != first {
            return false;
        }
        count += 1;
    }
    count >= 3
}

/// What the words of an answer are cut into: the parts of `blocks` that are not a printed call. A `<details>` that is closed is a fold (`folds`): it is cut out
/// first, and what stands in it is cut again as the words of an answer are, to as many folds in folds as `folds::MOST_DEPTH`.
fn words_blocks(text: &str) -> Vec<Block> {
    words_blocks_in(text, 0)
}

fn words_blocks_in(text: &str, depth: usize) -> Vec<Block> {
    if depth >= folds::MOST_DEPTH || !folds::may_hold(text) {
        return plain_words_blocks(text);
    }
    let mut out = Vec::new();
    for part in folds::parts(text) {
        match part {
            folds::Part::Words(range) => out.extend(plain_words_blocks(&text[range])),
            folds::Part::Fold { summary, open, body } => out.push(Block::Fold { summary, open, body: words_blocks_in(&text[body], depth + 1) }),
        }
    }
    out
}

/// The lines that are gathered, from the first that has anything in it to the last, as a block of words of their own; nothing when there is nothing but blank lines. The lines are put together
/// once: the lines joined and then copied without their blank ends copied the words of a whole answer twice.
fn flush_prose(prose: &mut Vec<std::borrow::Cow<str>>, out: &mut Vec<Block>) {
    if prose.iter().any(|line| !line.trim().is_empty()) {
        let first = prose.iter().position(|line| !line.is_empty()).unwrap_or(0);
        let last = prose.iter().rposition(|line| !line.is_empty()).unwrap_or(0);
        out.push(Block::Prose(prose[first..=last].join("\n")));
    }
    prose.clear();
}

/// The words of an answer with no fold in them, cut into blocks.
fn plain_words_blocks(text: &str) -> Vec<Block> {
    use self::flush_prose as flush;
    let mut out = Vec::new();
    let mut prose: Vec<std::borrow::Cow<str>> = Vec::new();
    let mended = with_leading_pipes(text);
    let text: &str = &mended;
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some((fence, lang)) = fence_open(line) {
            flush(&mut prose, &mut out);
            // A block that stands under an item of a list is written in from the margin by as many spaces as its fence has before it: the code is what is inside, as it was written.
            let room = line.len() - line.trim_start_matches(' ').len();
            let mut code = Vec::new();
            for next in lines.by_ref() {
                if fence_close(next, &fence) {
                    break;
                }
                code.push(unindented(next, room));
            }
            out.push(Block::Code { lang, code: code.join("\n") });
        } else if let Some((formula, more)) = math::display(line, &lines) {
            // Display math, `$$` on a line of its own, is the card that a fence of `math` makes.
            flush(&mut prose, &mut out);
            for _ in 0..more {
                lines.next();
            }
            out.push(Block::Code { lang: "math".to_string(), code: formula });
        } else if let Some((level, words)) = heading_of(line) {
            flush(&mut prose, &mut out);
            out.push(Block::Heading(level, marks_capped(&words, 0).into_owned()));
        } else if is_rule(line) && prose.last().is_none_or(|last| last.trim().is_empty()) {
            // A rule has to stand apart: `---` straight under a line of words is the underline of a heading, which the library sets.
            flush(&mut prose, &mut out);
            out.push(Block::Rule);
        } else if let Some(first) = quoted(line) {
            flush(&mut prose, &mut out);
            // A line of a quotation has lost its first mark, which counts as one of the eight.
            let mut quote = vec![marks_capped(first, 1)];
            while let Some(more) = lines.peek().and_then(|next| quoted(next)) {
                quote.push(marks_capped(more, 1));
                lines.next();
            }
            let words = quote.join("\n");
            let words = alert_worded(&words).unwrap_or(words);
            out.push(Block::Quote(table_rows::pipes_added(&words).unwrap_or(words)));
        } else if item_of(line).is_some() {
            flush(&mut prose, &mut out);
            let mut bullets: Vec<Bullet> = Vec::new();
            let mut stops: Vec<usize> = Vec::new();
            let mut next = Some(line);
            while let Some(line) = next {
                let (spaces, rest) = indented(line);
                if let Some((marker, words)) = item_of(line) {
                    while stops.last().is_some_and(|last| *last > spaces) {
                        stops.pop();
                    }
                    if stops.last() != Some(&spaces) {
                        stops.push(spaces);
                    }
                    let depth = stops.len() - 1;
                    let marker = if depth > 0 && marker == "\u{2022}" { "\u{25e6}".to_string() } else { marker };
                    let (marker, words) = task_item(marker, words.trim());
                    bullets.push(Bullet { depth, marker, text: marks_capped(&words, 1).into_owned() });
                } else if let Some(last) = bullets.last_mut() {
                    // What goes on under an item, in a little, is more of it.
                    last.text.push('\n');
                    last.text.push_str(&marks_capped(rest.trim_end(), 0));
                }
                // The list goes on while there are items, and lines in a little under them, with blank lines between: it ends at a line
                // that is neither, and at a fence or a heading, which are blocks of their own.
                next = None;
                let mut ahead = lines.clone();
                let mut blanks = 0;
                while ahead.peek().is_some_and(|line| line.trim().is_empty()) {
                    ahead.next();
                    blanks += 1;
                }
                if let Some(candidate) = ahead.peek().copied() {
                    let (spaces, rest) = indented(candidate);
                    // A line in a little goes on the item; one that stands at the margin does only when it is an item, and a rule (`---`) is none.
                    let goes_on = (spaces >= 2 || (item_of(candidate).is_some() && !is_rule(candidate)))
                        && fence_open(candidate).is_none()
                        && heading_of(candidate).is_none()
                        && !rest.is_empty();
                    if goes_on {
                        for _ in 0..blanks {
                            lines.next();
                        }
                        next = lines.next();
                    }
                }
            }
            for bullet in &mut bullets {
                if let Some(mended) = table_rows::pipes_added(&bullet.text) {
                    bullet.text = mended;
                }
            }
            out.push(Block::List(bullets));
        } else {
            prose.push(marks_capped(line, 0));
        }
    }
    flush(&mut prose, &mut out);
    out
}

/// A paragraph as the rows of the list: one row, or, when it is more than a piece (`MOST_PIECE`), a row for each piece (`pieces`). A paragraph
/// of three million bytes was one row, and a frame laid out and painted all of it; now only the pieces in sight are (b476).
fn push_paragraph(out: &mut Vec<Block>, words: String) {
    if words.len() <= MOST_PIECE {
        out.push(Block::Prose(words));
    } else {
        out.extend(pieces(&words).into_iter().map(|piece| Block::Prose(piece.to_string())));
    }
}

fn row_blocks_from(raw: Vec<Block>) -> Vec<Block> {
    let mut out = Vec::with_capacity(raw.len());
    for block in raw {
        match block {
            Block::Prose(words) => {
                if !words.lines().any(|line| line.trim().is_empty()) {
                    if !words.is_empty() {
                        push_paragraph(&mut out, words);
                    }
                    continue;
                }
                let mut para: Vec<&str> = Vec::new();
                for line in words.lines() {
                    if line.trim().is_empty() {
                        if !para.is_empty() {
                            push_paragraph(&mut out, para.join("\n"));
                            para.clear();
                        }
                    } else {
                        para.push(line);
                    }
                }
                if !para.is_empty() {
                    push_paragraph(&mut out, para.join("\n"));
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// Cuts what the agent said into blocks for the rows of a long answer: each paragraph or table is its own `Block::Prose`, while a
/// fenced code block (even with blank lines inside), a nested list, a quotation and a heading each stay one block.
#[cfg(test)]
pub(super) fn row_blocks(text: &str) -> Vec<Block> {
    row_blocks_from(blocks(text))
}

/// How the library sets the paragraphs that are left to it: a gap of `BLOCK_GAP` points between them, a hierarchy of headings where there are
/// some in what is left to it (the ones that stand alone are cut out and set here), the code that stands in a line as a chip a little
/// smaller than the words round it. The library's own typography changed in 0.7.3; what is not chosen here is put back as it was
/// (a code block the library still sets, a table's cell), so that taking a newer library does not restyle the chat. What no hook
/// reaches (the markers and the gaps of a list, how a table shares its width, unless `prose_style_for` asks for a grid) is the library's now.
pub(crate) fn prose_style(theme: Theme) -> TextViewStyle {
    TextViewStyle::default()
        // The gap is in rems of the window's 16 points, so that it is `BLOCK_GAP` points.
        .paragraph_gap(rems(BLOCK_GAP / 16.0))
        .heading_font_size(|level, _| px(heading_size(level)))
        .inline_code(HighlightStyle {
            color: Some(theme.text),
            background_color: Some(mix(pane(theme), theme.text, 0.12)),
            font_weight: Some(FontWeight::NORMAL),
            ..Default::default()
        })
        // No border, the lines as far apart as those of the prose around it, and the room round them that the blocks that are set here have (`code_inside`): the one place of it
        // that is the library's, so that a block that it sets (one in a list or a quote) is padded as the others are.
        .code_block(StyleRefinement::default().px(px(CODE_PAD_X)).py(px(CODE_PAD_Y)).border_0().line_height(relative(PROSE_LINE)))
        .table(table_frame(theme))
        .table_cell(table_cell())
        // The head row is in the quiet words of the look: the library's own grey was one grey for every look, 2.25 : 1 on Cursio Dark and 2.10 : 1
        // on Tokyo Night, and the names that say what the numbers are nearly vanished. Its band is a hair of the text over the body (`table_head_ground`), never darker than the body.
        .table_head(StyleRefinement::default().text_color(dim(theme)).bg(table_head_ground(theme)))
}

/// What a table stands on: the block's one surface (`block_ground`), where the library laid a grey of its own under the cells, with the block's one hairline round it (the frame has its 1 point
/// of border already, in a colour that the library shares with the lines between the cells, which stay as they were: none that can be seen).
fn table_frame(theme: Theme) -> StyleRefinement {
    let ground = block_ground(theme);
    StyleRefinement::default().bg(ground).border_color(theme.outline_of(ground))
}

/// The band of a table's head row: a hair of the text over the table's surface, one solid colour. It was a grey darker than the body in a dark look. The preview of a block of CSV
/// (`visual::table_view`) has the same band.
pub(super) fn table_head_ground(theme: Theme) -> gpui_kit::Hsla {
    mix(block_ground(theme), theme.text, 0.04)
}

/// A cell of a table, as it was: 8 px across, 4 up and down, and the size of the prose.
fn table_cell() -> StyleRefinement {
    StyleRefinement::default().px_2().py_1().text_size(px(text_size::prose()))
}

/// `prose_style` for these words. A table whose every cell is short (a date, a hash, a number with its unit, a name: `table_rows::all_cells_short`)
/// is a grid that is read cell by cell, and the library, which shares the width of a table by what its columns need, shrinks the widest of them
/// and wraps their words where the pane is narrower (`2026-11-` over `05`, a hash of forty letters over three lines: Tern 0.9.11, `build155`,
/// C1). Such a table is set the way the library has for cells that must not wrap: `white-space: nowrap` on the cell and a table that scrolls
/// sideways (the horizontal overflow of `table`), so a table that fits is drawn as it was and one that does not is read by moving it. A table
/// with a sentence in a cell, or none, is set as it always was: a sentence has to wrap.
///
/// In a Thread in a pane of the class `Small` or under it (`narrow`, `narrow::Class`) a table with a sentence in a cell scrolls sideways too: the library's own way
/// for a table that is wider than its pane, where its columns keep a floor of up to 160 points so that each reads. The columns of such a table shared the 170
/// points that a Small pane has, the longest word of a cell was broken in the middle and the last column was cut off (`build160_thread_narrow_rest` item 9).
pub(crate) fn prose_style_for(theme: Theme, words: &str, narrow: bool) -> TextViewStyle {
    if !table_rows::all_cells_short(words) {
        if !narrow {
            return prose_style(theme);
        }
        let mut table = table_frame(theme);
        table.overflow.x = Some(gpui_kit::Overflow::Scroll);
        return prose_style(theme).table(table);
    }
    let mut table = table_frame(theme);
    table.overflow.x = Some(gpui_kit::Overflow::Scroll);
    prose_style(theme).table(table).table_cell(table_cell().whitespace_nowrap())
}

/// How much bigger than the Thread's text each of the first three levels of heading is, as a multiple of it (`PROSE`): the sizes of the headings are these times the text, so that a
/// heading follows the text where the text changes size. The other levels are the size of the text.
pub(super) const HEADING_STEPS: [f32; 3] = [1.428, 1.318, 1.214];

/// How big a heading of this level is: a step of `HEADING_STEPS` over the words that it stands over for each of the first three levels, and the size of the words for the others.
pub(super) fn heading_size(level: u8) -> f32 {
    // The size of the words of the answer now: a heading follows them where the settings chose another step (`text_size`).
    let words = text_size::prose();
    match level {
        1..=3 => words * HEADING_STEPS[usize::from(level) - 1],
        _ => words,
    }
}

/// The line of a heading as a multiple of its size: Cursor's glass headings are set on 1.3.
pub(super) const HEADING_LINE: f32 = 1.3;

/// How tall one line of a heading of this level is, in whole points: `HEADING_LINE` of its size, to the nearest point. GPUI draws a line at the half point at the finest, so a
/// heading on 1.3 of a size that is not whole stood a half point off, and every row under a heading was a half point off the whole points that the lines of the prose (24) and of a row of
/// work (22 in a box of 26) stand on.
pub(super) fn heading_line(level: u8) -> f32 {
    (heading_size(level) * HEADING_LINE + 0.5).floor()
}

/// What tells a part of what the agent said from every other part of the conversation, for the views that keep what they were shown
/// (a selection, a scroll, the way to copy): the row it is in in the top bits, its place in the row below them, and the low 20 bits
/// left for the items of a list (`item_id`). (The ids were `row * 1000 + place` with the place cut at 999: the thousandth part of a long
/// message and the ones after it were one view.)
pub(super) fn part_id(row: usize, at: usize) -> usize {
    (((row as u64 & 0xF_FFFF) << 44) | ((at as u64 & 0xFF_FFFF) << 20)) as usize
}

/// The row that a part's id (see `part_id`) was made in.
pub(super) fn row_of_part(id: usize) -> usize {
    ((id as u64) >> 44) as usize
}

/// What tells an item of a list from the others of the list and of the conversation: the id of the list and the place of the item.
pub(super) fn item_id(list: usize, at: usize) -> usize {
    list | (at & 0xF_FFFF)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn shared_block_view(
    block: &SharedBlock,
    ix: usize,
    at: usize,
    open_block: bool,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
    cx: &App,
    motion: Option<&TextViewMotion>,
    of_the_column: bool,
    lights: Option<Lights>,
) -> AnyElement {
    let id = part_id(ix, at);
    // A table in a Small pane (or a narrower one) is set to scroll sideways (`prose_style_in`); the view is read here, where the rows of the list are made.
    let narrow = view.read_with(cx, |this, _| this.narrow_class() <= narrow::Class::Small).unwrap_or(false);
    match block {
        // A block is known by the id of its place (`chat-prose-ID`, `chat-heading-ID`, `chat-quote-ID`, `chat-list-ID`, as `chat-code-ID` and `chat-rule-ID` are), on the box that
        // stands in the answer's flow: the room between two blocks is not in either of them (`gap_between`, put on by the column that holds them), so that it is read from the
        // boxes.
        // The words of the column hold a table that stands out of their edge to the box's, as every framed block of the column does; the words round it keep theirs (`prose_view_with`).
        SharedBlock::Prose(words) => {
            // The block that ends an answer that is being said is the one whose table has nothing under it yet that is written (`prose_view_writing_at_end`). Whether the answer is being said
            // is the Thread's own word (`SaidStore::held`), the same with the fade as without it.
            let last = view
                .read_with(cx, |this, _| this.said_blocks.held(ix) && this.said_blocks.map().borrow().get(&ix).is_some_and(|said| at + 1 == said.blocks.len()))
                .unwrap_or(false);
            let words = if last {
                prose_view_writing_at_end(("said", id), words.clone(), theme, view, motion, narrow, of_the_column, lights)
            } else if of_the_column {
                prose_view_in_column(("said", id), words.clone(), theme, view, motion, narrow, lights)
            } else {
                prose_view_moving_lit(("said", id), words.clone(), theme, view, motion, narrow, lights)
            };
            named(div().w_full().flex().flex_col().child(words), move || format!("chat-prose-{id}")).into_any_element()
        }
        SharedBlock::Heading(level, words) => named(
            div()
                .w_full()
                .text_size(px(heading_size(*level)))
                .font_weight(FontWeight::SEMIBOLD)
                // A line of whole points (`heading_line`): 1.3 of a size is not a whole number of points, which GPUI draws at the half point at the finest.
                .line_height(px(heading_line(*level)))
                .child(prose_view_moving_lit(("said-head", id), words.clone(), theme, view, motion, narrow, lights)),
            move || format!("chat-heading-{id}"),
        )
        .into_any_element(),
        SharedBlock::Quote(words) => named(
            div()
                .w_full()
                .pl(px(S3))
                .border_l_2()
                .border_color(mix(pane(theme), theme.text, 0.3))
                .text_color(dim(theme))
                .child(prose_view_moving_lit(("said-quote", id), words.clone(), theme, view, motion, narrow, lights)),
            move || format!("chat-quote-{id}"),
        )
        .into_any_element(),
        SharedBlock::List(bullets) => shared_list_view(bullets, id, theme, view, motion, narrow, lights),
        SharedBlock::Call(words) => call_view(words, id, theme, mono, view, cx, lights),
        SharedBlock::Fold { summary, open, body } => fold_view(summary, *open, body, ix, at, theme, mono, view, cx, motion, lights),
        // One hairline across the answer, in the ink that a quotation's bar has but fainter: the library's own rule is drawn in a colour that is clear on
        // purpose (`Theme::component_theme`: every stroke of the library would come back with it), so the rule is drawn here.
        SharedBlock::Rule => named(div().w_full().h(px(1.0)).bg(mix(pane(theme), theme.text, 0.2)), move || format!("chat-rule-{id}")).into_any_element(),
        SharedBlock::Code { lang, code } => match visual::Visual::of_fence_in(lang, view.read_with(cx, |this, _| this.draws_visuals).unwrap_or(false)) {
            Some(kind) => visual::card(kind, lang, code, id, open_block, theme, mono, view, cx),
            // A formula that is read whole is typeset where its card stood; one that is still being written or is not understood is the card of its source (`math_draw`).
            None if lang.as_str() == "math" && !open_block && math_draw::typesets(code) => math_draw::card(code, id, theme, mono, view, cx),
            None => code_view(lang, code, id, theme, mono, view, cx, lights.filter(|_| lit_code(lang, code))),
        },
    }
}

/// A block that stands in the column itself, and not inside a fold: a plate (the block of code, a printed call, a fold, a diagram or a formula that is drawn as a
/// box) stands out of the words' edge as every plate of the Thread does (`user_box::OUTDENT`), so that it has the column's one left edge and what is written in it
/// begins where all the words do. The words, the headings, the lists and the rule are the words and keep their edge; a table among the words is a plate too, and the views of the
/// words are cut at it so that it can stand out like the others (`prose_view_with`, `of_the_column`).
#[allow(clippy::too_many_arguments)]
fn column_block_view(
    block: &SharedBlock,
    ix: usize,
    at: usize,
    open_block: bool,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
    cx: &App,
    motion: Option<&TextViewMotion>,
    lights: Option<Lights>,
) -> AnyElement {
    let one = shared_block_view(block, ix, at, open_block, theme, mono, view, cx, motion, true, lights);
    match block {
        SharedBlock::Code { .. } | SharedBlock::Call(_) | SharedBlock::Fold { .. } => div().ml(px(-super::user_box::OUTDENT)).child(one).into_any_element(),
        _ => one,
    }
}

/// The room between a block of an answer and the one under it: `HEADING_AFTER` under a heading, whatever stands under it (a heading too), `HEADING_BEFORE` over a heading
/// that has something over it, `LIST_BEFORE` between a paragraph and the list that it brings in, `LIST_AFTER` under a list (whatever follows it that is not a heading), and the
/// block gap between every other pair. ONE rule, read by the answer that is
/// one row (`said_row`), by the answer that is cut into a row for each block (`said_part_row`) and by what stands in a fold (`fold_view`): the library has a gap for the
/// paragraphs that it sets itself (`prose_style`) and none that a heading or a list could carry, so Cursio puts the room between its blocks, and a long answer is the same
/// answer as a short one. (A list is always a block of its own here: `plain_words_blocks` cuts it out of the words, so the library never sets one under a paragraph.)
/// The numbers are Cursio's own; where they came from is said at `BLOCK_GAP` and the constants beside it.
pub(super) fn gap_between(above: &SharedBlock, below: &SharedBlock) -> f32 {
    match (above, below) {
        (SharedBlock::Heading(..), _) => HEADING_AFTER,
        (_, SharedBlock::Heading(..)) => HEADING_BEFORE,
        (SharedBlock::Prose(_), SharedBlock::List(_)) => LIST_BEFORE,
        (SharedBlock::List(_), _) => LIST_AFTER,
        _ => BLOCK_GAP,
    }
}

/// A block of an answer with the room that the block over it leaves, as the top of a box that holds it: none for the first block of a column.
fn spaced(block: AnyElement, gap: Option<f32>) -> AnyElement {
    match gap {
        Some(gap) if gap > 0.0 => div().w_full().mt(px(gap)).child(block).into_any_element(),
        _ => block,
    }
}

/// An answer that a plugin drew: its tree, with the answer's own views where the tree places them. The words that the find lights are shared out to the views in the order of the answer and not in the order
/// that the tree places them in, so that the place that is looked at is counted as the answer says its words (a tree that leaves a block out, or sets it first, does not move the numbers).
#[allow(clippy::too_many_arguments)]
fn plugin_answer(
    tree: &crate::plugin_message::tree::Tree,
    parts: &Arc<[SharedBlock]>,
    ix: usize,
    open_at: Option<usize>,
    rest: &RefCell<Option<Lights>>,
    motion: Option<&TextViewMotion>,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
    cx: &App,
) -> AnyElement {
    let lit: Vec<Option<Lights>> = (0..parts.len()).map(|at| share(rest, |lights| parts[at].count(&lights.matcher))).collect();
    let block = |at: usize| column_block_view(&parts[at], ix, at, open_at == Some(at), theme, mono, view, cx, motion, lit[at].clone());
    let body = tree.body.then(|| {
        div()
            .w_full()
            .flex()
            .flex_col()
            .children((0..parts.len()).map(|at| spaced(block(at), at.checked_sub(1).map(|up| gap_between(&parts[up], &parts[at])))))
            .into_any_element()
    });
    let blocks = (0..parts.len()).map(|at| tree.blocks.contains(&at).then(|| block(at))).collect();
    // The name tells a script that the answer is a plugin's drawing and not Cursio's (the rows of both are `chat-said-IX`).
    let drawn = super::message_tree::draw(tree, super::message_tree::Slots { body, blocks }, theme, mono);
    named(div().w_full().flex().flex_col().child(drawn), move || format!("chat-plugin-said-{ix}")).into_any_element()
}

/// What the agent says: Markdown, set in the parts that `blocks` cuts it into. What it said in a turn is copied from the end of the turn
/// (see `footer_row`); a block of code has a way to copy itself, and a block of a diagram, a picture or a table is a card with the
/// drawing of it (see `visual`). `writing` is the agent still saying it: a block that is not closed yet is shown as its source.
pub(super) fn said_row(text: &str, ix: usize, writing: bool, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    // The motion that the views of this row are given: the library fades the words that an update adds, and only the answer that is paced has them (`reveal::fade`).
    let (cached, motion) = view
        .read_with(cx, |this, _| (ensure_said(&this.said_blocks, ix, text), reveal::motion_for(this.said_blocks.cut(), ix)))
        .ok()
        .unzip();
    let motion = motion.flatten();
    let (parts, ends_open): (Arc<[SharedBlock]>, bool) = match cached {
        Some(c) => (c.blocks, c.ends_open),
        None => (
            blocks(text).into_iter().map(SharedBlock::from_block).collect::<Vec<_>>().into(),
            visual::ends_open(text),
        ),
    };
    let open_at = (writing && ends_open).then(|| parts.len().saturating_sub(1));
    // The words that the find lights in this answer, shared out to its views in the order that they are drawn.
    let rest = RefCell::new(view.read_with(cx, |this, _| this.lights_of(ix, theme)).ok().flatten());
    let on_menu = view.clone();
    // The tree that a plugin made for the answer, when one draws it and the tree is there: the answer's own views stand in it where it places them.
    let tree = super::message_book::said_tree(text, ix, writing, &parts, view, cx);
    let body = div()
        .id(("chat-said-row", ix))
        .w_full()
        .flex()
        .flex_col()
        .text_size(px(text_size::prose()))
        .text_color(theme.text)
        .line_height(relative(PROSE_LINE))
        .on_mouse_down(gpui_kit::MouseButton::Right, |_, _, cx| cx.stop_propagation())
        // The menu of the answer opens where the right button is let go, so that a link or a picture under it, whose own menu opens there
        // (`link_menu`, `picture_menu`), is asked first.
        .on_mouse_up(gpui_kit::MouseButton::Right, move |event: &gpui_kit::MouseUpEvent, window, cx| {
            cx.stop_propagation();
            on_menu.update(cx, |this, cx| this.open_msg_menu(ix, event.position, window, cx)).ok();
        });
    let body = match tree {
        Some(tree) => body.child(plugin_answer(&tree, &parts, ix, open_at, &rest, motion.as_ref(), theme, mono, view, cx)),
        None => body.children((0..parts.len()).map(|at| {
            let mine = share(&rest, |lights| parts[at].count(&lights.matcher));
            let block = column_block_view(&parts[at], ix, at, open_at == Some(at), theme, mono, view, cx, motion.as_ref(), mine);
            spaced(block, at.checked_sub(1).map(|up| gap_between(&parts[up], &parts[at])))
        })),
    };
    // The words of an answer are the text of the look, in the answer that is one row as in the one that is a row for each block (`said_part_row`).
    let body = body.children(crate::window_spots::mark(crate::theme::custom::spots::Owner::TEXT));
    let body = match view.read_with(cx, |this, cx| this.stop_handle(&format!("msg-row-{ix}"), cx)).ok() {
        Some(stop) => crate::controls::key_stop(body, &stop, format!("msg-row-{ix}"), &theme),
        None => body,
    };
    let row = named(named(body, move || format!("msg-row-{ix}")), move || format!("chat-said-{ix}"));
    // A scripted run and a test know that the words of this row were given the fade by this name (nothing in a build for people).
    let row = if motion.is_some() { named(row, move || reveal::fade_mark(ix)) } else { row };
    row.into_any_element()
}

/// One block of a long answer of the agent (`parts_len > 1`), as its own row of the virtual list: the first block carries the room and
/// head of the item, each block after it stands the room of its pair below the one before (`gap_between`, as in `said_row`), and the last block carries the
/// action strip under the message.
#[allow(clippy::too_many_arguments)]
pub(super) fn said_part_row(
    ix: usize,
    part: usize,
    parts_len: usize,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some((slot, block, open_block, hit, who, motion, room, lights)) = view
        .read_with(cx, |this, cx| {
            let log = this.terminal.read(cx).chat()?;
            let Item::Said(text) = log.items.get(ix)? else { return None };
            let cached = said_for_draw(&this.said_blocks, ix, text);
            let block = cached.blocks.get(part)?.clone();
            let writing = log.working.is_some() && ix + 1 == log.items.len();
            let open_block = writing && cached.ends_open && part + 1 == parts_len;
            let slot = this.slots.get(ix).copied().unwrap_or(Slot::ALONE);
            let hit = this
                .find
                .row_hit(ix)
                .filter(|_| cached.first_part_with(this.find.query(), this.find.options()) == part)
                .or_else(|| this.hit_light(ix).filter(|_| cached.nth_part_with(this.hit_word().trim(), Options::default(), this.hit_nth()) == part));
            let who = (part == 0 && slot.head).then(|| log.author_of(ix).to_string());
            let motion = reveal::motion_for(this.said_blocks.cut(), ix);
            // The room that the block over this one leaves is the pair's, as in the answer that is one row.
            let room = part.checked_sub(1).and_then(|up| cached.blocks.get(up)).map(|above| gap_between(above, &block));
            // The words that the find lights in this block, when the places before it do not reach the one that is looked at.
            let lights = this.lights_of(ix, theme).map(|lights| part_lights(lights, &cached, part));
            Some((slot, block, open_block, hit, who, motion, room, lights))
        })
        .ok()
        .flatten()
    else {
        return div().into_any_element();
    };
    let on_menu = view.clone();
    let one = div()
        .id(("chat-said-part", part_id(ix, part)))
        .w_full()
        .text_size(px(text_size::prose()))
        .text_color(theme.text)
        .line_height(relative(PROSE_LINE))
        .on_mouse_down(gpui_kit::MouseButton::Right, |_, _, cx| cx.stop_propagation())
        // The menu of the answer opens where the right button is let go, so that a link or a picture under it, whose own menu opens there
        // (`link_menu`, `picture_menu`), is asked first.
        .on_mouse_up(gpui_kit::MouseButton::Right, move |event: &gpui_kit::MouseUpEvent, window, cx| {
            cx.stop_propagation();
            on_menu.update(cx, |this, cx| this.open_msg_menu(ix, event.position, window, cx)).ok();
        })
        .child(column_block_view(&block, ix, part, open_block, theme, mono, view, cx, motion.as_ref(), lights))
        // The words of an answer are the text of the look: the sheet that edits a look is told so where they are pressed (`window_spots`).
        .children(crate::window_spots::mark(crate::theme::custom::spots::Owner::TEXT));
    let one = if motion.is_some() { named(one, move || reveal::fade_mark(ix)) } else { one };
    let body = if part == 0 {
        let one = match view.read_with(cx, |this, cx| this.stop_handle(&format!("msg-row-{ix}"), cx)).ok() {
            Some(stop) => crate::controls::key_stop(one, &stop, format!("msg-row-{ix}"), &theme),
            None => one,
        };
        named(named(one, move || format!("msg-row-{ix}")), move || format!("chat-said-{ix}")).into_any_element()
    } else {
        one.into_any_element()
    };
    // What a screen reader reads of the block is its words (`screen_reader`); where none reads, this is the element as it was.
    let body = super::screen_reader::voiced_part(body, ix, part, part_id(ix, part), &block, view, window, cx);
    let head = who.map(|who| head_row(ix, &who, theme));
    let group: SharedString = format!("msg-{ix}").into();
    let strip = (part + 1 == parts_len)
        .then(|| message_strip(ix, &Item::Said(String::new()), theme, view, cx))
        .flatten();
    // The clear layer that tells the Thread whether the pointer is on this message, for the buttons that fade in with it (`cards::Pointed`).
    let pointer = strip.as_ref().map(|_| pointer_here(ix, view));
    // The cards of the reviews of the turn that this answer ends stand under its buttons, on the last part (`reviewer::card`).
    let reviews = if part + 1 == parts_len { super::reviewer::review_cards(ix, theme, view, cx) } else { Vec::new() };
    let fresh = part == 0 && slot.fresh;
    let top_gap = if part == 0 {
        if fresh { 0.0 } else { slot.gap }
    } else {
        room.unwrap_or(BLOCK_GAP)
    };
    let lit = hit.map(|hit| find_light(hit, top_gap, ix, theme));
    let outer = in_column(
        div()
            .relative()
            .pt(px(top_gap))
            .group(group)
            .flex()
            .flex_col()
            .gap(px(S2))
            // The words of an answer begin at the text edge, as `row` sets them (a long answer is the same answer in one row or in many).
            .pl(px(super::user_box::TEXT_IN))
            .children(pointer)
            .children(head)
            .child(body)
            .children(strip)
            .children(reviews)
            .children(lit),
    );
    let row = outer.into_any_element();
    // The first message of a new day has the quiet line of that day over it (`when::with_day_line`), over the New line where it has one.
    let day = if part == 0 { view.read_with(cx, |this, cx| this.day_words_of(ix, cx)).ok().flatten() } else { None };
    super::when::with_day_line(with_new_line(row, fresh, slot.gap, theme), ix, day, slot.gap, theme)
}

/// Paragraphs of Markdown, set by the library, with the way to copy a block of code that it sets itself.
pub(super) fn prose_view_shared(id: (&'static str, usize), words: SharedString, theme: Theme, door: &WeakEntity<ChatView>) -> AnyElement {
    prose_view_inked(id, words, theme, None, door)
}

/// The same, in the colour `ink` when there is one (the library sets the words of a view that has a style of its own in the text colour of
/// the theme, whatever colour the box round it has: a quiet or a red line needs the colour on the view).
pub(super) fn prose_view_inked(id: (&'static str, usize), words: SharedString, theme: Theme, ink: Option<gpui_kit::Hsla>, door: &WeakEntity<ChatView>) -> AnyElement {
    prose_view_with(id, words, theme, ink, None, door, false, false, false, None)
}

/// The same, for the words of the answer: when `motion` is one, the library fades in the words that an update adds to them (`reveal::fade`).
pub(super) fn prose_view_moving(id: (&'static str, usize), words: SharedString, theme: Theme, door: &WeakEntity<ChatView>, motion: Option<&TextViewMotion>, narrow: bool) -> AnyElement {
    prose_view_with(id, words, theme, None, motion, door, narrow, false, false, None)
}

/// The same, for the words of a block of an answer, which the find may light (`Lights`): the words that it looks for are lit in the view, each place by itself.
pub(super) fn prose_view_moving_lit(id: (&'static str, usize), words: SharedString, theme: Theme, door: &WeakEntity<ChatView>, motion: Option<&TextViewMotion>, narrow: bool, lights: Option<Lights>) -> AnyElement {
    prose_view_with(id, words, theme, None, motion, door, narrow, false, false, lights)
}

/// The same, for the words that stand in the column itself (not in a list item, a quotation or a fold): a table among them is a framed block of the column and takes the box's own edges
/// (`prose_view_with`).
fn prose_view_in_column(id: (&'static str, usize), words: SharedString, theme: Theme, door: &WeakEntity<ChatView>, motion: Option<&TextViewMotion>, narrow: bool, lights: Option<Lights>) -> AnyElement {
    prose_view_with(id, words, theme, None, motion, door, narrow, true, false, lights)
}

/// The same, for the block that is the END of the answer that is being written: a table that ends its words is not given the three items that stand under a table until
/// something comes after it or the answer is done (`ends_the_words`). `of_the_column` is as for `prose_view_in_column`.
// A thin way into `prose_view_with` (ten arguments, allowed there): it fixes two of them and hands on the other eight as they came.
#[allow(clippy::too_many_arguments)]
pub(super) fn prose_view_writing_at_end(id: (&'static str, usize), words: SharedString, theme: Theme, door: &WeakEntity<ChatView>, motion: Option<&TextViewMotion>, narrow: bool, of_the_column: bool, lights: Option<Lights>) -> AnyElement {
    prose_view_with(id, words, theme, None, motion, door, narrow, of_the_column, true, lights)
}

#[allow(clippy::too_many_arguments)]
fn prose_view_with(id: (&'static str, usize), words: SharedString, theme: Theme, ink: Option<gpui_kit::Hsla>, motion: Option<&TextViewMotion>, door: &WeakEntity<ChatView>, narrow: bool, of_the_column: bool, writing_at_end: bool, lights: Option<Lights>) -> AnyElement {
    let ix = id.1;
    // A line of marks that the library would take seconds to nest is capped before anything reads the words, whichever way they came (`marks_tamed`).
    let tamed = match marks_tamed(&words) {
        std::borrow::Cow::Borrowed(_) => None,
        std::borrow::Cow::Owned(tamed) => Some(tamed),
    };
    let words = tamed.map_or(words, SharedString::from);
    let in_the_sheet = id.0 == table_big::LAYER;
    let kind = id.0;
    let door = door.clone();
    let motion = motion.cloned();
    // `base` is where the words of the view begin in the words of the block: a table is known by its place in the block (the names of its signs, what `Expand` opens), which is the
    // same whether the words round it are cut away from it or not.
    // `last` is whether the view is the one that holds the end of the words: only a table that ends THEM is still being written (`ends_the_words`), not one that has the words of
    // another part after it.
    // A view that the find lights is drawn from a state of its own (`LitView`), and what is told of the view is the same either way.
    let build = move |view_id: gpui_kit::ElementId, words: SharedString, base: usize, last: bool, lights: Option<Lights>| -> AnyElement {
        // Words that the library would panic on are set as the lines they were written in (`library_safe`), before anything below reads or measures them.
        let words = super::library_safe::shared(words);
        let door = door.clone();
        let tables = door.clone();
        let said = words.clone();
        let writing = writing_at_end && last;
        let style = prose_style_for(theme, &words, narrow);
        let motion = motion.clone();
        let set = move |view: TextView| -> TextView {
            let view = view
                .style(style)
                .when_some(ink, |view, ink| view.text_color(ink))
                // The pictures it draws itself, the chips of the links that GitHub has answered for (`issue_chip`), and the chips of the files that the code names (`file_chip`).
                .markdown_extensions(math_draw::with_math(file_chip::with_files(issue_chip::extensions(theme, &door), theme, &door, format!("{kind}-{ix}-{base}"))))
                // The right button on a link is the menu of the link (`link_menu`); every other press is what it was.
                .on_link_click(move |url, event, window, cx| {
                    if !link_menu::asked(&door, url, event, window, cx) { link_ask::press(&door, url, window, cx) }
                })
                .code_block_actions(move |block, _, _| {
                    let code = block.code();
                    let mut hasher = DefaultHasher::new();
                    code.hash(&mut hasher);
                    Clipboard::new(SharedString::from(format!("copy-code-{ix}-{:x}", hasher.finish()))).value(code).tooltip(tr!("Copy the code"))
                })
                // Three quiet items under each table: `Expand`, which opens it large (the table that is open large has none), `Copy as cells`, and the sign that copies the table as Markdown, as the library
                // reads it back, and not the words of its cells.
                .table_actions(move |table, window, cx| {
                    if writing && ends_the_words(&said, table.span.as_ref().map(|span| span.end)) {
                        return div();
                    }
                    let at = base + table.span.as_ref().map_or(0, |span| span.start);
                    let sign = Clipboard::new(SharedString::from(format!("copy-table-{ix}-{at}")))
                        .with_size(Size::Small)
                        .value(SharedString::from(table.markdown.clone()))
                        .tooltip(tr!("Copy the table"));
                    // Named among the copies (`chat-copy-`): the list forgets those at each frame, so a table that has scrolled away leaves no sign behind, and the
                    // layout lint of the scripts lets a control of a row stand below the window.
                    let holder = named(div().flex_none().child(sign), move || format!("chat-copy-table-{ix}-{at}"));
                    let cells = copy_as_cells(ix, at, table_cells(table), theme, window, cx);
                    let expand = (!in_the_sheet).then(|| table_big::expand_button(&tables, ix, at, SharedString::from(table.markdown.clone()), theme));
                    // The soft edges of a table that goes on past the pane, over its frame: the library draws the table and keeps its scroll where a host cannot ask for it but from here (`code_fade::over_library_table`).
                    let edges = table.span.as_ref().map(|span| super::code_fade::over_library_table(ix, at, span.start, block_ground(theme), table_head_ground(theme), window, cx));
                    div().w_full().flex().items_center().justify_end().children(expand).child(cells).child(holder).children(edges)
                });
            reveal::given_to(view, id, motion.as_ref())
        };
        match lights {
            Some(lights) => LitView { id: view_id, words, lights, set: Box::new(set) }.into_any_element(),
            None => set(TextView::markdown(view_id, words)).into_any_element(),
        }
    };
    if words.len() <= MOST_PIECE {
        // The plain `owner/repo#12` that GitHub has answered for are written as the link a chip is made from (`plain_refs`), last, on the words as the library reads them.
        let words = plain_refs::shared(soft_breaks::shared(angles::shared(math::shared_typeset(words))));
        if let Some(parts) = of_the_column.then(|| table_rows::cut_at_tables(&words)).flatten() {
            return cut_at_tables_view(id, &words, parts, lights, build);
        }
        return build(id.into(), words, 0, true, lights);
    }
    // The pieces of a long text are views one under the other, and the places that the find lights go to them in order.
    let rest = RefCell::new(lights);
    in_pieces_with(id, words.as_ref(), true, |id, piece| {
        let mine = share(&rest, |lights| lights.count_in(&piece));
        build(id, SharedString::from(piece), 0, true, mine)
    })
}

/// The words of the column that have a table in them (`table_rows::cut_at_tables`), as a view for each part: the table is a plate that stands out of the edge of the words to the box's,
/// as the plates of the Thread do (`column_block_view`), and the words before it, between two tables and after it keep their edge. The library lays a table inside the view that holds
/// the words round it, so the plate of the table, the strip that scrolls it and the corners that the strip keeps clean are all of the one view that stands out; the views are one under
/// the other with the gap that the library leaves between its paragraphs, and are told apart by the id of the whole and the place of the part, as the pieces of a long text are
/// (`in_pieces`). A selection of words goes on within a part and stops at its end, as it does at a block of code.
fn cut_at_tables_view(
    id: (&'static str, usize),
    words: &SharedString,
    parts: Vec<(std::ops::Range<usize>, bool)>,
    lights: Option<Lights>,
    build: impl Fn(gpui_kit::ElementId, SharedString, usize, bool, Option<Lights>) -> AnyElement,
) -> AnyElement {
    let count = parts.len();
    let rest = RefCell::new(lights);
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(BLOCK_GAP))
        .children(parts.into_iter().enumerate().map(|(at, (place, is_table))| {
            let named = if at == 0 { id.into() } else { gpui_kit::ElementId::named_usize(format!("{}-{at}", id.0), id.1) };
            let piece = SharedString::from(words[place.clone()].to_string());
            let mine = share(&rest, |lights| lights.count_in(&piece));
            let view = build(named, piece, place.start, at + 1 == count, mine);
            if is_table { div().ml(px(-super::user_box::OUTDENT)).child(view).into_any_element() } else { view }
        }))
        .into_any_element()
}

/// Whether the table that ends at `table_end` is the end of the `words` that are being said: only space comes after it, or lines that begin with a pipe, which are the rows of the table that
/// are being written (the library ends the table at its last whole row, and the rows that go on from it are told a few words at a time, one or more in a piece of the stream: the items
/// were up under the table in the frames in which such a line was there and gone in those in which it was not). The three items that stand under a table (`Expand`, `Copy as cells`, the sign that copies it) are at the end of the row then, which is
/// where the row grows: each row of the table that came put them down by its height and the ease of the row took them up again, a control that jumped 20 to 30 points and came back for
/// every row that a model wrote. They come with whatever follows the table (a block after a blank line), or when the answer is done.
pub(super) fn ends_the_words(words: &str, table_end: Option<usize>) -> bool {
    table_end.is_none_or(|end| {
        // What is left of the line that the last whole row ends, and then lines that begin with a pipe (rows that the stream has not finished): a blank line, or a line of any other
        // words, is a block after the table, and the table has its items. One row, or several in one piece of the stream, are the same.
        words.get(end..).is_none_or(|rest| rest.trim_end().split('\n').skip(1).all(|line| line.trim_start().starts_with('|')))
    })
}

/// Words for the library, one text view for each of the pieces that `pieces` cuts them into: the piece after the one above it, with
/// the gap that the library leaves between paragraphs. Words no longer than a piece are the one view that they always were. The
/// views are told apart by the id of the whole and the place of the piece; a selection of words goes on within a piece and stops
/// at its end (the views know nothing of each other), which only a text of more than 16 KiB in one block can meet.
pub(crate) fn in_pieces(id: (&'static str, usize), words: &str, view: impl Fn(gpui_kit::ElementId, String) -> TextView) -> AnyElement {
    in_pieces_with(id, &marks_tamed(words), false, |id, piece| {
        // A piece that the library would panic on is set as the lines it was written in (`library_safe`).
        let piece = super::library_safe::instead(&piece).unwrap_or(piece);
        view(id, piece).into_any_element()
    })
}

/// `in_pieces`, for views that have the plugin of typeset math (`typeset`): the formulas that are read whole are marked for it, and the other views set every formula as code.
fn in_pieces_with(id: (&'static str, usize), words: &str, typeset: bool, view: impl Fn(gpui_kit::ElementId, String) -> AnyElement) -> AnyElement {
    // A formula in a line is set as code before anything else reads the words (`math`).
    let words = if typeset { math::inline_typeset(words) } else { math::inline(words) };
    // The words in angle brackets that are no tags are marked before the text is cut, so that the marking sees the whole of it (`angles`).
    let words = angles::kept(&words);
    // A single line break of the words is kept as a line break, and not as the space that Markdown reads it as (`soft_breaks`); the pieces are cut at line ends, after it.
    let words = soft_breaks::keep_soft_breaks(&words);
    // The plain `owner/repo#12` that GitHub has answered for are links for the chips (`plain_refs`), before the words are cut at the ends of lines.
    let words = plain_refs::given(&words);
    let parts = pieces(&words);
    if let [only] = parts[..] {
        return view(id.into(), only.to_string());
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(BLOCK_GAP))
        .children(parts.into_iter().enumerate().map(|(at, piece)| {
            let named = if at == 0 { id.into() } else { gpui_kit::ElementId::named_usize(format!("{}-{at}", id.0), id.1) };
            view(named, piece.to_string())
        }))
        .into_any_element()
}

/// A list: each item stands in from the text by its depth, its marker is quiet, and the items are a little apart.
pub(super) fn shared_list_view(bullets: &[SharedBullet], id: usize, theme: Theme, door: &WeakEntity<ChatView>, motion: Option<&TextViewMotion>, narrow: bool, lights: Option<Lights>) -> AnyElement {
    let rest = RefCell::new(lights);
    // The list is `chat-list-ID` and each of its items `chat-bullet-ITEM_ID`, for the same reason as the blocks of an answer.
    named(
        div().w_full().flex().flex_col().gap(px(LIST_GAP)).children(bullets.iter().enumerate().map(|(at, bullet)| {
            let mine = share(&rest, |lights| lights.count_in(&bullet.text));
            named(
                div()
                    .w_full()
                    .flex()
                    .gap(px(S1))
                    .pl(px(S2 + bullet.depth as f32 * S4))
                    // The box of a task is read as a word of the item, in the colour of its words, and the other markers are quiet.
                    .child(div().min_w(px(S4)).flex_none().text_color(if is_task_box(&bullet.marker) { theme.text } else { theme.text_faint }).child(bullet.marker.clone()))
                    .child(div().flex_1().min_w_0().child(prose_view_moving_lit(("said-item", item_id(id, at)), bullet.text.clone(), theme, door, motion, narrow, mine))),
                move || format!("chat-bullet-{}", item_id(id, at)),
            )
        })),
        move || format!("chat-list-{id}"),
    )
    .into_any_element()
}

// ---- a block of code ---------------------------------------------------------------------------

/// How many lines of a block of code are shown before the way to more, and how many each step of that way adds. A block of fifty
/// thousand lines is a log that was pasted in: its first lines are what is read and the rest is a click away, so that its row is as
/// cheap to draw as that of a function.
pub(super) const CODE_FIRST: usize = 200;
pub(super) const CODE_STEP: usize = 1000;
/// The most blocks of code whose colours are kept between frames, and the most bytes of text that they hold between them.
pub(super) const LIT_BLOCKS: usize = 48;
pub(super) const LIT_BYTES: usize = 8 * 1024 * 1024;

/// How many of `total` lines are shown when the person has opened `steps` steps of more.
pub(super) fn code_shown(total: usize, steps: usize) -> usize {
    total.min(CODE_FIRST + steps * CODE_STEP)
}

/// What the control for more says: how many lines the next step brings.
pub(super) fn code_more_words(left: usize) -> String {
    let next = left.min(CODE_STEP);
    tr_n!(next, "Show {n} more line", "Show {n} more lines")
}

/// A line of a block of code, ready to be drawn: its text (a tab is four spaces), the colours of its words as runs of that text, and
/// what the whole line is tinted by when it is a line of a diff that was added or taken away.
#[derive(Clone)]
pub(super) struct CodeLine {
    pub(super) text: SharedString,
    pub(super) runs: Arc<[(std::ops::Range<usize>, HighlightStyle)]>,
    pub(super) tint: Option<gpui_kit::Hsla>,
}

/// A line of code made ready from its spans. The runs of plain text are left out, so that a block that is not coloured has none.
pub(super) fn code_line(text: &str, spans: &[highlight::Span], palette: &highlight::Palette) -> CodeLine {
    let (shown, tabs): (SharedString, Vec<usize>) = if text.is_empty() {
        (SharedString::from(" "), Vec::new())
    } else if text.contains('\t') {
        let mut out = String::with_capacity(text.len() + 8);
        // Where the tabs of the line are, and not a place for every byte of it: a line of a megabyte was eight megabytes of places.
        let mut tabs = Vec::new();
        for (at, ch) in text.char_indices() {
            if ch == '\t' {
                tabs.push(at);
                out.push_str("    ");
            } else {
                out.push(ch);
            }
        }
        (SharedString::from(out), tabs)
    } else {
        (SharedString::from(text.to_string()), Vec::new())
    };
    // Where a place of the text is in the line with its tabs spread (the spans are on those edges): every tab before it is three bytes more.
    let place = |ix: usize| ix + 3 * tabs.partition_point(|&tab| tab < ix);
    let mut runs = Vec::new();
    let mut tint = None;
    for span in spans {
        if matches!(span.kind, highlight::Kind::Added | highlight::Kind::Removed) {
            tint = Some(palette.color(span.kind).opacity(DIFF_TINT));
        }
        if !palette.is_text(span.kind) {
            runs.push((place(span.range.start)..place(span.range.end), HighlightStyle { color: Some(palette.color(span.kind)), ..Default::default() }));
        }
    }
    CodeLine { text: shown, runs: runs.into(), tint }
}

/// A block of code that was drawn lately, with what was made of its text.
pub(super) struct Lit {
    pub(super) key: u64,
    pub(super) growing: highlight::Growing,
    pub(super) palette: highlight::Palette,
    /// The lines made so far, from the first: the ones that are shown, and not those behind the way to more.
    pub(super) lines: Vec<CodeLine>,
}

thread_local! {
    /// The blocks of code that were drawn lately, so that a frame that draws a block again makes nothing, and the next frame of a block that
    /// has a line more (an agent is writing it) makes only that line. The newest is last.
    pub(super) static LIT: std::cell::RefCell<Vec<Lit>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What `code_view` draws of a block: its lines that are shown, how many there are in all, and the colours.
pub(super) struct CodePlan {
    pub(super) palette: highlight::Palette,
    pub(super) lines: Vec<CodeLine>,
    pub(super) total: usize,
}

/// The lines to draw of a block of code, with their colours. The text is lexed once (the lines that are finished are kept while the
/// block grows: see `highlight::Growing`), a line is made ready once for the palette that it is drawn in, and only the lines that are
/// shown are made, so that what this costs does not depend on how long the block is. A block is known by its row, its language and
/// the beginning of its text, so that two panes do not take each other's.
pub(super) fn code_plan(lang: &str, code: &str, id: usize, theme: Theme, steps: usize) -> CodePlan {
    let palette = code_palette(theme);
    let language = highlight::Lang::from_fence(lang);
    let key = {
        let mut hasher = DefaultHasher::new();
        (id, lang).hash(&mut hasher);
        hasher.finish()
    };
    LIT.with(|lit| {
        let mut lit = lit.borrow_mut();
        let mut one = match lit.iter().position(|one| {
            one.key == key && (code.starts_with(one.growing.text()) || one.growing.text().starts_with(code))
        }) {
            Some(at) => lit.remove(at),
            None => Lit { key, growing: language.map_or_else(highlight::Growing::unlit, highlight::Growing::new), palette, lines: Vec::new() },
        };
        one.growing.update(code);
        if one.palette != palette {
            one.palette = palette;
            one.lines.clear();
        } else {
            let kept = one.growing.kept();
            one.lines.truncate(kept);
        }
        let total = one.growing.len();
        let shown = code_shown(total, steps);
        while one.lines.len() < shown {
            let (text, spans) = one.growing.line(one.lines.len()).unwrap_or(("", &[]));
            let line = code_line(text, spans, &palette);
            one.lines.push(line);
        }
        let lines = one.lines[..shown].to_vec();
        lit.push(one);
        // The oldest go when there are too many, or they hold too much between them (the newest stays).
        let mut bytes: usize = lit.iter().map(|one| one.growing.text().len()).sum();
        while lit.len() > 1 && (lit.len() > LIT_BLOCKS || bytes > LIT_BYTES) {
            bytes -= lit.remove(0).growing.text().len();
        }
        CodePlan { palette, lines, total }
    })
}

/// The column of the numbers of a block of code: how wide it is, how big the figures are and what they are written in. Every fenced block has one (a command's output, which is no
/// block of code, has none): the number of a line is what a person says of it, and the last one says how long the block is, which a word in a head used to.
#[derive(Clone, Copy)]
pub(super) struct Gutter {
    width: f32,
    size: f32,
    ink: gpui_kit::Hsla,
}

/// How far the first figure stands in from the block's left edge: the room that the code had at its left before the numbers came, one step more.
pub(super) const GUTTER_LEFT: f32 = S3;
/// The room between the numbers and the code: in Cursor's block the figure ends 26 points from the edge and the code starts at 48.
pub(super) const GUTTER_GAP: f32 = 22.0;
/// How much of the text's colour the figures have over the block: 36 per cent (the quaternary step of Cursor's ladder, `#686868` over its block of `#191919`).
const GUTTER_INK: f32 = 0.36;
/// The least that the figures read against the block: they are marks that are looked past and not words that are read (3 to 1, the least of a mark).
const GUTTER_LEAST: f32 = 3.0;

/// The figures of a block of `lines` lines, set in `ground`'s palette: two digits wide at the least, so that a block of nine lines and one of ninety have their code in one place, and
/// a size under the code's, as Cursor sets them (12 beside 14).
pub(super) fn gutter_of(lines: usize, palette: &highlight::Palette) -> Gutter {
    let size = code_text_size() * (THREAD_SMALL / CODE);
    let digits = lines.max(10).to_string().len() as f32;
    let (ground, text) = (palette.ground, palette.text);
    let ink = mix(ground, text, GUTTER_INK);
    let ink = if contrast(ink, ground) >= GUTTER_LEAST { ink } else { (1..=10).map(|step| mix(ink, text, step as f32 / 10.0)).find(|tried| contrast(*tried, ground) >= GUTTER_LEAST).unwrap_or(text) };
    Gutter { width: (digits * gutter::DIGIT * size).ceil(), size, ink }
}

/// One line of a block as a row: its number, then its words with the colours of their kinds, and the tint of a line of a diff, which runs from edge to edge of the block (the row
/// is the block's width and carries the room at its sides itself). A row that does not wrap is one line of the code high; one that wraps is as high as the rows its line is set over,
/// at the same pitch, and its number stands by the first.
fn code_row(line: &CodeLine, at: usize, gutter: Gutter, wraps: bool, pick: Option<&Pickable>) -> Div {
    let pitch = px(code_text_size() * 1.55);
    let number = div().flex_none().w(px(gutter.width)).text_right().text_size(px(gutter.size)).text_color(gutter.ink).child(SharedString::from((at + 1).to_string()));
    let words = div().ml(px(GUTTER_GAP)).when(wraps, |this| this.flex_1().min_w_0()).when(!wraps, |this| this.flex_none()).child(StyledText::new(line.text.clone()).with_highlights(line.runs.iter().cloned()));
    let row = div()
        .when(wraps, |this| this.w_full().min_h(pitch))
        .when(!wraps, |this| this.h(pitch))
        .line_height(pitch)
        .flex()
        .items_start()
        .pl(px(GUTTER_LEFT))
        .pr(px(CODE_PAD_X))
        .when_some(line.tint, |this, tint| this.bg(tint))
        .child(number)
        .child(words);
    match pick {
        Some(pick) => pick.row(row, at),
        None => row,
    }
}

/// The lines of a plan as elements, with no pick of the pointer on them: a row of a fixed height for each, with its number and the colours of its words.
#[cfg(test)]
pub(super) fn code_lines(plan: &CodePlan) -> Vec<Div> {
    code_lines_with(plan, None)
}

/// `code_lines`, for the rows of a block that the pointer may pick the lines of (`code_pick`).
fn code_lines_with(plan: &CodePlan, pick: Option<&Pickable>) -> Vec<Div> {
    let gutter = gutter_of(plan.total, &plan.palette);
    plan.lines.iter().enumerate().map(|(at, line)| code_row(line, at, gutter, false, pick)).collect()
}

/// The lines of a plan as elements, for lines that wrap (`wrap_code`): a row is one line of the code high where the line is short and as high as its rows when it is set over more,
/// with the same pitch as a row that does not wrap.
fn wrapped_code_lines(plan: &CodePlan, pick: Option<&Pickable>) -> Vec<Div> {
    let gutter = gutter_of(plan.total, &plan.palette);
    plan.lines.iter().enumerate().map(|(at, line)| code_row(line, at, gutter, true, pick)).collect()
}

/// What a block of code is: the lines, which do not wrap but scroll along when they are longer than the room (unless the settings say they wrap), and the
/// strip with the way to more lines (and to fewer again) when there are more than are shown. A card that sets code in a head of its
/// own (a picture or a table in its source: see `visual`) has it too.
pub(super) struct CodeInside {
    pub(super) lines: AnyElement,
    pub(super) foot: Option<AnyElement>,
    pub(super) ground: gpui_kit::Hsla,
}

/// The room above and under the lines of a block of code: 9 points, so that a block of one line is 42 points high with its hairline, as the block that he looked at is (40 inside: a line of
/// 21.7 and 9 over and under it), where it was 36 with 6. The room at the right is `CODE_PAD_X`, 10, and at the left the gutter's (`GUTTER_LEFT`). The code that the library sets itself has the same
/// two numbers (`prose_style`), so a block in a list or a quotation is the same.
pub(super) const CODE_PAD_X: f32 = 10.0;
pub(super) const CODE_PAD_Y: f32 = 9.0;

/// The lines of a block of code and the way to more of them. The words are in the colours of `highlight`, and a block of more than
/// `CODE_FIRST` lines shows that many, with a control under them for more (and for fewer again).
#[allow(clippy::too_many_arguments)]
pub(super) fn code_inside_with(lang: &str, code: &str, id: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App, lights: Option<Lights>, pickable: bool) -> CodeInside {
    let dim = dim(theme);
    let row = row_of_part(id);
    // How many steps of more are open: `code-ID-1`, `code-ID-2` ... a step is open only if the one before it is.
    let steps = (1..).take_while(|step| view.read_with(cx, |this, _| this.is_open(&format!("code-{id}-{step}"), false)).unwrap_or(false)).count();
    let mut plan = code_plan(lang, code, id, theme, steps);
    // The places that the find lights are lit in the lines that are shown.
    if let Some(lights) = &lights {
        lit_lines(&mut plan.lines, lights);
    }
    // The pointer picks the lines of a block of the answer (`code_pick`), and not of the code that a card holds in its head.
    let pick = pickable.then(|| Pickable::new(id, code, theme, view, cx));
    let held = |lines: Div| match &pick {
        Some(pick) => pick.lines(lines),
        None => lines,
    };
    let shown = plan.lines.len();
    let left = plan.total - shown;
    let more = (left > 0).then(|| {
        let toggle = view.clone();
        let key = format!("code-{id}-{}", steps + 1);
        let control = crate::controls::fade_fill(
            div()
                .id(("code-more", id))
                .flex_none()
                .px(px(S2))
                .py(px(S1))
                .shaped(Form::Chip)
                .cursor_pointer()
                // accent: press — the word button that shows more of a code block
                .text_color(legible(theme.accent, theme)),
            theme.pill_hover,
        )
        .child(SharedString::from(code_more_words(left)))
            .on_click(move |_: &ClickEvent, _, cx| {
                let key = key.clone();
                toggle.update(cx, |this, cx| this.toggle(&key, row, cx)).ok();
            });
        named(control, move || format!("chat-code-more-{id}"))
    });
    let fewer = (steps > 0).then(|| {
        let toggle = view.clone();
        let control = crate::controls::fade_fill(
            div()
                .id(("code-less", id))
                .flex_none()
                .px(px(S2))
                .py(px(S1))
                .shaped(Form::Chip)
                .cursor_pointer()
                .text_color(dim),
            theme.pill_hover,
        )
        .child(tr!("Show fewer lines"))
            .on_click(move |_: &ClickEvent, _, cx| {
                toggle
                    .update(cx, |this, cx| {
                        for step in 1..=steps {
                            this.toggle(&format!("code-{id}-{step}"), row, cx);
                        }
                    })
                    .ok();
            });
        named(control, move || format!("chat-code-less-{id}"))
    });
    if more.is_none() {
        forget_named(&format!("chat-code-more-{id}"));
    }
    if fewer.is_none() {
        forget_named(&format!("chat-code-less-{id}"));
    }
    let text = plan.palette.text;
    let foot = more.is_some() || fewer.is_some();
    // The lines are one box that is as wide as the longest of them (`flex_none`) and at least as wide as the pane (`min_w_full`); `SideScroll` is the scroller
    // that the wheel and the swipe move it in, with the soft edges over it where it goes on.
    let lines = if wrap_lines() {
        // Where the settings say that long lines wrap, the lines are one box as wide as the room and a long line is set over more rows: nothing goes on past the edge, so no scroller.
        named(
            held(div().w_full().min_w_0().py(px(CODE_PAD_Y)).font_family(mono.clone()).text_size(px(code_text_size())).text_color(text).children(wrapped_code_lines(&plan, pick.as_ref()))),
            move || format!("chat-block-lines-{id}"),
        )
        .into_any_element()
    } else {
        code_fade::SideScroll::new(
            id,
            named(
                held(
                    div()
                        .min_w_full()
                        .flex_none()
                        .py(px(CODE_PAD_Y))
                        .font_family(mono.clone())
                        .text_size(px(code_text_size()))
                        .text_color(text)
                        .whitespace_nowrap()
                        .children(code_lines_with(&plan, pick.as_ref())),
                ),
                move || format!("chat-block-lines-{id}"),
            )
            .into_any_element(),
            plan.palette.ground,
        )
        .into_any_element()
    };
    let foot = foot.then(|| {
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(S2))
            .px(px(S2))
            .py(px(S1))
            .border_t_1()
            .border_color(theme.outline_of(plan.palette.ground))
            .text_size(px(META))
            .children(more)
            .children(fewer)
            .into_any_element()
    });
    CodeInside { lines, foot, ground: plan.palette.ground }
}

/// The lines of a block of code, as `code_inside_with` has them with no word lit.
pub(super) fn code_inside(lang: &str, code: &str, id: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> CodeInside {
    code_inside_with(lang, code, id, theme, mono, view, cx, None, false)
}

/// How far the pill of a block's buttons stands out over the block's top edge: its top is this far above the edge and the rest of it, 15 points, is over the block, as Cursor's pill stands (17 out
/// and 14.5 in, measured on his picture). The holder of the block (`code_view`) has this much room above it that it takes back with a margin, so that the pointer on the part of the pill that
/// is outside the block is still on the block and the buttons stay drawn.
pub(super) const PILL_OUT: f32 = 17.0;
/// The room round the two buttons in their pill: 3 points and the hairline, so that the corner of the buttons (`Form::Chip`, 6) and the pill's (`Form::Control`, 10) are concentric.
const PILL_PAD: f32 = 3.0;

/// How high the row is that names a block: a line of the quiet words with the room that Cursor's head row has over and under it (6 and 6 round a line of 18, `components.tsv:136`) and its hairline.
const NAME_ROW: f32 = 31.0;
/// How far the name stops short of the block's right end, so that it never runs under the pill (60 wide, flush at the right) when the pill comes.
const NAME_CLEAR: f32 = 72.0;

/// What the fence of a block names: the first word after its ticks (a language, `rust`, or a file: an address, `file:///work/notes.md`, which is how the text of a file that came with an answer is
/// fenced (`acp::transcript`), or a path, `src/main.rs`), and nothing for a bare fence.
pub(super) fn fence_name(info: &str) -> Option<&str> {
    info.split([' ', '\t']).find(|word| !word.is_empty())
}

/// The row that names a block, in the quiet words at the top of its card and over its own hairline: the language as it was written, or the address of the file without its scheme, cut at the
/// end when it is long. Only a block that names something has one, as in Cursor, where the head row is for a block that names a file or a language and a bare fence (his block) has none.
fn name_row(name: &str, id: usize, ground: gpui_kit::Hsla, theme: Theme) -> AnyElement {
    let shown = SharedString::from(name.strip_prefix("file://").unwrap_or(name).to_string());
    let row = div()
        .flex_none()
        .w_full()
        .h(px(NAME_ROW))
        .flex()
        .items_center()
        .pl(px(GUTTER_LEFT))
        .pr(px(NAME_CLEAR))
        .border_b_1()
        .border_color(theme.outline_of(ground))
        .text_size(px(THREAD_SMALL))
        .text_color(dim(theme))
        .child(div().min_w_0().truncate().child(shown));
    named(row, move || format!("chat-code-name-{id}")).into_any_element()
}

/// A block of code: the lines (see `code_inside`) in one card with one edge, and on the card's top edge, half over it, a small pill at the right that holds the buttons: `Run` for a
/// block of shell that has something to run, and the copy (`CodeButtons`). The pill, its edge and the pictures come with the pointer on the block or the keyboard on one of the buttons, and are not
/// there at rest; the buttons keep their boxes and their places in the Tab order all the time. What a block says of itself is its numbers: the last one is how long it is. A block that names a
/// language or a file (`fence_name`) has one row over its lines for the name; a bare fence is its lines.
#[allow(clippy::too_many_arguments)]
pub(super) fn code_view(lang: &str, code: &str, id: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App, lights: Option<Lights>) -> AnyElement {
    let row = row_of_part(id);
    let inside = code_inside_with(lang, code, id, theme, mono, view, cx, lights, true);
    // `Run` is for a block of shell that has something to run.
    let runs = run_block::is_shell(lang) && run_block::typed_lines(code).is_some();
    if !runs {
        forget_named(&format!("chat-block-run-{id}"));
    }
    let group = SharedString::from(format!("chat-code-card-{id}"));
    let pill = CodeButtons { id, row, code: code.to_string(), run: runs, group: group.clone(), ground: inside.ground, theme, view: view.clone() };
    let card = div()
        .w_full()
        .flex()
        .flex_col()
        .shaped(Form::Card)
        .bg(inside.ground)
        .border_1()
        .border_color(theme.outline_of(inside.ground))
        .overflow_hidden()
        .children(fence_name(lang).map(|name| name_row(name, id, inside.ground, theme)))
        .child(inside.lines)
        .children(inside.foot);
    // A script finds the block, to look at its colours, by this name.
    let card = named(card, move || format!("chat-code-{id}"));
    // The holder is the group that the pointer is on: it reaches `PILL_OUT` over the card, where the pill stands out, and its margin takes that room back, so nothing below it moves. The card
    // clips its corners; the pill is the holder's, so that nothing clips the half of it that is over the edge.
    div().w_full().relative().mt(px(-PILL_OUT)).pt(px(PILL_OUT)).group(group).child(card).child(pill).into_any_element()
}

/// A table as cells (b3391): a line for each row, the header first, and a tab between the cells. That is the form that a sheet or the table of a document takes as cells, and a pipe or a comma in a
/// cell does not break it. A tab or a line break in a cell would, so each is a space and the cell stays one. A row that is short (a table that is still being written) has the cells that it has: no tab is made up.
pub(super) fn table_cells(table: &gpui_kit::component::text::TableData) -> String {
    std::iter::once(&table.headers)
        .chain(&table.rows)
        .map(|row| row.iter().map(|cell| cell.replace(['\t', '\r', '\n'], " ")).collect::<Vec<_>>().join("\t"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `Copy as cells`, a second item under a table (b3391), at the left of the sign that copies it as Markdown: a quiet word that puts the table on the clipboard as cells (`table_cells`). The kit's clipboard
/// holds words and no second form of them, so the cells are the one form it can carry that a sheet takes apart (a table as HTML would be the other half). It says `Copied` for a moment after the press,
/// as the buttons that copy do. Named among the copies (`chat-copy-`), as the sign is.
fn copy_as_cells(ix: usize, at: usize, cells: String, theme: Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let copied = window.use_keyed_state(SharedString::from(format!("chat-cells-copied-{ix}-{at}")), cx, |_, _| None::<std::time::Instant>);
    let shown = usize::from(copy_is_up(&copied, cx));
    let button = super::undo::quiet_of(("chat-copy-cells", at), &[tr!("Copy as cells"), tr!("Copied")], shown, dim(theme)).on_click(move |_: &ClickEvent, _, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(cells.clone()));
        copied.update(cx, |since, cx| {
            *since = Some(widgets::now());
            cx.notify();
        });
        // The word goes back when its time is up: the frame that follows it is asked for, and it reads the clock.
        let copied = copied.clone();
        cx.spawn(async move |cx| {
            cx.background_executor().timer(super::cards::COPIED).await;
            copied.update(cx, |_, cx| cx.notify());
        })
        .detach();
    });
    named(button, move || format!("chat-copy-cells-{ix}-{at}")).into_any_element()
}

/// Whether a copy that was done lately still shows its check: `copied` is when it was done (`CopyButton`), and the check stays for `COPIED`.
pub(super) fn copy_is_up(copied: &Entity<Option<std::time::Instant>>, cx: &App) -> bool {
    copied.read(cx).is_some_and(|since| widgets::now().saturating_duration_since(since) < super::cards::COPIED)
}

/// The group to give `IconButton::shown_with` for buttons that come with the pointer on what they belong to (his A959: the copy and `Run` of a block of code, the two buttons of a changed
/// file): `group` while their pictures wait for the pointer, and none (`controls::NO_GROUP`: the pictures stay) while the keyboard is on one of `stops` or while `keep` says so (a copy
/// that was done keeps its check in sight for its few seconds). A control that is not drawn is no stop of the keyboard, so the buttons keep their boxes and their places in the Tab order
/// all the time, and only their pictures wait.
pub(super) fn come_with(group: &SharedString, stops: &[&FocusHandle], keep: bool, window: &Window) -> SharedString {
    if keep || stops.iter().any(|stop| stop.is_focused(window)) { SharedString::from(crate::controls::NO_GROUP) } else { group.clone() }
}

/// The copy button of a block of code and of a changed file: an icon button of 24 points whose picture is the copy until it is pressed and a check in the green of a change that was made for
/// `COPIED` after it (the text is on the clipboard, and there is no word to say it). It is a stop of the Tab key like the buttons of a row; a press of the pointer does not take the keyboard
/// from the field.
pub(super) struct CopyButton {
    /// The control's own id and the name of its stop: one for each block or file, so that two of them in one row do not share a handle.
    pub id: gpui_kit::ElementId,
    pub name: String,
    pub tip: &'static str,
    pub text: String,
    /// What the check is drawn in: the green of the ground it stands on.
    pub ink: gpui_kit::Hsla,
}

impl CopyButton {
    /// The button. `stop` keeps the keyboard on it from one frame to the next, `shown` is what `come_with` said, and `copied` is the state that says when a copy was done last.
    pub(super) fn element(self, stop: &FocusHandle, shown: SharedString, copied: &Entity<Option<std::time::Instant>>, theme: Theme, cx: &App) -> crate::controls::IconButton {
        let CopyButton { id, name, tip, text, ink } = self;
        let done = copy_is_up(copied, cx);
        let state = copied.clone();
        crate::controls::icon_button(id, if done { assets::CHECK } else { assets::COPY }, theme)
            .tip(tip, None)
            .shown_with(shown)
            .when(done, |button| button.ink(ink))
            .track_focus(stop)
            .tab_stop(true)
            .key_context(crate::controls::stop_context(name))
            .focus_visible(move |style| style.shadow(crate::design::focus_ring(&theme)))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(move |_: &ClickEvent, _, cx| {
                // The press is the button's own: it does not open or shut the row it stands in.
                cx.stop_propagation();
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                state.update(cx, |since, cx| {
                    *since = Some(widgets::now());
                    cx.notify();
                });
                // The check goes when its time is up: the frame that follows it is asked for, and it reads the clock.
                let state = state.clone();
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(super::cards::COPIED).await;
                    state.update(cx, |_, cx| cx.notify());
                })
                .detach();
            })
    }
}

/// What the pill of a block's buttons is filled with: a hair of the text over the block (Cursor's pill is 6 of 255 over its block of 25), one solid colour, so that nothing under it shines through.
fn pill_fill(ground: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Hsla {
    mix(ground, theme.text, 0.04)
}

/// The pill of a block of code (`code_view` stands it on the block's top edge, at the right): `Run`, for a block of shell that has something to run, and the copy, two ghost icons of 24 points. The
/// buttons are in the layout and in the Tab order all the time; the pill's own fill and hairline and the pictures of the buttons are drawn while the pointer is on the block or the keyboard is on one
/// of the buttons, and while a copy that was done shows its check (`come_with`). A script knows `Run` as `chat-block-run-ID` and the copy as `chat-code-copy-ROW`.
#[derive(IntoElement)]
struct CodeButtons {
    id: usize,
    row: usize,
    code: String,
    run: bool,
    group: SharedString,
    /// What the block is filled with: the pill is a step over it.
    ground: gpui_kit::Hsla,
    theme: Theme,
    view: WeakEntity<ChatView>,
}

impl RenderOnce for CodeButtons {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let CodeButtons { id, row, code, run, group, ground, theme, view } = self;
        let stop_of = |name: String, cx: &App| view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).unwrap_or_else(|_| cx.focus_handle());
        let run_stop = run.then(|| stop_of(format!("code-run-{id}"), cx));
        let copy_stop = stop_of(format!("code-copy-{id}"), cx);
        let copied = window.use_keyed_state(("chat-code-copied", id), cx, |_, _| None::<std::time::Instant>);
        let done = copy_is_up(&copied, cx);
        let shown = {
            let stops: Vec<&FocusHandle> = run_stop.iter().chain([&copy_stop]).collect();
            come_with(&group, &stops, done, window)
        };
        // A block of shell that has something to run has the way to run it, before the way to copy it: the window types it into a new Terminal tab (`run_block`). It is an icon button as the copy is, so
        // the two are one kind of thing; only its picture waits for the pointer, so the control stays a stop of the keyboard.
        let run_button = run_stop.as_ref().map(|stop| {
            let asked = view.clone();
            let code = code.clone();
            let control = crate::controls::icon_button(("code-run", id), assets::PLAY, theme)
                .tip(tr!("Run in a new Terminal tab"), None)
                .shown_with(shown.clone())
                .track_focus(stop)
                .tab_stop(true)
                .key_context(crate::controls::stop_context(format!("code-run-{id}")))
                .focus_visible(move |style| style.shadow(crate::design::focus_ring(&theme)))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_: &ClickEvent, _, cx| {
                    // The press is the button's own: it does not open or shut the row it stands in.
                    cx.stop_propagation();
                    let code = code.clone();
                    asked.update(cx, |this, cx| this.run_block(&code, cx)).ok();
                });
            named(div().flex_none().child(control), move || format!("chat-block-run-{id}"))
        });
        let copy = CopyButton { id: ("code-copy", id).into(), name: format!("code-copy-{id}"), tip: tr!("Copy the code"), text: code, ink: green(theme) }.element(&copy_stop, shown.clone(), &copied, theme, cx);
        let fill = pill_fill(ground, theme);
        let edge = design::edge_on(&theme, fill);
        div()
            .absolute()
            .top(px(0.0))
            .right(px(0.0))
            .flex()
            .items_center()
            .gap(px(S1))
            .p(px(PILL_PAD))
            .shaped(Form::Control)
            .border_1()
            .bg(fill)
            .border_color(edge)
            // The plate waits for the pointer as the pictures do, all of it as one thing (Cursor's holder is `opacity 0` at rest and `1` over its block): it is drawn all the time, so its buttons keep
            // their places; where nothing is waited for (the keyboard is on a button, a copy was done) it stays.
            .when(!shown.is_empty(), |this| this.opacity(0.0).group_hover(shown.clone(), |style| style.opacity(1.0)))
            .children(run_button)
            .child(named(div().flex_none().child(copy), move || format!("chat-code-copy-{row}")))
    }
}

/// A call that a model printed as words and did not make (`printed_call`): a quiet block that is shut, with a head that says what it is, and that
/// opens to the text as it was printed, set as code is (the same lines, the way to more of them and the way to copy). It is never set as
/// paragraphs: the angle brackets, the bars and the quotes of the markup are what a person would otherwise have to read as if they were prose. A
/// find that looks at this answer opens it, so that what it found can be seen (as the rows of a tool are).
fn call_view(words: &str, id: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App, lights: Option<Lights>) -> AnyElement {
    let row = row_of_part(id);
    let key = format!("call-{id}");
    let found = view.read_with(cx, |this, _| this.find.is_open() && this.find.item() == Some(row)).unwrap_or(false);
    let open = found || view.read_with(cx, |this, _| this.is_open(&key, false)).unwrap_or(false);
    let (toggle, press) = (view.clone(), key.clone());
    let stop = view.read_with(cx, |this, cx| this.stop_handle(&format!("call-open-{id}"), cx)).unwrap_or_else(|_| cx.focus_handle());
    let copy = Clipboard::new(SharedString::from(format!("copy-call-{id}")))
        .with_size(Size::Small)
        .value(SharedString::from(words.to_string()))
        .tooltip(tr!("Copy the text"));
    let head = div()
        .id(("call-head", id))
        .w_full()
        .h(px(28.0))
        .px(px(S3))
        .flex()
        .items_center()
        .gap(px(S2))
        .text_size(px(META))
        .text_color(dim(theme))
        .cursor_pointer()
        .on_click(move |_: &ClickEvent, _, cx| {
            let key = press.clone();
            toggle.update(cx, |this, cx| this.toggle(&key, row, cx)).ok();
        })
        .child(rich::chevron(open, None, ("call-chevron", id), theme))
        .child(div().flex_1().min_w_0().truncate().child(tr!("A call printed as text, not run")))
        .when(open, |this| this.child(named(div().flex_none().child(copy), move || format!("chat-call-copy-{id}"))));
    // The head is a stop of the Tab key like the rows of a tool: Enter and Space open it.
    let head = crate::controls::key_stop(head, &stop, format!("call-open-{id}"), &theme);
    let inside = open.then(|| code_inside_with("", words, id, theme, mono, view, cx, lights, false));
    let ground = inside.as_ref().map_or_else(|| block_ground(theme), |inside| inside.ground);
    if inside.is_none() {
        forget_named(&format!("chat-call-body-{id}"));
        forget_named(&format!("chat-call-copy-{id}"));
    }
    let card = div()
        .w_full()
        .flex()
        .flex_col()
        .shaped(Form::Card)
        .bg(ground)
        .border_1()
        .border_color(theme.outline_of(ground))
        .overflow_hidden()
        .child(named(head, move || format!("chat-call-head-{id}")))
        .when_some(inside, |this, inside| {
            let body = div().w_full().flex().flex_col().border_t_1().border_color(theme.outline_of(ground)).child(inside.lines).children(inside.foot);
            this.child(named(body, move || format!("chat-call-body-{id}")))
        });
    named(card, move || format!("chat-call-{id}")).into_any_element()
}

/// The place that the block `k` of a fold at the place `at` has in the ids of an answer's parts (`part_id`): above every place that the blocks of an answer reach, and told from
/// the other blocks of the fold and of the other folds by a mix of the two numbers.
fn inner_at(at: usize, k: usize) -> usize {
    const INNER: usize = 1 << 23;
    INNER | (at.wrapping_mul(0x9E37).wrapping_add(k + 1) & (INNER - 1))
}

/// A `<details>` of an answer (`folds`): a quiet card with the chevron of the rows of a tool and the summary at its head, shut unless the tag said `open`, and under the head,
/// when it is open, what stands in the fold as the blocks of an answer. A press on the head opens and shuts it, and so do Enter and Space where it holds the keyboard. The find
/// opens it for as long as a word that only its body says is the match, as it opens a row of a tool, and it goes back when the find has gone on. A script knows the card
/// by `chat-details-N`, its head by `chat-details-head-N` and its body, while it is open, by `chat-details-body-N` (`chat-fold-N` is the line of a run of work).
#[allow(clippy::too_many_arguments)]
fn fold_view(
    summary: &SharedString,
    usual: bool,
    body: &Arc<[SharedBlock]>,
    ix: usize,
    at: usize,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
    cx: &App,
    motion: Option<&TextViewMotion>,
    lights: Option<Lights>,
) -> AnyElement {
    let id = part_id(ix, at);
    let key = format!("details-{id}");
    let found = view
        .read_with(cx, |this, _| {
            this.find.is_open()
                && this.find.item() == Some(ix)
                && !this.find.query().trim().is_empty()
                && body.iter().any(|block| block.says(this.find.matcher()))
        })
        .unwrap_or(false);
    let open = found || view.read_with(cx, |this, _| this.is_open(&key, usual)).unwrap_or(usual);
    let (toggle, press) = (view.clone(), key.clone());
    let stop = view.read_with(cx, |this, cx| this.stop_handle(&format!("details-open-{id}"), cx)).unwrap_or_else(|_| cx.focus_handle());
    let head = div()
        .id(("details-head", id))
        .w_full()
        .h(px(28.0))
        .px(px(S3))
        .flex()
        .items_center()
        .gap(px(S2))
        .text_size(px(META))
        .text_color(theme.text)
        .cursor_pointer()
        .on_click(move |_: &ClickEvent, _, cx| {
            let key = press.clone();
            toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
        })
        .child(rich::chevron(open, None, ("details-chevron", id), theme))
        .child(div().flex_1().min_w_0().truncate().child(summary.clone()));
    // The head is a stop of the Tab key like the rows of a tool: Enter and Space open it.
    let head = crate::controls::key_stop(head, &stop, format!("details-open-{id}"), &theme);
    // What the find lights in the body goes to its blocks in order.
    let rest = RefCell::new(lights);
    let inside = (open && !body.is_empty()).then(|| {
        div()
            .w_full()
            .flex()
            .flex_col()
            .p(px(S3))
            .border_t_1()
            // The line under the head is the card's own ring (the card stands on the pane), not the fainter `card_border`, which in a Light look is `#f0f0f0` beside the ring's `#dfdfe0`.
            .border_color(theme.outline_of(pane(theme)))
            .children(body.iter().enumerate().map(|(k, block)| {
                let mine = share(&rest, |lights| block.count(&lights.matcher));
                let inside = shared_block_view(block, ix, inner_at(at, k), false, theme, mono, view, cx, motion, false, mine);
                spaced(inside, k.checked_sub(1).map(|up| gap_between(&body[up], block)))
            }))
    });
    if inside.is_none() {
        forget_named(&format!("chat-details-body-{id}"));
    }
    let card = div()
        .w_full()
        .flex()
        .flex_col()
        .shaped(Form::Card)
        .border_1()
        .border_color(theme.outline_of(pane(theme)))
        .overflow_hidden()
        .child(named(head, move || format!("chat-details-head-{id}")))
        .when_some(inside, |this, inside| this.child(named(inside, move || format!("chat-details-body-{id}"))));
    named(card, move || format!("chat-details-{id}")).into_any_element()
}


#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod sites_tests;
#[cfg(test)]
pub(super) mod cut_costs_tests;
#[cfg(test)]
mod cut_reuse_tests;
