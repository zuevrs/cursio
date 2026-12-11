//! The three facts of a card about its tools (build88 h3 and h4, fix188 t2): how the agent is given Cursio's tools (`tools_door`), whether it has a
//! question tool of its own (`lacks_question_tool`), and whether it refuses a tool server that is a program (`refuses_programs`). Every card but
//! the six of dsh, Codex, Cursor Agent, OpenCode, Gemini CLI and Hermes Agent says what it always did: a program, a question tool of its own, and programs that it starts.
//! A new fact about one agent goes into its card; a card that changes one of these says so here, over the line, and moves only itself.
//! The road of pi that Cursio drives itself has a card of its own for them (`pi_rpc::SPEC`), pinned in `pi_ask_tests`.

use super::*;

#[test]
fn only_dsh_codex_cursor_opencode_gemini_and_hermes_take_their_tools_at_an_address_and_only_they_lack_a_question_tool() {
    // fix188 t2: Codex joined dsh when its card was flipped (its Default collaboration mode has no tool that asks the person, and its adapter says it
    // takes an address). The commit that made it is `t2 (flip)`; reverting that commit alone puts this pin back to dsh.
    // Mended to the new fact (2026-11-19): Cursor Agent joined them. Real turns in its default mode and in `plan` found no question tool in any
    // of them (`AskQuestion isn't available in this session`), and its real `initialize` says `mcpCapabilities` `{"http": true, "sse": true}`.
    // The commit that flipped its card is one commit with this line; reverting it alone puts this pin back to dsh and Codex.
    // Mended to the new fact (b4733): OpenCode joined them. Its own question tool is switched off for `opencode acp` (ACP cannot answer it), so a Thread of it asked nothing with
    // a card. The commit that flipped its card is one commit with this line; reverting it alone puts this pin back to dsh, Codex and Cursor Agent.
    // Mended to the new fact (b5379): Devin is given no list at all, a third door (`File`): a real 3000.14.30821 answered `session/new` with one program in `mcpServers` and then said
    // `No servers found`, for it starts only the servers of its own list (`acp/tests/devin_tools_door.rs` has the exchange). The commit that gave it the door is one commit with this line.
    // Mended to the new fact (2026-12-06, the real cell X3 C08): Gemini CLI joined them. Asked for its question tool it said in every mode that it has none and asked in plain text, and its real `initialize`
    // says `mcpCapabilities` `{"http": true, "sse": true}`, so Cursio's own tool reaches it at the address of the Thread. The commit that flipped its card is one commit with this line.
    // Mended to the new fact (its question tool): Hermes Agent joined them. It lacks a question tool too (the same cell), and its real `initialize` has no `mcpCapabilities` but a real `session/new` that named
    // a server at an address was taken all the same, so its card says the address itself (`takes_an_address_unsaid`). The commit that flipped its card is one commit with this line.
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let by_address = matches!(vendor, VendorId::Dsh | VendorId::Codex | VendorId::Cursor | VendorId::OpenCode | VendorId::Gemini | VendorId::Hermes);
        let door = match vendor {
            _ if by_address => ToolsDoor::Http,
            VendorId::Devin => ToolsDoor::File,
            _ => ToolsDoor::Stdio,
        };
        assert_eq!(card.tools_door, door, "{}: how it is given its tools", card.key);
        assert_eq!(card.lacks_question_tool, by_address, "{}: whether Cursio gives it a tool to ask the person", card.key);
    }
}

#[test]
fn only_hermes_takes_an_address_that_its_handshake_does_not_say_and_a_card_that_says_so_has_the_address_for_its_door() {
    // `takes_an_address_unsaid` is read only where `initialize` says nothing of `http` (`Doorway::learn`), and it is what makes a handshake with no `mcpCapabilities` give the address. It is a fact of
    // Hermes Agent alone (a real `session/new` with a server at an address was taken, with no word of it in its handshake); no other card says it, and a card that does has `Http` for its door.
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let says = card.acp_quirks.takes_an_address_unsaid();
        assert_eq!(says, vendor == VendorId::Hermes, "{}: whether its card says an address that its handshake does not", card.key);
        assert!(!says || card.tools_door == ToolsDoor::Http, "{}", card.key);
    }
}

#[test]
fn the_card_that_lacks_a_question_tool_takes_its_tools_at_an_address() {
    // The question tool is listed by the Thread's own door, the one way in that leads back to the Thread: a card that lacks the tool and takes
    // a program has no way to be given it, so such a card is a mistake of the table, not a choice.
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        assert!(!card.lacks_question_tool || card.tools_door == ToolsDoor::Http, "{}", card.key);
    }
}

#[test]
fn only_dsh_refuses_a_program_and_a_card_that_refuses_one_takes_its_tools_at_an_address() {
    // `refuses_programs` is what keeps the person's other tool servers out of a Thread that is given its tools at an address: the card of an agent
    // that starts programs says false, and such an agent is given them beside Cursio's own address. A card that refuses programs and is given
    // one all the same would end its session in an error, so it must say `Http`.
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        assert_eq!(card.refuses_programs, vendor == VendorId::Dsh, "{}: whether the person's tool servers are left out of its Thread", card.key);
        assert!(!card.refuses_programs || card.tools_door == ToolsDoor::Http, "{}", card.key);
    }
}

#[test]
fn no_card_tells_its_agent_that_this_program_runs_commands_for_it() {
    // fix188 t3 is a spike: `client_terminal` (ACP `clientCapabilities.terminal`) is false for every agent, because a command that the client runs is
    // outside the agent's own sandbox and no real turn of it has been looked at. The only thing that turns it on is a stand-in begun with
    // `cursio acp --client-terminal`; a card that says true later is a deliberate commit that changes this line and says why.
    for vendor in VendorId::ALL {
        assert!(!vendor.spec().client_terminal, "{}: told that the client runs its commands", vendor.spec().key);
    }
}
