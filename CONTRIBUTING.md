# Contributing to Cursio

Issues are welcome: a fault you met, something that surprised you, an agent you would like Cursio to know. [Open one](https://github.com/zuevrs/cursio/issues/new/choose) and the form asks for what helps. A bug report carries the output of `cursio doctor`, which says what is set up for Cursio and what is not, and changes nothing. Read it before you paste it.

Everyone who takes part follows the [Code of Conduct](CODE_OF_CONDUCT.md). A security problem is not for a public issue: [SECURITY.md](SECURITY.md) says where to send it.

## A small fix

A small fix is a pull request. Keep it to one change, and put a test with it that fails without the fix and passes with it, beside the code it covers. Before you send it, these two lines pass on your Mac, where `NAME` is part of the name of what you touched:

```sh
cargo check --locked --release --features offscreen
cargo test --locked --release --features offscreen NAME
```

Do not run `cargo fmt`: the code is not rustfmt-formatted, and a change to whole files cannot be reviewed. [docs/REFERENCE.md](docs/REFERENCE.md#working-on-the-code) has the other two lines of the loop (the build with no window, and clippy) and says where things are.

## A larger change

Start as an issue. Say what you want to change and why, and wait for an answer before you write it: a large pull request that nobody asked for is the one that costs you the most if it does not fit.

## How a change gets in

This repository is exported from a working tree. A merged pull request is replayed there with you as co-author, and the next export shows it here.

There is no contributor licence agreement to sign. What you send is licensed as the project is, under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), as the licence files say.

Write it yourself, or say which agent did. A pull request that cannot be reviewed in a few minutes is closed with a kind note: split it, or open an issue first.

## Build it

You need a Mac and Rust 1.99.1 or newer.

```sh
git clone https://github.com/zuevrs/cursio.git
cd cursio
./bundle.sh
open target/Cursio.app
```

`./bundle.sh` builds the release binary and wraps it as `target/Cursio.app`. With the two Linux Rust targets added (`rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl`) it also builds the programs that "Install there" puts on a Linux server; `CURSIO_LINUX=0 ./bundle.sh` leaves them out. `CURSIO_WINDOWS_EXE=/path/to/cursio.exe ./bundle.sh` adds the program that "Install there" puts on a Windows PC: the file that a Windows computer built with `cargo build --locked --release --no-default-features` (a Mac cannot link it; [docs/RELEASE.md](docs/RELEASE.md) says how it is carried). `CURSIO_MAC_ARCH=x86_64 ./bundle.sh`, with `rustup target add x86_64-apple-darwin` done first, makes the app for a Mac with an Intel processor, and stops if the program it made is not for that processor. [docs/REFERENCE.md](docs/REFERENCE.md#working-on-the-code) says how the code builds four ways and how it is tested.

## Pictures

The pictures of the pages are in `docs/img`: a PNG with `-light` and `-dark` in its name is one picture in two looks, and the GIFs are in `gif/`. `sh docs/check_links.sh` checks the links of the pages and the pictures: a PNG is at most 450 KiB, all of them together at most 4 MiB, and a picture that no page shows is a fault. Two GIFs are shown by no page now, and they are kept: [three panes side by side](docs/img/gif/hero.gif), and [a Manager, its helpers and the Board](docs/img/gif/manager-board.gif). The picture that shows when the repository's address is shared is [docs/img/social-preview.png](docs/img/social-preview.png), 1280 by 640 pixels and under 1 MB: `sh launch/check_preview.sh` checks that, and `sh launch/check_readme.sh` checks that the README stays one sentence, one picture and a few short parts.
