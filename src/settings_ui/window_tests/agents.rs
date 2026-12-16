use super::*;

#[gpui_kit::test]
fn the_switch_for_tabs_that_agents_bring_forward_is_over_the_caps_and_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The Agents page has tabs (mended to the new fact): the caps and the switch are on the tab Workers & access, which is pressed first.
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    // The row is under the caps, with more of the page after it: the page is taken down to it, as a script would scroll. The way down is counted from where the page stands (`scrolled_to`) and not
    // from its top.
    let first = drawn(cx, handle);
    let (body, caps, focus) = (first.at("settings-body"), first.at("agent-each-up"), first.at("agents-may-focus"));
    // Mended to the new fact (the tabs): the switch is a row of the group Access at the top of the tab, and the caps stand in the group Workers, under it.
    assert!(focus.y < caps.y, "over the caps, not under them: {caps:?} {focus:?}");
    let down = |cx: &mut TestAppContext, view: &Entity<SettingsView>| super::agent_list::scrolled_to(cx, handle, view, "agents-may-focus");
    let boxes = down(cx, &view);
    let shown = boxes.at("agents-may-focus");
    assert!(shown.y >= body.y && shown.bottom() <= body.bottom(), "the switch is in the page's window: {body:?} {shown:?}");
    // Off to begin with, as the file has it; a click turns it on, and on it is turned off.
    assert!(said(cx, &view).contains("agents may focus: off"), "{}", said(cx, &view));
    click(cx, handle, "agents-may-focus");
    assert_eq!(*picked.borrow(), [Pick::AgentsMayFocus(true)]);
    let on = Config { agents_may_focus: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    down(cx, &view);
    assert!(said(cx, &view).contains("agents may focus: on"), "{}", said(cx, &view));
    click(cx, handle, "agents-may-focus");
    assert_eq!(*picked.borrow(), [Pick::AgentsMayFocus(true), Pick::AgentsMayFocus(false)]);
}

/// The boxes of the settings that are named for the scripts and are not a control to press, or are pressed by the box round them: each
/// with the reason. A name that ends in `*` stands for all that begin so.
pub(super) const NOT_PRESSED: &[(&str, &str)] = &[
    // The line over the list of the Agents page: how many agents stand each way and how old the look at this computer is. They are words with a dot, named for the scripts that read them; the one
    // button beside them (`agents-look-again`) is held to the rule.
    ("agents-count-*", "how many agents stand one way, with its dot: words, not a control"),
    ("agents-look-says", "how old the look at this computer is: words, and the button beside it is held to the rule"),
    // The library's segmented choice (`choices`): its root is the library's `Tab`, 24 points high, and the click is on that root; the name sits on the
    // pill that the root draws in its middle, 18 high. `a_press_just_over_or_under_a_choice_picks_it` presses the points that only the root has.
    ("agent-icons-*", "a segment: the pill of a tab whose root is 24 high"),
    ("tab-icon-colour-*", "a segment: the pill of a tab whose root is 24 high (build117, t3: when the icon of a tab shows its colour)"),
    ("tab-icon-tint-*", "a segment: the pill of a tab whose root is 24 high (b3324: Off, Accent and Terminal, which colour the pictures on the tab icons are drawn in)"),
    // MENDED to the new fact (b3482): the choice of the shell icons has a fourth word, Ink, so it is a list under the chip `select-shell-icons`, and `shell-icons-*` are the words of that list while it is open (they were
    // the pills of a segment, build117, t5: how a pane with no agent is drawn on its tab).
    ("shell-icons-*", "a word of the open list under the chip `select-shell-icons` (Drawn, Plain, Themed and Ink: how a pane with no agent is drawn on its tab)"),
    // MENDED to the new fact (his A1163d): `Density` and `Pane style` are the one switch `Compact layout` (`compact-layout`), which is a switch and has no pill, so their two entries are out of the table.
    ("option-as-meta-*", "a segment: the pill of a tab whose root is 24 high"),
    // MENDED to the new fact (his A1163d, rule 8): the rows `Weight`, `Thicker text` and `Thinner text` are the one row `Stroke weight`, whose three segments are of the kind that the others are, 18 high in a root of 24
    // that takes the press; and `Bold and italic` is three words now (a track, not a list), as `Force bold and italic styles` is its middle word. The rule is not loosened.
    ("font-stroke-weight-*", "a segment: the pill of a tab whose root is 24 high (Thinner, Normal and Thicker: how thick the strokes of a pane's text are)"),
    ("font-bold-italic-*", "a segment: the pill of a tab whose root is 24 high (Font's own, Drawn by hand and Regular only: which faces bold and italic text is drawn in)"),
    ("cursor-shape-*", "a segment: the pill of a tab whose root is 24 high"),
    ("cursor-blink-*", "a segment: the pill of a tab whose root is 24 high"),
    ("scroll-speed-*", "a segment: the pill of a tab whose root is 24 high"),
    ("terminal-scrollbar-*", "a segment: the pill of a tab whose root is 24 high"),
    ("menubar-click-*", "a segment: the pill of a tab whose root is 24 high"),
    // MENDED to the new fact (Automatic is the fourth word of the language of dictation): the row is a list under the chip `select-voice-language`, and `voice-language-*` are the words of that
    // list while it is open (they were the pills of a segment).
    ("voice-language-*", "a word of the open list under the chip `select-voice-language` (System, Automatic, English and Russian: what dictation listens in)"),
    ("voice-mode-*", "a segment: the pill of a tab whose root is 24 high"),
    ("keep-awake-*", "a segment: the pill of a tab whose root is 24 high"),
    ("app-icon-*", "a segment: the pill of a tab whose root is 24 high (b3176: the Dock, the menu bar or both)"),
    ("editor-*", "a segment: the pill of a tab whose root is 24 high"),
    ("padding-colour-*", "a segment: the pill of a tab whose root is 24 high (build108, t2: Background and Extend; b3174: and Extend always)"),
    ("fade-inactive-*", "a segment: the pill of a tab whose root is 24 high (build107, t2: which part of a pane that is not in front fades)"),
    ("fade-amount-*", "a segment: the pill of a tab whose root is 24 high (build107, t2: how much of a faded pane is taken away)"),
    ("focus-border-strength-*", "a segment: the pill of a tab whose root is 24 high (build107, t3: how thick that line is)"),
    ("focus-border-animation-*", "a segment: the pill of a tab whose root is 24 high (build107, t3: how that line goes to the next pane)"),
    // The presets of the Keyboard page (k4 of build83_keys_layer): one row of four segments. Named one by one, so that the Apply and Cancel buttons
    // of the look, which `key-preset-*` would also hide, stay held to the rule.
    ("key-preset-cursio", "a segment: the pill of a tab whose root is 24 high"),
    ("key-preset-ghostty", "a segment: the pill of a tab whose root is 24 high"),
    ("key-preset-kitty", "a segment: the pill of a tab whose root is 24 high"),
    ("key-preset-tmux", "a segment: the pill of a tab whose root is 24 high"),
    ("opens-*", "a segment: the pill of a tab whose root is 24 high"),
    // New fact (the row `Project order` of the Appearance page, key `project_order`): its three words are segments, in the card of the tab list.
    ("project-order-*", "a segment: the pill of a tab whose root is 24 high"),
    ("rail-show-*", "a segment: the pill of a tab whose root is 24 high"),
    ("rail-side-*", "a segment: the pill of a tab whose root is 24 high"),
    ("rail-peeks-*", "a segment: the pill of a tab whose root is 24 high (build276: Briefly and Never, whether a plate comes out of the rail when an agent finishes or asks)"),
    ("settings-browser-panel-*", "a segment: the pill of a tab whose root is 24 high"),
    ("settings-new-tab-*", "a segment: the pill of a tab whose root is 24 high (build115, t4: the two words of what a new tab opens; a press just over or under one picks it, `new_tab_row.rs`)"),
    // MENDED to the new fact (his A980b): `sidebar-swipe-*` (Off, Option and Always of the swipe of the tab list, build118 t4) went with its row; `tabs-hide-*` are the two segments of the row `Tab list`.
    ("tabs-hide-*", "a segment: the pill of a tab whose root is 24 high (his A980b: whether the tab list hides until the pointer touches its edge; his A1039f: the words are Always and On hover, and the strip hides by them too; his A1046b: and Hidden, a third)"),
    ("helpers-open-*", "a segment: the pill of a tab whose root is 24 high (In tabs and Beside the Manager: where a helper opens, `helpers_open`)"),
    // Taken out (his A1163d, "the same thing twice", rule 8): the row `Bar when the list is away` and its two segments are gone, `Tab list` is the one row for the list put away.
    // MENDED to the new fact (the row `Button order`, rule 8): its two segments are of the one kind that the others are, 18 high in a root of 24 that takes the press; the rule is not loosened.
    ("list-buttons-*", "a segment: the pill of a tab whose root is 24 high (Standard and Reversed: which way round the buttons at the head and the foot of the tab list stand)"),
    // MENDED to the new fact (the rows `Thread text size` and `Diff view` of the page of an agent, rule 8): their segments are of the one kind that the others are, 18 high in a root of 24 that takes the press; the rule is not loosened.
    ("settings-thread-text-*", "a segment: the pill of a tab whose root is 24 high (Small, Normal and Large: how big the agent's words are in its Threads)"),
    ("settings-diff-view-*", "a segment: the pill of a tab whose root is 24 high (Unified and Split: how a change shows its two versions)"),
    // (`tools-set-*` was a segment too; the calm Tools page, build6_settings_pages2, makes each of the three a row of its own that is far
    // taller than 24, so it needs no excuse.)
    // Words and values that are shown, not pressed.
    // MENDED to the new fact (b2751): the block `Custom instructions` of the fold `More` draws how many of its letters the text area holds as one line of words;
    // its `Use` and `Reset` and the text area itself are held to the rule.
    ("custom-instructions-count", "the line under the text area that says how many of the 4,000 letters it holds (b2751): words, not a control"),
    ("notify-grid-way-*", "the word over a column of the notification grid (Mark, Banner, Badge, Sound): shown, and the switches under it are the controls"),
    ("notify-grid-why-*", "the line under the name of an event of the events card that says why a way that is on is quiet (Banners are off, Muted while Focus is on): words, not a control"),
    ("dictation-test", "the card that tries the voice on the page of Dictation: a card, and its buttons are held to the rule"),
    ("dictation-test-fact-*", "a line of that card that says where the voice goes, in which language and from which microphone: words, not a control"),
    ("dictation-test-level", "the chart of the microphone's level in that card: a picture, not a control"),
    ("dictation-test-words", "the field of that card that shows what was heard: words, not a control"),
    ("dictation-test-note", "the line of that card that says how the test stands: words, not a control"),
    ("shortcut-panel-*", "a shortcut key badge that is shown, not a control"),
    // The page of one agent: the name and the word of how it stands, in its head, named for the tests of the head; the head's own button is held to the rule.
    ("agent-page-name", "the name of the agent in the head of its page, named for the tests of the head: words, not a control"),
    ("agent-page-word", "the word of how the agent stands in the head of its page, named for the tests of the head: words, not a control"),
    ("agent-page-where", "where the agent was found and what version, under its name in the head of its page: words, not a control"),
    // the calm Agents page (build6_settings_agents): words that are named for the page's tests and the scripts, and are not pressed.
    ("agents-other-computers", "the sentence under the list about other computers; its button is agents-open-computers"),
    // MENDED to the new fact (the calm More): the line is the words under the title of the row, named by the row (`settings-small-job-note`, no agent in the name: one agent's page stands at a time).
    ("settings-small-job-note", "the line under the row of the model for small jobs (build138, t2): how to star a model, or that the model it was set to is no longer listed: words, not a control"),
    ("font-fallback-yes-*", "a family that is installed, said with a tick: words, not a control"),
    ("font-fallback-no-*", "a family that is not installed, said with a cross: words, not a control"),
    ("settings-row-*", "the title of a row, named for the scripts that read a page's type: words, and the row's own control or the row takes the press"),
    ("settings-header-*", "the name of a section, named for the scripts: words, not a control"),
    ("settings-words-*", "the words under the title of a row, named for the tests that say how many lines they are (his A1013d, pack_cards_text_walls_1119): words, not a control"),
    ("settings-about-*", "the line under the name of a section, named for the tests that say it is one line (build170, p3): words, not a control"),
    ("settings-title", "the page's title in its head, named for the tests of the head (design51, his A835): words, not a control"),
    ("settings-lead", "the one sentence under the page's title, one line, named for the tests of the head (design51, his A835): words, not a control"),
    // The page's name that stands, quietly, at the end of a found row: words, inside the row that takes the press.
    ("settings-result-*-page", "the name of the page of a found row, at the end of its line, inside the row of the result, which takes the press: words, not a control"),
    ("settings-result-*-line", "the one line that a found row says under its name, inside the row of the result, which takes the press: words, not a control"),
    ("agents-profiles-about", "the line under `Profiles`, named for the test that says it stays in the column of the page in two lines at most (build170, p2): words, not a control; its button is agents-profile-add"),
    ("tools-restart-note", "the note under the card of the agents (when an agent finds the tools), named for the page's tests: words, not a control"),
    ("tools-agent-*", "the name and the word of where it stands, inside the row of an agent on the Tools page (tools-row-*), which takes the press"),
    ("tools-threads-*", "the name and the word of where it stands, inside the row of the Threads on the Tools page (tools-row-threads), which takes the press"),
    ("tools-why-*", "the one line under the name of an agent that is here and cannot be given tools, saying why and what a person can do, inside its row (tools-row-*; A1061b): words, not a control"),
    // MENDED to the new fact (the Tools page names one agent): how the agent that is named stands and what its own rules came to are words in the lines of the card of its access, each beside the menu or the
    // button of its line, which take the press; the mark in the chip that names the agent is a picture inside the chip, which takes the press. The rule is not loosened for a control.
    ("tools-state-*", "the word of how the agent that is named stands on its own list of tools (Has tools, No tools, Not installed ...), in its line of the card of its access, beside its steps, which take the press: words, not a control"),
    ("tools-rules-value", "what the agent's own permission rules came to, in the line of its own rules, beside the button that opens its page, which takes the press: words, not a control"),
    ("select-*-lead", "the mark at the left of a chip that chooses (the logo of the agent on the Tools page): a picture inside the chip, which takes the press, not a control"),
    ("terminal-app-links-*", "a segment: the pill of a tab whose root is 24 high (build186, l1: Ask first, Always and Never for a link that opens another program)"),
    ("terminal-web-links-*", "a segment: the pill of a tab whose root is 24 high (System or Cursio for where a click on a web link in a pane opens it)"),
    ("task-worktree-*", "a segment: the pill of a tab whose root is 24 high (fix377_worktree_is_a_choice: Ask, Always and Never for how a new Task starts)"),
    ("sound-volume-*", "a segment: the pill of a tab whose root is 24 high (b2025: Quiet, Normal and Loud, how loud the tones of the grid's Sound column are)"),
    ("text-contrast-*", "a segment: the pill of a tab whose root is 24 high (b2025: Normal and Higher, how far the words of the window stand from what is behind them)"),
    ("text-smoothing-*", "a segment: the pill of a tab whose root is 24 high (b2899: System and Thinner, how a Mac draws pale text on a dark look)"),
    ("pane-head-*", "a segment: the pill of a tab whose root is 24 high (Always, On hover and Hidden, when the head of a pane is drawn)"),
    // MENDED to the new fact (b3440, rule 8): the three rows of the surface that the panes stand on (`sheet_rows.rs`) draw their options as segments of the one kind that the others are,
    // 18 high in a root of 24 that takes the press; the rule is not loosened (the roots `pane-surface`, `sheet-lines` and `sheet-line-tone` are still held to it). The tests of the next
    // landing found it: the pack that built the rows ran no test of this rule.
    ("pane-surface-*", "a segment: the pill of a tab whose root is 24 high (Cards and Sheet: whether the panes of a tab keep a gap between them or stand on one sheet cut by thin lines)"),
    ("sheet-lines-*", "a segment: the pill of a tab whose root is 24 high (Between panes and Top to bottom: how far the thin lines of a sheet run)"),
    ("sheet-line-tone-*", "a segment: the pill of a tab whose root is 24 high (Automatic, Darker and Lighter: what tone the thin lines of a sheet are)"),
    // The row `Secure Keyboard Entry` (fewer rows: it was two switches, `Secure Keyboard Entry` and `Protect password prompts`) is a track of three words of the same kind.
    ("secure-keyboard-entry-*", "a segment: the pill of a tab whose root is 24 high (Off, Passwords and Always: whether other programs may read what is typed in Cursio)"),
    // Mended to the new fact (his A1062f, rule 8): the track of the row `Display language` is a track of segments like the four above.
    ("language-*", "a segment: the pill of a tab whose root is 24 high (his A1062f: English, Русский and Automatic, the language of the window's words)"),
    // Taken out (his A1163d, "the same thing twice", rule 8): the row `Reduce motion` and its three segments are gone, `Animation style` is the one row of motion.
    // New fact (the row `Animation style`): its three segments are of the one kind that the others are, 18 high in a root of 24 that takes the press; the rule is not loosened.
    ("animation-style-*", "a segment: the pill of a tab whose root is 24 high (Snappy, Natural and Off: how the panes, the line round the pane in front and the list of tabs move)"),
    ("trusted-kind-*", "how the links of a trusted kind begin, inside its row of the list `Trusted links` (build186, l1): words, and its Remove is `trusted-link-remove-*`, which is held to the rule"),
    ("state-trusted-links-empty-*", "the title and the hint of the empty block of the trusted kinds of link (build186, l1): words, not a control"),
    ("state-own-themes-empty-*", "the title and the hint of the card that says a person has no look of their own (b3509): words, not a control"),
    ("state-own-themes-no-match-*", "the title and the hint of the card that says no look of theirs holds what was typed (b3509): words, not a control"),
    ("state-roots-empty-*", "the title and the hint of the empty block of the folders to look in: words, not a control"),
    ("selection-bg-note", "the line under the fill's field that says why a colour is not used, or nothing (build108, t3): words, not a control"),
    ("selection-fg-note", "the line under the text colour's field that says why a colour is not used, or nothing (build108, t3): words, not a control"),
    // MENDED to the new fact (b3327, rule 8): the three cards of the little picture of a tab's marks under `Icons` are named so that a test can read where each is drawn; the picture takes no press
    // and says no word, so its cards are not controls and the rule of the hit box is not held to them. The rule is not loosened for a control.
    // MENDED to the new fact (b4156, rule 8): the little picture is a strip of three sample tabs now (cards, the `+N`, the word of how the tab stands, the x), under Icons and over the rows of Tabs on
    // the Rail page; each part is named so that a test can read where it stands, and none takes a press. The rule of the hit box is not loosened for a control.
    ("tab-icons-preview-*", "the parts of the strip of three sample tabs over the rows of the tab switches (b3327, b4156): cards, the +N, the word, the x: a picture that is looked at and takes no press, not a control"),
    ("work-still-tab-icons-preview-mark-*", "the sign of work at the corner of the card of the sample tab at work, in the strip over the rows of the tab switches (b4156): the sample is the tab in front, where the sign stands still, a picture of 12 points that takes no press, not a control"),
    // MENDED to the new fact (b4468, rule 8): the row `Thread background` is the picture of the background that stands, its name and the button `Choose...` (A1145); the name is a line of words, named after the
    // background (`thread-background-name-glyphs`) for the tests that read which one the row holds, and the button beside it takes the press. It has a prefix of its own so that only the words are excused: the
    // picture (`thread-background-thumb`) and the button (`thread-background-choose`) stay held to the rule, which a `thread-background-*` would not do. The rule is not loosened for a control.
    ("thread-background-name-*", "the name of the background that stands, inside the row `Thread background`, named for the tests that read which one the row holds: words, not a control; its button is thread-background-choose"),
    // build172, C6: Customize is a sheet and has no row in the list of pages; the old name of the page, which scripts press, is a box of one point
    // that opens it in this frame on Skills. A person never meets it.
    ("page-library", "the alias of the page that was the Library and is Customize now: one point, no look, pressed by old scripts and never by a hand"),
    // Found by the landing of the Russian rows, red on main since the label of a page was named (b4055, 2026-11-25 16:12): the words inside the row of a page in the list at the side of Settings
    // (`page-item-N`, 28 high, which takes the press) are named so that a test can read where the label is cut; they are no control and the rule of the hit box is not held to them.
    ("page-*-label", "the words of a page in the list at the side of Settings, named for the test that says where a long label is cut (b4055), inside the row of the page, which takes the press: words, not a control"),
    // MENDED to the new fact (the Updates page, rule 8): the card of the updates is the page `Updates` now, which is held to the rule too (`PAGES_TO_HIT`), and General keeps one line that points to it. The two
    // segments of the channel are of the one kind that the others are, 18 high in a root of 24 that takes the press; the word of a state is words beside the button of its row. The rule is not loosened for a control.
    ("about-channel-*", "a segment: the pill of a tab whose root is 24 high (Stable and Preview: which releases the check for updates looks for)"),
    ("general-update-word", "the word on the line `Updates` of General that says how Cursio stands (Up to date, Update available): words, not a control; its button is link-updates"),
    ("updates-state-*", "the word of a state in a row of the Updates page (Up to date, Update available, Updating, Failed): words beside the button of its row, not a control"),
    ("updates-checked", "the time of the last check at the top of the Updates page: words beside `Check now`, not a control"),
    // The calm Agents page and its More: the one word of an agent's state inside its line of the list, the words of the folded line of the agents that are not here, and the quiet title of a part of
    // a fold. Each is words that the eye reads and the pointer passes: the line of the agent, the toggle `agents-missing-toggle` and the rows under a title take the press. The rule is not loosened for a control.
    ("agent-list-word-*", "the one word of an agent's state (Ready, Installed, Found, Check failed, what is heard of it) inside its line of the list, where its button does not say it already, which takes the press and has a tip: words, not a control"),
    ("agent-list-not-installed", "the words `Not installed: N` of the folded line of the agents that are not here; the toggle `agents-missing-toggle` beside them takes the press"),
    ("settings-part-*", "the quiet title of a part of a fold (the helpers, Undo, a Thread ...) over the rows that belong together: words, not a control"),
    // New fact (the one kit of forms): how a thing stands is one sentence under the rows it is about (`form::status_line`); its box is named so that a test can read where the sentence is
    // cut, and it takes no press. The button of a line (`ssh-agent-check`) is its own box and stays held to the rule.
    ("history-file-reading", "the sentence under the field of the history file that says which file is read: words, not a control"),
    ("ask-words-about", "the sentence under the two asks that says what their words do: words, not a control"),
    ("ssh-agent-status", "the sentence under the agent of ssh that says what the agent answered: words beside its button `ssh-agent-check`, not a control"),
    ("ssh-agent-note", "the sentence under the agent of ssh that says how many keys it holds: words, not a control"),
];

/// The pages that a person changes things on, as they are drawn with nothing set, by the name that the scripts give them.
const PAGES_TO_HIT: [(&str, Page); 11] = [
    // General is a page with switches and a choice (build242, item 3), so it is held to the rule too.
    ("general", Page::General),
    // The page of the updates holds the switches, the channel and the buttons that were General's card.
    ("updates", Page::Updates),
    ("appearance", Page::Appearance),
    ("notifications", Page::Notifications),
    ("shortcuts", Page::Shortcuts),
    ("dictation", Page::Dictation),
    ("projects", Page::Projects),
    ("terminal", Page::Terminal),
    ("agents", Page::Agents),
    ("rail", Page::Rail),
    ("tools", Page::Tools),
];

#[gpui_kit::test]
fn every_named_control_on_a_page_of_the_settings_is_24_points_each_way_to_hit_or_is_not_one_to_press(cx: &mut TestAppContext) {
    // The Agents page lists the agents that the computer has, and a card of Claude Code is here where its own program is. A computer with none has no rows, and the page
    // then draws the two lines of its empty list in the place of the rows, so that the rule was held to another page than a developer's. The computer is
    // given a stand-in `claude` that does nothing (`testkit::programs_first`), and the rows are drawn whether or not it has the agent. MENDED TO THE NEW FACT: the stand-in was `npx`, and
    // the card was there for the adapter that `npx` runs; an agent is here only where its own program is.
    let _here = crate::testkit::programs_first::with(&["claude"]);
    let mut misses = String::new();
    for (name, page) in PAGES_TO_HIT {
        let (_guard, handle, _view) = settings_window(cx, page, &Config::default());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("settings-body"), "the {name} page is drawn");
        for line in crate::controls::under_hit(NOT_PRESSED) {
            misses.push_str(&format!("{name}: {line}\n"));
        }
    }
    assert!(
        misses.is_empty(),
        "controls of the settings that are under {} points a side, in the box that the pointer finds them in (`controls::hit_box` pads one):\n{misses}",
        crate::controls::HIT
    );
}

#[gpui_kit::test]
fn a_press_on_the_words_of_a_switch_flips_it_as_a_press_on_the_switch_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // MENDED to the new fact (the page in five tabs): the row is in a fold lower on the page than the card it stood in, so the page is taken down to it first.
    let switch = super::agent_list::scrolled_to(cx, handle, &view, "copy-on-select").at("copy-on-select");
    let on = said(cx, &view).contains("copy on select: true");
    // The title of the row is at the left of the switch, on its line, and the row goes the width of the page: a press well to the left of
    // the switch is on the row and on nothing else.
    press(cx, handle, switch.x - 240.0, switch.middle());
    assert_eq!(*picked.borrow(), [Pick::CopyOnSelect(!on)], "the row of a switch is the switch's");
    // And a press on the switch itself is heard once, not once by the switch and once more by its row.
    press(cx, handle, switch.x + 18.0, switch.middle());
    assert_eq!(*picked.borrow(), [Pick::CopyOnSelect(!on), Pick::CopyOnSelect(!on)], "a press on the switch is heard once");
}

#[gpui_kit::test]
fn a_press_on_the_points_over_and_under_a_switch_flips_it_and_is_heard_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // MENDED to the new fact (the page in five tabs): `Copy on select` is a row of the fold `Pasting and links`, lower on the page than the card it stood in, so the page is taken down to it first.
    let switch = super::agent_list::scrolled_to(cx, handle, &view, "copy-on-select").at("copy-on-select");
    assert!(same(switch.h, crate::controls::HIT), "the named box is the one the pointer finds the switch in: {switch:?}");
    let on = said(cx, &view).contains("copy on select: true");
    // The switch is drawn 20 high in the middle of its box of 24: one point in from the top edge and the foot are two that it does not cover.
    press(cx, handle, switch.x + 18.0, switch.y + 1.0);
    press(cx, handle, switch.x + 18.0, switch.bottom() - 1.0);
    assert_eq!(*picked.borrow(), [Pick::CopyOnSelect(!on), Pick::CopyOnSelect(!on)], "once for each press");
}

#[gpui_kit::test]
fn a_press_just_over_or_under_a_choice_picks_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let segment = drawn(cx, handle).at("agent-icons-colour");
    // MENDED to the new fact (rule 8): the named box is the choice's whole box, as high as the track (24), and the pill is 18 high in the middle of it, three points in from each edge
    // (`controls::segment_corners`); a point and a half in from the box's edge is over the pill's rim, on the choice.
    press(cx, handle, segment.x + segment.w / 2.0, segment.y + 1.5);
    assert_eq!(picked.borrow().len(), 1, "a press over the pill is a press on the choice: {:?}", picked.borrow());
    press(cx, handle, segment.x + segment.w / 2.0, segment.bottom() - 1.5);
    assert_eq!(picked.borrow().len(), 2, "and so is one under it: {:?}", picked.borrow());
}
