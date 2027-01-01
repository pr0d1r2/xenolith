# Changelog

All notable changes to `xenolith` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com), and this project adheres to
[Semantic Versioning](https://semver.org).

## Version ladder

A minor version here is a level of **guarantee**, not a feature count. Each
rung answers one question: *what can you rely on at this tag?*

**An even minor is stable; an odd minor is functional but not for
production** -- the Linux 2.x and GNOME convention, and the one
[`microlith`](https://github.com/pr0d1r2/microlith) and
[`sherd`](https://github.com/pr0d1r2/sherd) state, so one reading serves the
fleet. The parity describes the *release*, not the work that went into it.
`nix:V110` in [`nix/SPEC.md`](nix/SPEC.md) is the rule; the milestones in
[`SPEC.md`](SPEC.md) (`.:C25`) are the source of the rungs.

| version | parity | what you can rely on | status |
|---|---|---|---|
| `0.1` | odd | **first public artifact.** Every verb over six languages -- nix, pkl and shell end to end, just, tcl and xml as the fleet hooks they replace -- each a crate behind its own `lang-*` feature; extraction for nix, pkl and just hosts; the nix package with its linters; the public doc set and the release machinery | reached |
| `0.2` | even | that surface settled: what the first users found, fixed -- no grammar vendored as C, valid Tcl no longer refused, a package for Intel Macs -- plus python as the first guest from the data family | reached |
| `0.3` | odd | **a library-only Markdown host.** `xenolith-lang-markdown`, behind the non-default `lang-markdown`, hands library callers the shell in Markdown code blocks; `xnl` scans no file as Markdown, and only gains a `markdown` row in `xnl langs`. A minor, off the milestone order, because `LangId` and `DelimKind` gain variants (`nix:V111`); M4 (CI languages) takes the next rung | reached |
| later | -- | one language family per milestone, in the order the language survey sets (`.:C25`): CI, data, web and application languages, then test hosts | planned |
| `1.0` | -- | the contract frozen: the CLI surface, the JSON output, the `xenolith.toml` schema and the library API | planned |

Pre-`1.0` SemVer permits a minor to break, and here each rung *is* a
behaviour change, so that permission is used honestly rather than worked
around. crates.io is immutable -- yanking hides a version, it does not delete
it -- so the release is cut by `cargo-release` from [`release.toml`](release.toml),
behind the full gate, and never by hand.

## [Unreleased]

## [0.3.0] - 2027-01-01

A library-only Markdown host, plus a dependency update off three
advisories; `xnl` scans no file as Markdown, with or without the new
feature, and its output changes only where it names languages (below). Odd rung
(CHANGELOG ladder, `nix:V110`). A minor rather than a patch because
`LangId` and `DelimKind` in `xenolith-lang-api` gain variants, which
breaks a caller that matches either enum exhaustively (`nix:V111`). It is
not milestone M4: the CI languages (yaml, dockerfile) move to the next
rung.

### Added

- `xenolith-lang-markdown`, behind the new feature `lang-markdown`, which
  is **not** in `default`: `MarkdownHost::sites` returns the fenced and
  indented code blocks of a Markdown document that hold shell, for
  library callers (`languages:C18`). `xnl` never claims a Markdown file,
  with or without the feature, so no file is scanned as Markdown and no
  finding changes. What `xnl` does print differently: `xnl langs` lists
  `markdown` (compiled-in or compiled-out, with `lang-markdown`) in its
  human and JSON output, and `xnl check --strict-hosts` refusing a
  `.markdown` file says Markdown's host is for library callers only,
  rather than that no crate provides it. `LangId` gains
  `Markdown` and `DelimKind` gains `MarkdownFence` and `MarkdownIndented`;
  a caller matching either enum exhaustively must add the new arms. A
  fence whose info word names another language (`text`, `python`) is no
  site, even when its body opens with a shell shebang. A
  block that holds no shell never fails the document, even when the
  parser's text for it cannot be reproduced from the source; an info
  string is read as CommonMark decodes it (`&#x73;h` is `sh`); a document
  ending its lines with a lone CR does not yield its fences as written.
  In a `console` block the shell reads only what was typed: prompts are
  removed and output lines emptied, and a command still open (a loop, an
  `if`, a `case`, a group, a heredoc, a quote, a trailing `|`, `&&` or a
  backslash) keeps its `> ` continuation lines, while a `> ` line after a
  finished command, such as npm's `> pkg@1.0.0 test` banner, stays output.

### Security

- The lockfile moves `serde_json` to 1.0.158, off RUSTSEC-2026-0649,
  RUSTSEC-2026-0650 and RUSTSEC-2026-0659, and `serde_core` off a yanked
  1.0.229, so an `xnl` built from this tree carries neither.

## [0.2.1] - 2026-11-10

A patch on the `0.2` rung, off the ladder (`nix:V110`): the next rung,
`0.3`, is milestone M4 (CI languages -- yaml, dockerfile), which has not
landed. What a caller can observe: `xnl graph` follows a shell script's
own loads (`. lib.sh`, `bash ./x.sh`) and can flag one that dangles; a nix
builder whose body sits in parentheses is now a site; a bad
`[[extract.rule]]` template is refused when `xenolith.toml` loads; and
`xnl langs` marks languages with no feature yet as `planned`.
`cargo semver-checks` finds no API break against `v0.2.0` (`nix:V111`),
but a repository that passed `xnl check` or `xnl graph` under 0.2.0 can
fail under 0.2.1 -- each such failure is an embed or load 0.2.0 missed.

### Added

- `xnl graph` reads loads out of shell hosts: `.` / `source`, `bash`,
  `sh` or `exec` followed by a path, and a script run by its path
  (`./x.sh`, `lib/y.bash`). `$VAR` and `${VAR}` set earlier in the file
  and a leading `$(dirname "$0")/` or `$(dirname "${BASH_SOURCE[0]}")/`
  are resolved; a load whose file does not exist is a `dangling-load`, and
  a shell host that does not parse is a host error in `xnl graph` rather
  than being counted as unknown.
- `[[extract.rule]]` templates are validated when the config loads:
  `path`, `companion` and each `invoke` argument may use only the known
  template variables (`{name}`, `{ext}`, `{host_dir}`, `{host_stem}`,
  `{sink}`, `{guest}`, plus `{path}` / `{path_stem}` in `companion` and
  `invoke`); an unclosed `{`, an absolute path or a `..` that leaves the
  repository is a config error naming the key.
- The library gains `Config::stale_rules`, the extract rules that match no
  observed site. The CLI does not report `stale-rule` findings yet.

### Changed

- `xnl langs` shows a language with no `lang-*` feature yet as `planned`,
  with no feature column (and no `feature` field in `--format json`),
  instead of `compiled-out` with a feature name that does not exist.
- An `xnl extract` refusal for a host whose loads cannot be read back now
  says why: its load idiom is still unsupported, or the rewritten file's
  loads failed to parse.

### Fixed

- A nix builder whose body is parenthesised, as nixfmt writes it --
  `pkgs.writeShellScript "n" (''...'')` -- is now a site: it is checked
  and can be extracted, where 0.2.0 skipped it.

## [0.2.0] - 2026-10-25

The 0.1 surface, settled: every host formerly backed by a vendored grammar
is now read by pure Rust; the shell and Python guests still use their
published tree-sitter grammar crates. Valid Tcl the old grammar refused is
read; Intel Macs get a flake package; and python joins as a guest. Even
rung (CHANGELOG ladder, `nix:V110`). A minor rather than a patch because
the just, pkl and tcl crates drop their public `grammar` module and the pkl
host refuses files 0.1.0 read (`nix:V111`).

### Added

- Python as a guest (`lang-python`, on by default): a python heredoc,
  `-c` argument, just shebang recipe or nix `writers.writePython3` body is
  judged instead of stopping `xnl check` with exit 2. One expression
  statement stays inline; anything more is flagged, and an extract is a
  `*.py` file run by `python3`, linted by `ruff check` and
  `ruff format --check`. A new crate, `xenolith-lang-python`.
- The `x86_64-darwin` package output for Intel Mac consumers. It is
  declared, not tier-1: CI does not build it and the cache does not carry
  it, so it builds from source (`nix:C7`).

### Changed

- The pkl host reads files with `pklr`, a pure-Rust Pkl parser, instead
  of a vendored tree-sitter grammar: no generated C, no `build.rs`, no
  `unsafe`, and with this no crate in the workspace vendors a grammar.
  Validity now matches Pkl 0.31.1 and hk 2.x: a file they refuse to load
  (for instance a `///` doc comment inside an object) is a
  `host-parse-error` instead of being read anyway.
- The just host reads justfiles with its own pure-Rust parser (a lexer
  and a recursive descent over just's own grammar) instead of a vendored
  tree-sitter grammar: no generated C, no `build.rs`, no `unsafe`. Over
  204 real-world justfiles it reports exactly what the grammar did.
- The xml host reads documents with `quick-xml`, a pure-Rust XML reader,
  instead of tree-sitter-xml: no C is compiled for it. Its reports on 37
  real-world XML and property-list files are unchanged.
- The tcl host reads Tcl with its own pure-Rust word parser instead of a
  vendored tree-sitter grammar: no generated C, no `build.rs`, no
  `unsafe`.
- `xenolith-lang-just`, `xenolith-lang-pkl` and `xenolith-lang-tcl` no
  longer export a `grammar` module.

### Fixed

- Valid Tcl the old grammar rejected no longer fails a whole file:
  `regexp` with a switch (`-line`, `-all`, `-nocase`, `-start i`, `--`)
  or a braced string, a parenthesis in a word (`set x {(a)}`,
  `puts (a)`), `set x a(b)`, `[f]($y)`. A quote inside a bare word
  (`a"b"`) is text, as in Tcl, so `exec sh -c a"b"` is a site.

## [0.1.0] - 2026-09-27

The first public release: one language per file, checked, extracted and
linted, over the six languages the fleet's embedded-shell hooks covered.

### Added

- **`xnl check`** -- reports every non-trivial embed: a shell script in a Nix
  attribute or string, an hk step, a justfile recipe, a heredoc or `-c`
  argument in a shell script, an `exec` in Tcl, a launchd plist's
  `ProgramArguments`. A single simple command stays inline; a pipeline,
  sequence, loop or heredoc is flagged. `--format human|json`.
- **`xnl extract`** -- prints the diff that moves each embed into its own file
  and rewrites the host to load it; `--write` applies it, `--relocate` moves
  extracts the config now places elsewhere. Supported for nix, pkl and just
  hosts; shell, tcl and xml hosts are report-only and refused with a reason
  (`src/extract:T177`).
- **`xnl inline`** -- puts an extract that has become trivial back into its
  host, and refuses one that more than one host loads.
- **`xnl graph`** -- lists every host → extract load, and flags dangling loads
  and orphaned extracts.
- **`xnl lint`** -- runs each language's linters over extracts and host files;
  `--fix` runs the fixers, `--sites` lints embeds in place and reports at the
  host's line, and commands a config names run only under `--trust-config`.
- **`xnl langs`** and **`xnl migrate`** -- what this build carries, and legacy
  `.<lang>-embedded-shell-allowlist` files turned into `xenolith.toml`
  ([docs/MIGRATION.md](docs/MIGRATION.md)).
- **`xenolith.toml`** -- nested per directory; `[[allow]]` keeps one embed
  inline by the hash of its body; `[[exclude]]`, per-verb excludes, inline
  thresholds, extract layouts and per-language lint commands. A stale
  `[[allow]]` is a violation; a stale exclude is a warning. `[threshold.just]
  max_lines` (default 1) sets how many lines a just recipe may keep inline.
- **A host file that does not parse fails the run** (`[parse] host_errors =
  "error"` by default): a syntax error, a BOM or bytes that are not UTF-8 is
  never a silent pass.
- **Six language crates** behind `lang-just`, `lang-nix`, `lang-pkl`,
  `lang-shell`, `lang-tcl` and `lang-xml`, all on by default, over the
  `xenolith-lang-api` contract; three grammars vendored as C with their
  upstream records. `xenolith-tcl-syntax`, Tcl's parse errors found in Rust.
- **The nix flake** -- `packages.default` wraps `xnl` with the linters of its
  languages, `.override { languages = [ ... ]; }` builds a subset, and
  `checks` cover the test suite, clippy, the closure and the dogfood run.
- **The library** -- `xenolith::check` and the engines behind every verb.
- **The public doc set** in the fleet's shape -- README, `docs/`, this file,
  `release.toml` -- with the README badges, the Languages table and
  [`docs/THIRD-PARTY-NOTICES.md`](docs/THIRD-PARTY-NOTICES.md) generated by
  `xenolith-dev`, an unpublished workspace member, and gated for drift.

### Not in this release

- `--format sarif` is refused with exit 2 (`src/cli:T103`).
- `xnl init` does not exist yet (`src/cli:T96`).
- A launchd plist's `sh -c` script is reported, never extracted: launchd runs
  a job from `/`, so no load path is right on every machine
  (`languages/data/xml:T190`).
- A zsh script is linted with `zsh -n` only -- shellcheck refuses zsh and
  `shfmt -ln zsh` rejects valid zsh -- and embeds inside a zsh script are not
  checked.
- A finding with no site (a stale exclude) is a warning, not a violation,
  until the JSON shape can carry one honestly.
