//! Markdown as a host, for library callers (`languages:C18`).
//!
//! No file is claimed (`languages/markdown:V359`): to `xnl` a code block
//! is documentation, in every build (`languages:C18`). [`Host::sites`] is
//! the entry point, and it answers the same question it answers for any
//! other host -- which bodies hold shell, and where.
//!
//! The guest is found by exclusion (`languages:V81`): shell is the one
//! candidate; an info word naming a shell keeps it, one naming anything
//! else removes it whatever the body says, and for a shell word or no
//! word a shebang on the body's first line naming another language
//! removes it too. Whether an untagged body really IS shell is
//! the guest's parse to decide (`languages:V77`), and this crate does not
//! link the shell crate (`languages:C24`).
//!
//! The extract direction is refused, with `loads` and `inline`: a code
//! block stays where it is (`languages:C18`).

use std::path::Path;

use xenolith_lang_api::{
    Delim, DelimKind, Detection, Error, GuestEnv, Host, Invoke, LangId, LintCmd, LoadRef, Result,
    Site, detect_guest, shebang,
};

use crate::blocks::{self, Block};
use crate::console;

#[cfg(test)]
mod tests;

/// The info word whose body is a terminal session (`languages/markdown:V362`).
const CONSOLE: &str = "console";

/// The one guest a code block is offered to.
const CANDIDATES: &[LangId] = &[LangId::Shell];

/// The markdown host.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MarkdownHost;

fn refused(operation: &'static str) -> Error {
    Error::unsupported(LangId::Markdown, operation)
}

/// The first word of an info string, ASCII lowercase: the language it
/// names, as `sh title="setup"` names `sh`.
fn word(info: &str) -> Option<String> {
    info.split_whitespace().next().map(str::to_ascii_lowercase)
}

/// The explicit context an info word gives (`languages:V81` stage 2), and
/// the dialect it names: `sh`, `bash` and `zsh` name both, `shell` and
/// `console` name shell alone, any other word names a language that is
/// not shell, and no word gives no context at all.
pub(crate) fn context(word: Option<&str>) -> (Option<&'static [LangId]>, Option<&'static str>) {
    match word {
        None => (None, None),
        Some("sh") => (Some(CANDIDATES), Some("sh")),
        Some("bash") => (Some(CANDIDATES), Some("bash")),
        Some("zsh") => (Some(CANDIDATES), Some("zsh")),
        Some("shell" | CONSOLE) => (Some(CANDIDATES), None),
        Some(_) => (Some(&[]), None),
    }
}

/// The guest of a block whose info word is `word` and whose text, as the
/// guest reads it, is `text`; `None` when exclusion leaves nothing.
///
/// A word naming another language is no site before detection runs: the
/// shared detector lets a shebang rebuild from the candidates (stage 3),
/// which would turn a `text` fence quoting `#!/bin/sh` back into shell
/// (`languages/markdown:V361`, `languages/markdown:B14`).
pub(crate) fn guest(word: Option<&str>, text: &str) -> Option<LangId> {
    let (context, _) = context(word);
    if context.is_some_and(<[LangId]>::is_empty) {
        return None;
    }
    let shebang = shebang::parse(text).and_then(|line| shebang::guest_of(&line));
    detect_guest(Detection {
        candidates: CANDIDATES,
        forced: None,
        context,
        shebang,
        tag: None,
        rejects: &[],
    })
}

/// The site for `block`, or `None` when it holds no shell.
fn site(block: Block) -> Option<Site> {
    let word = block.info.as_deref().and_then(word);
    let text = if word.as_deref() == Some(CONSOLE) {
        console::commands(&block.text)
    } else {
        block.text
    };
    let guest = guest(word.as_deref(), &text)?;
    let (_, dialect) = context(word.as_deref());
    let sink = match (&word, block.fenced) {
        (Some(word), _) => format!("fence:{word}"),
        (None, true) => "fence".to_owned(),
        (None, false) => "indented".to_owned(),
    };
    let kind = if block.fenced {
        DelimKind::MarkdownFence {
            info: block.info.unwrap_or_default(),
            strip: block.strip,
        }
    } else {
        DelimKind::MarkdownIndented { strip: block.strip }
    };
    Some(Site {
        sink,
        guest,
        env: GuestEnv {
            dialect: dialect.map(str::to_owned),
            options: Vec::new(),
        },
        delim: Delim {
            kind,
            open: block.open,
            body: block.body,
            close: block.close,
        },
        holes: Vec::new(),
    })
}

/// The line, counted from 1, that `at` falls on.
fn line_of(src: &str, at: usize) -> usize {
    src.get(..at)
        .map_or(0, |before| before.matches('\n').count())
        + 1
}

impl Host for MarkdownHost {
    fn id(&self) -> LangId {
        LangId::Markdown
    }

    /// Never: a code block is documentation to `xnl`
    /// (`languages/markdown:V359`, `languages:C18`).
    fn claims(&self, _path: &Path, _head: &str) -> bool {
        false
    }

    /// Every code block holding shell, in source order
    /// (`languages/markdown:V360`, `languages/markdown:V361`).
    ///
    /// Markdown has no syntax errors, so the one failure is a site whose
    /// text no span reproduces: reporting its raw bytes as the body would
    /// hand the caller text the parser never read. A block that holds no
    /// shell is never handed out, so it is never checked and never fails
    /// the document (`languages/markdown:B13`).
    fn sites(&self, src: &str) -> Result<Vec<Site>> {
        let mut out = Vec::new();
        for block in blocks::blocks(src) {
            let raw = block.body.of(src).unwrap_or_default();
            let reproduced = blocks::strip_lines(raw, &block.strip) == block.text;
            let start = block.body.start;
            let Some(site) = site(block) else {
                continue;
            };
            if !reproduced {
                return Err(Error::parse(
                    LangId::Markdown,
                    format!(
                        "line {}: a code block whose text no span reproduces (a tab partly \
                         inside a container's or the fence's indent?)",
                        line_of(src, start)
                    ),
                ));
            }
            out.push(site);
        }
        Ok(out)
    }

    /// Not offered: a code block is never replaced by a load
    /// (`languages:C18`), so there is none to read back.
    fn loads(&self, _src: &str) -> Result<Vec<LoadRef>> {
        Err(refused("loads"))
    }

    /// Refused: a code block stays where it is (`languages:C18`).
    fn rewrite(&self, _src: &str, _site: &Site, _invoke: &Invoke, _path: &Path) -> Result<String> {
        Err(refused("rewrite"))
    }

    /// Refused with [`MarkdownHost::rewrite`]: there is no load to inline.
    fn inline(&self, _src: &str, _load: &LoadRef, _body: &str) -> Result<String> {
        Err(refused("inline"))
    }

    /// The body as the guest reads it: each line without its container
    /// prefix, CRLF as LF (`languages/markdown:V360`), and for a
    /// `console` block only the commands typed (`languages/markdown:V362`).
    fn unescape(&self, delim: &Delim, raw: &str) -> Result<String> {
        match &delim.kind {
            DelimKind::MarkdownFence { info, strip } => {
                let body = blocks::strip_lines(raw, strip);
                Ok(if word(info).as_deref() == Some(CONSOLE) {
                    console::commands(&body)
                } else {
                    body
                })
            }
            DelimKind::MarkdownIndented { strip } => Ok(blocks::strip_lines(raw, strip)),
            _ => Err(refused("unescape")),
        }
    }

    /// None: no Markdown file is claimed, so none is linted.
    fn checks(&self) -> Vec<LintCmd> {
        Vec::new()
    }

    /// None, for the same reason.
    fn fixers(&self) -> Vec<LintCmd> {
        Vec::new()
    }
}
