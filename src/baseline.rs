//! The baseline: `.xenolith-baseline`, the known violations a run skips
//! (`src:V31`).
//!
//! A false positive, or old debt, in a file nobody touched blocks every
//! push of a repository that runs `xnl check` or `xnl graph` in its gate;
//! the only way past it used to be skipping the hook altogether. The
//! baseline is the reviewed way out: a committed file listing the
//! violations a repository has accepted, which the two engines drop from
//! their reports so they fail only on what is new.
//!
//! An entry is keyed by file, rule and the finding's TEXT -- never a
//! position (`src:V31`, the reading `src/config:V10` fixed for
//! `[[allow]]`): an edit elsewhere in the file keeps the entry valid, an
//! edit to the finding itself invalidates it. What the text is, is each
//! rule's own call:
//!
//! * `dangling-load` -- the load path as the host writes it;
//! * `orphan-extract` -- the extract's path, which is the finding;
//! * `xenolith` -- the body's content hash, the same key an `[[allow]]`
//!   carries (`src/config:V10`).
//!
//! Only those three rules are baselineable (`src:V32`): they are findings
//! about content. The `stale-*` rules are feedback about the config
//! itself, and a baselined complaint about the config would be a complaint
//! nobody could act on -- so the parser refuses any other rule id rather
//! than carrying an entry that could never shrink.
//!
//! Entries that no longer match are the file shrinking, not growing: a
//! whole-tree run that is not writing the file warns `stale-baseline`
//! per unmatched entry of a rule it judges (`src:V33`), and
//! `--write-baseline` (`src/cli:V103`) replaces the file with what the
//! run matched and found, the other engine's entries carried over
//! untouched. Parsing follows the config's rule (`src/config` §G):
//! REFUSE, never skip -- a file this module half-understands is debt the
//! user believes is recorded, so anything else is an error the caller
//! maps to exit 2.
//!
//! The engines hold the run state through [`Run`]: which entries the run
//! consumed, what a writing run records, and what is left stale. Each
//! engine judges only its own rules (`src:V32`) -- `check` the
//! `xenolith` rule, `graph` the `dangling-load` and `orphan-extract`
//! rules -- so an entry of any other rule is outside the run's judgment:
//! never stale, and preserved by a writing run. Nothing here reads a
//! config or a language: the file and the keys are all there is.

use std::collections::BTreeSet;
use std::fmt;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use toml::Table;

use crate::model::Rule;

#[cfg(test)]
mod tests;

/// The baseline file `xnl check` and `xnl graph` read at the root
/// (`src:V31`), and the one `--write-baseline` rewrites.
pub const FILE: &str = ".xenolith-baseline";

/// The warning code for an entry no violation matched (`src:V33`).
pub const STALE: &str = "stale-baseline";

/// The warning code for a baseline a run rewrote (`src/cli:V103`).
pub const WRITTEN: &str = "baseline-written";

/// The rules a baseline entry may name, in id order (`src:V32`).
const BASELINEABLE: &[Rule] = &[Rule::DanglingLoad, Rule::OrphanExtract, Rule::Xenolith];

/// The schema versions this build reads, as `src/config:V70` does.
const VERSIONS: &[i64] = &[1];

/// Characters that make a path a glob (`src/config:V9`): a baseline names
/// files the engines name it back, never patterns.
const WILDCARDS: &[char] = &['*', '?', '[', ']'];

/// One known violation, as the file holds it and the engines key it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    /// The host file, repo-root relative, as the engine names it.
    pub file: String,
    /// The rule that fired.
    pub rule: Rule,
    /// The finding's text: the load path, the extract path, or the body
    /// hash (`src:V31`).
    pub text: String,
}

impl Entry {
    /// The entry a violation with `key` would be matched by.
    fn of(key: &Key<'_>) -> Entry {
        Entry {
            file: key.file.to_owned(),
            rule: key.rule,
            text: key.text.to_owned(),
        }
    }
}

/// What a violation is, as [`Run::known`] is asked it: the same three
/// parts as an [`Entry`], borrowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key<'a> {
    /// The file, repo-root relative, as the engine names it.
    pub file: &'a str,
    /// The rule that fired.
    pub rule: Rule,
    /// The finding's text (`src:V31`).
    pub text: &'a str,
}

/// Why a baseline was refused. The CLI maps it to exit 2 (`src/cli` §I).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaselineError {
    /// The file at fault: the baseline itself, or the one being written.
    pub path: PathBuf,
    /// What is wrong, and what would be accepted.
    pub message: String,
}

impl fmt::Display for BaselineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.message)
    }
}

impl std::error::Error for BaselineError {}

/// The parsed `.xenolith-baseline`: every entry, deduped and in file
/// order -- the file's order is the write order, and a set cannot hold a
/// duplicate entry twice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Baseline {
    entries: BTreeSet<Entry>,
}

impl Baseline {
    /// Parse one baseline file.
    ///
    /// # Errors
    ///
    /// The message to refuse with: text that is not TOML, a version that
    /// is missing or unsupported, a key that is unknown, an entry whose
    /// rule is not baselineable (`src:V32`), or a field that is missing,
    /// empty, or a glob.
    pub fn parse(text: &str) -> Result<Baseline, String> {
        let root: Table = text
            .parse()
            .map_err(|e: toml::de::Error| e.to_string().trim_end().to_owned())?;
        let mut baseline = Baseline::default();
        let mut version: Option<i64> = None;
        for (key, value) in &root {
            match key.as_str() {
                "version" => version = Some(parse_version(value)?),
                "entry" => {
                    for (i, entry) in entries(value)?.into_iter().enumerate() {
                        baseline
                            .entries
                            .insert(parse_entry(&format!("entry[{i}]"), entry)?);
                    }
                }
                other => return Err(format!("{other}: unknown key")),
            }
        }
        // `parse_version` has already refused every version outside the
        // supported set, so an unknown one cannot reach here.
        if version.is_none() {
            let supported: Vec<String> = VERSIONS.iter().map(ToString::to_string).collect();
            return Err(format!(
                "version: missing; supported: {}",
                supported.join(", ")
            ));
        }
        Ok(baseline)
    }

    /// Every entry, in file order (`src:V11`).
    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }

    /// Whether an entry matches `key`, exact on all three parts
    /// (`src:V31`). No prefix, no pattern: a loose match is a blanket
    /// allow by another name, and a finding the engine names differently
    /// from the file is a stale entry the user is told about rather than
    /// one silently kept alive.
    fn matches(&self, entry: &Entry) -> bool {
        self.entries.contains(entry)
    }
}

/// The baseline state of ONE run: what the run consumed, what a writing
/// run records, and what is left stale.
///
/// The engines create it with [`Run::load`] -- naming the rules they
/// judge -- before they scan, ask it [`Run::known`] for each violation
/// they would report, and read [`Run::stale`] and [`Run::entries`] at
/// the end. `known` answers for both modes: an entry in the file covers
/// the violation, and a run writing the baseline records the violation
/// as known debt even when no entry does yet -- either way it is dropped
/// from the report, which is what makes `--write-baseline` a green
/// command that records (`src/cli:V103`).
#[derive(Debug, Clone, Default)]
pub struct Run {
    baseline: Option<Baseline>,
    write: bool,
    /// The rules this run judges (`src:V32`): an entry of any other rule
    /// is outside the run's judgment -- never matched, never stale, and
    /// preserved by a writing run.
    judged: BTreeSet<Rule>,
    /// Entries a violation of this run matched, for [`Run::stale`].
    matched: BTreeSet<Entry>,
    /// What the file holds after this run: what it matched and, when
    /// writing, what it found.
    kept: BTreeSet<Entry>,
}

impl Run {
    /// The baseline at `root`, or an empty run when there is none.
    /// `write` is `--write-baseline` (`src/cli:V103`); `judged` is the
    /// rules this run judges (`src:V32`) -- entries of any other rule
    /// stand outside its judgment.
    ///
    /// # Errors
    ///
    /// [`BaselineError`] when the file exists but cannot be read or does
    /// not parse (`src:V31`, exit 2).
    pub fn load(root: &Path, write: bool, judged: &[Rule]) -> Result<Run, BaselineError> {
        let path = root.join(FILE);
        let judged: BTreeSet<Rule> = judged.iter().copied().collect();
        match fs::read_to_string(&path) {
            Ok(text) => Baseline::parse(&text)
                .map(|baseline| Run {
                    baseline: Some(baseline),
                    write,
                    judged,
                    ..Run::default()
                })
                .map_err(|message| BaselineError { path, message }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Run {
                write,
                judged,
                ..Run::default()
            }),
            Err(e) => Err(BaselineError {
                path,
                message: e.to_string(),
            }),
        }
    }

    /// Whether a violation with `key` stands dropped from the report: an
    /// entry covers it, or the run writes the baseline and records it.
    /// Either way the violation is consumed, which is what keeps
    /// [`Run::stale`] and [`Run::entries`] exact.
    pub fn known(&mut self, key: &Key<'_>) -> bool {
        let entry = Entry::of(key);
        let covered = self
            .baseline
            .as_ref()
            .is_some_and(|baseline| baseline.matches(&entry));
        if covered {
            self.matched.insert(entry.clone());
        }
        if covered || self.write {
            self.kept.insert(entry);
        }
        covered || self.write
    }

    /// Whether this run rewrites the file (`src/cli:V103`), which is
    /// also why it reports no stale entries: the rewrite itself drops
    /// them.
    #[must_use]
    pub fn writing(&self) -> bool {
        self.write
    }

    /// Every entry of a rule this run judges that no violation of the
    /// run matched, in file order (`src:V33`). An entry of a rule the
    /// run does not judge is the other engine's debt -- never stale
    /// here. A run writing the baseline reports none: the rewrite
    /// itself drops them, and the diff says what went.
    pub fn stale(&self) -> impl Iterator<Item = &Entry> {
        let judged = &self.judged;
        let matched = &self.matched;
        self.baseline
            .iter()
            .flat_map(|baseline| baseline.entries.iter())
            .filter(move |entry| judged.contains(&entry.rule) && !matched.contains(entry))
    }

    /// Every entry the file would hold after this run: what it matched,
    /// what a writing run found, and the entries of rules the run does
    /// not judge, preserved -- deduped and sorted, the write order
    /// (`src/cli:V103`).
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        let judged = &self.judged;
        self.kept.iter().chain(
            self.baseline
                .iter()
                .flat_map(|baseline| baseline.entries.iter())
                .filter(move |entry| !self.kept.contains(entry) && !judged.contains(&entry.rule)),
        )
    }
}

/// Rewrite the baseline at `root` from `run`, and return how many
/// entries it now holds.
///
/// # Errors
///
/// [`BaselineError`] when the file cannot be written.
pub fn write(root: &Path, run: &Run) -> Result<usize, BaselineError> {
    let path = root.join(FILE);
    fs::write(&path, render(run.entries())).map_err(|e| BaselineError {
        path: path.clone(),
        message: e.to_string(),
    })?;
    Ok(run.entries().count())
}

/// The bytes of a baseline holding `entries`, sorted -- the same bytes on
/// every run and platform (`src:V11`).
fn render<'a>(entries: impl Iterator<Item = &'a Entry>) -> String {
    let mut out = String::from(
        "# Known violations xenolith skips (src:V31).\n\
         # One [[entry]] per finding, keyed by file, rule and text -- never\n\
         # a line number, so an edit elsewhere keeps the entry valid.\n\
         # `xnl check --write-baseline` and `xnl graph --write-baseline`\n\
         # refresh this file, recording what the run finds and dropping\n\
         # the entries nothing matches any more; such an entry is\n\
         # reported as stale-baseline, so the file can grow as well as\n\
         # shrink.\n",
    );
    out.push_str("version = 1\n");
    for entry in entries {
        out.push_str("\n[[entry]]\n");
        let _ = writeln!(out, "file = {}", quoted(&entry.file));
        let _ = writeln!(out, "rule = {}", quoted(entry.rule.as_str()));
        let _ = writeln!(out, "text = {}", quoted(&entry.text));
    }
    out
}

/// `s` as one TOML basic string: quoted, with the escapes the format
/// names. Writing is the half of quoting everyone gets wrong, and a text
/// holding a quote or a backslash must read back as what it was.
fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7F => {
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn parse_version(value: &toml::Value) -> Result<i64, String> {
    let supported: Vec<String> = VERSIONS.iter().map(ToString::to_string).collect();
    let supported = supported.join(", ");
    match value.as_integer() {
        Some(v) if VERSIONS.contains(&v) => Ok(v),
        Some(v) => Err(format!(
            "version: unknown version {v}; supported: {supported}"
        )),
        None => Err(format!("version: a whole number; supported: {supported}")),
    }
}

/// The `[[entry]]` array, each an error if it is not a table.
fn entries(value: &toml::Value) -> Result<Vec<&Table>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| "entry: an array of tables".to_owned())?;
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            item.as_table()
                .ok_or_else(|| format!("entry[{i}]: a table"))
        })
        .collect()
}

fn parse_entry(at: &str, t: &Table) -> Result<Entry, String> {
    for leaf in t.keys() {
        let key = format!("{at}.{leaf}");
        match leaf.as_str() {
            "file" | "rule" | "text" => {}
            _ => return Err(format!("{key}: unknown key")),
        }
    }
    let required = |leaf: &str| -> Result<String, String> {
        let key = format!("{at}.{leaf}");
        let value = t.get(leaf).ok_or_else(|| format!("{key}: required"))?;
        let s = value
            .as_str()
            .ok_or_else(|| format!("{key}: a string"))?
            .to_owned();
        if s.trim().is_empty() {
            return Err(format!("{key}: must not be empty"));
        }
        Ok(s)
    };
    let file = required("file")?;
    if file.contains(WILDCARDS) {
        return Err(format!(
            "{at}.file: an entry names one file; a wildcard would cover findings nobody has \
             looked at (src/config:V9)"
        ));
    }
    let rule = required("rule")?;
    let rule = Rule::from_id(&rule).ok_or_else(|| {
        format!(
            "{at}.rule: unknown rule `{rule}`; a baseline holds {}",
            names()
        )
    })?;
    if !BASELINEABLE.contains(&rule) {
        return Err(format!(
            "{at}.rule: `{}` cannot be baselined: the file holds findings about content, \
             not config feedback (src:V32)",
            rule.as_str(),
        ));
    }
    let text = required("text")?;
    Ok(Entry { file, rule, text })
}

/// The baselineable rule ids, for an error that says what IS accepted.
fn names() -> String {
    BASELINEABLE
        .iter()
        .map(|rule| format!("`{}`", rule.as_str()))
        .collect::<Vec<_>>()
        .join(", ")
}
