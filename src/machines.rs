//! The computers whose shells the window shows: this Mac, and any others
//! reached over ssh. Each is one chip in the bar; the one in front says whose
//! tabs are below it.

use crate::assets;
use crate::theme::Theme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, App, ClickEvent, Context, Entity, EventEmitter, Hsla,
    InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, div, px, svg,
};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// ssh is being asked to reach the machine.
    Connecting,
    Ready,
    /// It could not be reached; the window says why.
    Failed,
}

#[derive(Clone, Debug)]
pub struct Chip {
    pub name: SharedString,
    /// What ssh is told to connect to; `None` for this Mac.
    pub host: Option<SharedString>,
    pub status: Status,
    /// How many panes rang, or finished, while nobody was looking.
    pub attention: usize,
}

impl Chip {
    pub fn is_remote(&self) -> bool {
        self.host.is_some()
    }
}

/// A machine the config knows, whether or not it is open.
#[derive(Clone, Debug)]
pub struct Known {
    pub name: SharedString,
    pub host: SharedString,
}

pub enum MachinesEvent {
    /// The chip at this position was picked.
    Selected(usize),
    /// The chip at this position was closed: the connection ends, the
    /// programs on that machine carry on.
    Closed(usize),
    /// The list of machines was asked for.
    Browse,
}

impl EventEmitter<MachinesEvent> for Machines {}

pub struct Machines {
    pub chips: Vec<Chip>,
    pub active: usize,
    /// Every machine of the config, open or not.
    pub known: Vec<Known>,
}

impl Machines {
    pub fn new(this_mac: String, known: Vec<Known>) -> Self {
        Machines {
            chips: vec![Chip {
                name: SharedString::from(this_mac),
                host: None,
                status: Status::Ready,
                attention: 0,
            }],
            active: 0,
            known,
        }
    }

    pub fn position(&self, name: &str) -> Option<usize> {
        self.chips.iter().position(|chip| chip.name.as_ref() == name)
    }

    /// The config names other machines than it did.
    pub fn set_known(&mut self, known: Vec<Known>, cx: &mut Context<Self>) {
        self.known = known;
        cx.notify();
    }

    /// The machines that could be opened and are not.
    pub fn unopened(&self) -> impl Iterator<Item = &Known> {
        self.known
            .iter()
            .filter(|known| self.position(known.name.as_ref()).is_none())
    }

    pub fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.chips.len() {
            cx.emit(MachinesEvent::Selected(ix));
        }
    }

    pub fn close(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.chips.len() && self.chips[ix].is_remote() {
            cx.emit(MachinesEvent::Closed(ix));
        }
    }

    pub fn browse(&mut self, cx: &mut Context<Self>) {
        cx.emit(MachinesEvent::Browse);
    }

    pub fn set_status(&mut self, name: &str, status: Status, cx: &mut Context<Self>) {
        if let Some(chip) = self.chips.iter_mut().find(|chip| chip.name.as_ref() == name)
            && chip.status != status {
                chip.status = status;
                cx.notify();
            }
    }

    pub fn set_attention(&mut self, name: &str, attention: usize, cx: &mut Context<Self>) {
        if let Some(chip) = self.chips.iter_mut().find(|chip| chip.name.as_ref() == name)
            && chip.attention != attention {
                chip.attention = attention;
                cx.notify();
            }
    }

    /// How many panes, on every machine, are asking for a look.
    pub fn waiting(&self) -> usize {
        self.chips.iter().map(|chip| chip.attention).sum()
    }

    pub fn push(&mut self, chip: Chip, cx: &mut Context<Self>) -> usize {
        self.chips.push(chip);
        cx.notify();
        self.chips.len() - 1
    }

    pub fn remove(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix == 0 || ix >= self.chips.len() {
            return;
        }
        self.chips.remove(ix);
        if self.active > ix {
            self.active -= 1;
        } else if self.active == ix {
            self.active = 0;
        }
        cx.notify();
    }

    pub fn set_active(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.chips.len() && self.active != ix {
            self.active = ix;
            cx.notify();
        }
    }

    /// One line per machine, for tests.
    pub fn describe(&self) -> String {
        let mut out = String::new();
        for (ix, chip) in self.chips.iter().enumerate() {
            out.push_str(&format!(
                "{} machine {}{}{}{}\n",
                if ix == self.active { ">" } else { " " },
                chip.name,
                match chip.status {
                    Status::Ready => "",
                    Status::Connecting => " [connecting]",
                    Status::Failed => " [failed]",
                },
                if chip.attention > 0 { " [attention]" } else { "" },
                chip.host
                    .as_ref()
                    .map(|host| format!(" ({host})"))
                    .unwrap_or_default(),
            ));
        }
        out
    }
}

/// What this Mac calls itself.
pub fn this_mac() -> String {
    let mut buffer = [0u8; 256];
    // SAFETY: the buffer is valid for the length given.
    let status = unsafe { libc::gethostname(buffer.as_mut_ptr().cast(), buffer.len()) };
    if status != 0 {
        return "this Mac".to_string();
    }
    let end = buffer.iter().position(|byte| *byte == 0).unwrap_or(buffer.len());
    let name = String::from_utf8_lossy(&buffer[..end]).into_owned();
    name.strip_suffix(".local").unwrap_or(&name).to_string()
}

fn glyph(path: &'static str, size: f32, color: Hsla) -> gpui_kit::Svg {
    svg().path(path).size(px(size)).flex_none().text_color(color)
}

fn dot(color: Hsla) -> gpui_kit::Div {
    div().size(px(7.0)).flex_none().rounded_full().bg(color)
}

/// The machines as chips. With only this Mac there is one, which says whose
/// shells these are; with more, they are what to click to go from one to
/// another.
pub fn chips(machines: &Entity<Machines>, theme: Theme, cx: &App) -> impl IntoElement {
    let model = machines.read(cx);
    let single = model.chips.len() == 1;
    // Whether there is somewhere else to go to.
    let browsable = model.unopened().next().is_some();
    let rows: Vec<_> = model
        .chips
        .iter()
        .enumerate()
        .map(|(ix, chip)| {
            let active = ix == model.active;
            let remote = chip.is_remote();
            let group = SharedString::from(format!("machine-{ix}"));
            let marker = match (chip.status, chip.attention > 0 && !active) {
                (Status::Connecting, _) => Some(
                    dot(theme.accent)
                        .with_animation(
                            ("machine-connecting", ix),
                            Animation::new(Duration::from_millis(900)).repeat(),
                            |dot, delta| {
                                dot.opacity(0.3 + 0.7 * (1.0 - (delta * 2.0 - 1.0).abs()))
                            },
                        )
                        .into_any_element(),
                ),
                (Status::Failed, _) => Some(dot(theme.danger).into_any_element()),
                (Status::Ready, true) => Some(dot(theme.waiting).into_any_element()),
                _ => None,
            };
            let mut row = div()
                .id(("machine", ix))
                .group(group.clone())
                .h(px(28.0))
                .px(px(11.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(7.0))
                .rounded(px(crate::widgets::RADIUS))
                .when(active, |this| this.bg(theme.chip))
                .child(glyph(
                    if remote { assets::SERVER } else { assets::LAPTOP },
                    14.0,
                    theme.text_dim,
                ))
                .child(
                    div()
                        .min_w_0()
                        .max_w(px(180.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.5))
                        .text_color(theme.text_dim)
                        .child(chip.name.clone()),
                )
                .children(marker);
            if !single {
                let machines = machines.clone();
                row = row
                    .cursor_pointer()
                    .when(!active, |this| this.hover(|style| style.bg(theme.pill_hover)).active(|style| style.bg(theme.pill_active)))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        machines.update(cx, |machines, cx| machines.select(ix, cx));
                    });
            } else if browsable {
                // The only chip, with other machines to go to: it is the way
                // to the list.
                let machines = machines.clone();
                row = row
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.pill_hover))
                    .active(|style| style.bg(theme.pill_active))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        machines.update(cx, |machines, cx| machines.browse(cx));
                    })
                    .child(glyph(assets::CHEVRON_DOWN, 11.0, theme.text_faint));
            }
            if remote {
                let machines = machines.clone();
                row = row.child(
                    div()
                        .id(("machine-close", ix))
                        .size(px(16.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .opacity(0.0)
                        .when(active, |this| this.opacity(0.6))
                        .group_hover(group, |style| style.opacity(0.9))
                        .hover(|style| style.bg(theme.pill_hover))
                        .active(|style| style.bg(theme.pill_active))
                        .on_click(move |_: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            machines.update(cx, |machines, cx| machines.close(ix, cx));
                        })
                        .child(glyph(assets::CLOSE, 9.0, theme.text_dim)),
                );
            }
            row
        })
        .collect();

    let mut strip = div().flex_none().flex().items_center().gap(px(2.0)).children(rows);
    if !single && browsable {
        let machines = machines.clone();
        strip = strip.child(
            div()
                .id("machine-add")
                .size(px(22.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(|style| style.bg(theme.pill_hover))
                .active(|style| style.bg(theme.pill_active))
                .on_click(move |_: &ClickEvent, _, cx| {
                    machines.update(cx, |machines, cx| machines.browse(cx));
                })
                .child(glyph(assets::PLUS, 11.0, theme.text_faint)),
        );
    }
    strip
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(name: &str) -> Known {
        Known {
            name: name.to_string().into(),
            host: format!("{name}.example.org").into(),
        }
    }

    fn remote(name: &str, status: Status) -> Chip {
        Chip {
            name: name.to_string().into(),
            host: Some(format!("{name}.example.org").into()),
            status,
            attention: 0,
        }
    }

    #[test]
    fn a_new_list_has_only_this_mac_in_front() {
        let machines = Machines::new("laptop".into(), vec![known("devbox")]);
        assert_eq!(machines.chips.len(), 1);
        assert_eq!(machines.active, 0);
        assert!(!machines.chips[0].is_remote());
        assert_eq!(machines.unopened().count(), 1);
    }

    #[test]
    fn what_is_open_is_not_offered_again() {
        let mut machines = Machines::new("laptop".into(), vec![known("devbox"), known("build")]);
        machines.chips.push(remote("devbox", Status::Ready));
        let left: Vec<_> = machines.unopened().map(|known| known.name.to_string()).collect();
        assert_eq!(left, ["build"]);
        assert_eq!(machines.position("devbox"), Some(1));
        assert_eq!(machines.position("elsewhere"), None);
    }

    #[test]
    fn the_description_says_which_is_in_front_and_what_is_wrong() {
        let mut machines = Machines::new("laptop".into(), vec![]);
        let mut chip = remote("devbox", Status::Failed);
        chip.host = Some("me@devbox".into());
        chip.attention = 1;
        machines.chips.push(chip);
        machines.active = 1;
        assert_eq!(
            machines.describe(),
            "  machine laptop\n> machine devbox [failed] [attention] (me@devbox)\n"
        );
    }
}
