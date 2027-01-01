# SPEC

## §G GOAL

crate `xenolith-lang-markdown` (feature `lang-markdown`, ⊥ `default`, `src:C1`): `pulldown-cmark` (pure Rust, ⊥ C, R358); host for LIBRARY callers only (`languages:C18`): code block bodies holding shell → `Site`s; `xnl` never claims a markdown file.

## §N NAV

rel|path|lens
up|.|-
up|languages|1 crate + node per language behind `lang-<lang>`: parser, sinks, load idiom, default linter
self|languages/markdown|markdown host for library callers: `pulldown-cmark` reader, code block sites holding shell (C18)
sib|languages/api|contract crate: `Host`/`Guest` traits, `LangId`, shared types, lens law harness
sib|languages/shebang|shebang parse/strip/wrap ∀ guest
sib|languages/shells|hub: shell family -- shell, bats, tcl
sib|languages/ci|hub: build, CI & config hosts -- nix, pkl, just, yaml, dockerfile
sib|languages/data|hub: data, text & markup -- python, sql, jq, awk, perl, xml
sib|languages/web|hub: web host & its guests -- html, js, css
sib|languages/rust|rust parser, rust host sinks
sib|languages/ruby|ruby parser, ruby host sinks

## §I INTERFACES

- `MarkdownHost`: `claims` → false ∀ path (V359); `sites(src)` → code block sites sorted by span (V360, V361); `unescape(&Delim, raw)` → body as the guest reads it (V360, V362); `loads`, `rewrite`, `inline`, `escape`, `placement` → `Unsupported` (⊥ extract, C18, `languages/api:V37`); `checks`, `fixers` ∅ (⊥ claimed ∴ ⊥ linted).
- sinks: fenced code block (backtick \| tilde fence, CommonMark) & indented code block, at any container depth (list item, block quote). ⊥ inline code, ⊥ HTML block, ⊥ fence text inside another code block (`languages:V2`).
- `DelimKind::MarkdownFence { info, strip }` \| `MarkdownIndented { strip }`: `info` = info string decoded per CommonMark (entities & backslash escapes: `&#x73;h` → `sh`), trimmed; `strip[i]` = leading bytes of body line `i` that belong to containers or fence indent, from the parser's text offsets.
- sink names: `fence` (no info), `fence:<word>` (first info word, ASCII lowercase), `indented`.

## §R RESEARCH

id|topic|finding|src
R358|parser 2027-01-01|`pulldown-cmark` 0.13 (MIT): CommonMark parser, pure Rust; `default-features = false` → deps `bitflags`, `memchr` (in tree), `unicase`; `into_offset_iter` gives each code block's range & its text pieces w/ byte ranges -- top level one piece, in containers one per line past the prefix, CRLF → LF, tab partly eaten by indent → synthetic piece. `tree-sitter-md` 0.5: 2 grammars (block, inline) compiled from C via `cc`, + `tree-sitter-language`. ∴ pulldown-cmark: fewer deps, ⊥ C, the xml precedent (`languages/data/xml:V357`)|crates.io API; offset probe over hand vectors

## §V INVARIANTS

V359: `claims` false ∀ path & head (`languages:C18`) ∴ `xnl check`/`extract`/`graph`/`lint` ⊥ read markdown in any build; `Host::sites` is the library entry point.
V360: ∀ code block → open = opening fence line (block start → past its newline), close = closing fence line (empty at block end when unclosed), body = lines between, raw incl. container prefixes; indented: open & close empty. spans from parser offsets (`languages/api/src/site:V38`). `unescape` = each line minus `strip[i]` bytes, CRLF → LF; ≡ the parser's code text, checked in `sites` ∀ block that is a site (V361): disagreement (a tab partly inside a container's or the fence's own indent) ⇒ `Error::Parse` naming the line, ⊥ a body that differs; a block ⊥ site is ⊥ checked ∴ never fails the document. known limit: a lone CR (⊥ LF) is ⊥ a line ending to the parser (CommonMark says it is) ∴ a document ending lines with lone CR ⊥ yields its fences as written.
V361: guest by exclusion (`languages:V81`), candidates = [shell]: first info word ∈ {`sh`, `bash`, `zsh`} → context [shell], dialect = word; `shell` \| `console` → context [shell], dialect ⊥; other word → ⊥ site (docs of another language, C18), decided before detection ∴ a shebang ⊥ restores shell there (`text` fence holding `#!/bin/sh` ⊥ site); no info \| indented → ⊥ context; shebang on body's first line → `shebang::guest_of` (stage 3), ∀ shell word \| no info \| indented. 1 left → site; 0 ⇒ ⊥ site. untagged body ⊥ shell → caller's guest parse (`languages:V77`, ⊥ link shell `languages:C24`).
V362: `console` (info word) body, after strip: line `$ ` \| `# ` → command w/o prefix; while the command so far is open, next line continues it (leading `> ` removed); other line → output, emptied to its newline ∴ line N of body = line N of guest text. open = small lexical check in this crate (⊥ link shell, `languages:C24`), as bash reads input: trailing unescaped `\` (⊥ in `'…'`, ⊥ in a comment) → any next line continues, `> ` or not; else open iff unclosed `'`, `$'` (`\` escapes), `"`, `` ` `` \| heredoc `<<`/`<<-` (word, quoted or not, ⊥ `<<<`) whose terminator line (`<<-`: leading tabs dropped) ⊥ yet seen \| last operator `|` `||` `&&` `|&` \| unclosed `(` (`$(`, subshell) \| `{` … `}`, `if` … `fi`, `case` … `esac`, `for`/`while`/`until`/`select` … `done`, reserved words only in command position, ⊥ in a case pattern; `((` … `))` arithmetic ⊥ heredoc, comment or keyword; `#` starting a word → comment to line end. open ⇒ only a `> ` line continues: a line without it ends the command (prompt → new command, else output) ∴ a misread opener costs ≤ the `> ` lines, ⊥ the session's output. closed ⇒ `> ` line = output (npm's `> pkg@1.0.0 test` banner). ⊥ modelled: zsh's named PS2 (`for> `, `quote> `: ⊥ `> ` ∴ output), zsh's non-interactive-comment default (`#` read as comment here), quotes nested in `"$(…)"` or `` `…` `` (a misread there shifts ≤ the `> ` lines).

## §T TASKS

| id | scope | tasks | done-when |
|----|-------|-------|-----------|
| M3 | publication |  | `sites` yields shell fences w/ fixtures (`tests:V15`) |

id|status|task|cites

## §B BUGS

id|date|cause|fix
B13|2027-01-01|the V360 reproduction check ran ∀ code block before the guest filter (V361) ∴ one block ⊥ shell whose body no span reproduces (a make recipe's tab in a list item) failed the whole document & its shell sites were lost|check only blocks that become sites; `Error::Parse` names a fence's own indent too (V360)
B14|2027-01-01|another info word gave context ∅ to `detect_guest`, whose shebang stage (`languages:V81` stage 3) rebuilds from the candidates ∴ a `text` fence holding `#!/bin/sh` became a shell site, against V361|another info word ⇒ ⊥ site before detection; shebang still decides ∀ shell word \| untagged block (V361)
B16|2027-01-01|V362 kept a `> ` line only after a trailing `\` ∴ `for … do`, `if … then`, a heredoc, an open quote or a trailing `\|`/`&&` lost their continuation lines: a loop came back truncated & `curl x \|` hid its piped `sh`|keep `> ` lines while a lexical check finds the command open; a `> ` line after a closed command stays output (V362)
