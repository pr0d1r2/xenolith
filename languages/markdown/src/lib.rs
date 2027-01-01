//! Markdown support for xenolith, for library callers.
//!
//! Markdown is a host whose sites are code blocks holding shell: fenced
//! blocks tagged `sh`, `bash`, `zsh`, `shell` or `console`, and untagged
//! or indented blocks, which are offered to shell by exclusion
//! (`languages/markdown:V361`). The `xnl` binary never claims a Markdown
//! file (`languages:C18`): to it a code block is documentation. A caller
//! that wants the shell in a document -- a scanner reading the commands a
//! README tells people to run -- calls [`MarkdownHost`]'s `sites`, the
//! same call it makes on any other host.
//!
//! The reader is `pulldown-cmark`, pure Rust: every span and
//! every container prefix comes off its offsets, never a scan for
//! backticks (`languages:C4`). No C is compiled.

mod blocks;
mod console;
pub mod host;

pub use crate::host::MarkdownHost;
