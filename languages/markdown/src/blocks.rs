//! Every code block in a document, with spans off the parser's offsets
//! (`languages/markdown:V360`).
//!
//! `pulldown-cmark` reports a code block as a range and its text as
//! pieces, each with the byte range it came from. At the top level one
//! piece covers the whole body; inside a list item or a block quote there
//! is one piece per line, starting past the container's prefix. So the
//! prefix of each line is where its first piece starts, and nothing here
//! has to know what a list marker or a `>` looks like.
//!
//! The parser's own text is kept beside the spans, because it is the
//! ground truth the host checks [`strip_lines`] against: where the two
//! differ -- a tab a container's or the fence's indent consumed only part
//! of, which the parser replaces with spaces that are not in the source --
//! no span can reproduce the body, and the host says so rather than guess.

use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use xenolith_lang_api::Span;

#[cfg(test)]
mod tests;

/// One code block, fenced or indented.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    /// The info string, decoded per `CommonMark` (entities and backslash
    /// escapes) and trimmed; `None` for an untagged fence and for an
    /// indented block.
    pub info: Option<String>,
    /// Whether the block was fenced rather than indented.
    pub fenced: bool,
    /// The opening fence line through its newline; empty when indented.
    pub open: Span,
    /// The lines between the fences, raw: container prefixes included.
    pub body: Span,
    /// The closing fence line; empty when indented or unclosed.
    pub close: Span,
    /// Per body line, the leading bytes that belong to containers or
    /// indent.
    pub strip: Vec<usize>,
    /// The block's text as the parser reads it.
    pub text: String,
}

/// Every code block in `src`, in document order.
pub(crate) fn blocks(src: &str) -> Vec<Block> {
    let mut found = Vec::new();
    let mut open: Option<(Option<String>, bool, Range<usize>)> = None;
    let mut pieces: Vec<Range<usize>> = Vec::new();
    let mut text = String::new();
    for (event, range) in Parser::new_ext(src, Options::empty()).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                let (info, fenced) = match kind {
                    CodeBlockKind::Fenced(info) => {
                        let info = info.trim();
                        ((!info.is_empty()).then(|| info.to_owned()), true)
                    }
                    CodeBlockKind::Indented => (None, false),
                };
                open = Some((info, fenced, range));
                pieces.clear();
                text.clear();
            }
            Event::Text(piece) if open.is_some() => {
                text.push_str(&piece);
                if !range.is_empty() {
                    pieces.push(range);
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some((info, fenced, range)) = open.take() {
                    found.push(block(src, info, fenced, &range, &pieces, &text));
                }
            }
            _ => {}
        }
    }
    found
}

/// One block from its range and the source ranges of its text pieces.
fn block(
    src: &str,
    info: Option<String>,
    fenced: bool,
    range: &Range<usize>,
    pieces: &[Range<usize>],
    text: &str,
) -> Block {
    let first = pieces.first().map(|piece| piece.start);
    let last = pieces.iter().map(|piece| piece.end).max();
    let (open, body_start) = if fenced {
        let end = line_end(src, range.start).min(range.end);
        (Span::new(range.start, end), end)
    } else {
        let start = first.map_or(range.start, |at| line_start(src, at));
        (Span::new(start, start), start)
    };
    let body_end = last.unwrap_or(body_start).max(body_start);
    let close = if fenced && body_end < range.end {
        Span::new(body_end, range.end)
    } else {
        Span::new(body_end, body_end)
    };
    let body = Span::new(body_start, body_end);
    Block {
        info,
        fenced,
        open,
        body,
        close,
        strip: strip(src, body, pieces),
        text: text.to_owned(),
    }
}

/// Per line of `body`, how far into the line its first text piece starts;
/// zero for a line a piece runs through, or that no piece starts on.
fn strip(src: &str, body: Span, pieces: &[Range<usize>]) -> Vec<usize> {
    let raw = body.of(src).unwrap_or_default();
    let mut at = body.start;
    let mut out = Vec::new();
    for line in raw.split_inclusive('\n') {
        let end = at + line.len();
        // A piece already running when the line starts carries the line
        // from its first byte: nothing of it is prefix. (Under CRLF the
        // parser starts a piece at the `\n`, one byte into the `\r\n`.)
        let carried = pieces
            .iter()
            .any(|piece| piece.start < at && at < piece.end);
        let first = pieces
            .iter()
            .map(|piece| piece.start)
            .find(|start| (at..end).contains(start));
        out.push(match first {
            Some(start) if !carried => start - at,
            _ => 0,
        });
        at = end;
    }
    out
}

/// One past the newline ending the line that holds `at`, or the end of
/// `src`.
fn line_end(src: &str, at: usize) -> usize {
    src.get(at..)
        .and_then(|rest| rest.find('\n'))
        .map_or(src.len(), |newline| at + newline + 1)
}

/// The start of the line that holds `at`.
fn line_start(src: &str, at: usize) -> usize {
    src.get(..at)
        .and_then(|before| before.rfind('\n'))
        .map_or(0, |newline| newline + 1)
}

/// `raw` with `strip[i]` leading bytes dropped from line `i` and CRLF
/// read as LF: the body as the parser reads it
/// (`languages/markdown:V360`). A line with no entry keeps every byte; a
/// strip past the line's content, or off a character boundary, keeps
/// only its newline.
pub(crate) fn strip_lines(raw: &str, strip: &[usize]) -> String {
    let mut out = String::with_capacity(raw.len());
    for (i, line) in raw.split_inclusive('\n').enumerate() {
        let (content, newline) = match line.strip_suffix('\n') {
            Some(content) => (content.strip_suffix('\r').unwrap_or(content), "\n"),
            None => (line, ""),
        };
        let skip = strip.get(i).copied().unwrap_or(0);
        out.push_str(content.get(skip..).unwrap_or_default());
        out.push_str(newline);
    }
    out
}
