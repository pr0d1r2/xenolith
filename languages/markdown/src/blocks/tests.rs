//! The code block walk: the mirror of `src/blocks.rs` (`src:C139`).
//!
//! What is pinned (`languages/markdown:V360`): each block's spans and
//! per-line strip come from the parser's offsets, and [`strip_lines`]
//! over the raw body reproduces the parser's own text.

use xenolith_lang_api::Span;

use super::{Block, blocks, strip_lines};

fn one(src: &str) -> Block {
    let mut all = blocks(src);
    assert_eq!(all.len(), 1, "{src:?}");
    all.remove(0)
}

#[test]
fn a_fence_has_its_info_spans_and_text() {
    let src = "```sh\necho one\n```\n";
    let block = one(src);
    assert_eq!(block.info.as_deref(), Some("sh"));
    assert_eq!(block.open, Span::new(0, 6));
    assert_eq!(block.body, Span::new(6, 15));
    assert_eq!(block.close, Span::new(15, 18));
    assert_eq!(block.strip, [0]);
    assert_eq!(block.text, "echo one\n");
}

#[test]
fn an_indented_block_has_no_info_and_empty_delimiters() {
    let src = "    echo one\n";
    let block = one(src);
    assert_eq!(block.info, None);
    assert_eq!(block.open, Span::new(0, 0));
    assert_eq!(block.body, Span::new(0, 13));
    assert_eq!(block.close, Span::new(13, 13));
    assert_eq!(block.strip, [4]);
}

#[test]
fn an_empty_info_string_is_no_info() {
    assert_eq!(one("```\necho\n```\n").info, None);
    assert_eq!(one("```   \necho\n```\n").info, None);
}

#[test]
fn the_strip_is_per_line_and_taken_from_the_parser() {
    let src = "> ```sh\n> echo one\n> echo two\n> ```\n";
    let block = one(src);
    assert_eq!(block.strip, [2, 2]);
    assert_eq!(block.text, "echo one\necho two\n");
}

#[test]
fn strip_lines_removes_each_prefix_and_reads_crlf_as_lf() {
    assert_eq!(strip_lines("  a\n    b\n", &[2, 2]), "a\n  b\n");
    assert_eq!(strip_lines("a\r\nb\r\n", &[0, 0]), "a\nb\n");
    // A line with no entry keeps everything.
    assert_eq!(strip_lines("  a\n  b\n", &[2]), "a\n  b\n");
    // A strip longer than the line empties it, never panics.
    assert_eq!(strip_lines(" \n", &[4]), "\n");
    assert_eq!(strip_lines("", &[]), "");
}

#[test]
fn a_document_without_code_has_no_blocks() {
    assert!(blocks("prose `inline` only\n").is_empty());
}
