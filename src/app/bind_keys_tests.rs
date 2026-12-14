//! The window's keys after k2 against the keys before it: `keymap/old_keys.txt` is the list that the hand-written `bind_keys` made (one binding a
//! line: chord, action, context, in the order it bound them), dumped before the table existed. The table must make the same keys: the same lines,
//! and where two bindings are for the same chord in the same context, the same one wins.

use super::*;
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

const OLD_KEYS: &str = include_str!("../keymap/old_keys.txt");

/// A binding as a line of the old list: the chord, the action (with the number or the key it takes), the context.
fn said(binding: &KeyBinding) -> String {
    let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
    let action = binding.action();
    let name = action.name();
    let action = if let Some(select) = action.as_any().downcast_ref::<SelectTab>() {
        format!("{name}({})", select.0)
    } else if let Some(gpui_kit::Unbind(inner)) = action.as_any().downcast_ref::<gpui_kit::Unbind>() {
        format!("{name}({inner})")
    } else {
        name.to_string()
    };
    let context = binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default();
    format!("{chord}\t{action}\t{context}")
}

/// What `bind_keys` bound after the library's keys, in order, as lines.
fn bound_now(cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let library = cx.key_bindings().borrow().bindings().count();
        bind_keys(cx);
        let all: Vec<KeyBinding> = cx.key_bindings().borrow().bindings().cloned().collect();
        all.iter().skip(library).map(said).collect()
    })
}

/// The lines grouped by chord and context, each group in the order it was bound: what decides which of two bindings of one key wins.
fn by_place(lines: &[String]) -> BTreeMap<(String, String), Vec<String>> {
    let mut places: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for line in lines {
        let mut cells = line.split('\t');
        let (chord, action, context) = (cells.next().unwrap(), cells.next().unwrap(), cells.next().unwrap_or_default());
        places.entry((context.to_string(), chord.to_string())).or_default().push(action.to_string());
    }
    places
}

#[gpui_kit::test]
fn the_table_binds_every_key_that_the_hand_written_list_bound_and_no_other(cx: &mut TestAppContext) {
    let now = bound_now(cx);
    let old: Vec<String> = OLD_KEYS.lines().map(str::to_string).collect();
    let (mut now_sorted, mut old_sorted) = (now.clone(), old.clone());
    now_sorted.sort();
    old_sorted.sort();
    let gone: Vec<&String> = old_sorted.iter().filter(|line| !now_sorted.contains(line)).collect();
    let new: Vec<&String> = now_sorted.iter().filter(|line| !old_sorted.contains(line)).collect();
    assert!(gone.is_empty() && new.is_empty(), "no longer bound: {gone:#?}\nbound now and not before: {new:#?}");
    assert_eq!(now_sorted.len(), old_sorted.len(), "each key as many times as before");
}

#[gpui_kit::test]
fn where_two_bindings_share_a_key_and_a_context_the_same_one_comes_last(cx: &mut TestAppContext) {
    let now = bound_now(cx);
    let old: Vec<String> = OLD_KEYS.lines().map(str::to_string).collect();
    assert_eq!(by_place(&now), by_place(&old));
}

#[test]
fn the_old_list_is_the_one_the_task_dumped() {
    // The fixture is frozen: its size and its first and last lines are the facts that say it was not edited to fit.
    // 200 lines were dumped for the task; ten came after its base (New Terminal, Float pane, Ask on the side and Next unviewed file with their quiet keys
    // of the palette, and the Tab rule of the card of a side), put in the place where the hand-written list bound them, and seventeen since
    // (`build96`: t7, the settings key in the Settings' own context, which closes the settings; t5, the two keys that move a tab up and down
    // and the quiet line of each in the palette; `build99` t1: Back and Forward with their quiet keys of the palette, two lines each; `build99` t2:
    // F6 and Shift-F6 in the Workspace, alt-F6 and alt-Shift-F6 in the Terminal, and the quiet line of each in the Palette and the Terminal: eight lines).
    // Mended in r141 to the new fact: the two packs met, 215 + 4 + 8 = 227.
    // Mended again to the new fact in `fix180_thread_quality` t5 (b509): one line more, `cmd-l` for Add to prompt in the context of the change and the file that
    // are looked at, put beside Quote's line where the table binds it: 227 + 1 = 228, and the last line is the one that it always was, one place later.
    // Mended again to the new fact in `build133` t5: two lines more, `ctrl-cmd-t` for Switch Thread and Terminal in the Workspace and its quiet line in
    // the Palette, put beside Float pane's: 228 + 2 = 230, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in the walk between the person's messages: two lines more, `cmd-up` and `cmd-down` for Go to your previous and your next
    // message in the context of the Thread, put beside the Terminal's two prompt lines where the table binds them: 230 + 2 = 232, and the last line is still the one
    // that it always was, two places later.
    // Mended again to the new fact in `build280_subscriptions_place`: two lines fewer, the Tab and Shift-Tab that the card over the Usage foot kept (the context `UsageCard`), which
    // is gone with the foot: 232 - 2 = 230, and the last line is still the one that it always was, two places earlier.
    // Mended again to the new fact in b1668: four lines more, `ctrl-p` and `ctrl-n` as the line above and the line below in the Thread's field (the context
    // `Composer > Input`) and as the arrows among the rows that the field offers (`Offering > Input`), each put beside the arrow it follows where the table
    // binds it: 230 + 4 = 234, and the last line is still the one that it always was, four places later.
    // Mended again to the new fact over `his A900c` (the keys that page a Thread, `build309`): four lines more, `pageup`, `pagedown`, `home` and `end` for the
    // Thread's page up, page down, start and end in the context of the Thread, put beside the two prompt lines where the table binds them (the field's own
    // are in the deeper context `Input` and win while it has the keyboard): 234 + 4 = 238, and the last line is still the one that it always was, four places later.
    // Mended again to the new fact in the keys of the two references that the window had a command for and no chord: eight lines more,
    // each put where the table binds it: `cmd-n` for New Thread, `cmd-e` for Show what changed and `alt-cmd-enter` for Float pane (the last two with their quiet line in the
    // Palette), `ctrl-cmd-i` for Insert recent path (not quiet, so one line), `ctrl-cmd-f` for the full screen and `cmd-enter` for the split along the longer side of a
    // terminal pane: 238 + 8 = 246, and the last line is still the one that it always was, eight places later.
    // Mended again to the new fact in b3544 (Quick Look of the links on the screen): two lines more, `cmd-y` for Quick Look in the Workspace and its quiet line in the
    // Palette, put beside the F6 lines: 246 + 2 = 248, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in b3527: two lines more, `alt-cmd-w` for Close tab in the Workspace and its quiet line in the Palette, put beside Shift-Command-W's where the table binds them: 248 + 2 = 250 (the two packs that added lines met here, 246 + 2 + 2), and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in b3528: two lines more, `ctrl-shift-pageup` for Move tab left in the Workspace and its quiet line in the Palette, put beside the sign's where the table binds them: 250 + 2 = 252, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in b3529: two lines more, `ctrl-shift-pagedown` for Move tab right in the Workspace and its quiet line in the Palette, put beside the sign's where the table binds them: 252 + 2 = 254, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in b3530: one line more, `cmd-shift-up` for the start of the Thread in the context of the Thread, put beside Home's where the table binds it: 254 + 1 = 255, and the last line is still the one that it always was, one place later.
    // Mended again to the new fact in b3531: one line more, `cmd-shift-down` for the end of the Thread in the context of the Thread, put beside End's where the table binds it: 255 + 1 = 256, and the last line is still the one that it always was, one place later.
    // Mended again to the new fact in the key that opens Diagnostics: three lines more, `cmd-shift-,` for Open diagnostics in the Workspace and in the Settings' own context (put
    // beside Open settings' two) and its quiet line in the Palette (put beside Open settings' too): 256 + 3 = 259, and the last line is still the one that it always was, three places later.
    // Mended again to the new fact in the search of the text of the files: one line more, `cmd-shift-f` for Search in files in the Workspace (not quiet: the key takes the place of the list
    // that is open), put beside Find a file's where the table binds it: 246 + 1 = 247, and the last line is still the one that it always was, one place later.
    // Mended again to the new fact in the walk through the lines that the search of the files found: six lines more, `f4` and `shift-f4` for Next and Previous search result in the
    // Workspace, the quiet line of each in the Palette, and the line of each in the Terminal that lets the plain key through to a program (as F6's do), put beside Search in files'
    // where the table binds them: 247 + 6 = 253, and the last line is still the one that it always was, six places later.
    // Mended again to the new fact in the gallery of the pictures of a Thread: two lines more, `cmd-shift-'` for Show the pictures of this Thread in the Workspace and its quiet line in the
    // Palette, put after the lines of the results of the search where the table binds them: 253 + 2 = 255, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in the keys of the lines that wait for their turn (the context `QueueRows`, `app/queue_keys.rs`): seven lines more at the end of the list, `up`, `down`, `escape`, `right`, `cmd-backspace`, `enter` and `space`: 246 + 7 = 253 on its own, 268 + 7 = 275 on the stack, and the
    // last line that was dumped before them is still the one that it always was, at the same place.
    // Mended again to the new fact in the split to the left: two lines more, `cmd-shift-left` for Split pane left in the Workspace and its quiet line in the Palette, each put where
    // the table binds it: 246 + 2 = 248 on its own, 275 + 2 = 277 on the stack, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in the Undo of an archive: two lines more, `cmd-z` for Undo the last archive in the Workspace and its quiet line in the Palette, put after the gallery's
    // where the table binds them: the stack of the wave had 275, so 275 + 2 = 277, and 277 + 2 = 279 with the split to the left that stands on it; the last line is still the one that it always was, two places later.
    // Mended again to the new fact in b3644: two lines more, `ctrl-cmd-z` for Zen mode in the context of the Workspace and its quiet line in the Palette, put
    // beside the quiet lines of the other keys of the Workspace: 246 + 2 = 248 on its own, 279 + 2 = 281 on the stack, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in b3462: one line more, `cmd-shift-e` for Copy mode (the keyboard cursor of a terminal pane) in the context of the Terminal, put beside
    // the Terminal's lines for the blocks of output where the table binds it: 246 + 1 = 247 on its own, 281 + 1 = 282 on the stack, and the last line is still the one that it always was, one place later.
    // Mended again to the new fact in the list of recent agents (b3699): `ctrl-tab` and `ctrl-shift-tab` are the keys of Recent agents now, and no longer second keys of Next and Previous
    // tab, so two lines of the list name another action (and their quiet lines in the Palette go with the chords): 246 lines, as before, the first and the last the same.
    // Mended again to the new fact in b3700 (Archive session): two lines more, `cmd-shift-e` for Archive session in the Workspace and its quiet line in the Palette, put beside Quick
    // Look's where the table binds it: 248 + 2 = 250 on its own, 282 + 2 = 284 on the stack, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact of the stack, where b3700 and b3462 met: Archive session has the same chord as Copy mode, so its key is bound in the context of the Thread, where the
    // Terminal's cannot meet it (`edit::clashes` says two keys that can both be in front clash, and the Keyboard page would tell it to everyone), and a key of the Thread has no quiet line
    // in the Palette: the line of b3700 above is one line, not two: 282 + 1 = 283 on the stack, and the last line is still the one that it always was, one place later.
    // Mended again to the new fact in b3536: one line more, `ctrl-cmd-w` for Close window in no context (the window's own key, as Minimize's is), put beside Control-Command-F's where the table binds it: 283 + 1 = 284, and the last line is still the one that it always was, one place later.
    // Mended again in b3556: two lines more, `cmd-shift-m` for Fill the window with the files panel in Workspace and its quiet line in the Palette, put beside Show or hide files' where the table binds them: 284 + 2 = 286, the last line two places later.
    // Mended again in b3588: `cmd-shift-c` for Copy link to this Thread, in Chat, after Add to prompt's: 286 + 1 = 287, the last line one place later again.
    // Mended again to the new fact in the walk between the agents (b3590): four lines more, `alt-down` for Next agent and `alt-up` for Previous agent in the Workspace and the quiet line
    // of each in the Palette, put beside Next tab's and Previous tab's where the table binds them: 287 + 4 = 291, and the last line is still the one that it always was, four places later.
    // Mended again to the new fact in the key that shows what hides at the top for a few seconds (b3546): two lines more, `alt-cmd-b` for it in the Workspace and its quiet line in the
    // Palette, each put beside Focus Sessions' where the table binds it: 246 + 2 = 248 on its own, 291 + 2 = 293 on the stack.
    // Mended again to the new fact in the key that draws the heads of the panes for a few seconds (b3547): two lines more, `alt-cmd-shift-t` for it in the Workspace and its quiet line in the Palette,
    // each put beside Zoom pane's where the table binds it: 248 + 2 = 250 on its own, 293 + 2 = 295 on the stack, and the last line is still the one that it always was, four places later (line 288 of the file).
    // Mended again to the new fact in b3538 (Install update when idle): two lines more, `alt-cmd-shift-u` for it in the Workspace and its quiet line in the Palette, put beside Archive session's
    // where the table binds it: 295 + 2 = 297 on the stack, and the last line is still the one that it always was, two places later (line 290 of the file).
    // Mended again to the new fact in the key that opens the branch picker: two lines more, `alt-cmd-.` for Open the branch picker in the Workspace and its quiet line in the Palette, put
    // after Show what changed's where the table binds them: 297 + 2 = 299 on the stack, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in Command-A in the viewer of a file and of a change: one line more, `cmd-a` for Select all in the Peek context, put after the Terminal's where the
    // table binds it: 299 + 1 = 300 on the stack, and the last line is still the one that it always was, one place later.
    // Mended again to the new fact in Control-G in the viewer of a file: one line more, `ctrl-g` for Go to line in the Peek context (it has no quiet line in the Palette: that is for the
    // Workspace's keys), put after the branch picker's where the table binds it: 300 + 1 = 301 on the stack, and the last line is still the one that it always was, one place later.
    // Mended again to the new fact in the four ways back to a pane that had the keyboard: eight lines more, `ctrl-cmd-r`, `ctrl-cmd-shift-r`, `ctrl-cmd-b` and `ctrl-cmd-shift-b` for Go to recent pane, Go to recent pane in tab, Focus back in window and Focus back in tab
    // in the Workspace and the quiet line of each in the Palette, each put where the table binds it: 301 + 8 = 309 on the stack, and the last line is still the one that it always was, eight places later (line 302 of the file).
    // Mended again to the new fact of the stack (the e2e of tail f557, 2026-11-24; the pack_wv_terminalb_2 row b3627): one line more, `cmd-g` for Go to recent folder in the key context `Prompt` (the pane's, where a shell waits for a command
    // and no find bar is open), put after Insert recent path's where the table binds it: 309 + 1 = 310 on the stack, and the last line is still the one that it always was, one place later.
    // Mended again to the new fact of the stack (b3579 on the stack of terminalb_2): one line more, `ctrl-shift-/` for Show keyboard shortcuts in no context (the window's own key; it is not quiet, so it has no quiet line in the Palette),
    // put beside Copy link to this Thread's where the table binds it: 310 + 1 = 311 on the stack, and the last line is still the one that it always was, one place later.
    // Mended again to the new fact in b3539: two lines more, `alt-cmd-shift-n` for New Thread on computer in the Workspace and its quiet line in the Palette, each put beside New Terminal's where the
    // table binds it: 311 + 2 = 313 on the stack, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in the Hard reload of a Browser pane (b3811): one line more, `cmd-shift-r` for Hard reload in the context `Browser`, put after Rename tab's where the table binds it (it has
    // no quiet line in the Palette: that is for the Workspace's keys): 313 + 1 = 314 on the stack, and the last line is still the one that it always was, one place later.
    // Mended again to the new fact in b3576 (Shift-Tab steps the mode): one line more, `shift-tab` for Cycle mode in the context of the Thread's field (`Composer > Input`), put beside
    // `ctrl-r`'s where the table binds it: 314 + 1 = 315 on the stack, and the last line is still the one that it always was, one place later.
    // Mended again to the new fact in b3628 (Open a link on the screen): one line more, `cmd-shift-h` for the list of the links of the screen in the Workspace (not quiet: it is a list, so its
    // key is heard with the palette open and has no line of its own in the Palette), put beside Quick Look's where the table binds it: 315 + 1 = 316 on the stack, and the last line is still the one that it
    // always was, one place later.
    // Mended again to the new fact in the Redo of an archive (b3604): two lines more, `cmd-shift-z` for Redo the last archive in the Workspace and its quiet line in the Palette, put after Undo
    // the last archive's where the table binds them: 316 + 2 = 318, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in b3822 (Shift-Command-W is Close window's and Close tab has Option-Command-W alone): the line of `ctrl-cmd-w` for Close window is the line of `cmd-shift-w` now, in no
    // context, and Close tab's two lines of `cmd-shift-w` (in the Workspace, and its quiet line in the Palette) are gone: 318 - 2 = 316 on the stack, and the last line is still the one that it always
    // was, two places earlier.
    // Mended again to the new fact in b4151 (Control-J and Control-K move the highlight of the palette's lists): two lines more, `ctrl-j` and `ctrl-k` with no action in the context
    // `Palette > Input`, put after the field's last line of keys where `field_keys_as` binds them: 316 + 2 = 318 on the stack, and the last line is still the one that it always was, two places later.
    // Mended again to the new fact in the key of the funnel of the tab list (b2515): two lines more, `alt-cmd-i` for Show only what the agents do in the Workspace and its quiet line in the Palette, each put
    // beside Show the board's where the table binds them: 318 + 2 = 320 on the stack, and the line that closes the offer is two places later (line 310 of the file).
    // Mended again to the new fact in b4180 (the key back from the field of a Thread): one line more, `alt-shift-tab` for Go back from the field in the context of the Thread, put after End's two where the
    // table binds it: 320 + 1 = 321 on the stack, and the line that closes the offer is one place later (line 311 of the file).
    // Mended again to the new fact in Mark as unread (his b4146): two lines more, `alt-cmd-u` for it in the Workspace and its quiet line in the Palette, put at the end of the list (no other line has that chord): 321 + 2 = 323 on the stack.
    // Mended again to the new fact in b4778 (no key of the window acts behind an open menu): 103 lines more at the end of the list, the quiet line of each chord that is quiet behind the palette (all of
    // those lines but Tab and Shift-Tab, which are the palette's own rule and not a quiet row's) in the context `PopupMenu`, which is the model's menu with its levels of effort and the library's drop-down of
    // the mode and of every other chip: 323 + 103 = 426 on the stack, and the line that closes the offer is still where it was (line 311 of the file).
    // Mended again to the new fact in Control-S in the field of a Thread of Claude Code (it puts the draft aside): one line more, `ctrl-s` for it in the context of the field (`Composer > Input`), put at the end of the
    // list (no other line has that chord): 426 + 1 = 427 on the stack, and the line that closes the offer is still where it was (line 311 of the file).
    // Mended again to the new fact in the three keys of the field of a Thread that switch what the footer shows (`chat_ui/key_steps.rs`): three lines more, `alt-p` for the next model, `alt-t` for the next
    // level of thinking and `alt-o` for fast mode, each in the context of the Thread (`Chat`), put at the end of the list (no other line has those chords, and a key of the Thread has no quiet line): 427 + 3 = 430
    // on the stack, and the line that closes the offer is still where it was (line 311 of the file).
    // Mended again to the new fact in Control-G in the field of a Thread (it hands the draft to the person's editor): one line more, `ctrl-g` for it in the context of the field (`Composer > Input`), put at the
    // end of the list (the Peek context's `ctrl-g` for Go to line is another context): 430 + 1 = 431 on the stack, and the line that closes the offer is still where it was (line 311 of the file).
    // Mended again to the new fact in the keys that move a line that waits for its turn (the context `QueueRows`): two lines more, `shift-up` and `shift-down`, put after the other keys of that context where
    // the table binds them: 431 + 2 = 433, and the line that closes the offer is still where it was (line 311 of the file).
    let lines: Vec<&str> = OLD_KEYS.lines().collect();
    assert_eq!(lines.len(), 433);
    assert_eq!(lines[0], "cmd-q\tcursio::Quit\t");
    assert_eq!(lines[311], "escape\tcursio::OfferClose\tOffering > Input");
}
