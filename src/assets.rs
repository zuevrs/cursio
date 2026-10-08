//! The few icons the window chrome draws, drawn here so the binary does not
//! carry an icon catalogue. The shapes follow the Lucide style: 24 px grid,
//! 2 px round strokes.

use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

macro_rules! icon {
    ($name:literal, $body:literal) => {
        (
            concat!("cursio/", $name, ".svg"),
            concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</svg>"
            ),
        )
    };
}

pub const PLUS: &str = "cursio/plus.svg";
pub const CLOSE: &str = "cursio/close.svg";
pub const SPLIT_RIGHT: &str = "cursio/split-right.svg";
pub const SPLIT_DOWN: &str = "cursio/split-down.svg";
pub const SUN: &str = "cursio/sun.svg";
pub const MOON: &str = "cursio/moon.svg";
pub const LAPTOP: &str = "cursio/laptop.svg";
pub const PROMPT: &str = "cursio/prompt.svg";
pub const SEARCH: &str = "cursio/search.svg";
pub const COMMAND: &str = "cursio/command.svg";
pub const BOT: &str = "cursio/bot.svg";
pub const ZAP: &str = "cursio/zap.svg";
pub const CHEVRON_UP: &str = "cursio/chevron-up.svg";
pub const CHEVRON_DOWN: &str = "cursio/chevron-down.svg";
pub const SERVER: &str = "cursio/server.svg";
pub const ALERT: &str = "cursio/alert.svg";
pub const CURSIO: &str = "cursio/cursio.svg";
pub const ARC: &str = "cursio/arc.svg";
pub const SWAP: &str = "cursio/swap.svg";
pub const CHECK: &str = "cursio/check.svg";
pub const SEND: &str = "cursio/send.svg";
pub const OPEN: &str = "cursio/open.svg";
pub const STOP: &str = "cursio/stop.svg";
pub const UNDO: &str = "cursio/undo.svg";
pub const RAIL: &str = "cursio/rail.svg";

const ICONS: &[(&str, &str)] = &[
    // A window with the rail at its edge: a short bar, apart from the border.
    icon!("rail", r#"<rect width="18" height="18" x="3" y="3" rx="3"/><path d="M16.5 9.5v5"/>"#),
    icon!("plus", r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#),
    icon!("close", r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#),
    icon!(
        "split-right",
        r#"<rect width="18" height="18" x="3" y="3" rx="3"/><path d="M12 3v18"/>"#
    ),
    icon!(
        "split-down",
        r#"<rect width="18" height="18" x="3" y="3" rx="3"/><path d="M3 12h18"/>"#
    ),
    icon!(
        "sun",
        r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#
    ),
    icon!("moon", r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>"#),
    icon!(
        "laptop",
        r#"<rect width="14" height="10" x="5" y="5" rx="2"/><path d="M2.5 19h19"/>"#
    ),
    icon!("prompt", r#"<path d="m5 8 5 4-5 4"/><path d="M13 17h6"/>"#),
    icon!("search", r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>"#),
    icon!(
        "command",
        r#"<path d="M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3"/>"#
    ),
    icon!(
        "bot",
        r#"<path d="M12 8V4H8"/><rect width="16" height="12" x="4" y="8" rx="2"/><path d="M2 14h2"/><path d="M20 14h2"/><path d="M15 13v2"/><path d="M9 13v2"/>"#
    ),
    icon!(
        "zap",
        r#"<path d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z"/>"#
    ),
    icon!("chevron-up", r#"<path d="m18 15-6-6-6 6"/>"#),
    icon!("chevron-down", r#"<path d="m6 9 6 6 6-6"/>"#),
    icon!(
        "server",
        r#"<rect width="20" height="8" x="2" y="2" rx="2" ry="2"/><rect width="20" height="8" x="2" y="14" rx="2" ry="2"/><path d="M6 6h.01"/><path d="M6 18h.01"/>"#
    ),
    icon!(
        "alert",
        r#"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/>"#
    ),
    icon!(
        "swap",
        r#"<path d="M8 3 4 7l4 4"/><path d="M4 7h16"/><path d="m16 21 4-4-4-4"/><path d="M20 17H4"/>"#
    ),
    icon!("check", r#"<path d="M20 6 9 17l-5-5"/>"#),
    icon!("send", r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#),
    icon!("open", r#"<path d="M7 7h10v10"/><path d="M7 17 17 7"/>"#),
    icon!("stop", r#"<rect width="12" height="12" x="6" y="6" rx="2.5"/>"#),
    icon!(
        "undo",
        r#"<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11"/>"#
    ),
    // The mark of the app, as the menu bar draws it: a C, and the cursor of a
    // prompt where it opens, on a canvas of 18 points.
    (
        "cursio/cursio.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round"><path d="M11.82 5.18A5.4 5.4 0 1 0 11.82 12.82"/><rect x="10" y="7.1" width="2" height="3.8" rx="0.5" fill="currentColor" stroke="none"/></svg>"#,
    ),
    // A third of a ring, which turns round a circle of 36 points: an agent
    // at work.
    (
        "cursio/arc.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="36" height="36" viewBox="0 0 36 36" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M18 2A16 16 0 0 1 31.86 26"/></svg>"#,
    ),
];

/// Our icons first, the component library's defaults for anything else.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, svg)) = ICONS.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(svg.as_bytes())));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names: Vec<SharedString> = ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect();
        names.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(names)
    }
}
