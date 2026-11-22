//! The line that a pane's Thread is typed with again (`chat_command_for_product`) takes the pane's own recorded line only where it is the line of the agent that is asked for: a
//! pane that went on with another agent can still hold the line of the one before it, and that line starts the wrong agent for the one in front.

use super::chat_command_for_product;
use crate::sessions::Product;

#[test]
fn a_recorded_line_is_taken_only_where_it_is_the_line_of_the_agent_asked_for() {
    let omp_own = Product::Omp.chat(None).expect("omp has a Thread line");
    let grok_own = Product::Grok.chat(None).expect("Grok has a Thread line");
    assert_ne!(omp_own, grok_own);

    // omp's line, asked for by the pane that goes on with Grok: Grok's own default line, and never omp's program; with a session, the agent's own line goes back to it.
    assert_eq!(chat_command_for_product(Product::Grok, Some(omp_own.as_str()), &[], None), Some(grok_own.clone()));
    let resumed = chat_command_for_product(Product::Claude, Some(omp_own.as_str()), &[], Some("sess-7")).expect("Claude Code resumes");
    assert!(resumed.contains("--resume sess-7") && resumed.contains("claude-agent-acp") && !resumed.contains("omp --mode"), "{resumed}");

    // omp's line for omp stays what it was recorded as (the program that was chosen for it, and the words of Cursio's own that the line carries), minus the session it was in.
    let chosen = "\"$CURSIO_BIN\" acp --name omp --tools all --resume old -- /opt/omp/bin/omp --mode rpc";
    assert_eq!(
        chat_command_for_product(Product::Omp, Some(chosen), &[], None).as_deref(),
        Some("\"$CURSIO_BIN\" acp --name omp --tools all -- /opt/omp/bin/omp --mode rpc")
    );

    // The name in the line is judged first, and the program after the `--` where the line says no name that is known.
    let by_program = "\"$CURSIO_BIN\" acp -- grok --no-auto-update agent stdio --verbose";
    assert_eq!(chat_command_for_product(Product::Grok, Some(by_program), &[], None).as_deref(), Some(by_program));
    assert_eq!(chat_command_for_product(Product::Omp, Some(by_program), &[], None), Some(omp_own.clone()), "Grok's program is not omp's");
    let unnamed_name = "\"$CURSIO_BIN\" acp --name Mystery -- /opt/omp/bin/omp --mode rpc";
    assert_eq!(chat_command_for_product(Product::Omp, Some(unnamed_name), &[], None).as_deref(), Some(unnamed_name));
    let named_for_another = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /opt/omp/bin/omp --mode rpc";
    assert_eq!(chat_command_for_product(Product::Omp, Some(named_for_another), &[], None), Some(omp_own), "the name that is known says whose it is, whatever the program is");

    // A line that names nothing that is known is not taken: not for the agent that is asked for either.
    let stranger = "\"$CURSIO_BIN\" acp --name Mystery -- /opt/mystery/agent --serve";
    assert_eq!(chat_command_for_product(Product::Grok, Some(stranger), &[], None), Some(grok_own));
}
