//! The console rule: a terminal session read as the commands typed into
//! it (`languages/markdown:V362`).
//!
//! A `console` block shows prompts and output together. The shell reads
//! only what was typed: a line opening with a `$ ` or `# ` prompt is a
//! command, without its prompt; a command ending in a backslash carries
//! on to the next line, whose `> ` continuation prompt goes too; anything
//! else is output. Output is emptied rather than dropped, so line N of
//! the result is line N of the block and a finding still points at the
//! line a reader sees.

#[cfg(test)]
mod tests;

/// The prompts that open a command.
const PROMPTS: &[&str] = &["$ ", "# "];

/// The prompt a shell prints before a continuation line.
const CONTINUATION: &str = "> ";

/// `body`, LF line endings already, as the commands typed into it.
pub(crate) fn commands(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut continued = false;
    for line in body.split_inclusive('\n') {
        let (content, newline) = line
            .strip_suffix('\n')
            .map_or((line, ""), |content| (content, "\n"));
        let kept = if continued {
            Some(content.strip_prefix(CONTINUATION).unwrap_or(content))
        } else {
            PROMPTS
                .iter()
                .find_map(|prompt| content.strip_prefix(prompt))
        };
        continued = kept.is_some_and(|command| command.ends_with('\\'));
        out.push_str(kept.unwrap_or_default());
        out.push_str(newline);
    }
    out
}
