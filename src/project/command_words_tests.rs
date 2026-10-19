//! What a program of a pane is called: the words a person typed, read back from the arguments of the process.

use super::{command_words, is_cursio_helper};

fn args(line: &[&str]) -> Vec<String> {
    line.iter().map(|word| (*word).to_string()).collect()
}

fn words(line: &[&str]) -> String {
    command_words(&args(line), "fallback")
}

#[test]
fn a_program_is_called_by_what_was_typed_and_not_by_the_file_that_runs() {
    // An interpreter that runs a script is told with it; a tool that is installed as a script is its own name.
    assert_eq!(words(&["node", "server.js"]), "node server.js");
    assert_eq!(words(&["node", "/Users/me/app/server.js"]), "node server.js");
    assert_eq!(words(&["node", "--inspect", "src/server.js", "--port", "3000"]), "node server.js");
    assert_eq!(words(&["node", "/opt/homebrew/bin/npm", "run", "dev"]), "npm run dev");
    assert_eq!(words(&["node", "./node_modules/.bin/vite"]), "vite");
    assert_eq!(words(&["python3", "manage.py", "runserver", "0.0.0.0:8000"]), "python3 manage.py runserver");
    assert_eq!(words(&["python3", "-m", "http.server", "8000"]), "python3 -m http.server");
    assert_eq!(words(&["java", "-jar", "app.jar"]), "java app.jar");
    assert_eq!(words(&["bun", "run", "dev"]), "bun run dev");
    // Code given on the command line has no name but the interpreter's.
    assert_eq!(words(&["node", "-e", "console.log(1)"]), "node");
}

#[test]
fn what_a_program_was_told_to_do_is_kept_while_it_is_plain_words() {
    assert_eq!(words(&["/Users/me/.cargo/bin/cargo", "build", "--release"]), "cargo build");
    assert_eq!(words(&["cargo", "test", "-p", "cursio"]), "cargo test");
    assert_eq!(words(&["docker", "compose", "up", "-d"]), "docker compose up");
    assert_eq!(words(&["npm", "run", "serve:dev", "--", "--port", "1"]), "npm run serve:dev");
    // A path or a flag ends the words: a test file is not a part of the name.
    assert_eq!(words(&["pytest", "tests/test_a.py", "-x"]), "pytest");
    assert_eq!(words(&["tail", "-f", "log.txt"]), "tail");
    // Three words at most.
    assert_eq!(words(&["make", "build", "test", "install", "all"]), "make build test");
    assert_eq!(words(&["sleep", "600"]), "sleep 600");
}

#[test]
fn a_shell_that_was_given_a_line_is_told_by_the_line() {
    assert_eq!(words(&["sh", "-c", "sleep 600"]), "sleep 600");
    assert_eq!(words(&["/bin/zsh", "-c", "cd app && npm start"]), "cd app");
    assert_eq!(words(&["-zsh"]), "zsh");
    assert_eq!(words(&["bash", "-l"]), "bash");
}

#[test]
fn what_cannot_be_read_is_called_by_the_name_the_system_gave() {
    assert_eq!(command_words(&[], "pid-7"), "pid-7");
    assert_eq!(command_words(&args(&[""]), "pid-7"), "pid-7");
}

#[test]
fn only_cursios_own_helpers_are_helpers() {
    assert!(is_cursio_helper(&args(&["cursio", "acp", "--name", "omp", "--", "omp"])));
    assert!(is_cursio_helper(&args(&["/Applications/Cursio.app/Contents/MacOS/cursio", "mcp"])));
    assert!(is_cursio_helper(&args(&["cursio", "hooks", "event"])));
    // What a person runs of Cursio's command line is a program of theirs, and so is a program that is only called alike.
    assert!(!is_cursio_helper(&args(&["cursio", "screen"])));
    assert!(!is_cursio_helper(&args(&["cursio"])));
    assert!(!is_cursio_helper(&args(&["omp", "acp"])));
    assert!(!is_cursio_helper(&[]));
}
