//! The built-in schemes and their terminal palettes. The first two use Cursio's original colours.
//! The others specify the sixteen ANSI colours, background, text, cursor, selection and accent
//! from which the window derives its own colours.
//!
//! Where a published palette gives the same colour twice (its bright row repeats the normal one), the bright one here
//! is that colour made a little lighter (a little darker on a light background), so that the sixteen are all different
//! and a program that tells them apart still can. Where it gives a colour that cannot be seen on its own background
//! (Solarized's bright black on its dark ground), or one that is hardly there (Nord's, Tokyo Night's), the colour is
//! moved until it can be read: it is the one that shells and editors write their hints and comments in.

use super::{Appearance, CURSIO_DARK, CURSIO_LIGHT, Numbers, Scheme, cursio, scheme};
use cursio_core::tr;

pub(super) fn build() -> Vec<Scheme> {
    use Appearance::{Dark, Light};
    vec![
        cursio(CURSIO_DARK, tr!("Cursio Dark"), Dark),
        cursio(CURSIO_LIGHT, tr!("Cursio Light"), Light),
        // Ethan Schoonover's palette, with the ANSI colours placed as terminals place them, but for bright black, which
        // is base03 there: the colour of the background itself, so that what a program writes in it (a comment, a hint)
        // cannot be seen. Here it is a step towards base01.
        // The accent is Solarized's blue lifted to 0x5face2, in lightness only (0x268bd2 read 4.1 to 1 as a link on the pane, 3.8 on the sheet and 3.3 as the word of the
        // Board's chip, which is that blue over its own tint); the ANSI blue stays the published one (`fix14_themes_contrast`, `scheme_contrast`).
        scheme("solarized-dark", tr!("Solarized Dark"), Dark, Numbers {
            bg: 0x002b36, fg: 0x839496, cursor: 0x93a1a1, selection: 0x0b4552, accent: 0x5face2,
            ansi: [
                0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
                0x4a6a74, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xfdf6e3,
            ],
        }),
        // Its text is base01, the emphasised one: base00 on this paper is only 4.1 to 1. The accent is the blue a little
        // deeper, so that white can be written on it. White and bright white are base2 and base3 in the original: the
        // paper itself, and so not to be seen; here they are two greys that can be.
        // And a hair deeper again, 0x1c669a, for the word of the Board's chip, which is the accent over its own tint (0x1e6fa8 read 4.0 to 1 there).
        scheme("solarized-light", tr!("Solarized Light"), Light, Numbers {
            bg: 0xfdf6e3, fg: 0x586e75, cursor: 0x586e75, selection: 0xe6dfc8, accent: 0x1c669a,
            ansi: [
                0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xa6b1ae,
                0x002b36, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xc1c8c4,
            ],
        }),
        // The accent is the bright blue a step lighter, 0x8eada1: the word of the Board's chip read 4.2 to 1 on 0x83a598.
        scheme("gruvbox-dark", tr!("Gruvbox Dark"), Dark, Numbers {
            bg: 0x282828, fg: 0xebdbb2, cursor: 0xebdbb2, selection: 0x504945, accent: 0x8eada1,
            ansi: [
                0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984,
                0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xebdbb2,
            ],
        }),
        // Black is Gruvbox's dark0 here, and not its paper, which a light window cannot print on.
        scheme("gruvbox-light", tr!("Gruvbox Light"), Light, Numbers {
            bg: 0xfbf1c7, fg: 0x3c3836, cursor: 0x3c3836, selection: 0xd5c4a1, accent: 0x076678,
            ansi: [
                0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0x7c6f64,
                0x928374, 0x9d0006, 0x79740e, 0xb57614, 0x076678, 0x8f3f71, 0x427b58, 0x3c3836,
            ],
        }),
        scheme("nord", tr!("Nord"), Dark, Numbers {
            bg: 0x2e3440, fg: 0xd8dee9, cursor: 0xd8dee9, selection: 0x434c5e, accent: 0x88c0d0,
            ansi: [
                0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0,
                0x616e88, 0xcd848b, 0xb7cca5, 0xefd6a5, 0x9db6cf, 0xc4a7bf, 0x8fbcbb, 0xeceff4,
            ],
        }),
        // The accent is the purple two points lighter, 0xbf97f9: the word of the Board's chip read 4.4 to 1 on 0xbd93f9.
        scheme("dracula", tr!("Dracula"), Dark, Numbers {
            bg: 0x282a36, fg: 0xf8f8f2, cursor: 0xf8f8f2, selection: 0x44475a, accent: 0xbf97f9,
            ansi: [
                0x21222c, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xf8f8f2,
                0x6272a4, 0xff6e6e, 0x69ff94, 0xffffa5, 0xd6acff, 0xff92df, 0xa4ffff, 0xffffff,
            ],
        }),
        scheme("tokyo-night", tr!("Tokyo Night"), Dark, Numbers {
            bg: 0x1a1b26, fg: 0xc0caf5, cursor: 0xc0caf5, selection: 0x283457, accent: 0x7aa2f7,
            ansi: [
                0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6,
                0x565f89, 0xff899d, 0x9fe044, 0xfaba4a, 0x8db0ff, 0xc7a9ff, 0xa4daff, 0xc0caf5,
            ],
        }),
        scheme("catppuccin-mocha", tr!("Catppuccin Mocha"), Dark, Numbers {
            bg: 0x1e1e2e, fg: 0xcdd6f4, cursor: 0xf5e0dc, selection: 0x45475a, accent: 0xcba6f7,
            ansi: [
                0x45475a, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xbac2de,
                0x585b70, 0xf6a5bb, 0xbae9b6, 0xfae8c1, 0xa3c4fb, 0xf7cfec, 0xace8de, 0xa6adc8,
            ],
        }),
        // The accent is the mauve a little deeper, 0x7519ec, so that it reads as a word on the sidebar and on the Board's chip (0x8839ef read 4.4 and 3.8 to 1).
        // The cursor is the rosewater 0xdc8a78 a step deeper, 0xd36c56: the block was 2.3 to 1 on this paper, and the letter that stands in it is the paper's own colour.
        scheme("catppuccin-latte", tr!("Catppuccin Latte"), Light, Numbers {
            bg: 0xeff1f5, fg: 0x4c4f69, cursor: 0xd36c56, selection: 0xccd0da, accent: 0x7519ec,
            ansi: [
                0x5c5f77, 0xd20f39, 0x40a02b, 0xdf8e1d, 0x1e66f5, 0xea76cb, 0x179299, 0xacb0be,
                0x6c6f85, 0xac0c2f, 0x348323, 0xb77418, 0x1954c9, 0xc061a6, 0x13787d, 0xbcc0cc,
            ],
        }),
        // The accent is the blue a hair lighter, 0x67b2f0: the word of the Board's chip read 4.4 to 1 on 0x61afef.
        scheme("one-dark", tr!("One Dark"), Dark, Numbers {
            bg: 0x282c34, fg: 0xabb2bf, cursor: 0x528bff, selection: 0x3e4451, accent: 0x67b2f0,
            ansi: [
                0x1e2127, 0xe06c75, 0x98c379, 0xd19a66, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
                0x5c6370, 0xe78c93, 0xafd096, 0xdbb088, 0x84c1f3, 0xd396e4, 0x7bc6cf, 0xffffff,
            ],
        }),
        scheme("rose-pine", tr!("Rose Pine"), Dark, Numbers {
            bg: 0x191724, fg: 0xe0def4, cursor: 0xe0def4, selection: 0x403d52, accent: 0xc4a7e7,
            ansi: [
                0x26233a, 0xeb6f92, 0x31748f, 0xf6c177, 0x9ccfd8, 0xc4a7e7, 0xebbcba, 0xe0def4,
                0x6e6a86, 0xef8faa, 0x5e93a8, 0xf8cf95, 0xb2dae1, 0xd1baec, 0xefcbc9, 0xe7e5f6,
            ],
        }),
        // The accent is the aqua a step lighter, 0x8cc2bb: the word of the Board's chip read 4.2 to 1 on 0x7fbbb3.
        scheme("everforest-dark", tr!("Everforest Dark"), Dark, Numbers {
            bg: 0x2d353b, fg: 0xd3c6aa, cursor: 0xd3c6aa, selection: 0x475258, accent: 0x8cc2bb,
            ansi: [
                0x343f44, 0xe67e80, 0xa7c080, 0xdbbc7f, 0x7fbbb3, 0xd699b6, 0x83c092, 0xd3c6aa,
                0x859289, 0xec9a9c, 0xbace9c, 0xe3cb9b, 0x9bcac4, 0xdfafc6, 0x9eceaa, 0xddd3bd,
            ],
        }),
        scheme("kanagawa", tr!("Kanagawa"), Dark, Numbers {
            bg: 0x1f1f28, fg: 0xdcd7ba, cursor: 0xc8c093, selection: 0x2d4f67, accent: 0x7e9cd8,
            ansi: [
                0x090618, 0xc34043, 0x76946a, 0xc0a36e, 0x7e9cd8, 0x957fb8, 0x6a9589, 0xc8c093,
                0x727169, 0xe82424, 0x98bb6c, 0xe6c384, 0x7fb4ca, 0x938aa9, 0x7aa89f, 0xdcd7ba,
            ],
        }),
        scheme("ayu-mirage", tr!("Ayu Mirage"), Dark, Numbers {
            bg: 0x1f2430, fg: 0xcccac2, cursor: 0xffcc66, selection: 0x34455a, accent: 0x73d0ff,
            ansi: [
                0x171b24, 0xed8274, 0x87d96c, 0xfacc6e, 0x6dcbfa, 0xdabafa, 0x90e1c6, 0xc7c7c7,
                0x686868, 0xf28779, 0xd5ff80, 0xffd173, 0x73d0ff, 0xdfbfff, 0x95e6cb, 0xffffff,
            ],
        }),
        // Nine looks more (build118 t2), after the older sixteen so that their order in the picker and in the file stays. Each is the
        // published palette written out; a colour that read under the floor of its rule on its own ground was moved the least that
        // passes, in lightness only, and the comment of its look says by how much.
        // Atom's One Light (MIT). The bright row is the normal one a step deeper, so that the sixteen differ and read on
        // this paper. Moved in lightness: the accent 0x4078f2 read 3.55 to 1 as a link on the sidebar (3.88 on the pane), 4.05
        // under the white of a button and 3.2 as words on the Board's chip, and 0x1055e9 reads 5.3, 6.0 and 4.5; the text
        // 0x383a42 is 0x363840, since the faint words in the middle of the picked tab's pill read 4.43 (least 4.5).
        scheme("one-light", tr!("One Light"), Light, Numbers {
            bg: 0xfafafa, fg: 0x363840, cursor: 0x526fff, selection: 0xe5e5e6, accent: 0x1055e9,
            ansi: [
                0x383a42, 0xe45649, 0x50a14f, 0xc18401, 0x4078f2, 0xa626a4, 0x0184bc, 0xa0a1a7,
                0x696c77, 0xca1243, 0x3e8a3d, 0x986801, 0x2c5fd1, 0x8a1f88, 0x016a97, 0x8a8c93,
            ],
        }),
        // Rose Pine Dawn (MIT, the same family as Rose Pine above). Its black is the overlay colour 0xf2e9e1; the bright
        // row is the normal one a step deeper. Moved in lightness: the accent 0x907aa9 read 3.18 to 1 as a link on the
        // sidebar, 4.06 under a button's white (so the dark ink was taken, which reads 1.8 on the danger red) and 2.9 on the
        // Board's chip; 0x6f5888 reads 5.1, 6.1 under white and 4.5.
        scheme("rose-pine-dawn", tr!("Rose Pine Dawn"), Light, Numbers {
            bg: 0xfaf4ed, fg: 0x575279, cursor: 0x575279, selection: 0xdfdad9, accent: 0x6f5888,
            ansi: [
                0xf2e9e1, 0xb4637a, 0x286983, 0xea9d34, 0x56949f, 0x907aa9, 0xd7827e, 0x575279,
                0x9893a5, 0x9a4f65, 0x1d5167, 0xd18010, 0x417a85, 0x78628f, 0xbf6764, 0x433e60,
            ],
        }),
        // Tokyo Night Day, the day style of folke's tokyonight.nvim (Apache-2.0), after enkia's Tokyo Night (MIT). The rest of
        // the bright row is the normal one a step deeper; bright black is the published 0xa1a6c5 (2.07 to 1 on this paper,
        // the colour that hints and comments are written in). Moved in lightness: the paper 0xe1e2e7 is 0xeeeef2. On the
        // glass a card of 0xe1e2e7 over a black desktop is 0.365 bright, and the glass window takes white for the words under
        // 0.4, so they read 1.2 to 1 on a white desktop and the outline, the tile and the box that is pointed at lost their
        // step; 0xededf1 still failed the picked tab's pill lit from above over a white desktop, and 0xeeeef2 passes both.
        // The accent 0x2e7de9 read 2.85 as a link on the sidebar, 4.02 under white and 2.6 on the Board's chip; 0x1459b9
        // reads 5.3, 6.7 and 4.5.
        scheme("tokyo-night-day", tr!("Tokyo Night Day"), Light, Numbers {
            bg: 0xeeeef2, fg: 0x3760bf, cursor: 0x3760bf, selection: 0xb7c1e3, accent: 0x1459b9,
            ansi: [
                0xb4b5b9, 0xf52a65, 0x587539, 0x8c6c3e, 0x2e7de9, 0x9854f1, 0x007197, 0x6172b0,
                0xa1a6c5, 0xe0155a, 0x4a6a2f, 0x7a5d31, 0x1e6bd6, 0x8340dc, 0x006086, 0x3760bf,
            ],
        }),
        // Everforest Light, medium contrast (MIT). The bright row is the normal one a step deeper. Moved in lightness: the
        // accent 0x8da101 read 2.47 to 1 as a link on the sidebar (the dark ink was taken under it, which reads 1.8 on the
        // danger red); 0x5b6801 reads 5.2, 6.1 under white and 4.6 on the Board's chip. The text 0x5c6a72 is 0x5a6870: the
        // faint words in the middle of the picked tab's pill read 4.43 (least 4.5).
        scheme("everforest-light", tr!("Everforest Light"), Light, Numbers {
            bg: 0xfdf6e3, fg: 0x5a6870, cursor: 0x5c6a72, selection: 0xeaedc8, accent: 0x5b6801,
            ansi: [
                0x5c6a72, 0xf85552, 0x8da101, 0xdfa000, 0x3a94c5, 0xdf69ba, 0x35a77c, 0xa6b0a0,
                0x829181, 0xe0423f, 0x738600, 0xc28900, 0x2c7ba8, 0xc4559f, 0x2b8c66, 0x939f91,
            ],
        }),
        // Kanagawa Lotus (MIT). The bright row is the normal one a step deeper where the palette has no brighter colour.
        // Moved in lightness: the paper 0xf2ecbc is 0xf4efc4 (a card of it over a black desktop is 0.395 bright, under the
        // 0.4 where the words turn white on the glass, and 0xf3efc3 failed the picked tab's pill lit from above); the text
        // 0x545464 is 0x505060 (the faint words in that pill read 4.44, least 4.5); the accent 0x4d699b read 4.21 as a link on
        // the sidebar and 3.8 on the Board's chip, and 0x455d8a reads 5.2 and 4.5.
        scheme("kanagawa-lotus", tr!("Kanagawa Lotus"), Light, Numbers {
            bg: 0xf4efc4, fg: 0x505060, cursor: 0x43436c, selection: 0xc9cbd1, accent: 0x455d8a,
            ansi: [
                0x43436c, 0xc84053, 0x6f894e, 0x77713f, 0x4d699b, 0xb35b79, 0x597b75, 0x8a8980,
                0x716e61, 0xd7474b, 0x6e915f, 0x836f4a, 0x6693bf, 0x766b90, 0x5e857a, 0x625f56,
            ],
        }),
        // Ayu Light (MIT). ANSI 3 is 0xe6a542, the published 0xeca944 a step deeper (1.95 to 1 on this paper, 2.05 now);
        // bright yellow 0xe6a545 for 0xf2ae49 (1.84, 2.05) and bright white 0xcccccc for 0xd1d1d1 (1.46, 1.54). Also moved in
        // lightness: the accent 0xe6791b read 2.59 to 1 as a link on the sidebar (the dark ink was taken under it, which reads
        // 1.8 on the danger red), 0x995011 reads 5.3 and 6.0 under white; the cursor 0xff6a00 read 2.75 on the paper (least 3),
        // 0xf26500 reads 3.03.
        scheme("ayu-light", tr!("Ayu Light"), Light, Numbers {
            bg: 0xfafafa, fg: 0x5c6166, cursor: 0xf26500, selection: 0xd1e4f4, accent: 0x995011,
            ansi: [
                0x000000, 0xea6c6d, 0x6cbf43, 0xe6a542, 0x3199e1, 0x9e75c7, 0x46ba94, 0xbababa,
                0x686868, 0xf07171, 0x86b300, 0xe6a545, 0x399ee6, 0xa37acc, 0x4cbf99, 0xcccccc,
            ],
        }),
        // Monokai, Wimer Hazenberg's colours as Base16 has them (MIT). Its black is a shade darker than the ground, so
        // that it is told from it; the bright row is the normal one a step lighter (the published row repeats it).
        scheme("monokai", tr!("Monokai"), Dark, Numbers {
            bg: 0x272822, fg: 0xf8f8f2, cursor: 0xf8f8f0, selection: 0x49483e, accent: 0xa6e22e,
            ansi: [
                0x1e1f1c, 0xf92672, 0xa6e22e, 0xf4bf75, 0x66d9ef, 0xae81ff, 0xa1efe4, 0xf8f8f2,
                0x75715e, 0xfb5f93, 0xbdea5d, 0xf7cf94, 0x8be4f3, 0xc2a2ff, 0xbaf4ec, 0xf9f8f5,
            ],
        }),
        // GitHub Dark, the default dark of the Primer palette as primer/github-vscode-theme has it (MIT). The ground is 0x0e1319
        // for the published 0x0d1117: Ground and Sunken were 1.0275 apart (least 1.03) and are 1.031.
        scheme("github-dark", tr!("GitHub Dark"), Dark, Numbers {
            bg: 0x0e1319, fg: 0xe6edf3, cursor: 0x2f81f7, selection: 0x1f3d66, accent: 0x58a6ff,
            ansi: [
                0x484f58, 0xff7b72, 0x3fb950, 0xd29922, 0x58a6ff, 0xbc8cff, 0x39c5cf, 0xb1bac4,
                0x6e7681, 0xffa198, 0x56d364, 0xe3b341, 0x79c0ff, 0xd2a8ff, 0x56d4dd, 0xf0f6fc,
            ],
        }),
        // Slate: the dark palette of Material Theme (Apache License 2.0, by Mattia Astorino), as kept in `antfu/vsc-material-theme`
        // (`NOTICES.md` says why that copy). The look is not named for it on purpose; its id stays `material`, so that a file that says
        // `theme = "material"` still names it (`config::SCHEME_IDS`). The Palenight, Darker and Ocean variants of that theme are not here.
        scheme("material", tr!("Slate"), Dark, Numbers {
            bg: 0x263238, fg: 0xeeffff, cursor: 0xffcc00, selection: 0x3a4d56, accent: 0x80cbc4,
            ansi: [
                0x000000, 0xff5370, 0xc3e88d, 0xffcb6b, 0x82aaff, 0xc792ea, 0x89ddff, 0xeeffff,
                0x546e7a, 0xff7a90, 0xd2f0a8, 0xffd98c, 0xa3c0ff, 0xd5aaf0, 0xa6e8ff, 0xffffff,
            ],
        }),
        // Eight looks of Cursio's own (b3359), after the others so that the order of the picker and of the file stays. They come from no published palette: the colours
        // and the names are Cursio's, one for each of the families that the picker had fewest looks of (a warm, a green, a neutral, a violet and a rose dark look, and a teal, a
        // violet and a neutral light one). Each text reads 12 to 1 or better on its ground, each accent 6 to 1 or better, and the twelve hues of the sixteen 4.9 to 1 or better.
        // Ember: a dark look with a warm ground, brown with a red in it, and an amber accent. Cursio's own colours (no published palette).
        scheme("ember", tr!("Ember"), Dark, Numbers {
            bg: 0x1d1510, fg: 0xebdeca, cursor: 0xfe9d4a, selection: 0x533929, accent: 0xfe9d4a,
            ansi: [
                0x2c231b, 0xe67b70, 0x86ae4c, 0xc1981f, 0x3ea8e9, 0xd57bb9, 0x10b6af, 0xd0c9c3,
                0x877f77, 0xfea196, 0xa3cf64, 0xe4b73a, 0x77c7fe, 0xfb97db, 0x0dd9d1, 0xf5efe9,
            ],
        }),
        // Moss: a dark look with a green ground and a lime accent. The accent is not the green of the window's own `ok`: in that green the keywords and the strings of a block of code
        // would be one colour (`highlight::colors`). Cursio's own colours.
        scheme("moss", tr!("Moss"), Dark, Numbers {
            bg: 0x0f1d15, fg: 0xd7e4d1, cursor: 0xa6cf5c, selection: 0x1f4932, accent: 0xa6cf5c,
            ansi: [
                0x1c2c20, 0xe67b6e, 0x58b670, 0xb29f25, 0x4ba6ec, 0xd17cc0, 0x00b4bb, 0xc5cdc6,
                0x7a837c, 0xfea195, 0x72d88b, 0xd4bf3e, 0x81c5fe, 0xf798e3, 0x0cd7e0, 0xecf2ed,
            ],
        }),
        // Graphite: a dark look with a neutral ground, a grey with no hue to speak of, and a quiet steel accent. Cursio's own colours.
        scheme("graphite", tr!("Graphite"), Dark, Numbers {
            bg: 0x18191c, fg: 0xe1e3e7, cursor: 0x58c7ef, selection: 0x3b4151, accent: 0x58c7ef,
            ansi: [
                0x26282b, 0xe67a73, 0x64b468, 0xbd9b20, 0x61a1f0, 0xcd7ec6, 0x00b4bb, 0xc7cad3,
                0x7d808a, 0xfea199, 0x7ed682, 0xdfba3b, 0x91c1fe, 0xf29aea, 0x0cd7e0, 0xedf0f7,
            ],
        }),
        // Amethyst: a dark look with a violet ground and a lilac accent. Cursio's own colours.
        scheme("amethyst", tr!("Amethyst"), Dark, Numbers {
            bg: 0x1e142a, fg: 0xe7dff1, cursor: 0xd59cf8, selection: 0x4f356a, accent: 0xd59cf8,
            ansi: [
                0x2e203d, 0xe67978, 0x58b670, 0xb99d21, 0x57a3ef, 0xd57bb9, 0x05b3c1, 0xccc9d1,
                0x827e88, 0xfea09d, 0x72d88b, 0xdbbc3b, 0x8ac3fe, 0xfb97db, 0x11d6e7, 0xf2eff6,
            ],
        }),
        // Rosewood: a dark look with a rose ground and a pink accent. Cursio's own colours.
        scheme("rosewood", tr!("Rosewood"), Dark, Numbers {
            bg: 0x251317, fg: 0xf2dddf, cursor: 0xfa94ae, selection: 0x60323b, accent: 0xfa94ae,
            ansi: [
                0x372024, 0xe67978, 0x58b670, 0xb99d21, 0x57a3ef, 0xcd7ec6, 0x05b3c1, 0xd2c7c9,
                0x897d7e, 0xfea09d, 0x72d88b, 0xdbbc3b, 0x8ac3fe, 0xf29aea, 0x11d6e7, 0xf7edee,
            ],
        }),
        // Lagoon: a light look with a teal paper and a deep teal accent. Cursio's own colours.
        scheme("lagoon", tr!("Lagoon"), Light, Numbers {
            bg: 0xe7f6f6, fg: 0x0a3341, cursor: 0x0a3341, selection: 0x99c4c4, accent: 0x076464,
            ansi: [
                0x1b3237, 0xa63931, 0x027835, 0x7d5e04, 0x0165af, 0x933d83, 0x007176, 0xb1b9bb,
                0x5a6669, 0x8f1714, 0x015e28, 0x624902, 0x004f8b, 0x7c1f6e, 0x01585c, 0x99a0a1,
            ],
        }),
        // Wisteria: a light look with a violet paper and a deep violet accent. Cursio's own colours.
        scheme("wisteria", tr!("Wisteria"), Light, Numbers {
            bg: 0xf4f0fc, fg: 0x2d2544, cursor: 0x2d2544, selection: 0xc0b6d5, accent: 0x6741b1,
            ansi: [
                0x2f2b3b, 0xa63836, 0x05782e, 0x825b02, 0x1c62b3, 0x933d83, 0x06707e, 0xb8b6bd,
                0x64626b, 0x8f151c, 0x015e22, 0x664700, 0x024b95, 0x7c1f6e, 0x055762, 0x9e9da3,
            ],
        }),
        // Pebble: a light look with a neutral paper and a slate accent. Cursio's own colours.
        scheme("pebble", tr!("Pebble"), Light, Numbers {
            bg: 0xf1f0ed, fg: 0x2c2a26, cursor: 0x2c2a26, selection: 0xc0b9a7, accent: 0x015d8a,
            ansi: [
                0x342d1c, 0xa63931, 0x05782e, 0x7d5e04, 0x1c62b3, 0x933d83, 0x02717a, 0xbab7b0,
                0x66635a, 0x8f1714, 0x015e22, 0x624902, 0x024b95, 0x7c1f6e, 0x02585f, 0xa09e99,
            ],
        }),
    ]
}
