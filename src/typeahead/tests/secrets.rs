//! What looks like a secret, and what must not be taken for one.

use crate::typeahead::secret::looks_secret;

#[test]
fn lines_that_hold_or_name_a_secret_are_secrets() {
    let secrets = [
        "export OPENAI_API_KEY=sk-proj-abcdefghijklmnopqrstuvwxyz0123456789",
        "export GITHUB_TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789",
        "curl -H \"Authorization: Bearer abc123\" https://api.example.com/v1/me",
        "mysql -u root --password=hunter2",
        "gpg --passphrase x file",
        "export DB_PASSWORD=x",
        "git clone https://me:hunter2@github.com/x/y.git",
        "aws configure set aws_secret_access_key abc",
        "STRIPE_KEY=sk_live_abc123 node app.js",
        "echo AKIAIOSFODNN7EXAMPLE > creds",
        "npm config set //registry.npmjs.org/:_authToken=npm_abcdefghijklmnopqrstuvwxyz0123456789",
        "echo eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0 | cut -d. -f2",
        "echo \"-----BEGIN RSA PRIVATE KEY-----\"",
        "echo Qm9vZ2xlU2VjcmV0S2V5MTIzNDU2Nzg5MEFiQ2RFZg== | base64 -d",
        "SSH_AUTH_SOCK=/tmp/x ssh host",
        "export SESSION_COOKIE=abc",
        "docker login -u me --password-stdin",
        "export slack=xoxb-123456789012-abcdefghijklmnop",
    ];
    for line in secrets {
        assert!(looks_secret(line), "{line}");
    }
}

#[test]
fn ordinary_lines_are_not_secrets() {
    let plain = [
        "git status",
        "cargo test --locked --release --features offscreen suggest::",
        "cd ~/projects/cursio",
        "docker run -p 8080:80 nginx",
        "ls -la /Users/casey2/Projects/cursio-par/something-long/another-folder-with-a-long-name-123",
        "ssh macmini",
        "rm -rf target",
        "export PATH=$HOME/bin:$PATH",
        "git log --oneline -n 20",
        "curl https://example.com/health",
        "git checkout 3f2a9c1d4e5b6a7988990011223344556677889a",
        "omp --resume 01a164ee-86bf-71c6-93aa-85b4376adadf",
        "ssh-add ~/.ssh/id_ed25519",
        "echo $KEYBOARD",
        "python3 -m http.server 8000",
        "make keys",
        "git commit -m \"fix the typo in the readme\"",
    ];
    for line in plain {
        assert!(!looks_secret(line), "{line}");
    }
}

#[test]
fn a_line_longer_than_any_that_is_read_is_left_out_whatever_it_holds() {
    use crate::typeahead::secret::MOST_BYTES;
    // Up to the bound a line is read as ever; one byte past it nobody reads it word by word (the gate of r113: ten megabytes of words
    // took 15 s of CPU time, and every caller has dropped a line of more than 600 characters before it asks, so nothing that is kept changes).
    assert!(!looks_secret(&"a".repeat(MOST_BYTES)));
    assert!(looks_secret(&"a".repeat(MOST_BYTES + 1)));
    assert!(!looks_secret(&"ab ".repeat(2_000)));
    assert!(looks_secret(&"ab ".repeat(4_000)));
    assert!(looks_secret(&"ab ".repeat(3_500_000)));
}
