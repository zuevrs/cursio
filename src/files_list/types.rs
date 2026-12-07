//! The types of file that have a picture of their own: a table of what a file is called and what it is (`ROWS`), and the lookup that tells a name's row (`find`).
//!
//! A row is a type: its name, the picture that says it (`assets::file_icons`: a rounded square with the letters of a language, a page with the letters of a format, or a
//! picture of the thing), the family of hue its picture has in `Colour` (`file_icon_colour::Kind`; a family says what a file is for and never which type it is, so the
//! picture is the type: one hue goes to many rows), and the names and extensions that are it. A name that no row has keeps the picture of its family (`files_list::Kind`).
//!
//! The lookup is the order that a person reads a name in: the whole name (`cargo.toml`, `.gitignore`), then, for a name that begins with a dot, its first word as an
//! extension (`.env.local` and `.env` are `env`, `.eslintrc.json` is `eslintrc`), then what follows each dot from the first to the last (`types.d.ts` is `d.ts`, then `ts`).
//! The case of a name never matters, and of a path it is the last part that says.

use crate::assets::{self, file_icons as pic};
use crate::file_icon_colour::Kind as Hue;
use std::collections::HashMap;
use std::sync::OnceLock;

/// One type of file.
#[derive(Clone, Copy, Debug)]
pub struct Type {
    /// What it is called, in words (a row that is told apart in a test, a sheet or a tip).
    pub name: &'static str,
    /// The picture that says it.
    pub picture: &'static str,
    /// The family of hue its picture has in `Colour`.
    pub hue: Hue,
    /// File names that are this type whole, in lower case (`cargo.toml`, `.gitignore`, `license`).
    pub names: &'static [&'static str],
    /// What follows a dot in a name that is this type, in lower case and with no dot before it (`rs`, `d.ts`, `tar.gz`, and for a dotfile its first word: `env`, `bashrc`).
    pub extensions: &'static [&'static str],
}

const fn file_type(name: &'static str, picture: &'static str, hue: Hue, names: &'static [&'static str], extensions: &'static [&'static str]) -> Type {
    Type { name, picture, hue, names, extensions }
}

/// Every type, in the order of a project: the languages first, then what they are built with and described by, then what is not code.
pub const ROWS: &[Type] = &[
    // Languages: the square with their letters.
    file_type("Rust", pic::LANG_RUST, Hue::Rust, &[], &["rs"]),
    file_type("Cargo manifest", pic::THING_PACKAGE, Hue::Rust, &["cargo.toml"], &[]),
    file_type("Rust toolchain", pic::THING_SETTINGS, Hue::Rust, &["rust-toolchain", "rust-toolchain.toml", "rustfmt.toml", ".rustfmt.toml", "clippy.toml", ".clippy.toml", "deny.toml"], &[]),
    file_type("Python", pic::LANG_PYTHON, Hue::Python, &[], &["py", "pyi", "pyw", "pyx", "pxd"]),
    file_type("Python project", pic::THING_PACKAGE, Hue::Python, &["pyproject.toml", "requirements.txt", "pipfile", "setup.py", "setup.cfg", "manifest.in"], &[]),
    file_type("Notebook", pic::FMT_IPYNB, Hue::Python, &[], &["ipynb"]),
    file_type("JavaScript", pic::LANG_JS, Hue::Script, &[], &["js", "mjs", "cjs", "es6"]),
    file_type("JSX", pic::LANG_JSX, Hue::Script, &[], &["jsx"]),
    file_type("TypeScript", pic::LANG_TS, Hue::Script, &[], &["ts", "mts", "cts"]),
    file_type("TSX", pic::LANG_TSX, Hue::Script, &[], &["tsx"]),
    file_type("Node manifest", pic::THING_NPM, Hue::Script, &["package.json", "npm-shrinkwrap.json"], &[]),
    file_type("Script settings", pic::THING_SETTINGS, Hue::Script, &["tsconfig.json", "jsconfig.json", "tsconfig.base.json", "deno.json", "deno.jsonc", "biome.json", "biome.jsonc"], &["babelrc", "swcrc"]),
    file_type("Go", pic::LANG_GO, Hue::Go, &[], &["go"]),
    file_type("Go module", pic::THING_PACKAGE, Hue::Go, &["go.mod", "go.work"], &[]),
    file_type("Swift", pic::LANG_SWIFT, Hue::Swift, &[], &["swift"]),
    file_type("Swift package", pic::THING_PACKAGE, Hue::Swift, &["package.swift", "podfile", "cartfile"], &["podspec"]),
    file_type("Kotlin", pic::LANG_KOTLIN, Hue::Jvm, &[], &["kt", "kts"]),
    file_type("Java", pic::LANG_JAVA, Hue::Jvm, &[], &["java"]),
    file_type("Scala", pic::LANG_SCALA, Hue::Jvm, &[], &["scala", "sc", "sbt"]),
    file_type("Groovy", pic::LANG_GROOVY, Hue::Jvm, &["jenkinsfile"], &["groovy", "gvy"]),
    file_type("Clojure", pic::LANG_CLOJURE, Hue::Jvm, &[], &["clj", "cljs", "cljc", "edn"]),
    file_type("Java build", pic::THING_BUILD, Hue::Jvm, &["pom.xml", "build.gradle", "settings.gradle", "gradlew"], &["gradle", "gradle.kts"]),
    file_type("Java archive", pic::THING_JAR, Hue::Archive, &[], &["jar", "war", "ear"]),
    file_type("C", pic::LANG_C, Hue::C, &[], &["c"]),
    file_type("C header", pic::LANG_HEADER, Hue::C, &[], &["h", "hpp", "hh", "hxx", "h++"]),
    file_type("C++", pic::LANG_CPP, Hue::C, &[], &["cpp", "cc", "cxx", "c++", "ino", "inl", "ipp", "tpp", "ixx", "cppm", "cu", "cuh"]),
    file_type("Objective-C", pic::LANG_OBJC, Hue::C, &[], &["m", "mm"]),
    file_type("Assembly", pic::LANG_ASM, Hue::C, &[], &["asm", "s"]),
    file_type("WebAssembly text", pic::LANG_WAT, Hue::C, &[], &["wat"]),
    file_type("Solidity", pic::LANG_SOLIDITY, Hue::C, &[], &["sol"]),
    file_type("C#", pic::LANG_CSHARP, Hue::Jvm, &[], &["cs", "csx"]),
    file_type("F#", pic::LANG_FSHARP, Hue::Jvm, &[], &["fs", "fsx", "fsi"]),
    file_type("Ruby", pic::LANG_RUBY, Hue::Swift, &["rakefile", "vagrantfile"], &["rb", "rake", "gemspec", "ru"]),
    file_type("Gem manifest", pic::THING_PACKAGE, Hue::Swift, &["gemfile"], &[]),
    file_type("PHP", pic::LANG_PHP, Hue::Jvm, &["artisan"], &["php", "phtml"]),
    file_type("Composer manifest", pic::THING_PACKAGE, Hue::Jvm, &["composer.json"], &[]),
    file_type("Perl", pic::LANG_PERL, Hue::Python, &[], &["pl", "pm"]),
    file_type("Lua", pic::LANG_LUA, Hue::Python, &[], &["lua"]),
    file_type("R", pic::LANG_R, Hue::Python, &[], &["r", "rmd", "rprofile"]),
    file_type("Elixir", pic::LANG_ELIXIR, Hue::Jvm, &[], &["ex", "exs", "heex", "eex"]),
    file_type("Erlang", pic::LANG_ERLANG, Hue::Swift, &[], &["erl", "hrl"]),
    file_type("Haskell", pic::LANG_HASKELL, Hue::Jvm, &["cabal.project"], &["hs", "lhs", "cabal"]),
    file_type("OCaml", pic::LANG_OCAML, Hue::Rust, &["dune", "dune-project"], &["ml", "mli", "opam"]),
    file_type("Dart", pic::LANG_DART, Hue::Go, &[], &["dart"]),
    file_type("Julia", pic::LANG_JULIA, Hue::Jvm, &[], &["jl"]),
    file_type("Zig", pic::LANG_ZIG, Hue::Rust, &[], &["zig", "zon"]),
    file_type("Nim", pic::LANG_NIM, Hue::Script, &[], &["nim", "nims", "nimble"]),
    file_type("SQL", pic::LANG_SQL, Hue::Data, &[], &["sql", "psql", "pgsql"]),
    file_type("GraphQL", pic::LANG_GRAPHQL, Hue::Web, &[], &["graphql", "gql"]),
    file_type("Protocol Buffers", pic::LANG_PROTO, Hue::Data, &[], &["proto"]),
    file_type("Terraform", pic::LANG_TERRAFORM, Hue::Jvm, &[], &["tf", "tfvars", "hcl", "tfstate"]),
    file_type("Nix", pic::LANG_NIX, Hue::Python, &[], &["nix"]),
    file_type("Shader", pic::LANG_SHADER, Hue::Web, &[], &["wgsl", "glsl", "hlsl", "metal", "frag", "vert", "comp", "vsh", "fsh", "shader"]),
    file_type(
        "Shell",
        pic::LANG_SHELL,
        Hue::Shell,
        &[],
        &["sh", "bash", "zsh", "fish", "ksh", "csh", "command", "bashrc", "zshrc", "profile", "bash_profile", "zprofile", "zshenv", "bash_aliases", "envrc"],
    ),
    file_type("PowerShell", pic::LANG_POWERSHELL, Hue::Shell, &[], &["ps1", "psm1", "psd1"]),
    file_type("Batch", pic::LANG_BATCH, Hue::Shell, &[], &["bat", "cmd"]),
    file_type("Vue", pic::LANG_VUE, Hue::Web, &[], &["vue"]),
    file_type("Svelte", pic::LANG_SVELTE, Hue::Web, &[], &["svelte"]),
    file_type("Astro", pic::LANG_ASTRO, Hue::Web, &[], &["astro"]),
    file_type("Vim script", pic::LANG_VIM, Hue::Shell, &[], &["vim", "vimrc", "gvimrc"]),
    // The web: pages of a format, and the templates that make them.
    file_type("HTML", pic::FMT_HTML, Hue::Web, &[], &["html", "htm", "xhtml"]),
    file_type("CSS", pic::FMT_CSS, Hue::Web, &[], &["css", "pcss", "postcss"]),
    file_type("SCSS", pic::FMT_SCSS, Hue::Web, &[], &["scss"]),
    file_type("Sass", pic::FMT_SASS, Hue::Web, &[], &["sass"]),
    file_type("Less", pic::FMT_LESS, Hue::Web, &[], &["less"]),
    file_type("Stylesheet", assets::FILE_CODE, Hue::Web, &[], &["styl", "stylus", "sss"]),
    file_type("Template", assets::FILE_CODE, Hue::Web, &[], &["hbs", "handlebars", "ejs", "j2", "jinja", "jinja2", "liquid", "njk", "pug", "jade", "erb", "mustache", "twig", "tpl", "haml", "slim", "tmpl", "gohtml", "templ"]),
    file_type("XML", pic::FMT_XML, Hue::Data, &[], &["xml", "xsd", "xsl", "xslt", "wsdl", "rss", "atom", "plist", "xib", "storyboard", "csproj", "fsproj", "vcxproj", "props", "targets"]),
    file_type("SVG", pic::FMT_SVG, Hue::Image, &[], &["svg"]),
    // Documents and what a project says about itself.
    file_type("Markdown", pic::FMT_MD, Hue::Markdown, &[], &["md", "markdown", "mkd", "qmd"]),
    file_type("MDX", pic::FMT_MDX, Hue::Markdown, &[], &["mdx"]),
    file_type("Readme", pic::THING_BOOK, Hue::Markdown, &["readme", "readme.md", "readme.txt", "readme.rst", "readme.markdown", "readme.adoc"], &[]),
    file_type("Agent notes", assets::BOT, Hue::Markdown, &["agents.md", "claude.md", "gemini.md", "cursor.md", "codex.md", "agent.md", "copilot-instructions.md", ".cursorrules", ".windsurfrules", ".clinerules", "skill.md", "llms.txt", "llms-full.txt"], &[]),
    file_type(
        "Licence",
        pic::THING_LICENSE,
        Hue::Text,
        &[
            "license", "licence", "license.md", "license.txt", "licence.md", "license-mit", "license-apache", "license-bsd", "license-mit.md", "license-apache.md", "copying", "copying.md",
            "unlicense", "notice", "notice.md", "notice.txt", "patents",
        ],
        &[],
    ),
    file_type(
        "Changelog",
        pic::THING_HISTORY,
        Hue::Text,
        &["changelog", "changelog.md", "changelog.txt", "changes", "changes.md", "history", "history.md", "news", "news.md", "release-notes.md", "release_notes.md", "releases.md"],
        &[],
    ),
    file_type("Project notes", pic::THING_NOTES, Hue::Text, &["authors", "authors.md", "maintainers", "maintainers.md", "codeowners", "contributors", "contributors.md", "todo", "todo.md"], &[]),
    file_type("Plain text", pic::FMT_TXT, Hue::Text, &[], &["txt", "text"]),
    file_type("Log", pic::FMT_LOG, Hue::Text, &[], &["log"]),
    file_type("LaTeX", pic::FMT_TEX, Hue::Text, &[], &["tex", "sty", "cls", "dtx"]),
    file_type("Text markup", assets::FILE_TEXT, Hue::Text, &[], &["rst", "adoc", "asciidoc", "org", "wiki", "pod", "textile", "bib", "bibtex", "rtf"]),
    file_type("Subtitles", pic::FMT_SRT, Hue::Text, &[], &["srt", "vtt", "ass", "ssa"]),
    file_type("PDF", pic::FMT_PDF, Hue::Docs, &[], &["pdf"]),
    file_type("Word document", pic::FMT_DOC, Hue::Docs, &[], &["doc", "docx", "docm", "dot", "dotx", "odt", "pages"]),
    file_type("Presentation", pic::FMT_PPT, Hue::Docs, &[], &["ppt", "pptx", "pps", "ppsx", "odp"]),
    file_type("E-book", pic::THING_BOOK, Hue::Docs, &[], &["epub", "mobi", "azw", "azw3", "djvu"]),
    file_type("Diagram", pic::THING_DIAGRAM, Hue::Docs, &[], &["drawio", "excalidraw", "mmd", "mermaid", "puml", "plantuml", "gv", "vsd", "vsdx"]),
    file_type("Spreadsheet", pic::FMT_XLS, Hue::Data, &[], &["xls", "xlsx", "xlsm", "xlsb", "ods", "numbers"]),
    file_type("CSV", pic::FMT_CSV, Hue::Data, &[], &["csv"]),
    file_type("Table", assets::FILE_TABLE, Hue::Data, &[], &["tsv", "tab", "psv"]),
    // Data and settings.
    file_type("JSON", pic::FMT_JSON, Hue::Data, &[], &["json", "jsonc", "json5", "jsonl", "ndjson", "geojson", "webmanifest", "har", "jsonld"]),
    file_type("YAML", pic::FMT_YAML, Hue::Data, &[], &["yaml", "yml"]),
    file_type("TOML", pic::FMT_TOML, Hue::Data, &[], &["toml"]),
    file_type("Database", pic::THING_DATABASE, Hue::Data, &[], &["db", "sqlite", "sqlite3", "db3", "mdb", "accdb", "realm", "prisma"]),
    file_type("Columnar data", assets::FILE_TABLE, Hue::Data, &[], &["parquet", "feather", "arrow", "avro", "orc"]),
    file_type("Environment", pic::FMT_ENV, Hue::Dotfile, &[], &["env"]),
    file_type(
        "Settings",
        pic::THING_SETTINGS,
        Hue::Dotfile,
        &[
            "tox.ini", "pytest.ini", "mypy.ini", "ruff.toml", ".ruff.toml", ".swiftlint.yml", ".tool-versions", ".flake8", ".pylintrc", ".bazelrc", ".inputrc", ".rspec", ".rubocop.yml",
            ".yamllint", ".yamllint.yml", ".coveragerc", ".pre-commit-config.yaml", ".golangci.yml", ".golangci.yaml",
        ],
        &[
            "ini", "cfg", "conf", "config", "properties", "editorconfig", "prettierrc", "eslintrc", "stylelintrc", "npmrc", "nvmrc", "yarnrc", "browserslistrc", "clang-format",
            "clang-tidy", "xcconfig", "entitlements", "code-workspace", "ruby-version", "python-version", "node-version", "prettierignore", "eslintignore", "npmignore",
        ],
    ),
    file_type("Git", pic::THING_GIT, Hue::Dotfile, &[".gitignore", ".gitattributes", ".gitmodules", ".gitkeep", ".gitconfig", ".gitmessage", ".mailmap", ".git-blame-ignore-revs", ".keep"], &[]),
    file_type("Lock file", assets::FILE_LOCK, Hue::Lock, &["go.sum", "bun.lockb", "pnpm-lock.yaml", "package-lock.json", "yarn.lock", "cargo.lock", "composer.lock", "gemfile.lock", "package.resolved", ".terraform.lock.hcl"], &["lock", "lockb"]),
    file_type(
        "Container",
        pic::THING_CONTAINER,
        Hue::Shell,
        &["dockerfile", "containerfile", "docker-compose.yml", "docker-compose.yaml", "compose.yml", "compose.yaml", ".dockerignore", "dockerfile.dev", "dockerfile.prod", "dockerfile.production", "dockerfile.local", "dockerfile.test", "dockerfile.ci", "dockerfile.base", "dockerfile.build"],
        &["dockerfile"],
    ),
    file_type(
        "Build script",
        pic::THING_BUILD,
        Hue::Shell,
        &["makefile", "gnumakefile", "justfile", "cmakelists.txt", "taskfile.yml", "taskfile.yaml", "build.bazel", "workspace", "meson.build", "sconstruct", "configure"],
        &["mk", "cmake", "make", "ninja", "bzl", "bazel"],
    ),
    // Pictures, sound and moving pictures.
    file_type("PNG", pic::FMT_PNG, Hue::Image, &[], &["png", "apng"]),
    file_type("JPEG", pic::FMT_JPG, Hue::Image, &[], &["jpg", "jpeg", "jfif", "jpe"]),
    file_type("GIF", pic::FMT_GIF, Hue::Image, &[], &["gif"]),
    file_type("WebP", pic::FMT_WEBP, Hue::Image, &[], &["webp"]),
    file_type("TIFF", pic::FMT_TIFF, Hue::Image, &[], &["tif", "tiff"]),
    file_type("Image", assets::FILE_IMAGE, Hue::Image, &[], &["bmp", "pbm", "pgm", "ppm", "tga", "dds", "exr", "hdr", "avif", "heic", "heif", "jxl", "eps", "ktx", "ktx2"]),
    file_type("Camera raw", pic::FMT_RAW, Hue::Image, &[], &["raw", "cr2", "cr3", "nef", "dng", "arw", "orf", "raf", "rw2"]),
    file_type("Icon", pic::FMT_ICO, Hue::Image, &[], &["ico", "icns", "cur"]),
    file_type("Photoshop", pic::FMT_PSD, Hue::Image, &[], &["psd", "psb"]),
    file_type("Illustrator", pic::FMT_AI, Hue::Image, &[], &["ai"]),
    file_type("Design file", assets::FILE_IMAGE, Hue::Image, &[], &["fig", "sketch", "xd", "afdesign", "afphoto", "kra", "xcf"]),
    file_type("Audio", pic::THING_AUDIO, Hue::Image, &[], &["mp3", "m4a", "aac", "ogg", "oga", "flac", "wav", "aiff", "aif", "opus", "wma", "mid", "midi", "amr"]),
    file_type("Video", pic::THING_VIDEO, Hue::Image, &[], &["mp4", "mov", "mkv", "webm", "avi", "m4v", "wmv", "flv", "mpg", "mpeg", "3gp", "ogv"]),
    file_type("Font", pic::THING_FONT, Hue::Text, &[], &["ttf", "otf", "woff", "woff2", "eot", "ttc"]),
    file_type("3D model", pic::THING_MODEL, Hue::Image, &[], &["glb", "gltf", "obj", "stl", "fbx", "blend", "usdz", "usd", "dae", "3mf", "ply", "step", "stp", "iges", "dwg", "dxf", "skp"]),
    // What is packed, installed or compiled, and what keeps a secret.
    file_type("ZIP", pic::FMT_ZIP, Hue::Archive, &[], &["zip", "zipx"]),
    file_type("RAR", pic::FMT_RAR, Hue::Archive, &[], &["rar"]),
    file_type("7-Zip", pic::FMT_7Z, Hue::Archive, &[], &["7z"]),
    file_type("Tarball", pic::FMT_TAR, Hue::Archive, &[], &["tar", "tgz", "tbz", "tbz2", "txz", "tzst", "tar.gz", "tar.bz2", "tar.xz", "tar.zst", "tar.lz", "tar.lz4"]),
    file_type("Compressed", pic::THING_ARCHIVE, Hue::Archive, &[], &["gz", "bz2", "xz", "zst", "lz", "lz4", "lzma", "z", "br", "cpio"]),
    file_type("Disk image", pic::THING_DISC, Hue::Archive, &[], &["dmg", "iso", "img", "vhd", "vhdx", "vmdk", "qcow2"]),
    file_type("Installer", pic::THING_PACKAGE, Hue::Archive, &[], &["pkg", "deb", "rpm", "msi", "apk", "ipa", "appimage", "snap", "flatpak", "whl", "egg", "gem", "nupkg", "vsix", "crx", "xpi", "aar"]),
    file_type("Compiled", pic::THING_BINARY, Hue::Dotfile, &[], &["exe", "dll", "so", "dylib", "a", "o", "lib", "bin", "class", "pyc", "pyo", "elc", "wasm", "node", "rlib", "rmeta", "pdb", "elf", "dex", "core", "profraw", "profdata"]),
    file_type("Binary data", pic::THING_BINARY, Hue::Data, &[], &["npy", "npz", "h5", "hdf5", "pkl", "pickle", "pt", "pth", "onnx", "safetensors", "gguf", "ckpt", "tflite", "pb", "mat", "rds", "rdata", "dat"]),
    file_type("Certificate", pic::THING_CERTIFICATE, Hue::Lock, &[], &["pem", "crt", "cer", "der", "csr", "p12", "pfx", "p7b", "crl"]),
    file_type(
        "Key",
        pic::THING_KEY,
        Hue::Lock,
        &["id_rsa", "id_ed25519", "id_ecdsa", "id_dsa", "id_rsa.pub", "id_ed25519.pub", "known_hosts", "authorized_keys"],
        &["key", "pub", "asc", "gpg", "pgp", "sig", "kdbx", "keystore", "jks", "htpasswd"],
    ),
    file_type("Patch", pic::THING_DIFF, Hue::Text, &[], &["diff", "patch", "rej", "orig"]),
];

/// Where each name and each extension of `ROWS` is: made once, because a row is asked for by every row of a list on every frame.
struct Index {
    names: HashMap<&'static str, usize>,
    extensions: HashMap<&'static str, usize>,
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let (mut names, mut extensions) = (HashMap::new(), HashMap::new());
        for (at, row) in ROWS.iter().enumerate() {
            for name in row.names {
                names.entry(*name).or_insert(at);
            }
            for extension in row.extensions {
                extensions.entry(*extension).or_insert(at);
            }
        }
        Index { names, extensions }
    })
}

/// The picture of a type at the small size (12 points, beside a name in a Thread), where its own would be smudged: a language's square with its first letter, and for a page with
/// letters the plain page of its family (the same ones the rows of the tree had before the types). A picture that is read as it is (a thing, a logo, the pages of the family)
/// stays.
pub fn small_picture(row: &Type) -> &'static str {
    if let Some(small) = pic::small(row.picture) {
        return small;
    }
    match row.picture {
        pic::FMT_PDF | pic::FMT_DOC | pic::FMT_PPT | pic::FMT_TXT | pic::FMT_MD | pic::FMT_MDX | pic::FMT_LOG | pic::FMT_TEX | pic::FMT_SRT => assets::FILE_TEXT,
        pic::FMT_XLS | pic::FMT_CSV => assets::FILE_TABLE,
        pic::FMT_HTML | pic::FMT_CSS | pic::FMT_SCSS | pic::FMT_SASS | pic::FMT_LESS | pic::FMT_IPYNB => assets::FILE_CODE,
        pic::FMT_XML | pic::FMT_YAML | pic::FMT_TOML | pic::FMT_ENV | pic::FMT_JSON => assets::FILE_CONFIG,
        pic::FMT_SVG | pic::FMT_GIF | pic::FMT_JPG | pic::FMT_PNG | pic::FMT_WEBP | pic::FMT_TIFF | pic::FMT_RAW | pic::FMT_ICO | pic::FMT_PSD | pic::FMT_AI => assets::FILE_IMAGE,
        pic::FMT_ZIP | pic::FMT_RAR | pic::FMT_7Z | pic::FMT_TAR => pic::THING_PACKAGE,
        other => other,
    }
}

/// The type of the file called `name` (a path is read by its last part), or None where no row has it and the picture is the family's.
pub fn find(name: &str) -> Option<&'static Type> {
    let lower = crate::os_paths::name_of(name).to_ascii_lowercase();
    let index = index();
    if let Some(at) = index.names.get(lower.as_str()) {
        return Some(&ROWS[*at]);
    }
    // A dotfile is told by its first word as an extension: `.env.local` is `env`, `.eslintrc.json` is `eslintrc`, `.bashrc` is `bashrc`.
    if let Some(first) = lower.strip_prefix('.').and_then(|rest| rest.split('.').next()).filter(|first| !first.is_empty())
        && let Some(at) = index.extensions.get(first)
    {
        return Some(&ROWS[*at]);
    }
    // Then what follows each dot, the longest first: `types.d.ts` is `d.ts` and then `ts`.
    let mut from = 0;
    while let Some(dot) = lower[from..].find('.') {
        from += dot + 1;
        if let Some(at) = index.extensions.get(&lower[from..]) {
            return Some(&ROWS[*at]);
        }
    }
    None
}

#[cfg(test)]
mod tests;
