//! What the chat has taken from Cursor's: the card of the files a turn changed (a badge for each file's language, the bare name of the
//! file, plain counts), the card that sticks to the top of the conversation with what the user asked and the to-dos docked under it,
//! the pills over the field, the quiet strip under it, and the menu that comes with a selection of what the agent said.
//!
//! What is decided (which message sticks, which hue a language has, what a changed file is called, what a tally of git says) is a plain
//! function with a test; what is drawn is thin. They live here so that `chat_ui.rs`, which is long enough, only names them.

use super::*;

// ---- the kind of a file ----------------------------------------------------------------------------------------------------

/// A file's kind as a badge: the letters it carries, and the hue of the badge (none for the quiet kinds: data and settings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Kind {
    pub letters: &'static str,
    pub hue: Option<u32>,
}

/// The kind of file at `path`, for the files that have a badge; none for the rest, which keep the picture of a file.
pub(super) fn kind_of(path: &str) -> Option<Kind> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    let (letters, hue) = match ext.as_str() {
        "rs" => ("RS", Some(0xe8590c)),
        "ts" | "tsx" => ("TS", Some(0x3178c6)),
        "js" | "jsx" | "mjs" | "cjs" => ("JS", Some(0xf0b400)),
        "py" => ("PY", Some(0x2f9e44)),
        "md" | "mdx" | "markdown" => ("MD", Some(0x1098ad)),
        "json" => ("{}", None),
        "toml" => ("TM", None),
        "yaml" | "yml" => ("YM", None),
        _ => return None,
    };
    Some(Kind { letters, hue })
}

/// What a badge of this kind is filled with and what its letters are written in, on a card whose own colour is `card`: the hue
/// tinted over the card, and the hue itself where it can be read on that tint (moved towards the text of the theme by as little as it
/// takes where it cannot). The quiet kinds are in the quiet words' colour.
pub(super) fn badge_colours(kind: Kind, theme: Theme, card: gpui_kit::Hsla) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    let tone: gpui_kit::Hsla = kind.hue.map_or(theme.text_dim, |hue| gpui_kit::rgb(hue).into());
    let ground = over(tone.opacity(0.18), card);
    (ground, legible_on(tone, ground, theme))
}

/// The badge of a kind of file: a small rounded square in the tint of its hue, with its letters.
pub(super) fn file_badge(kind: Kind, theme: Theme, card: gpui_kit::Hsla) -> Div {
    let (ground, ink) = badge_colours(kind, theme, card);
    div()
        .size(px(16.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .bg(ground)
        .text_size(px(9.0))
        .font_weight(FontWeight::BOLD)
        .text_color(ink)
        .child(kind.letters)
}

/// What stands before the bare name of each changed file: nothing, unless another changed file has the same name, and then its folder,
/// so that the two can be told apart. (The tip of every row has the whole path.)
pub(super) fn dirs_shown(paths: &[&str]) -> Vec<String> {
    let bare = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    paths
        .iter()
        .map(|path| {
            let name = bare(path);
            if paths.iter().filter(|other| bare(other) == name).count() > 1 { path[..path.len() - name.len()].to_string() } else { String::new() }
        })
        .collect()
}

/// `+3 −2` with no chip round it, for a row of a list: the colours of the lines it counts, and nothing else.
pub(super) fn plain_counts((added, removed): (usize, usize), theme: Theme, mono: &SharedString) -> Div {
    div()
        .flex_none()
        .flex()
        .gap(px(S2))
        .text_size(px(META))
        .font_family(mono.clone())
        .child(div().text_color(green(theme)).child(SharedString::from(format!("+{added}"))))
        .child(div().text_color(red(theme)).child(SharedString::from(format!("\u{2212}{removed}"))))
}

// ---- what the session stands in ----------------------------------------------------------------------------------------------

/// Where the session works and how it is doing: what the pill of the header and the strip under the field both say.
pub(super) struct Surroundings {
    pub cwd: String,
    /// What git says the folder is on. None for a folder with no branch and for a session on another computer (git is asked here only).
    pub branch: Option<String>,
    /// The servers of tools that the session has used, `cursio mcp` first.
    pub mcp_servers: Vec<String>,
    pub status: &'static str,
    pub dot: gpui_kit::Hsla,
    pub session: Option<String>,
}

/// What the tip of the pill of tools says for a level of the chat's tools: the groups of tools that `cursio mcp` is started with for it,
/// and whether it can only look. None where the level gives no tools, and then there is no pill.
pub(super) fn tools_words(level: crate::config::ChatTools) -> Option<String> {
    use crate::mcp::Group;
    let flags: Vec<String> = level.serve()?.iter().map(|flag| flag.to_string()).collect();
    let options = crate::mcp::Options::parse(&flags).ok()?;
    let groups: Vec<&str> = options
        .groups
        .iter()
        .map(|group| match group {
            Group::Panes => "panes",
            Group::Browser => "browser",
            Group::Screen => "screen",
            Group::Project => "project",
            Group::Publish => "publish",
        })
        .collect();
    Some(format!("{}{}", groups.join(", "), if options.read_only { " (read only)" } else { "" }))
}

/// The lines that the menu of the ring has: what the agent says of its context. Agents that speak ACP say how many tokens are used,
/// how many the window holds and what it cost; how much of it is the cache's, and when a quota begins again, they do not say, and
/// nothing is made up in their place.
fn usage_rows(usage: &chat::Usage) -> Vec<(&'static str, String, &'static str)> {
    let mut rows = vec![("Used", format!("{} tokens", chat::grouped(usage.used)), "chat-usage-used")];
    if usage.size > 0 {
        rows.push(("Window", format!("{} tokens", chat::grouped(usage.size)), "chat-usage-window"));
        if let Some(percent) = usage.percent() {
            rows.push(("Full", format!("{percent}%"), "chat-usage-full"));
        }
    }
    if let Some(cost) = usage.cost.as_ref().and_then(chat::Cost::words) {
        rows.push(("Cost so far", cost, "chat-usage-cost"));
    }
    rows
}

/// The menu of the ring: what is known of the context, and the one thing to do about a context that fills up, which is to have the
/// agent sum it up (`/compact`, said to it as any words of the user are).
fn usage_menu(
    usage: chat::Usage,
    theme: Theme,
    can_compact: bool,
    view: WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |mut menu, _, _| {
        menu = menu.min_w(px(250.0)).max_w(px(320.0));
        menu = menu.item(PopupMenuItem::label("Context window"));
        for (label, value, key) in usage_rows(&usage) {
            menu = menu.item(PopupMenuItem::element(move |_, _| {
                named(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(div().flex_none().text_size(px(11.5)).text_color(dim(theme)).child(label))
                        .child(div().min_w_0().text_size(px(11.5)).text_color(theme.text).truncate().child(SharedString::from(value.clone()))),
                    move || key.to_string(),
                )
            }));
        }
        menu = menu.item(PopupMenuItem::separator());
        let view = view.clone();
        menu.item(
            PopupMenuItem::element(move |_, _| {
                named(div().w_full().text_size(px(12.5)).child("Compact context (/compact)"), || "chat-usage-compact".to_string())
            })
            .disabled(!can_compact)
            .on_click(move |_, _, cx| {
                view.update(cx, |this, cx| this.say_again("/compact".to_string(), Vec::new(), cx)).ok();
            }),
        )
    }
}

/// What the session has used of its context, as a ring in the strip under the field that is as full as the context is: its tip says how
/// much of how much, and what it cost; a click opens the menu of it. A context that is nearly full is a warning: the agent has to sum it
/// up soon, or let go of some of it. An agent that says what it cost and not how much it holds has the cost in words in place of the ring.
fn usage_ring(usage: Option<&chat::Usage>, theme: Theme, view: &WeakEntity<ChatView>, can_compact: bool, cx: &mut Context<ChatView>) -> Option<AnyElement> {
    let Some((usage, words)) = usage.and_then(|usage| usage.words().map(|words| (usage, words))) else {
        forget_named("chat-usage");
        forget_named("chat-context-ring");
        return None;
    };
    let ground = pane(theme);
    let color = match usage.percent() {
        Some(95..) => theme.danger,
        Some(80..) => theme.warn,
        _ => dim(theme),
    };
    let color = legible_on(color, ground, theme);
    let mark = match usage.percent() {
        Some(percent) => div()
            .flex()
            .items_center()
            .gap(px(S1))
            .child(widgets::ring(percent.min(100) as u32, 16.0, color))
            .when(percent >= 75, |this| {
                this.child(div().text_size(px(META)).font_weight(FontWeight::MEDIUM).text_color(color).child(SharedString::from(format!("{percent}%"))))
            })
            .into_any_element(),
        None => div().text_size(px(META)).text_color(color).child(SharedString::from(words.clone())).into_any_element(),
    };
    let look = ButtonCustomVariant::new(cx).color(ground.opacity(0.0)).foreground(color).hover(theme.pill_hover).active(theme.pill_active);
    let button = Button::new("chat-usage-menu")
        .custom(look)
        .compact()
        .with_size(Size::XSmall)
        .h(px(CHIP))
        .px(px(S2))
        .rounded(px(CHIP / 2.0))
        .tab_stop(false)
        .child(mark)
        .dropdown_menu_with_anchor(Anchor::BottomRight, usage_menu(usage.clone(), theme, can_compact, view.clone()));
    let chip = div().id("chat-usage").flex_none().tooltip(widgets::tip_with(words, usage.details(), theme)).child(button);
    Some(named(named(chip, || "chat-usage".to_string()), || "chat-context-ring".to_string()).into_any_element())
}

impl ChatView {
    /// Where the session works and how it is doing. The branch is asked of git once for each folder, and the servers of tools are read
    /// from the tools that the log has gained since the last time.
    pub(super) fn surroundings(&mut self, cx: &mut Context<Self>) -> Option<Surroundings> {
        let theme = self.theme;
        let (cwd, items_len, status, dot, session) = {
            let term = self.terminal.read(cx);
            let log = term.chat()?;
            let cwd = if !log.cwd.is_empty() {
                log.cwd.clone()
            } else {
                term.cwd.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
            };
            let status = if term.lost {
                "Disconnected"
            } else if term.reconnecting {
                "Reconnecting\u{2026}"
            } else if log.over {
                "Ended"
            } else if log.working.is_some() {
                "Connected \u{b7} Working (<1ms local)"
            } else if log.ready {
                if self.local { "Connected \u{b7} <1ms local" } else { "Connected \u{b7} Remote SSH" }
            } else {
                "Starting\u{2026}"
            };
            let dot = if term.lost || log.over {
                theme.text_faint
            } else if term.reconnecting {
                theme.warn
            } else {
                theme.ok
            };
            (cwd, log.items.len(), status, dot, log.session.clone())
        };
        let branch = if self.local && !cwd.is_empty() {
            match &self.cached_branch {
                Some((cached_cwd, cached)) if cached_cwd == &cwd => cached.clone(),
                _ => {
                    let resolved = crate::handoff::branch_of(Path::new(&cwd));
                    self.cached_branch = Some((cwd.clone(), resolved.clone()));
                    resolved
                }
            }
        } else {
            None
        };
        if self.cached_mcp_servers.1.is_empty() || items_len < self.cached_mcp_servers.0 {
            self.cached_mcp_servers = (0, vec!["cursio mcp".to_string()]);
        }
        if items_len > self.cached_mcp_servers.0 {
            let scanned = self.cached_mcp_servers.0;
            if let Some(log) = self.terminal.read(cx).chat() {
                for item in &log.items[scanned..items_len.min(log.items.len())] {
                    if let Item::Tool(tool) = item
                        && let Some((server, _)) = chat_tools::server_of(&tool.title)
                        && !self.cached_mcp_servers.1.iter().any(|s| s == &server)
                    {
                        self.cached_mcp_servers.1.push(server);
                    }
                }
            }
            self.cached_mcp_servers.0 = items_len;
        }
        Some(Surroundings { cwd, branch, mcp_servers: self.cached_mcp_servers.1.clone(), status, dot, session })
    }

    /// The strip under the field, with no card and no rule: where the session is (its branch, the computer it is on) and what it is given
    /// (the Cursio tools) at the left, and how full its context is at the right. It says it all quietly; what has a menu is a control.
    pub(super) fn footer_bar(&mut self, can_compact: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let Surroundings { cwd, branch, mcp_servers, status, session, .. } = self.surroundings(cx)?;
        let dim = dim(theme);
        let bare = theme.pill_hover.opacity(0.0);
        let view = cx.entity().downgrade();
        let branch_chip = branch.clone().map(|name| {
            named(
                div()
                    .id("chat-footer-branch-chip")
                    .flex_none()
                    .max_w(px(180.0))
                    .h(px(CHIP))
                    .px(px(S2))
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .text_size(px(META))
                    .text_color(dim)
                    .tooltip(widgets::tip_with("Branch".to_string(), name.clone(), theme))
                    .child(glyph(assets::GIT_BRANCH, 12.0, dim))
                    .child(div().min_w_0().truncate().child(SharedString::from(name))),
                || "chat-footer-branch".to_string(),
            )
        });
        let look = ButtonCustomVariant::new(cx).color(bare).foreground(dim).hover(theme.pill_hover).active(theme.pill_active);
        let env_button = Button::new("chat-footer-env-pill")
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(CHIP))
            .px(px(S2))
            .rounded(px(CHIP / 2.0))
            .text_size(px(META))
            .dropdown_caret(true)
            .tab_stop(false)
            .child(glyph(if self.local { assets::LAPTOP } else { assets::SERVER }, 12.0, dim))
            .child(if self.local { "This Mac" } else { "Remote" })
            .dropdown_menu_with_anchor(
                Anchor::BottomLeft,
                env_menu(cwd, branch.unwrap_or_else(|| "main".to_string()), mcp_servers, status.to_string(), session, theme),
            );
        let env_chip = named(div().flex_none().child(env_button), || "chat-footer-env".to_string());
        let tools_chip = self.tools.clone().map(|words| {
            named(
                div()
                    .id("chat-footer-tools-pill")
                    .flex_none()
                    .h(px(CHIP))
                    .px(px(S2))
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .rounded(px(CHIP / 2.0))
                    .bg(theme.chip)
                    .text_size(px(META))
                    .text_color(dim)
                    .tooltip(widgets::tip_with("Cursio tools".to_string(), words, theme))
                    .child(glyph(assets::WRENCH, 11.0, dim))
                    .child("Tools"),
                || "chat-footer-tools".to_string(),
            )
        });
        let usage = self.terminal.read(cx).chat().and_then(|log| log.usage.clone());
        let ring = usage_ring(usage.as_ref(), theme, &view, can_compact, cx);
        Some(
            named(
                div()
                    .w_full()
                    .min_w_0()
                    .h(px(CHIP + 4.0))
                    .px(px(S2))
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .child(div().flex_1().min_w_0().overflow_hidden().flex().items_center().gap(px(S1)).children(branch_chip).child(env_chip).children(tools_chip))
                    .children(ring),
                || "chat-footer-bar".to_string(),
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_of_the_ring_says_what_the_agent_said_and_no_more() {
        let words = |rows: Vec<(&'static str, String, &'static str)>| rows.into_iter().map(|(label, value, _)| format!("{label}: {value}")).collect::<Vec<_>>();
        let usage = chat::Usage { used: 42_000, size: 100_000, cost: None };
        assert_eq!(words(usage_rows(&usage)), ["Used: 42,000 tokens", "Window: 100,000 tokens", "Full: 42%"]);
        let unsized_ = chat::Usage { used: 900, size: 0, cost: None };
        assert_eq!(words(usage_rows(&unsized_)), ["Used: 900 tokens"], "a window that is not known has no percentage");
        let priced = chat::Usage { used: 1_000, size: 2_000, cost: Some(chat::Cost { amount: 0.31, currency: "USD".into() }) };
        assert_eq!(words(usage_rows(&priced)).last().unwrap(), "Cost so far: $0.31");
    }

    #[test]
    fn the_pill_of_tools_names_what_the_level_gives() {
        use crate::config::ChatTools;
        assert_eq!(tools_words(ChatTools::None), None, "no tools, no pill");
        assert_eq!(tools_words(ChatTools::Read).as_deref(), Some("panes, browser, project (read only)"));
        assert_eq!(tools_words(ChatTools::Panes).as_deref(), Some("panes, browser, project"));
        assert_eq!(tools_words(ChatTools::All).as_deref(), Some("panes, browser, screen, project, publish"));
    }

    #[test]
    fn a_file_has_the_badge_of_its_language_and_the_unknown_have_none() {
        let kind = |path: &str| kind_of(path).map(|kind| (kind.letters, kind.hue.is_some()));
        assert_eq!(kind("src/actions.rs"), Some(("RS", true)));
        assert_eq!(kind("web/app.tsx"), Some(("TS", true)));
        assert_eq!(kind("web/app.ts"), Some(("TS", true)));
        assert_eq!(kind("a.js"), Some(("JS", true)));
        assert_eq!(kind("a.mjs"), Some(("JS", true)));
        assert_eq!(kind("tool.PY"), Some(("PY", true)), "the case of the extension is not the language's");
        assert_eq!(kind("docs/README.md"), Some(("MD", true)));
        assert_eq!(kind("package.json"), Some(("{}", false)));
        assert_eq!(kind("Cargo.toml"), Some(("TM", false)));
        assert_eq!(kind("ci.yml"), Some(("YM", false)));
        assert_eq!(kind("Makefile"), None);
        assert_eq!(kind(".gitignore"), None);
        assert_eq!(kind("a/b.d/rs"), None, "a folder with a dot in it is not an extension");
    }

    #[test]
    fn a_file_is_known_by_its_bare_name_and_by_its_folder_only_where_two_would_be_the_same() {
        assert_eq!(dirs_shown(&["src/actions.rs", "src/browser_view.rs"]), ["", ""]);
        assert_eq!(dirs_shown(&["src/a/mod.rs", "src/b/mod.rs", "src/lib.rs"]), ["src/a/", "src/b/", ""]);
        assert_eq!(dirs_shown(&["mod.rs", "src/mod.rs"]), ["", "src/"]);
        assert!(dirs_shown(&[]).is_empty());
    }

    #[test]
    fn the_letters_of_a_badge_are_read_on_its_tint_in_every_scheme() {
        let mut wrong = Vec::new();
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            // The card of the changed files is the chip's fill over the pane.
            let card = over(theme.chip, pane(theme));
            for path in ["a.rs", "a.ts", "a.js", "a.py", "a.md", "a.json", "a.toml", "a.yaml"] {
                let (ground, ink) = badge_colours(kind_of(path).unwrap(), theme, card);
                let got = contrast(ink, ground);
                if got < READABLE {
                    wrong.push(format!("{}: {path} is {got:.2}", scheme.name));
                }
            }
            for (what, ink) in [("+ counts", green(theme)), ("\u{2212} counts", red(theme))] {
                let got = contrast(ink, card);
                if got < READABLE {
                    wrong.push(format!("{}: {what} on the card are {got:.2}", scheme.name));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
