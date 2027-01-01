//! The console rule: a terminal session read as the commands typed into
//! it (`languages/markdown:V362`).
//!
//! A `console` block shows prompts and output together. The shell reads
//! only what was typed: a line opening with a `$ ` or `# ` prompt is a
//! command, without its prompt. A command ending in an unescaped
//! backslash carries on to the next line, whatever it holds. A command
//! the shell still finds open -- a loop, an `if`, a `case`, a group, a
//! heredoc, a quote, a trailing `|`, `&&` or `||` -- carries on through
//! the lines the shell prompted for with `> `, whose prompt goes too; the
//! first line without that prompt ends it. Anything else is output,
//! including a `> ` line after a closed command, as npm prints its
//! `> pkg@1.0.0 test` banner. Output is emptied rather than dropped, so
//! line N of the result is line N of the block and a finding still
//! points at the line a reader sees.
//!
//! Whether a command is open is a small lexical reading, as bash reads
//! input, done here because this crate never links the shell crate
//! (`languages:C24`). It reads quotes, comments, heredocs, list
//! operators, parentheses, arithmetic and the reserved words that open
//! and close compound commands in command position; it parses nothing.

use std::collections::VecDeque;

#[cfg(test)]
mod tests;

/// The prompts that open a command.
const PROMPTS: &[&str] = &["$ ", "# "];

/// The prompt a shell prints before a continuation line.
const CONTINUATION: &str = "> ";

/// A quote the shell has not seen close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quote {
    /// `'...'`: nothing escapes.
    Single,
    /// `$'...'`: a backslash escapes.
    AnsiC,
    /// `"..."`: a backslash escapes.
    Double,
    /// `` `...` ``: a backslash escapes.
    Back,
}

/// A construct the shell has not seen close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frame {
    /// `(` of a subshell, `$(`, `<(` or an array, until `)`.
    Paren,
    /// `{` until `}`.
    Brace,
    /// `if` until `fi`.
    If,
    /// `for`, `select`, `while` or `until` until `done`.
    Loop,
    /// `case` until `esac`; `body` once its `in` is read.
    Case { body: bool },
}

/// A heredoc whose body has not ended.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Heredoc {
    /// The terminator, quotes removed.
    delim: String,
    /// `<<-`: leading tabs of the terminator line are dropped.
    tabs: bool,
}

/// What the next word is to the shell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Next {
    /// An argument: no reserved word counts.
    #[default]
    Argument,
    /// A command name, where reserved words count.
    Command,
    /// A case pattern, up to its `)`.
    Pattern,
    /// The name after `function`.
    Name,
}

/// What the shell has read of one command so far.
#[derive(Debug, Default)]
struct Command {
    /// The line ended in an unescaped backslash.
    escaped: bool,
    quote: Option<Quote>,
    frames: Vec<Frame>,
    /// Open parentheses of an arithmetic `((`, counted from 2.
    arith: usize,
    heredocs: VecDeque<Heredoc>,
    /// The last token was `|`, `||`, `&&` or `|&`.
    operator: bool,
    next: Next,
}

/// The byte at `i`, if any.
fn at(bytes: &[u8], i: usize) -> Option<u8> {
    bytes.get(i).copied()
}

/// A byte that ends a word: blank or shell metacharacter.
fn ends_word(byte: u8) -> bool {
    matches!(
        byte,
        b' ' | b'\t' | b';' | b'&' | b'|' | b'(' | b')' | b'<' | b'>'
    )
}

impl Command {
    /// The shell would print a continuation prompt after what it read.
    fn open(&self) -> bool {
        self.escaped
            || self.quote.is_some()
            || self.arith > 0
            || self.operator
            || self.next == Next::Name
            || !self.frames.is_empty()
            || !self.heredocs.is_empty()
    }

    /// Reads one line of the command, prompt already removed.
    fn feed(&mut self, line: &str) {
        let joined = std::mem::take(&mut self.escaped);
        if !joined && self.quote.is_none() {
            if let Some(heredoc) = self.heredocs.front() {
                let text = if heredoc.tabs {
                    line.trim_start_matches('\t')
                } else {
                    line
                };
                if text == heredoc.delim {
                    self.heredocs.pop_front();
                }
                return;
            }
            if self.next == Next::Argument {
                self.next = Next::Command;
            }
        }
        self.lex(line, joined);
    }

    /// Lexes one line, `joined` when it continues an escaped newline.
    fn lex(&mut self, line: &str, joined: bool) {
        let bytes = line.as_bytes();
        // the current word: where it starts, and whether it is plain (no
        // quote or escape), as a reserved word must be
        let mut word = (joined || self.quote.is_some()).then_some((0, false));
        let mut i = 0;
        while let Some(byte) = at(bytes, i) {
            if let Some(quote) = self.quote {
                match (quote, byte) {
                    (Quote::Single | Quote::AnsiC, b'\'')
                    | (Quote::Double, b'"')
                    | (Quote::Back, b'`') => self.quote = None,
                    (Quote::AnsiC | Quote::Double | Quote::Back, b'\\') => i += 1,
                    _ => {}
                }
                i += 1;
                continue;
            }
            if self.arith > 0 {
                match byte {
                    b'(' => self.arith += 1,
                    b')' => self.arith -= 1,
                    _ => {}
                }
                i += 1;
                continue;
            }
            if !ends_word(byte) {
                let start = word.get_or_insert((i, true));
                match byte {
                    b'#' if start.0 == i => break,
                    b'\\' if at(bytes, i + 1).is_none() => {
                        self.escaped = true;
                        return;
                    }
                    b'\\' => {
                        start.1 = false;
                        i += 1;
                    }
                    b'\'' => self.quote = Some(Quote::Single),
                    b'"' => self.quote = Some(Quote::Double),
                    b'`' => self.quote = Some(Quote::Back),
                    b'$' if at(bytes, i + 1) == Some(b'\'') => {
                        self.quote = Some(Quote::AnsiC);
                        i += 1;
                    }
                    _ => {}
                }
                if self.quote.is_some() {
                    start.1 = false;
                }
                i += 1;
                continue;
            }
            if let Some((start, plain)) = word.take() {
                self.word(line.get(start..i).filter(|_| plain));
            }
            i = self.metachar(bytes, i);
        }
        if let Some((start, plain)) = word.filter(|_| self.quote.is_none()) {
            self.word(line.get(start..).filter(|_| plain));
        }
    }

    /// Reads the blank or metacharacter at `i`; the index past it.
    fn metachar(&mut self, bytes: &[u8], i: usize) -> usize {
        let Some(byte) = at(bytes, i) else {
            return i + 1;
        };
        if matches!(byte, b' ' | b'\t') {
            return i + 1;
        }
        self.operator = false;
        if self.next == Next::Pattern && matches!(byte, b'|' | b'(') {
            return i + 1;
        }
        match (byte, at(bytes, i + 1)) {
            (b'|', Some(b'|' | b'&')) | (b'&', Some(b'&')) => self.list_operator(i + 2),
            (b'|', _) => self.list_operator(i + 1),
            (b'&', Some(b'>')) => i + 1,
            (b';', Some(b';')) => {
                self.case_item_end();
                if at(bytes, i + 2) == Some(b'&') {
                    i + 3
                } else {
                    i + 2
                }
            }
            (b';', Some(b'&')) => {
                self.case_item_end();
                i + 2
            }
            (b'&' | b';', _) => {
                self.next = Next::Command;
                i + 1
            }
            (b'(', Some(b'(')) => {
                self.arith = 2;
                i + 2
            }
            (b'(', _) => self.open_paren(bytes, i),
            (b')', _) => {
                if self.next == Next::Pattern {
                    self.next = Next::Command;
                } else if self.frames.last() == Some(&Frame::Paren) {
                    self.frames.pop();
                    self.next = Next::Argument;
                }
                i + 1
            }
            (b'<', Some(b'<')) if at(bytes, i + 2) == Some(b'<') => i + 3,
            (b'<', Some(b'<')) => self.heredoc(bytes, i + 2),
            (b'<' | b'>', Some(b'&' | b'|' | b'>')) => i + 2,
            _ => i + 1,
        }
    }

    /// `|`, `||`, `&&` or `|&` ends before `past`.
    fn list_operator(&mut self, past: usize) -> usize {
        self.operator = true;
        self.next = Next::Command;
        past
    }

    /// `;;`, `;&` or `;;&`: the next case item begins with patterns.
    fn case_item_end(&mut self) {
        if matches!(self.frames.last(), Some(Frame::Case { body: true })) {
            self.next = Next::Pattern;
        } else {
            self.next = Next::Command;
        }
    }

    /// `(` at `i`: a function header `()` or an opening parenthesis.
    fn open_paren(&mut self, bytes: &[u8], i: usize) -> usize {
        let mut j = i + 1;
        while matches!(at(bytes, j), Some(b' ' | b'\t')) {
            j += 1;
        }
        self.next = Next::Command;
        if at(bytes, j) == Some(b')') {
            return j + 1;
        }
        self.frames.push(Frame::Paren);
        i + 1
    }

    /// The heredoc word after `<<` (at `i`); the index past it.
    fn heredoc(&mut self, bytes: &[u8], mut i: usize) -> usize {
        let tabs = at(bytes, i) == Some(b'-');
        if tabs {
            i += 1;
        }
        while matches!(at(bytes, i), Some(b' ' | b'\t')) {
            i += 1;
        }
        let mut delim = Vec::new();
        let mut quote = None;
        while let Some(byte) = at(bytes, i) {
            match (quote, byte) {
                (None, b'\'' | b'"') => quote = Some(byte),
                (Some(open), _) if open == byte => quote = None,
                (None, b'\\') => {
                    i += 1;
                    delim.extend(at(bytes, i));
                }
                (None, _) if ends_word(byte) => break,
                _ => delim.push(byte),
            }
            i += 1;
        }
        if !delim.is_empty() {
            self.heredocs.push_back(Heredoc {
                delim: String::from_utf8_lossy(&delim).into_owned(),
                tabs,
            });
        }
        i
    }

    /// One word; `Some` when it is plain, so may be a reserved word.
    fn word(&mut self, word: Option<&str>) {
        self.operator = false;
        if let (Some(Frame::Case { body: body @ false }), Some("in")) =
            (self.frames.last_mut(), word)
        {
            *body = true;
            self.next = Next::Pattern;
            return;
        }
        let word = word.unwrap_or_default();
        self.next = match self.next {
            Next::Pattern if word == "esac" => self.close_case(),
            Next::Pattern => Next::Pattern,
            Next::Name => Next::Command,
            Next::Argument => Next::Argument,
            Next::Command => self.reserved(word),
        };
    }

    /// A word in command position; what the next word is.
    fn reserved(&mut self, word: &str) -> Next {
        match word {
            "if" => self.push(Frame::If, Next::Command),
            "while" | "until" => self.push(Frame::Loop, Next::Command),
            "for" | "select" => self.push(Frame::Loop, Next::Argument),
            "case" => self.push(Frame::Case { body: false }, Next::Argument),
            "{" => self.push(Frame::Brace, Next::Command),
            "then" | "do" | "else" | "elif" | "!" | "time" => Next::Command,
            "fi" => self.close(|frame| frame == Frame::If),
            "done" => self.close(|frame| frame == Frame::Loop),
            "esac" => self.close_case(),
            "}" => self.close(|frame| frame == Frame::Brace),
            "function" => Next::Name,
            _ => Next::Argument,
        }
    }

    /// `esac`: closes the innermost `case`.
    fn close_case(&mut self) -> Next {
        self.close(|frame| matches!(frame, Frame::Case { .. }))
    }

    /// Opens `frame`; what the next word is.
    fn push(&mut self, frame: Frame, next: Next) -> Next {
        self.frames.push(frame);
        next
    }

    /// Closes the innermost frame when `closes` it; an argument follows.
    fn close(&mut self, closes: impl Fn(Frame) -> bool) -> Next {
        if self.frames.last().is_some_and(|frame| closes(*frame)) {
            self.frames.pop();
        }
        Next::Argument
    }
}

/// `body`, LF line endings already, as the commands typed into it.
pub(crate) fn commands(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut command: Option<Command> = None;
    for line in body.split_inclusive('\n') {
        let (content, newline) = line
            .strip_suffix('\n')
            .map_or((line, ""), |content| (content, "\n"));
        let continued = match &command {
            Some(open) if open.escaped => {
                Some(content.strip_prefix(CONTINUATION).unwrap_or(content))
            }
            Some(_) => content.strip_prefix(CONTINUATION),
            None => None,
        };
        let kept = continued.or_else(|| {
            command = None;
            let typed = PROMPTS
                .iter()
                .find_map(|prompt| content.strip_prefix(prompt));
            if typed.is_some() {
                command = Some(Command::default());
            }
            typed
        });
        if let (Some(typed), Some(open)) = (kept, command.as_mut()) {
            open.feed(typed);
            if !open.open() {
                command = None;
            }
        }
        out.push_str(kept.unwrap_or_default());
        out.push_str(newline);
    }
    out
}
