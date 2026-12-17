//! The one miniature of Cursio that stands at the top of the Appearance page, and of the Rail page with the rail on it: a desktop with one window on it, drawn from the tokens of the look the window wears and from the settings that the
//! page changes (the theme, where the tabs stand, how big the interface is, whether the window sees through), so that a press on a choice shows on the picture at once and the choices are judged
//! together and not one by one.
//!
//! What the picture shows is decided by plain values (`Scene`), so that a test can read them; the divs are drawn from those. The window is made of flex boxes and takes the room it is
//! given, so a narrow page only crops it as it would crop the real window. The lengths in it are real points and not design points: the picture keeps its size while the interface size grows,
//! and what the size changes is what the window holds, as it is in the real window. Nothing here moves, asks for a frame, opens a window or keeps a thing between two frames: it is drawn when the page
//! is, from the config and the theme that the page already holds.
//!
//! The tab list or strip has three conditions (`config::TabsHide`, the row `Tab list`: `Always`, `On hover`, `Hidden`), and the picture draws each as the window has it:
//! - `Always` (`never`): the list stands in the layout and the pane beside it (`workspace/sidebar.rs`); a strip stands in its row above or under the pane. The tabs are drawn where they stand.
//! - `On hover` (`auto`): the tabs are out of the layout and the pane has their room; the pointer at their edge brings them OVER the pane (`workspace/sidebar_hide.rs`: the list's drawer, the same column,
//!   with the card's line at its edge and the shadow of a floating thing, the pane cut at its edge and not moved; `workspace/strip_hide.rs`: the row of the strip on the window's ground, with the fade of
//!   the window's scrim past it and no line or shadow). At rest the window of `On hover` is the window of `Hidden`, so the picture is the moment the pointer is at the edge, with a tab under it.
//! - `Hidden`: the same layout at rest, and the pointer at the edge brings nothing: only a hand does (a command, F6, a swipe: `workspace/tabs_hidden.rs`). Where the list hides, a thin mark in the colour
//!   of a waiting dot stands at its edge while a tab out of sight asks for the person (`render_hide_mark`); the strip has none.
//! The picture's Thread is the one of the tab that asks and the window marks only tabs other than the one in front, so the mark stands for that: a tab out of sight can still ask. The word of the top
//! bar (`chrome`), which hides the strip with the bar, is not drawn: it is a row of its own.

use super::mac_only::windows_here;
use super::*;
use crate::config::{GlassAmount, InterfaceStyle, TabSays, TabsHide, TabsPlace};
use crate::design::{Form, Shaped};
use crate::rail::Look;
use crate::theme::{Appearance, Theme, glass_supported};
use gpui_kit::{Hsla, linear_color_stop, linear_gradient, px, relative};

/// How tall the picture is, in real points: a window and a margin of desktop above and below it. The page gives the width.
pub(super) const HEIGHT: f32 = 168.0;

/// How much of the picture's width the window takes, and the most it is wide: a window a little wider than it is tall, with the desktop at both sides of it.
const WINDOW_SHARE: f32 = 0.76;
const WINDOW_WIDEST: f32 = 440.0;
/// How tall the window is.
const WINDOW_HEIGHT: f32 = 138.0;
/// How round the window is, and the pane in it, at 100 per cent.
const WINDOW_CORNER: f32 = 9.0;
const PANE_CORNER: f32 = 5.0;

/// The two colours of the desktop that the window stands on: a blue that goes into a rose, so that a window that lets them through is seen to, whatever the look.
const DESKTOP: [u32; 2] = [0x3f7fc4, 0xd4668f];

/// The sizes of the parts of the window at 100 per cent, in points: the strip of the tabs along the top or the bottom, the list at a side, the gutter of ground round a pane, a row of the list and
/// the same row where the layout is compact. All of them follow the size of the interface, as the real parts do.
const STRIP: f32 = 25.0;
const LIST: f32 = 96.0;
const GUTTER: f32 = 5.0;
const ROW: f32 = 18.0;
const ROW_COMPACT: f32 = 14.0;
/// The most of the window that the list takes, whatever the size of the interface.
const LIST_MOST: f32 = 0.45;
/// How big the name of a tab is written at 100 per cent, and the line it stands in: small as the window is, but words, so that the tabs read as tabs of a list and not as bars.
const NAME: f32 = 8.5;
const NAME_LINE: f32 = 10.0;
/// The most a tab of the strip is wide, so that three tabs are three tabs and not a bar across the window.
const TAB_MOST: f32 = 84.0;
/// How far the strip that comes over the pane fades out past its row, and how far the shadow of the list that comes over it reaches: the window's own scrim and shadow at the size of the picture.
const FADE: f32 = 8.0;
const CAST: f32 = 18.0;
/// The mark that a hidden list has at its edge while a tab out of sight asks (`render_hide_mark`): a thin bar in the colour of a waiting dot, a little under the top of the edge.
const MARK_W: f32 = 3.0;
const MARK_H: f32 = 14.0;
const MARK_TOP: f32 = 12.0;

/// What the computer says about seeing through a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Facts {
    /// Whether this build can let the desktop show through a window at all.
    pub(super) supported: bool,
    /// Whether the system asks for less transparency (Reduce transparency, or Windows' three switches that make a window solid).
    pub(super) reduced: bool,
    /// Whether the window is a window of Windows, which keeps its cards on the ground all round.
    pub(super) windows: bool,
}

impl Facts {
    /// What this computer says now.
    pub(super) fn here() -> Facts {
        Facts { supported: glass_supported(), reduced: crate::access::reduce_transparency(), windows: windows_here() }
    }
}

/// What the picture shows of the window: the look it is drawn in, where the tabs stand, how big the interface is, how tight, and what the tabs say. Worked out from the config and the theme the
/// window wears, as the window works them out, so that the picture cannot say what the window does not look like.
#[derive(Clone, Debug)]
pub(super) struct Scene {
    /// The look the miniature is drawn in: the scheme that is worn, as it is, or with the glass on it where the window really is glass.
    pub(super) look: Theme,
    /// Whether the window is glass now: asked for, this build can, and the system has not asked for less transparency.
    pub(super) glass: bool,
    pub(super) place: TabsPlace,
    /// The size of the interface as a factor: 1 at 100 per cent.
    pub(super) scale: f32,
    pub(super) compact: bool,
    pub(super) says: TabSays,
    pub(super) windows: bool,
    /// Whether the tabs stand in the layout, come over the pane while the pointer is at their edge, or wait for a hand (`tabs_hide`).
    pub(super) hide: TabsHide,
    /// The rail of the window, on the picture that has it (the Rail page): where it stands on the desktop. None on the Appearance page, whose picture has no rail on it.
    pub(super) rail: Option<Edge>,
}

/// The words of one fact of a dump line, joined by blanks. A dump is read by scripts and not by a person, so its words are the code's and not a text of the window to say through `tr!`.
fn line(words: &[&str]) -> String {
    words.join(" ")
}

impl Scene {
    /// The scene for a config, in the theme that the window wears now (which is the look that is tried while the pointer is on a theme, and the one the system is in with `Auto`), on a computer that
    /// says `facts` of transparency.
    pub(super) fn of(config: &config::Config, worn: &Theme, facts: Facts) -> Scene {
        let (look, glass) = look_of(worn, config.interface_style, config.glass_amount, facts);
        Scene {
            look,
            glass,
            place: TabsPlace::of(config),
            scale: config.ui_scale.0 as f32 / config::UiScale::WHOLE as f32,
            compact: config.compact_layout(),
            says: TabSays::of(config),
            windows: facts.windows,
            hide: config.tabs_hide,
            rail: None,
        }
    }

    /// The same scene with the rail of the window on it at `edge`.
    pub(super) fn with_rail(self, edge: Edge) -> Scene {
        Scene { rail: Some(edge), ..self }
    }

    /// What the picture is, in the dump that scripts read: the look, the material and what the page set.
    pub(super) fn said(&self) -> String {
        let place = match self.place {
            TabsPlace::Top => "top",
            TabsPlace::Bottom => "bottom",
            TabsPlace::Left => "left",
            TabsPlace::Right => "right",
        };
        let mode = if self.look.appearance == Appearance::Dark { "dark" } else { "light" };
        let mut parts = vec![format!("{} ({mode})", self.look.scheme), if self.glass { "glass" } else { "classic" }.to_string(), line(&["tabs", place])];
        match self.hide {
            TabsHide::Never => {}
            TabsHide::Auto => parts.push(line(&["on", "hover"])),
            TabsHide::Hidden => parts.push("hidden".to_string()),
        }
        parts.push(line(&["interface", &format!("{}%", (self.scale * 100.0).round())]));
        parts.push(if self.compact { "compact" } else { "comfortable" }.to_string());
        if let Some(edge) = self.rail {
            parts.push(line(&["rail", &edge.said()]));
        }
        parts.join(", ")
    }
}

/// The look the miniature wears and whether it is glass: the scheme that the window wears (its mode's own where it wears one the catalogue does not have), with the glass on it at the amount the
/// config says where the window really is glass, and as the window wears it without the glass where it is not. On Windows the picture is drawn on what the window really has behind it.
pub(super) fn look_of(worn: &Theme, style: InterfaceStyle, amount: GlassAmount, facts: Facts) -> (Theme, bool) {
    let scheme = schemes::find(worn.scheme).unwrap_or_else(|| schemes::default_for(worn.appearance));
    let plain = Theme::from_scheme(scheme);
    let glass = style.is_glass() && facts.supported && !facts.reduced;
    let behind = crate::backdrop::chosen(if glass { InterfaceStyle::Glass } else { InterfaceStyle::Classic }).backdrop();
    if glass {
        (plain.glassy_with(crate::glass_style::strength().moved(amount.0)).on(behind), true)
    } else {
        (super::style_cards::classic_look(plain, behind), false)
    }
}

/// The three tabs of the picture, in the order the window lists agents in: what asks the person first, then what works, then what is quiet (`Look::urgency`). They stand for how an agent can be, and
/// are no agent of the person's: the picture says how the window looks, and who is in it is the window's own.
pub(super) const STATES: [Look; 3] = [Look::Waiting, Look::Working, Look::Idle];

/// The ground round the pane, as left, top, right and foot: a window of a Mac lays its pane against the edge of the list with one gutter at the other sides, as the real one does
/// (`workspace/one_surface.rs`); the strip that is above or below the pane stands where the gutter is; a window of Windows keeps its cards on the ground all round.
pub(super) fn gutters(place: TabsPlace, windows: bool, gutter: f32) -> [f32; 4] {
    let against = if windows { gutter } else { 0.0 };
    match place {
        TabsPlace::Top => [gutter, 0.0, gutter, gutter],
        TabsPlace::Bottom => [gutter, gutter, gutter, 0.0],
        TabsPlace::Left => [against, gutter, gutter, gutter],
        TabsPlace::Right => [gutter, gutter, against, gutter],
    }
}

/// The ground round the pane for tabs in the condition `hide`: as `gutters` says where they stand in the layout; one gutter all round where they are hidden, for nothing stands beside the pane; and where
/// they come over the pane while the pointer is at their edge, the pane is cut at their edge, so that no ground stands between them and it, on a window of Windows as on a Mac.
pub(super) fn gutters_for(place: TabsPlace, hide: TabsHide, windows: bool, gutter: f32) -> [f32; 4] {
    match hide {
        TabsHide::Never => gutters(place, windows, gutter),
        TabsHide::Auto => gutters(place, false, gutter),
        TabsHide::Hidden => [gutter; 4],
    }
}

/// A line of words as a bar, one colour.
fn bar(width: f32, height: f32, colour: Hsla) -> Div {
    div().flex_none().w(px(width)).h(px(height)).rounded(px(height / 2.0)).bg(colour)
}

/// A dot.
fn dot(side: f32, colour: Hsla) -> Div {
    div().flex_none().w(px(side)).h(px(side)).rounded(px(side / 2.0)).bg(colour)
}

/// What a window of this look is filled with. The glass window is the system's glass tinted with the look, which the desktop shows through; the Classic one is the look's ground, solid (the grey of
/// Mica only where the window really shows it, which is a material that the environment forces).
pub(super) fn ground_of(look: &Theme) -> Hsla {
    if look.glass {
        let [r, g, b, a] = look.tint;
        gpui_kit::Rgba { r, g, b, a }.into()
    } else if look.backdrop == crate::backdrop::Backdrop::Mica {
        let level = f32::from(crate::glass_style::mica_typical(look.appearance == Appearance::Dark)) / 255.0;
        gpui_kit::Rgba { r: level, g: level, b: level, a: 1.0 }.into()
    } else {
        Hsla { a: 1.0, ..design::fill(look, Tone::Ground) }
    }
}

/// What the list of tabs is filled with: the glass's own fill, and nothing in Classic, where the list is the window's ground.
pub(super) fn side_fill(look: &Theme) -> Hsla {
    if look.glass { look.glass_fills.side } else { gpui_kit::transparent_black() }
}

/// What a tab says of how its agent stands, as a dot: the one that asks, the one that works, and nothing for the one that is quiet, in the colours the window's own marks have (`rail_ui::tone`).
fn state_dot(look: &Theme, state: Look, side: f32) -> Option<Div> {
    (state != Look::Idle).then(|| dot(side, crate::rail_ui::tone(state, look)))
}

/// What the three tabs of the picture are called: three jobs that an agent can be at, one for each state (`STATES`), short enough for a tab of the strip. They are words of the window, as the real tabs' are the
/// names of the sessions, and say nothing of the person's own.
fn names() -> [SharedString; 3] {
    [SharedString::from(tr!("Fix login").to_string()), SharedString::from(tr!("Add tests").to_string()), SharedString::from(tr!("Notes").to_string())]
}

/// A line of words at the picture's size: one line in `ink`, cut with a mark where the room is short, as the real tab cuts a name.
fn words(text: SharedString, size: f32, line: f32, ink: Hsla) -> Div {
    div().flex_1().min_w_0().truncate().text_size(px(size)).line_height(px(line)).text_color(ink).child(text)
}

/// The tabs: three rows down a list, or three tabs along a strip, the first one in front, and the one that `hovered` names under the pointer. The first asks, the second works and the third is quiet, so every
/// mark that a tab can say is there to see. The names are read in the ink the list's own are: the tab in front in the text colour, and the others, which are agents', in the dim one (`workspace::sidebar::title_ink`).
fn tabs(scene: &Scene, vertical: bool, hovered: Option<usize>) -> Div {
    let (look, s) = (&scene.look, scene.scale);
    let row = if scene.compact { ROW_COMPACT } else { ROW } * s;
    let names = names();
    let one = move |at: usize, state: Look| {
        let front = at == 0;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.0 * s))
            .px(px(5.0 * s))
            .h(px(row))
            .rounded(px(4.0 * s))
            .overflow_hidden()
            .when(front, |tab| tab.picked_pill(look))
            .when(!front && hovered == Some(at), |tab| tab.bg(controls::hover_fill(look)))
            .when(vertical, |tab| tab.w_full())
            .when(!vertical, |tab| tab.flex_1().min_w_0().max_w(px(TAB_MOST * s)))
            .child(dot(6.0 * s, if front { look.text_dim } else { look.text_faint }))
            .child(words(names[at].clone(), NAME * s, NAME_LINE * s, if front { look.text } else { look.text_dim }))
            .when(scene.says.words() && !vertical && state != Look::Idle, |tab| tab.child(bar(11.0 * s, 3.5 * s, crate::rail_ui::word_tone(state, look))))
            .when(scene.says.mark(), |tab| tab.children(state_dot(look, state, 4.5 * s)))
    };
    let tabs = STATES.into_iter().enumerate().map(|(at, state)| one(at, state));
    named(
        if vertical {
            div().flex().flex_col().gap(px(2.0 * s)).p(px(5.0 * s)).children(tabs)
        } else {
            div().flex().items_center().w_full().gap(px(3.0 * s)).px(px(6.0 * s)).children(tabs)
        },
        || "miniature-tabs".to_string(),
    )
}

/// The parts of the Thread at 100 per cent, in points: the ground round it and the gap between its parts, the head, the field at the foot, and the question (its ground, its line of words, the gap under the
/// line and a row of answers). What the Thread must always show is made of these, so that the drawing and the room it asks for (`mod tests`) are the same numbers.
const THREAD_PAD: f32 = 7.0;
const THREAD_GAP: f32 = 5.0;
const THREAD_HEAD: f32 = NAME_LINE;
/// How big the dot is that says in the head that the agent asks.
const HEAD_DOT: f32 = 5.0;
const THREAD_FIELD: f32 = 15.0;
const ASK_PAD: f32 = 4.0;
const ASK_LINE: f32 = 4.0;
const ASK_GAP: f32 = 3.5;
const ASK_ANSWER: f32 = 9.0;

/// How far the Thread of the picture grows with the interface. The window of the picture keeps its size while the interface grows, so a Thread that grew with it all the way would push the question that
/// it asks out of the pane, and the question is what the Thread is there to show.
const THREAD_MOST: f32 = 1.2;

/// What the Thread is drawn at for a size of the interface: that size, as far as `THREAD_MOST`.
fn thread_scale(scale: f32) -> f32 {
    scale.min(THREAD_MOST)
}

/// The lines of what the agent said, at 100 per cent: how wide each is, how tall, and the gap between them. A line is drawn whole or not at all (`said_lines`).
const SAID_WIDTHS: [f32; 2] = [120.0, 84.0];
const SAID_LINE: f32 = 4.0;
const SAID_GAP: f32 = 3.5;

/// How tall the pane is, in real points, for the tabs at `place` in the condition `hide` and an interface at `scale`: the window less the strip of the tabs where it stands above or below the pane (a strip that is
/// hidden leaves its room to the pane, and one that comes over it cuts the pane at its edge), and less the ground round it.
fn pane_height(place: TabsPlace, hide: TabsHide, windows: bool, scale: f32) -> f32 {
    let [_, top, _, foot] = gutters_for(place, hide, windows, GUTTER * scale);
    let strip = if matches!(place, TabsPlace::Top | TabsPlace::Bottom) && hide != TabsHide::Hidden { STRIP * scale } else { 0.0 };
    WINDOW_HEIGHT - strip - top - foot
}

/// The room the Thread needs at `s` for what it must always show: its ground, its head, its question, the field at the foot and the three gaps between them. What the agent said takes what is left.
fn thread_needs(s: f32) -> f32 {
    (2.0 * THREAD_PAD + THREAD_HEAD + 2.0 * ASK_PAD + ASK_LINE + ASK_GAP + ASK_ANSWER + THREAD_FIELD + 3.0 * THREAD_GAP) * s
}

/// How tall `lines` lines of what the agent said are at `s`, with the gaps between them.
fn said_height(lines: usize, s: f32) -> f32 {
    match lines {
        0 => 0.0,
        n => (n as f32 * SAID_LINE + (n - 1) as f32 * SAID_GAP) * s,
    }
}

/// How many lines of what the agent said the pane has room for, as far as the picture has lines: the room that is left once the head, the question and the field have theirs. A line that the room
/// cuts through is a sliver at the edge of the pane and says nothing, so a line is drawn whole or not at all.
fn said_lines(place: TabsPlace, hide: TabsHide, windows: bool, scale: f32) -> usize {
    let s = thread_scale(scale);
    let room = pane_height(place, hide, windows, scale) - thread_needs(s);
    (0..=SAID_WIDTHS.len()).rev().find(|lines| said_height(*lines, s) <= room + 0.01).unwrap_or(0)
}

/// The question that an agent that waits has put to the person, as the Thread shows it: a card with the line of the question and two answers, the first of them filled as the primary button of the window
/// is. The card is a box of the Thread (`Tone::Card`, with its edge), so it is seen on a window of every look, which a bubble of the panel's tone was not.
fn ask(look: &Theme, s: f32) -> Div {
    let answer = |wide: f32, first: bool| {
        div()
            .flex_none()
            .w(px(wide * s))
            .h(px(ASK_ANSWER * s))
            .rounded(px(4.0 * s))
            .when(first, |answer| answer.bg(design::primary(look).fill))
            .when(!first, |answer| answer.tone(look, Tone::Well).edged(design::edge(look, Tone::Well)))
    };
    named(
        div()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(ASK_GAP * s))
            .p(px(ASK_PAD * s))
            .rounded(px(5.0 * s))
            .tone(look, Tone::Card)
            .edged(design::edge(look, Tone::Card))
            .child(bar(96.0 * s, ASK_LINE * s, look.text_dim))
            .child(div().flex().gap(px(4.0 * s)).child(answer(30.0, true)).child(answer(24.0, false))),
        || "miniature-ask".to_string(),
    )
}

/// The Thread in the pane: its head, which is the name of the tab in front, with the mark of an agent that asks, what the agent said, the question it asks, and the field to write in at the foot. What does not fit is dropped from the end of
/// what the agent said, whole lines at a time (`said_lines`), and never from the question.
fn thread(scene: &Scene) -> Div {
    let look = &scene.look;
    let s = thread_scale(scene.scale);
    let name = div().min_w_0().truncate().text_size(px(NAME * s)).line_height(px(THREAD_HEAD * s)).text_color(look.text).child(names()[0].clone());
    let head = div().flex_none().flex().items_center().gap(px(4.0 * s)).child(name).children(state_dot(look, Look::Waiting, HEAD_DOT * s));
    let lines = said_lines(scene.place, scene.hide, scene.windows, scene.scale);
    let said = div()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(SAID_GAP * s))
        .children(SAID_WIDTHS.iter().take(lines).map(|wide| bar(wide * s, SAID_LINE * s, look.text_faint)));
    let field = div()
        .flex_none()
        .w_full()
        .h(px(THREAD_FIELD * s))
        .px(px(6.0 * s))
        .rounded(px(6.0 * s))
        .tone(look, Tone::Well)
        .edged(design::edge(look, Tone::Well))
        .flex()
        .items_center()
        .justify_between()
        .child(bar(40.0 * s, 4.0 * s, look.text_faint))
        .child(dot(7.0 * s, look.text_dim));
    div()
        .size_full()
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(THREAD_GAP * s))
        .p(px(THREAD_PAD * s))
        .child(div().flex_1().min_h_0().overflow_hidden().flex().flex_col().gap(px(THREAD_GAP * s)).child(head).child(said).child(ask(look, s)))
        .child(named(field, || "miniature-field".to_string()))
}

/// The rail as the picture draws it: whether it is on, which edge of the desktop it stands at, and how far down that edge. What the file says of the first and what the window knows of the other two
/// (`SettingsView::set_rail_place`): the place along the edge is the window's own and is no setting, and the edge is the file's until the rail is dragged across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Edge {
    pub(super) show: RailShow,
    pub(super) side: RailSide,
    /// From 0 at the top of the free part of the desktop to 1 at the bottom (`rail::MIDDLE` is half way).
    pub(super) at: f32,
}

impl Edge {
    /// The rail of a config, at the place the window told (`None` before it has: the edge the file names, the middle of it).
    pub(super) fn of(config: &config::Config, told: Option<(RailSide, f64)>) -> Edge {
        let (side, at) = told.unwrap_or((config.rail.side, crate::rail::MIDDLE));
        Edge { show: config.rail.show, side, at: at.clamp(0.0, 1.0) as f32 }
    }

    /// What the picture is, in the dump that scripts read.
    pub(super) fn said(&self) -> String {
        let show = match self.show {
            RailShow::Auto => line(&["when", "behind"]),
            RailShow::Always => "always".to_string(),
            RailShow::Never => "off".to_string(),
        };
        let side = if self.side == RailSide::Left { "left" } else { "right" };
        [show, line(&[side, "edge"]), line(&[&format!("{:.0}%", self.at * 100.0), "down"])].join(", ")
    }
}

/// How much of its real size the rail is drawn at: a pill 52 points wide would be most of the margin of desktop that the window leaves.
const RAIL_SCALE: f32 = 0.6;

/// Where the middle of the rail is, from the top of the picture, for a place along the edge: the same maths as the window's own (`rail::middle_of`), at the size the rail is drawn at. The rail
/// keeps `rail::EDGE` from the ends of the edge, so a place of 0 and a place of 1 are each as far from the top and the foot as that.
pub(super) fn rail_middle(at: f32, tiles: usize) -> f32 {
    let half = rail_height(tiles) / 2.0;
    let margin = crate::rail::EDGE as f32 * RAIL_SCALE;
    let (top, bottom) = (margin + half, HEIGHT - margin - half);
    top + (bottom - top).max(0.0) * at.clamp(0.0, 1.0)
}

/// How tall the pill is for a number of tiles: the pill's own padding, the tiles and what lies between them.
fn rail_height(tiles: usize) -> f32 {
    let tiles = tiles.max(1) as f32;
    (2.0 * crate::rail::PILL_PAD as f32 + tiles * crate::rail::TILE as f32 + (tiles - 1.0) * crate::rail::DOT_GAP as f32) * RAIL_SCALE
}

/// The rail at the edge of the desktop: a pill of three tiles that stand for how an agent can be (asking, working, quiet), at the edge and the height the window has it. Where the rail is off it is
/// the same pill dimmed with no mark on it, so that where it would stand is still seen and nothing on it asks for anything. It is a picture: it takes no press and moves for nothing.
fn rail(scene: &Scene, edge: Edge) -> Div {
    let look = &scene.look;
    let k = RAIL_SCALE;
    let (width, tile) = (crate::rail::PILL_WIDTH as f32 * k, crate::rail::TILE as f32 * k);
    let on = edge.show != RailShow::Never;
    let height = rail_height(STATES.len());
    let top = rail_middle(edge.at, STATES.len()) - height / 2.0;
    let tiles = STATES.into_iter().map(|state| {
        div()
            .relative()
            .flex_none()
            .w(px(tile))
            .h(px(tile))
            .rounded(px(tile * 0.3))
            .tone(look, Tone::Sunken)
            .flex()
            .items_center()
            .justify_center()
            .child(dot(tile * 0.4, look.text_faint))
            .when(on, |tile_box| tile_box.children(state_dot(look, state, 6.0 * k).map(|mark| div().absolute().right(px(-1.5)).bottom(px(-1.5)).child(mark))))
    });
    let pill = div()
        .absolute()
        .top(px(top))
        .w(px(width))
        .h(px(height))
        .rounded(px(width / 2.0))
        .tone(look, Tone::Floating)
        .edged(design::edge(look, Tone::Floating))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(crate::rail::DOT_GAP as f32 * k))
        .children(tiles)
        .when(!on, |pill| pill.opacity(0.4));
    let inset = crate::rail::EDGE as f32 * k * 0.5;
    let pill = match edge.side {
        RailSide::Left => pill.left(px(inset)),
        RailSide::Right => pill.right(px(inset)),
    };
    named(pill, || "miniature-rail".to_string())
}

/// The list as it stands while the pointer is at the edge of a window whose list hides (`On hover`): over the pane, with the card's line at the edge where the pane begins and the shadow that a floating thing casts
/// (`workspace/sidebar_hide.rs`). It is the same column as the list in the layout, so it is the same drawing (`tabs`); the shadow is cast beside it and not under it, as the window casts it, so that the glass is
/// not darkened under the list.
fn drawer(scene: &Scene, hovered: Option<usize>) -> Div {
    let (look, s) = (&scene.look, scene.scale);
    let at_right = scene.place == TabsPlace::Right;
    let column = div().flex_none().w(px(LIST * s)).max_w(relative(LIST_MOST)).h_full().bg(side_fill(look)).child(tabs(scene, true, hovered));
    // Where the shadow falls, cut at the edge of the column: the box that casts it stands a hair past the edge, so that its shadow reaches into the cut.
    let caster = div().absolute().top_0().h_full().w(px(CAST * s)).shadow(design::shadow(look, Tone::Floating));
    let caster = if at_right { caster.left(px(CAST * s - 1.0)) } else { caster.left(px(1.0 - CAST * s)) };
    // The line every card has, in the first point of what is beside the list; a Light look of the Glass has none (`Workspace::card_has_outline`).
    let line = (!(scene.glass && look.appearance == Appearance::Light)).then(|| {
        let line = div().absolute().top_0().w(px(1.0)).h_full().bg(design::card_line(look));
        if at_right { line.left(px(CAST * s - 1.0)) } else { line.left_0() }
    });
    let beside = div().flex_none().relative().w(px(CAST * s)).h_full().overflow_hidden().child(caster).children(line);
    // The column and what is beside it, in the order of the edge they stand at: the shadow is toward the pane. They stand in a row of the window's whole width, because the cap of the column
    // is a share of that width, and a share of a width that depends on its own content collapses to nothing.
    let row = div().absolute().top_0().bottom_0().left_0().right_0().flex().when(at_right, |row| row.justify_end());
    named(if at_right { row.child(beside).child(column) } else { row.child(column).child(beside) }, || "miniature-drawer".to_string())
}

/// The strip as it stands while the pointer is at the edge of a window whose tabs hide (`On hover`): the row of the strip over the top (or the foot) of the pane, on the window's own ground, and the fade of the window's
/// scrim past it (`workspace/fullscreen_host.rs`), with no line and no shadow of its own.
fn strip_over(scene: &Scene, hovered: Option<usize>) -> Div {
    let (look, s) = (&scene.look, scene.scale);
    let at_foot = scene.place == TabsPlace::Bottom;
    let ground = ground_of(look);
    let row = div().flex_none().w_full().h(px(STRIP * s)).flex().items_center().child(tabs(scene, false, hovered));
    let angle = if at_foot { 0.0 } else { 180.0 };
    let fade = div().flex_none().w_full().h(px(FADE * s)).bg(linear_gradient(angle, linear_color_stop(ground, 0.0), linear_color_stop(ground.opacity(0.0), 1.0)));
    let over = div().absolute().left_0().right_0().flex().flex_col();
    named(if at_foot { over.bottom_0().child(fade).child(row) } else { over.top_0().child(row).child(fade) }, || "miniature-drawer".to_string())
}

/// The mark at the edge of a hidden list: a tab out of sight asks for the person, and the thin bar in the colour of a waiting dot says so (`Workspace::render_hide_mark`).
fn hide_mark(scene: &Scene) -> Div {
    let (look, s) = (&scene.look, scene.scale);
    let mark = div().absolute().top(px(MARK_TOP * s)).w(px(MARK_W * s)).h(px(MARK_H * s)).rounded(px(MARK_W * s / 2.0)).bg(crate::rail_ui::tone(Look::Waiting, look));
    named(if scene.place == TabsPlace::Right { mark.right(px(1.5 * s)) } else { mark.left(px(1.5 * s)) }, || "miniature-mark".to_string())
}

/// The window: the tabs where the config puts them, and the pane with the Thread in it. Where the tabs hide they are out of the layout and the pane has their room: what `On hover` shows is the moment that the
/// tabs come over the pane, and what `Hidden` shows is the window at rest, with the mark of a list that has a tab asking at its edge.
fn window(scene: &Scene) -> Div {
    let (look, s) = (&scene.look, scene.scale);
    let vertical = matches!(scene.place, TabsPlace::Left | TabsPlace::Right);
    let (coming, hides) = (scene.hide == TabsHide::Auto, scene.hide.hides());
    // At the moment of `On hover` the pointer is on the second tab, as it is on the one it came to.
    let hovered = coming.then_some(1);
    // What stands in the layout where the tabs are: the tabs themselves, or, where they come over the pane, the room they take.
    let in_layout = |drawn: bool| {
        if vertical {
            div().flex_none().w(px(LIST * s)).max_w(relative(LIST_MOST)).h_full().when(drawn, |list| list.bg(side_fill(look)).child(tabs(scene, true, hovered)))
        } else {
            div().flex_none().w_full().h(px(STRIP * s)).when(drawn, |strip| strip.flex().items_center().child(tabs(scene, false, hovered)))
        }
    };
    let [left, top, right, foot] = gutters_for(scene.place, scene.hide, scene.windows, GUTTER * s);
    let pane = div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .rounded(px(PANE_CORNER * s))
        // A pane that the tabs come over is cut at their edge: it is square there.
        .when(coming, |pane| match scene.place {
            TabsPlace::Left => pane.rounded_l(px(0.0)),
            TabsPlace::Right => pane.rounded_r(px(0.0)),
            TabsPlace::Top => pane.rounded_t(px(0.0)),
            TabsPlace::Bottom => pane.rounded_b(px(0.0)),
        })
        .bg(look.card)
        .child(thread(scene));
    let room = div().flex_1().min_w_0().min_h_0().flex().pl(px(left)).pt(px(top)).pr(px(right)).pb(px(foot)).child(pane);
    let inner = if scene.hide == TabsHide::Hidden {
        div().size_full().flex().child(room)
    } else {
        let tabs_part = in_layout(!hides);
        match scene.place {
            TabsPlace::Top => div().size_full().flex().flex_col().child(tabs_part).child(room),
            TabsPlace::Bottom => div().size_full().flex().flex_col().child(room).child(tabs_part),
            TabsPlace::Left => div().size_full().flex().child(tabs_part).child(room),
            TabsPlace::Right => div().size_full().flex().child(room).child(tabs_part),
        }
    };
    let over = match (scene.hide, vertical) {
        (TabsHide::Auto, true) => Some(drawer(scene, hovered)),
        (TabsHide::Auto, false) => Some(strip_over(scene, hovered)),
        (TabsHide::Hidden, true) => Some(hide_mark(scene)),
        _ => None,
    };
    named(
        div()
            .relative()
            .flex_none()
            .w(relative(WINDOW_SHARE))
            .max_w(px(WINDOW_WIDEST))
            .h(px(WINDOW_HEIGHT))
            .rounded(px(WINDOW_CORNER))
            .overflow_hidden()
            .bg(ground_of(look))
            .shadow(design::shadow_in(look.appearance == Appearance::Dark, Tone::Floating))
            .edged(design::edge(look, Tone::Ground))
            .child(inner)
            .children(over),
        || "miniature-window".to_string(),
    )
}

/// The picture: the desktop, and the window on it.
pub(super) fn picture(scene: &Scene) -> Div {
    let [from, to] = DESKTOP.map(|hex| Hsla::from(gpui_kit::rgb(hex)));
    let desktop = div()
        .relative()
        .flex_none()
        .w_full()
        .h(px(HEIGHT))
        .overflow_hidden()
        .shaped(Form::Panel)
        .bg(linear_gradient(135.0, linear_color_stop(from, 0.0), linear_color_stop(to, 1.0)))
        .flex()
        .items_center()
        .justify_center()
        .child(window(scene))
        .children(scene.rail.map(|edge| rail(scene, edge)));
    named(desktop, || "miniature".to_string())
}

impl SettingsView {
    /// The miniature as a card of the page, over the rows that choose what it shows. Where the system takes the Glass away from the window (or this computer has none) the line under it says so, in the
    /// words of the system: the picture is drawn as the window is, and a person who chose Glass is told why it is not.
    pub(super) fn appearance_scene(&self) -> Item {
        let scene = Scene::of(&self.config, &self.theme, Facts::here());
        let plan = super::style_cards::plan(glass_supported(), crate::access::reduce_transparency(), windows_here());
        let theme = self.theme;
        let note = plan.caption(self.config.interface_style.is_glass()).map(|words| {
            named(
                div().w_full().px(crate::scale::px(controls::XS)).text_size(crate::scale::px(12.0)).line_height(crate::scale::px(16.0)).text_color(theme.text_dim).child(words),
                || "style-note".to_string(),
            )
        });
        let body = div().w_full().flex().flex_col().gap(crate::scale::px(controls::SM)).child(picture(&scene)).children(note);
        Item::Card { label: "", #[cfg(test)] words: "", body: body.into_any_element() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    const SOLID: Facts = Facts { supported: true, reduced: false, windows: false };
    const HIDES: [TabsHide; 3] = [TabsHide::Never, TabsHide::Auto, TabsHide::Hidden];

    fn dark() -> Theme {
        Theme::from_scheme(schemes::default_for(Appearance::Dark))
    }

    #[test]
    fn the_window_is_glass_only_where_it_is_asked_for_and_can_be_and_nothing_asks_for_less() {
        let glass = Config { interface_style: InterfaceStyle::Glass, ..Config::default() };
        let classic = Config { interface_style: InterfaceStyle::Classic, ..Config::default() };
        assert!(Scene::of(&glass, &dark(), SOLID).glass);
        assert!(!Scene::of(&classic, &dark(), SOLID).glass, "Classic asks for no glass");
        assert!(!Scene::of(&glass, &dark(), Facts { reduced: true, ..SOLID }).glass, "Reduce transparency makes the window solid whatever the file says");
        assert!(!Scene::of(&glass, &dark(), Facts { supported: false, ..SOLID }).glass, "a computer that cannot see through a window has none");
        for facts in [SOLID, Facts { reduced: true, ..SOLID }, Facts { supported: false, ..SOLID }] {
            let scene = Scene::of(&glass, &dark(), facts);
            assert_eq!(scene.look.glass, scene.glass, "the look that is drawn is the glass exactly where the scene says it is glass");
        }
    }

    #[test]
    fn the_scene_follows_where_the_tabs_stand_and_the_size_of_the_interface() {
        let mut config = Config::default();
        config.ui_scale = config::UiScale(120);
        assert!((Scene::of(&config, &dark(), SOLID).scale - 1.2).abs() < 1e-6);
        for place in TabsPlace::ALL {
            let mut config = Config::default();
            config.tabs = place.layout();
            match place {
                TabsPlace::Top => config.strip_at = config::StripAt::Top,
                TabsPlace::Bottom => config.strip_at = config::StripAt::Bottom,
                TabsPlace::Left => config.tabs_side = config::TabsSide::Left,
                TabsPlace::Right => config.tabs_side = config::TabsSide::Right,
            }
            assert_eq!(Scene::of(&config, &dark(), SOLID).place, place);
        }
    }

    #[test]
    fn the_theme_the_window_wears_is_the_look_of_the_scene_and_a_look_the_catalogue_lacks_falls_to_its_mode() {
        for scheme in schemes::all() {
            let worn = Theme::from_scheme(scheme);
            for style in [InterfaceStyle::Glass, InterfaceStyle::Classic] {
                let (look, _) = look_of(&worn, style, GlassAmount(0), SOLID);
                assert_eq!(look.scheme, scheme.id, "{}", scheme.name);
                assert_eq!(look.appearance, scheme.family, "{}", scheme.name);
            }
        }
        let mut stray = Theme::new(Appearance::Light);
        stray.scheme = "no-such-look";
        assert_eq!(look_of(&stray, InterfaceStyle::Classic, GlassAmount(0), SOLID).0.scheme, schemes::default_for(Appearance::Light).id);
    }

    #[test]
    fn a_step_up_of_the_glass_lets_more_of_the_desktop_through_and_a_step_down_less() {
        let worn = dark();
        let mut last = f32::MAX;
        for steps in GlassAmount::LEAST..=GlassAmount::MOST {
            let (look, glass) = look_of(&worn, InterfaceStyle::Glass, GlassAmount(steps), SOLID);
            assert!(glass);
            assert!(look.card.a < last, "step {steps}: the pane is more see-through than the step below it");
            last = look.card.a;
        }
    }

    #[test]
    fn the_classic_window_is_the_scheme_as_it_is_and_its_ground_is_solid() {
        for scheme in schemes::all() {
            let worn = Theme::from_scheme(scheme);
            let (look, glass) = look_of(&worn, InterfaceStyle::Classic, GlassAmount(0), SOLID);
            assert!(!glass && !look.glass, "{}", scheme.name);
            assert_eq!(look, worn, "{}: Classic is the scheme as it is", scheme.name);
            assert_eq!(ground_of(&look).a, 1.0, "{}: and its ground lets nothing through", scheme.name);
            assert_eq!(side_fill(&look).a, 0.0, "{}: the list of Classic is the window's ground", scheme.name);
        }
    }

    #[test]
    fn the_pane_stands_against_the_list_on_a_mac_and_keeps_the_ground_all_round_on_windows() {
        for place in TabsPlace::ALL {
            let [left, top, right, foot] = gutters(place, false, 5.0);
            // The side where the tabs are has no gutter at all on a Mac: the tabs are there, and the pane touches the list.
            let none = [left, top, right, foot].iter().filter(|side| **side == 0.0).count();
            assert_eq!(none, 1, "{place:?}: one side only touches what holds the tabs");
            match place {
                TabsPlace::Top => assert_eq!(top, 0.0),
                TabsPlace::Bottom => assert_eq!(foot, 0.0),
                TabsPlace::Left => assert_eq!(left, 0.0),
                TabsPlace::Right => assert_eq!(right, 0.0),
            }
        }
        for place in [TabsPlace::Left, TabsPlace::Right] {
            assert!(gutters(place, true, 5.0).iter().all(|side| *side == 5.0), "{place:?}: Windows keeps the ground all round");
        }
    }

    #[test]
    fn the_tabs_of_the_picture_are_in_the_order_the_window_lists_agents_in() {
        let urgency: Vec<u8> = STATES.iter().map(|look| look.urgency()).collect();
        assert!(urgency.windows(2).all(|pair| pair[0] <= pair[1]), "what asks stands first: {urgency:?}");
        assert_eq!(STATES.iter().filter(|look| **look == Look::Waiting).count(), 1, "one tab asks");
        assert!(STATES.contains(&Look::Idle), "and one is quiet, so that the two are seen side by side");
    }

    #[test]
    fn the_question_of_the_thread_has_room_in_the_pane_at_every_size_of_the_interface_and_every_place_of_the_tabs() {
        for percent in (config::UiScale::LEAST..=config::UiScale::MOST).step_by(config::UiScale::STEP as usize) {
            let scale = percent as f32 / config::UiScale::WHOLE as f32;
            for place in TabsPlace::ALL {
                for (hide, windows) in HIDES.into_iter().flat_map(|hide| [(hide, false), (hide, true)]) {
                    let (room, needs) = (pane_height(place, hide, windows, scale), thread_needs(thread_scale(scale)));
                    assert!(needs <= room, "{percent}%, tabs {place:?} {hide:?}, windows {windows}: the Thread needs {needs} points and the pane has {room}");
                }
            }
        }
    }

    #[test]
    fn what_the_agent_said_is_drawn_in_whole_lines_and_every_line_that_fits_is_drawn() {
        for percent in (config::UiScale::LEAST..=config::UiScale::MOST).step_by(config::UiScale::STEP as usize) {
            let scale = percent as f32 / config::UiScale::WHOLE as f32;
            let s = thread_scale(scale);
            for place in TabsPlace::ALL {
                for (hide, windows) in HIDES.into_iter().flat_map(|hide| [(hide, false), (hide, true)]) {
                    let room = pane_height(place, hide, windows, scale) - thread_needs(s);
                    let lines = said_lines(place, hide, windows, scale);
                    assert!(said_height(lines, s) <= room + 0.01, "{percent}%, tabs {place:?} {hide:?}, windows {windows}: {lines} lines take {} points of the {room} that are left", said_height(lines, s));
                    assert!(lines == SAID_WIDTHS.len() || said_height(lines + 1, s) > room + 0.01, "{percent}%, tabs {place:?} {hide:?}, windows {windows}: another line would have fitted in {room} points");
                }
            }
        }
        // A window of the size that the interface starts at has room for both lines with the tabs at the top and the foot alike.
        assert_eq!(said_lines(TabsPlace::Top, TabsHide::Never, false, 1.0), SAID_WIDTHS.len());
        assert_eq!(said_lines(TabsPlace::Bottom, TabsHide::Never, false, 1.0), SAID_WIDTHS.len());
    }

    #[test]
    fn the_rail_stands_at_its_ends_and_in_the_middle_and_never_leaves_the_picture() {
        let tiles = STATES.len();
        let (first, last, middle) = (rail_middle(0.0, tiles), rail_middle(1.0, tiles), rail_middle(crate::rail::MIDDLE as f32, tiles));
        let half = rail_height(tiles) / 2.0;
        assert!(first - half >= 0.0 && last + half <= HEIGHT, "the pill stays inside the picture: {first} {last}");
        assert!(first < middle && middle < last);
        assert!((middle - HEIGHT / 2.0).abs() < 0.01, "the middle is the middle of the picture: {middle}");
        // A place that is out of range is kept at an end, as the window keeps the rail.
        assert_eq!(rail_middle(-3.0, tiles), first);
        assert_eq!(rail_middle(9.0, tiles), last);
        // The places are in the order of the window's: further down is a bigger number.
        let places: Vec<f32> = (0..=8).map(|step| rail_middle(step as f32 / 8.0, tiles)).collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{places:?}");
    }

    #[test]
    fn the_rail_is_where_the_window_says_and_in_the_middle_of_the_files_edge_before_it_has_said() {
        let mut config = Config::default();
        config.rail.side = RailSide::Left;
        let unsaid = Edge::of(&config, None);
        assert_eq!((unsaid.side, unsaid.at), (RailSide::Left, crate::rail::MIDDLE as f32));
        // What the window says wins: the rail may have been dragged to the other edge, and along it.
        let told = Edge::of(&config, Some((RailSide::Right, 0.25)));
        assert_eq!((told.side, told.at), (RailSide::Right, 0.25));
        // A place that is out of range is the end of the edge, and the file's own word on whether the rail is on is kept.
        config.rail.show = RailShow::Never;
        let beyond = Edge::of(&config, Some((RailSide::Left, 4.0)));
        assert_eq!((beyond.at, beyond.show), (1.0, RailShow::Never));
    }

    #[test]
    fn the_dump_says_where_the_tabs_hide_and_says_nothing_where_they_do_not() {
        for (hide, said) in [(TabsHide::Never, None), (TabsHide::Auto, Some(", on hover, ")), (TabsHide::Hidden, Some(", hidden, "))] {
            let config = Config { tabs_hide: hide, ..Config::default() };
            let now = Scene::of(&config, &dark(), SOLID).said();
            assert_eq!(Scene::of(&config, &dark(), SOLID).hide, hide);
            match said {
                Some(said) => assert!(now.contains(&format!(", tabs top{said}interface ")), "{hide:?}: {now}"),
                None => assert!(now.contains(", tabs top, interface ") && !now.contains("hover") && !now.contains("hidden"), "{hide:?}: {now}"),
            }
        }
    }

    #[test]
    fn the_pane_has_the_room_of_tabs_that_are_not_in_the_layout_and_is_cut_where_they_come_over_it() {
        for place in TabsPlace::ALL {
            for windows in [false, true] {
                let gutter = 5.0;
                // Hidden: nothing stands beside the pane, so the ground is the same all round.
                assert!(gutters_for(place, TabsHide::Hidden, windows, gutter).iter().all(|side| *side == gutter), "{place:?}");
                // On hover: the pane is cut at the edge of what comes over it, with no ground between them, on a Mac and on Windows alike.
                let cut = gutters_for(place, TabsHide::Auto, windows, gutter).iter().filter(|side| **side == 0.0).count();
                assert_eq!(cut, 1, "{place:?} windows {windows}");
                // Always: as the layout has it.
                assert_eq!(gutters_for(place, TabsHide::Never, windows, gutter), gutters(place, windows, gutter), "{place:?}");
            }
        }
        for place in [TabsPlace::Top, TabsPlace::Bottom] {
            let (shown, hidden) = (pane_height(place, TabsHide::Never, false, 1.0), pane_height(place, TabsHide::Hidden, false, 1.0));
            assert!((hidden - shown - (STRIP - GUTTER)).abs() < 0.01, "{place:?}: a strip that is hidden leaves its row to the pane, less the gutter that now stands where it was: {shown} against {hidden}");
            assert_eq!(pane_height(place, TabsHide::Auto, false, 1.0), shown, "{place:?}: the pane is cut at the strip that comes over it and is no taller");
        }
    }

    #[test]
    fn the_tabs_have_three_different_names_in_each_language_and_the_words_are_the_window_s() {
        for lang in [crate::i18n::Lang::En, crate::i18n::Lang::Ru] {
            let _speaking = crate::testkit::i18n::forced::speak(lang);
            let names = names();
            assert!(names.iter().all(|name| !name.trim().is_empty()), "{lang:?}: {names:?}");
            assert!(names[0] != names[1] && names[1] != names[2] && names[0] != names[2], "{lang:?}: {names:?}");
        }
        let english = names();
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        assert!(names().iter().zip(english.iter()).all(|(russian, english)| russian != english), "every name has its Russian");
    }

    #[test]
    fn only_a_scene_that_is_given_a_rail_has_one() {
        let config = Config::default();
        let plain = Scene::of(&config, &dark(), SOLID);
        assert!(plain.rail.is_none() && !plain.said().contains("rail"));
        let edge = Edge::of(&config, Some((RailSide::Left, 0.0)));
        let with = plain.with_rail(edge);
        assert_eq!(with.rail, Some(edge));
        assert!(with.said().ends_with(", rail when behind, left edge, 0% down"), "{}", with.said());
    }
}
