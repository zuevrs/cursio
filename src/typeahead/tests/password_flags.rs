//! A password given on the command line of a program that takes one there is a secret, though no word of the line names one (t4 of the
//! outbound audit): the line is not offered back in grey and is not kept in Cursio's own file. None of these is a real password.

use crate::typeahead::secret::looks_secret;

#[test]
fn a_password_given_as_the_flag_of_the_program_that_takes_it_is_a_secret() {
    let secrets = [
        "mysql -u root -phunter2 shop",
        "mysqldump -u root -phunter2 shop > shop.sql",
        "sudo mysqladmin -phunter2 status",
        "sshpass -p hunter2 ssh me@box",
        "sudo sshpass -p 'hunter2' scp f me@box:",
        "curl -u me:hunter2 https://api.example.com/v1/me",
        "curl --user me:hunter2 https://api.example.com",
        "curl --user=me:hunter2 https://api.example.com",
        "curl -ume:hunter2 https://api.example.com",
        "wget --user me -U me:hunter2 https://example.com/x",
        "redis-cli -h cache -a hunter2 ping",
        "docker login -u me -p hunter2 registry.example.com",
        "mongosh --host db -u root -p hunter2",
        "unzip -P hunter2 archive.zip",
        "7z x -phunter2 archive.7z",
        "ssh-keygen -t ed25519 -N hunter2 -f key",
        "openssl enc -aes-256-cbc -pass pass:hunter2 -in a -out b",
        "curl -H \"Authorization: Basic dXNlcjpwYXNz\" https://api.example.com",
        "curl -H 'Cookie: sid=abc' https://example.com",
        "curl -b 'sid=abc' https://example.com",
        // A long flag that carries the password may be given its value after an `=`.
        "redis-cli --pass=hunter2 ping",
    ];
    for line in secrets {
        assert!(looks_secret(line), "{line}");
    }
}

#[test]
fn the_shapes_of_keys_that_a_report_takes_out_are_the_shapes_that_a_line_is_not_kept_for() {
    for key in [
        "hvs.CAESIJlwZ1234567890abcdefghijklmnop",
        "dop_v1_0123456789abcdef0123456789abcdef0123456789abcdef",
        "shpat_0123456789abcdef0123456789abcdef",
        "whsec_0123456789abcdefghijklmnop",
        "hf_0123456789abcdefghijklmnopqrstuvwx",
        "xai-0123456789abcdefghijklmn",
        "sk_live_0123456789abcdefghijklmnop",
        "ya29.a0AfH6SMB0123456789abcdef",
    ] {
        assert!(looks_secret(&format!("vault login {key}")), "{key}");
        assert!(looks_secret(&format!("echo {key} > key")), "{key}");
    }
}

#[test]
fn a_line_with_the_same_flags_of_other_programs_and_no_password_is_no_secret() {
    let plain = [
        "mkdir -p build/out",
        "cp -p a b",
        "ssh -p 2222 box",
        "scp -P 22 f box:",
        "docker run -p 8080:80 nginx",
        "docker login registry.example.com",
        "docker ps -a",
        "mysql -p",
        "mysql -u root shop",
        "mysqldump --no-data -u root shop",
        "curl -u me https://api.example.com",
        "curl -u me: https://api.example.com",
        "curl -I https://example.com/health",
        "curl -H 'Accept: application/json' https://api.example.com",
        "unzip archive.zip -d out",
        "zip -r out.zip dir",
        "ssh-keygen -t ed25519 -N \"\" -f key",
        "redis-cli -h cache ping",
        "openssl enc -aes-256-cbc -pass env:ENC -in a -out b",
        "openssl x509 -in cert.pem -noout -dates",
        "wget https://example.com/file.tgz",
        "mongosh --host db",
        "7z x archive.7z",
    ];
    for line in plain {
        assert!(!looks_secret(line), "{line}");
    }
}
