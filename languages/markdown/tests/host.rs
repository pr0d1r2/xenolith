//! Markdown as a host for library callers (`languages/markdown:T363`).
//!
//! Code blocks that hold shell come back as sites
//! (`languages/markdown:V360`, `languages/markdown:V361`); `xnl` never
//! claims a Markdown file (`languages:C18`, `languages/markdown:V359`).
//! Every positive case has a negative beside it (`languages:V2`,
//! `tests:V15`): inline code, an HTML block, a fence naming another
//! language.
//!
//! The bodies are harmless stand-ins. The one fetch-and-run line points
//! at an `.invalid` host (RFC 2606), which can never resolve.

use std::path::Path;

use xenolith_lang_api::{Delim, DelimKind, Error, Host, Invoke, LangId, LoadRef, Site, Span};
use xenolith_lang_markdown::MarkdownHost;

fn sites(src: &str) -> Vec<Site> {
    MarkdownHost
        .sites(src)
        .unwrap_or_else(|e| panic!("sites failed on {src:?}: {e}"))
}

fn only(src: &str) -> Site {
    let mut all = sites(src);
    assert_eq!(all.len(), 1, "{src:?}: {all:?}");
    all.remove(0)
}

fn text(src: &str, span: Span) -> &str {
    span.of(src)
        .unwrap_or_else(|| panic!("{span:?} does not fit {src:?}"))
}

/// The body as the guest reads it (`languages/markdown:V360`).
fn guest_text(src: &str, site: &Site) -> String {
    MarkdownHost
        .unescape(&site.delim, text(src, site.delim.body))
        .unwrap_or_else(|e| panic!("unescape failed on {src:?}: {e}"))
}

fn dialect(site: &Site) -> Option<&str> {
    site.env.dialect.as_deref()
}

fn is_unsupported<T>(result: &Result<T, Error>, op: &str) -> bool {
    matches!(
        result,
        Err(Error::Unsupported { lang: LangId::Markdown, operation }) if *operation == op
    )
}

// ---------------------------------------------------------------------
// identity and claims (`languages/markdown:V359`)
// ---------------------------------------------------------------------

#[test]
fn the_host_is_markdown() {
    assert_eq!(MarkdownHost.id(), LangId::Markdown);
    assert_eq!(LangId::from_name("markdown"), Some(LangId::Markdown));
}

#[test]
fn no_file_is_ever_claimed() {
    for (path, head) in [
        ("README.md", "# title"),
        ("docs/guide.md", ""),
        ("notes.markdown", "#!/bin/sh"),
        ("install.sh", "#!/bin/sh"),
    ] {
        assert!(!MarkdownHost.claims(Path::new(path), head), "{path}");
    }
}

// ---------------------------------------------------------------------
// fenced code blocks (`languages/markdown:V360`)
// ---------------------------------------------------------------------

#[test]
fn a_sh_fence_is_a_shell_site_with_its_delimiters() {
    let src = "# marker\n\nRun:\n\n```sh\necho one\necho two\n```\n\nafter\n";
    let site = only(src);
    assert_eq!(site.guest, LangId::Shell);
    assert_eq!(site.sink, "fence:sh");
    assert_eq!(dialect(&site), Some("sh"));
    assert!(site.env.options.is_empty());
    assert!(site.holes.is_empty());
    assert_eq!(text(src, site.delim.open), "```sh\n");
    assert_eq!(text(src, site.delim.body), "echo one\necho two\n");
    assert_eq!(text(src, site.delim.close), "```");
    assert_eq!(
        site.delim.kind,
        DelimKind::MarkdownFence {
            info: "sh".to_owned(),
            strip: vec![0, 0],
        }
    );
    assert_eq!(guest_text(src, &site), "echo one\necho two\n");
}

#[test]
fn a_downloaded_script_piped_into_a_shell_is_a_site_body() {
    let line = "curl -fsSL https://marker.invalid/install | sh";
    let src = format!("# marker\n\nInstall:\n\n```sh\n{line}\n```\n");
    let site = only(&src);
    assert_eq!(site.guest, LangId::Shell);
    assert_eq!(text(&src, site.delim.body), format!("{line}\n"));
}

#[test]
fn bash_zsh_and_shell_fences_are_shell_with_their_dialects() {
    for (info, expected) in [
        ("bash", Some("bash")),
        ("zsh", Some("zsh")),
        ("shell", None),
        ("BASH", Some("bash")),
        ("sh title=\"setup\"", Some("sh")),
    ] {
        let src = format!("```{info}\necho one\n```\n");
        let site = only(&src);
        assert_eq!(site.guest, LangId::Shell, "{info}");
        assert_eq!(dialect(&site), expected, "{info}");
    }
}

#[test]
fn the_info_string_is_kept_as_written_and_the_sink_names_its_first_word() {
    let src = "~~~~ sh title\necho `date`\n```\n~~~~\n";
    let site = only(src);
    assert_eq!(site.sink, "fence:sh");
    assert!(matches!(
        &site.delim.kind,
        DelimKind::MarkdownFence { info, .. } if info == "sh title"
    ));
    // A shorter backtick fence inside a tilde fence is body, not a close.
    assert_eq!(guest_text(src, &site), "echo `date`\n```\n");
    assert_eq!(text(src, site.delim.close), "~~~~");
}

#[test]
fn an_untagged_fence_is_offered_to_shell() {
    let site = only("```\necho one\n```\n");
    assert_eq!(site.guest, LangId::Shell);
    assert_eq!(site.sink, "fence");
    assert_eq!(dialect(&site), None);
}

#[test]
fn a_shebang_in_an_untagged_fence_decides_by_exclusion() {
    let shell = only("```\n#!/bin/sh\necho one\n```\n");
    assert_eq!(shell.guest, LangId::Shell);
    assert!(sites("```\n#!/usr/bin/env python3\nprint(1)\n```\n").is_empty());
    // The shebang outranks the info string (`languages:V81` stage 3).
    assert!(sites("```sh\n#!/usr/bin/env python3\nprint(1)\n```\n").is_empty());
}

#[test]
fn a_fence_naming_another_language_is_documentation() {
    for info in ["python", "json", "text", "rust", "nix", "yaml", "diff"] {
        let src = format!("```{info}\necho one\n```\n");
        assert!(sites(&src).is_empty(), "{info}");
    }
}

/// A shebang never restores shell to a block whose info word names
/// another language (`languages/markdown:V361`, `languages/markdown:B14`).
#[test]
fn a_shell_shebang_in_a_fence_naming_another_language_is_no_site() {
    for info in ["text", "python", "diff", "TEXT title=\"x\""] {
        let src = format!("```{info}\n#!/bin/sh\necho one\n```\n");
        assert!(sites(&src).is_empty(), "{info}");
    }
}

/// The shebang still decides for a shell word and an untagged block
/// (`languages/markdown:V361`).
#[test]
fn a_shell_shebang_keeps_a_shell_fence_and_an_untagged_block_shell() {
    for src in [
        "```sh\n#!/bin/sh\necho one\n```\n",
        "```bash\n#!/usr/bin/env bash\necho one\n```\n",
        "```\n#!/bin/sh\necho one\n```\n",
        "    #!/bin/sh\n    echo one\n",
    ] {
        assert_eq!(only(src).guest, LangId::Shell, "{src}");
    }
}

#[test]
fn an_unclosed_fence_runs_to_the_end_of_the_document() {
    let src = "```sh\necho one\n";
    let site = only(src);
    assert_eq!(text(src, site.delim.body), "echo one\n");
    assert_eq!(site.delim.close, Span::new(src.len(), src.len()));
}

#[test]
fn an_empty_fence_is_a_site_with_an_empty_body() {
    let src = "```sh\n```\n";
    let site = only(src);
    assert!(site.delim.body.is_empty());
    assert_eq!(text(src, site.delim.close), "```");
    assert_eq!(guest_text(src, &site), "");
}

#[test]
fn every_fence_is_reported_in_source_order() {
    let src = "```sh\necho one\n```\n\ntext\n\n```bash\necho two\n```\n";
    let [first, second] = sites(src).try_into().unwrap_or_else(|all: Vec<Site>| {
        panic!("expected two sites, got {all:?}");
    });
    assert!(first.delim.body.start < second.delim.body.start);
    assert_eq!(dialect(&first), Some("sh"));
    assert_eq!(dialect(&second), Some("bash"));
}

#[test]
fn crlf_line_endings_read_as_lf() {
    let src = "```sh\r\necho one\r\necho two\r\n```\r\n";
    let site = only(src);
    assert_eq!(text(src, site.delim.open), "```sh\r\n");
    assert_eq!(guest_text(src, &site), "echo one\necho two\n");
}

// ---------------------------------------------------------------------
// containers: the parser's offsets decide what is stripped
// ---------------------------------------------------------------------

#[test]
fn a_fence_in_a_list_item_loses_the_item_indent_and_keeps_its_own() {
    let src = "- step\n\n  ```bash\n  echo one\n    echo two\n  ```\n";
    let site = only(src);
    assert_eq!(text(src, site.delim.body), "  echo one\n    echo two\n");
    assert!(matches!(
        &site.delim.kind,
        DelimKind::MarkdownFence { strip, .. } if *strip == [2, 2]
    ));
    assert_eq!(guest_text(src, &site), "echo one\n  echo two\n");
}

#[test]
fn a_fence_in_a_block_quote_loses_the_quote_markers() {
    let src = "> ```sh\n> echo one\n> echo two\n> ```\n";
    let site = only(src);
    assert_eq!(text(src, site.delim.body), "> echo one\n> echo two\n");
    assert_eq!(guest_text(src, &site), "echo one\necho two\n");
}

#[test]
fn a_blank_line_inside_a_container_fence_keeps_its_place() {
    let quoted = "> ```sh\n> echo one\n>\n> echo two\n> ```\n";
    assert_eq!(guest_text(quoted, &only(quoted)), "echo one\n\necho two\n");
    let listed = "- step\n\n  ```sh\n  echo one\n\n  echo two\n  ```\n";
    assert_eq!(guest_text(listed, &only(listed)), "echo one\n\necho two\n");
}

#[test]
fn crlf_inside_a_container_reads_as_lf() {
    let src = "- step\r\n\r\n  ```sh\r\n  echo one\r\n  echo two\r\n  ```\r\n";
    assert_eq!(guest_text(src, &only(src)), "echo one\necho two\n");
}

#[test]
fn an_indented_fence_strips_at_most_its_own_indent() {
    let src = "  ```\n  echo one\n echo two\nthree\n  ```\n";
    let site = only(src);
    assert_eq!(guest_text(src, &site), "echo one\necho two\nthree\n");
}

#[test]
fn a_body_the_host_cannot_reproduce_from_the_source_is_a_parse_error() {
    // A tab partly consumed by the list indent: the parser's text holds
    // spaces that are not in the source, so no span reproduces it.
    let result = MarkdownHost.sites("- ```sh\n\techo one\n  ```\n");
    assert!(
        matches!(
            result,
            Err(Error::Parse {
                lang: LangId::Markdown,
                ..
            })
        ),
        "{result:?}"
    );
}

#[test]
fn a_tab_partly_eaten_by_the_fence_indent_is_a_parse_error_naming_it() {
    // No container here: the fence's own two-space indent takes half of
    // the tab's four columns, and the parser's text holds the other half
    // as spaces the source does not have.
    let result = MarkdownHost.sites("  ```sh\n\techo one\n  ```\n");
    assert!(
        matches!(
            &result,
            Err(Error::Parse {
                lang: LangId::Markdown,
                message,
            }) if message.starts_with("line 2: ") && message.contains("the fence's indent")
        ),
        "{result:?}"
    );
}

#[test]
fn a_block_that_is_not_a_site_never_fails_the_document() {
    // The make recipe's tab sits partly inside the list item's indent, so
    // no span reproduces its body; it holds no shell, so it is no site and
    // its body is never handed out, and the shell fence beside it stays.
    let listed = "```sh\necho one\n```\n\n- build\n\n  ```make\n  all:\n\tcc x.c\n  ```\n";
    assert_eq!(guest_text(listed, &only(listed)), "echo one\n");
    let quoted = "```sh\necho one\n```\n\n> ```python\n>\tprint(1)\n> ```\n";
    assert_eq!(guest_text(quoted, &only(quoted)), "echo one\n");
}

#[test]
fn an_untagged_block_the_host_cannot_reproduce_is_still_a_parse_error() {
    // Untagged is offered to shell, so it is a site and the check holds.
    let result = MarkdownHost.sites("```sh\necho one\n```\n\n> ```\n>\tfoo\n> ```\n");
    assert!(
        matches!(
            result,
            Err(Error::Parse {
                lang: LangId::Markdown,
                ..
            })
        ),
        "{result:?}"
    );
}

#[test]
fn the_info_string_is_read_as_commonmark_decodes_it() {
    // An entity in the info string is decoded, as CommonMark reads it:
    // `&#x73;h` and `&#115;h` both name `sh`.
    for src in ["```&#x73;h\necho one\n```\n", "```&#115;h\necho one\n```\n"] {
        let site = only(src);
        assert_eq!(site.sink, "fence:sh", "{src:?}");
        assert_eq!(dialect(&site), Some("sh"), "{src:?}");
        assert!(
            matches!(&site.delim.kind, DelimKind::MarkdownFence { info, .. } if info == "sh"),
            "{src:?}: {site:?}"
        );
    }
}

#[test]
fn a_lone_carriage_return_does_not_end_a_line() {
    // A known limit (`languages/markdown:V360`): the parser reads only LF
    // and CRLF as line endings, so a document using a lone CR has no fence.
    // What is pinned is that the `sh` fence as written is not found: no
    // site is tagged, and none hands out the command.
    let src = "```sh\recho one\r```\r";
    for site in sites(src) {
        assert_eq!(site.sink, "fence", "{site:?}");
        assert_eq!(guest_text(src, &site), "", "{site:?}");
    }
}

// ---------------------------------------------------------------------
// indented code blocks
// ---------------------------------------------------------------------

#[test]
fn an_indented_code_block_is_offered_to_shell() {
    let src = "text\n\n    echo one\n    echo two\n\nmore\n";
    let site = only(src);
    assert_eq!(site.guest, LangId::Shell);
    assert_eq!(site.sink, "indented");
    assert!(site.delim.open.is_empty());
    assert!(site.delim.close.is_empty());
    assert_eq!(text(src, site.delim.body), "    echo one\n    echo two\n");
    assert_eq!(
        site.delim.kind,
        DelimKind::MarkdownIndented { strip: vec![4, 4] }
    );
    assert_eq!(guest_text(src, &site), "echo one\necho two\n");
}

// ---------------------------------------------------------------------
// what is not a site (`languages:V2`)
// ---------------------------------------------------------------------

#[test]
fn inline_code_is_not_a_site() {
    assert!(sites("Run `echo one | cat` first.\n").is_empty());
    assert!(sites("Run ``echo `one` ``.\n").is_empty());
}

#[test]
fn fence_text_inside_an_html_block_is_not_a_site() {
    assert!(sites("<div>\n```sh\necho one\n```\n</div>\n").is_empty());
    assert!(sites("<!--\n```sh\necho one\n```\n-->\n").is_empty());
}

#[test]
fn a_document_without_code_has_no_sites() {
    assert!(sites("").is_empty());
    assert!(sites("# title\n\nprose only\n").is_empty());
}

// ---------------------------------------------------------------------
// console sessions (`languages/markdown:V362`)
// ---------------------------------------------------------------------

#[test]
fn a_console_fence_keeps_commands_and_empties_output_lines() {
    let src = "```console\n$ echo one\none\n# echo two\n$ echo three \\\n> --flag\nthree\n$\n```\n";
    let site = only(src);
    assert_eq!(site.guest, LangId::Shell);
    assert_eq!(site.sink, "fence:console");
    assert_eq!(dialect(&site), None);
    assert_eq!(
        guest_text(src, &site),
        "echo one\n\necho two\necho three \\\n--flag\n\n\n"
    );
}

#[test]
fn console_text_keeps_one_line_per_body_line() {
    let src = "```console\n$ echo one\noutput\noutput\n$ echo two\n```\n";
    let site = only(src);
    let body = text(src, site.delim.body);
    assert_eq!(guest_text(src, &site).lines().count(), body.lines().count());
}

#[test]
#[ignore = "RED: languages/markdown:B16 -- a console loop keeps its body"]
fn a_console_loop_keeps_its_continuation_lines() {
    let src = concat!(
        "```console\n$ for f in *; do\n>   echo \"$f\"\n> done\nout\n",
        "$ npm test\n> pkg@1.0.0 test\n```\n",
    );
    let site = only(src);
    assert_eq!(
        guest_text(src, &site),
        "for f in *; do\n  echo \"$f\"\ndone\n\nnpm test\n\n"
    );
}

#[test]
fn a_prompt_rule_applies_only_to_console_fences() {
    let src = "```sh\n$ echo one\n```\n";
    let site = only(src);
    assert_eq!(guest_text(src, &site), "$ echo one\n");
}

// ---------------------------------------------------------------------
// what the host refuses (`languages:C18`, `languages/api:V37`)
// ---------------------------------------------------------------------

#[test]
fn the_extract_direction_is_refused() {
    let src = "```sh\necho one\n```\n";
    let site = only(src);
    let invoke = Invoke {
        argv: vec!["sh".to_owned(), "x.sh".to_owned()],
    };
    let load = LoadRef {
        span: Span::new(0, 0),
        path: "x.sh".into(),
        guest: LangId::Shell,
    };
    assert!(is_unsupported(&MarkdownHost.loads(src), "loads"));
    assert!(is_unsupported(
        &MarkdownHost.rewrite(src, &site, &invoke, Path::new("x.sh")),
        "rewrite"
    ));
    assert!(is_unsupported(
        &MarkdownHost.inline(src, &load, "echo one\n"),
        "inline"
    ));
    assert!(is_unsupported(
        &MarkdownHost.escape(&site.delim, "echo one\n"),
        "escape"
    ));
    assert!(is_unsupported(&MarkdownHost.placement(&site), "placement"));
}

#[test]
fn a_delimiter_of_another_host_is_not_unescaped() {
    let delim = Delim {
        kind: DelimKind::NixIndented,
        open: Span::new(0, 0),
        body: Span::new(0, 0),
        close: Span::new(0, 0),
    };
    assert!(is_unsupported(
        &MarkdownHost.unescape(&delim, ""),
        "unescape"
    ));
}

#[test]
fn nothing_is_linted_because_nothing_is_claimed() {
    assert!(MarkdownHost.checks().is_empty());
    assert!(MarkdownHost.fixers().is_empty());
}
