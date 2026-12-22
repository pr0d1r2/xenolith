//! One graph run over the candidates (`src/graph:V7`, `src/graph` §I).
//!
//! Per file: a host that claims it is asked for its loads, each resolved
//! to an edge or a `dangling-load`, and for its sites, whose placement
//! dirs become extract roots; a guest that reads it makes it an extract.
//! At the end, and only when the whole tree was read and every host's
//! loads are known, an extract under a root that no edge reaches is an
//! `orphan-extract`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use xenolith_lang_api::{DelimKind, Error, Guest, Host, LangId, LoadRef, shebang};

use super::judge::Loaded;
use super::roots::Roots;
use super::{Edge, Graph, GraphError, LOADS_UNSUPPORTED, resolve};
use crate::check::{HOST_PARSE_ERROR, Langs, UNCLAIMED};
use crate::config::{Config, Policy};
use crate::model::{Direction, Fix, Report, Rule, Violation, Warning};

#[cfg(test)]
mod tests;

/// The state of one run.
pub(crate) struct Scan<'a> {
    root: &'a Path,
    langs: &'a Langs<'a>,
    /// The baseline this run drops covered violations for (`src:V31`).
    baseline: &'a mut crate::baseline::Run,
    /// Violations and warnings so far.
    pub(crate) report: Report,
    /// Where extracts live (`src/graph:V50`).
    pub(crate) roots: Roots,
    edges: Vec<Edge>,
    /// Every load behind an edge, for [`super::judge`].
    pub(crate) loads: Vec<Loaded<'a>>,
    /// Every extract an edge reaches.
    loaded: BTreeSet<String>,
    /// Files a compiled-in guest reads, with that guest.
    extracts: Vec<(String, LangId)>,
    /// Host languages whose `loads` is unsupported, with a file count.
    unknown: BTreeMap<LangId, usize>,
    /// A claimed host file was not read, so its loads are unknown.
    unread: bool,
}

impl<'a> Scan<'a> {
    pub(crate) fn new(
        root: &'a Path,
        langs: &'a Langs<'a>,
        baseline: &'a mut crate::baseline::Run,
    ) -> Scan<'a> {
        Scan {
            root,
            langs,
            baseline,
            report: Report::new(),
            roots: Roots::default(),
            edges: Vec::new(),
            loads: Vec::new(),
            loaded: BTreeSet::new(),
            extracts: Vec::new(),
            unknown: BTreeMap::new(),
            unread: false,
        }
    }

    /// One candidate, under the config effective for it.
    pub(crate) fn file(
        &mut self,
        file: &Path,
        name: &str,
        config: &Config,
        strict_hosts: bool,
    ) -> Result<(), GraphError> {
        let head = head(&self.root.join(file));
        let hosts: Vec<&'a dyn Host> = self
            .langs
            .hosts
            .iter()
            .copied()
            .filter(|host| host.claims(file, &head))
            .collect();
        let reader = reader(self.langs.guests, file, &head);
        if hosts.is_empty() && reader.is_none() {
            return self.unclaimed(config, strict_hosts, name);
        }
        if let Some(guest) = reader {
            self.extracts.push((name.to_owned(), guest));
        }
        if hosts.is_empty() {
            return Ok(());
        }
        let text = fs::read(self.root.join(file))
            .map_err(|e| e.to_string())
            .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "not UTF-8".to_owned()));
        for host in hosts {
            match &text {
                Ok(src) => self.host(host, name, src, config),
                Err(detail) => self.host_error(config, host.id(), name, detail),
            }
        }
        Ok(())
    }

    /// A host file's loads and placements.
    fn host(&mut self, host: &'a dyn Host, name: &str, src: &str, config: &Config) {
        match host.loads(src) {
            Ok(loads) => {
                for load in &loads {
                    self.load(host, name, src, load);
                }
            }
            Err(Error::Unsupported { .. }) => {
                *self.unknown.entry(host.id()).or_default() += 1;
            }
            Err(e) => return self.host_error(config, host.id(), name, &e.to_string()),
        }
        // A site the host cannot place adds no root (`src/graph` §I).
        for site in host.sites(src).unwrap_or_default() {
            if let Ok(placement) = host.placement(&site) {
                self.roots.placement(&placement.dir, name);
            }
        }
    }

    /// One load: an edge, or a `dangling-load` at the load.
    fn load(&mut self, host: &'a dyn Host, name: &str, src: &str, load: &LoadRef) {
        let (line, col) = position(src, load.span.start);
        match resolve::resolve(self.root, name, &load.path) {
            Ok(extract) => {
                self.loaded.insert(extract.clone());
                self.loads.push(Loaded {
                    name: name.to_owned(),
                    host,
                    load: load.clone(),
                    line,
                    extract: extract.clone(),
                });
                self.edges.push(Edge {
                    host: PathBuf::from(name),
                    // Named once the load is read back (`super::judge`).
                    sink: String::new(),
                    line,
                    col,
                    extract: PathBuf::from(extract),
                    guest: load.guest,
                    params: Vec::new(),
                });
            }
            Err(resolve::Dangling::Unknown) => {}
            Err(why) => {
                // The baseline keys the debt by the load text, not the
                // line: the same load gone missing after an edit above
                // it is the same entry (`src:V31`).
                let text = load.path.display().to_string();
                if self.baseline.known(&crate::baseline::Key {
                    file: name,
                    rule: Rule::DanglingLoad,
                    text: &text,
                }) {
                    return;
                }
                self.report.push(Violation {
                    rule: Rule::DanglingLoad,
                    file: PathBuf::from(name),
                    line,
                    col,
                    host: host.id(),
                    guest: load.guest,
                    sink: String::new(),
                    site: DelimKind::ArgvString,
                    why: format!(
                        "the load of `{}` does not resolve: {why}",
                        load.path.display()
                    ),
                    directions: vec![Direction {
                        kind: Fix::Judgment,
                        action: format!(
                            "restore the extract, or point the load in {name} at the file it \
                             meant"
                        ),
                    }],
                });
            }
        }
    }

    /// `[parse] host_errors` for a claimed file its host could not read
    /// (`languages:V78`). Its loads are unknown whatever the policy.
    fn host_error(&mut self, config: &Config, host: LangId, name: &str, detail: &str) {
        self.unread = true;
        let message = format!("{name} did not parse as {host}, so its loads are unknown: {detail}");
        match config.parse.host_errors {
            Policy::Ignore => {}
            Policy::Warn => self.report.warn(Warning {
                code: HOST_PARSE_ERROR.to_owned(),
                file: Some(PathBuf::from(name)),
                message,
            }),
            Policy::Error => self.report.push(Violation {
                rule: Rule::HostParseError,
                file: PathBuf::from(name),
                line: 1,
                col: 1,
                host,
                guest: host,
                sink: String::new(),
                site: DelimKind::ArgvString,
                why: message,
                directions: vec![Direction {
                    kind: Fix::Judgment,
                    action: format!("fix the {host} syntax error in {name}"),
                }],
            }),
        }
    }

    /// A file nothing graphs (`src/check:V13`).
    fn unclaimed(
        &mut self,
        config: &Config,
        strict_hosts: bool,
        name: &str,
    ) -> Result<(), GraphError> {
        let policy = if strict_hosts {
            Policy::Error
        } else {
            config.langs.unclaimed
        };
        match policy {
            Policy::Ignore => Ok(()),
            Policy::Warn => {
                self.report.warn(Warning {
                    code: UNCLAIMED.to_owned(),
                    file: Some(PathBuf::from(name)),
                    message: format!(
                        "{name}: host unsupported: no host claims it and no guest reads it, \
                         so it was not graphed (src/check:V13)"
                    ),
                });
                Ok(())
            }
            Policy::Error => Err(GraphError::Unclaimed {
                file: PathBuf::from(name),
            }),
        }
    }

    /// The [`super::judge`] verdicts: its warnings, and each edge's sink
    /// -- one per load in [`Scan::loads`], whose order the edges share.
    pub(crate) fn judged(&mut self, judged: super::judge::Judged) {
        for warning in judged.warnings {
            self.report.warn(warning);
        }
        for (edge, sink) in self.edges.iter_mut().zip(judged.sinks) {
            edge.sink = sink;
        }
    }

    /// The orphan judgement, the baseline verdicts, then the graph
    /// (`src:V33`, `src/cli:V103`). `whole` is a run over every tracked
    /// file.
    ///
    /// # Errors
    ///
    /// [`GraphError::Baseline`] when `--write-baseline` was asked of a
    /// named-path run, or the write refused.
    pub(crate) fn finish(mut self, root: &Path, whole: bool) -> Result<Graph, GraphError> {
        // Said only where an orphan scan would have run: a whole-tree run
        // with at least one extract root. A named-path run judges no orphan
        // anyway, and with no root there is nothing to judge (`src/graph:B1`).
        let scanned = whole && self.roots.prefixes().next().is_some();
        for (lang, count) in self.unknown.iter().filter(|_| scanned) {
            self.report.warn(Warning {
                code: LOADS_UNSUPPORTED.to_owned(),
                file: None,
                message: format!(
                    "{lang} cannot report its loads in this build ({count} file(s)), so no \
                     orphan-extract was judged: an extract only it loads would be reported \
                     wrongly (src/graph:V7)"
                ),
            });
        }
        if whole && self.unknown.is_empty() && !self.unread {
            for (name, guest) in &self.extracts {
                let Some(prefix) = self.roots.covering(name) else {
                    continue;
                };
                if self.loaded.contains(name) {
                    continue;
                }
                // The baseline keys an orphan by its own path, which is
                // the whole finding (`src:V31`).
                if self.baseline.known(&crate::baseline::Key {
                    file: name,
                    rule: Rule::OrphanExtract,
                    text: name,
                }) {
                    continue;
                }
                self.report.push(orphan(name, *guest, prefix));
            }
        }
        if whole && !self.baseline.writing() {
            // An entry no violation matched is the file shrinking, said
            // where it can be known (`src:V33`). A writing run says
            // nothing here -- the rewrite itself drops the entry, and the
            // diff says what went.
            for entry in self.baseline.stale() {
                self.report.warn(Warning {
                    code: crate::baseline::STALE.to_owned(),
                    file: Some(PathBuf::from(&entry.file)),
                    message: format!(
                        "no violation matched this baseline entry: {} `{}`; refresh with \
                         `xnl graph --write-baseline` (src:V33)",
                        entry.rule.as_str(),
                        entry.text
                    ),
                });
            }
        }
        if self.baseline.writing() {
            if !whole {
                return Err(GraphError::Baseline(crate::baseline::BaselineError {
                    path: root.join(crate::baseline::FILE),
                    message: "--write-baseline needs a whole-tree run: it rewrites the file \
                              from what this run matched, and a named-path run would drop \
                              every other file's entries (src/cli:V103)"
                        .to_owned(),
                }));
            }
            let count = crate::baseline::write(root, self.baseline)?;
            self.report.warn(Warning {
                code: crate::baseline::WRITTEN.to_owned(),
                file: None,
                message: format!(
                    "{} written: {count} known violations (src:V31)",
                    crate::baseline::FILE
                ),
            });
        }
        let mut edges = self.edges;
        edges.sort_by(|a, b| {
            (&a.host, a.line, a.col, &a.extract).cmp(&(&b.host, b.line, b.col, &b.extract))
        });
        Ok(Graph {
            edges,
            report: self.report,
        })
    }
}

/// An `orphan-extract` at the extract itself.
fn orphan(name: &str, guest: LangId, prefix: &str) -> Violation {
    Violation {
        rule: Rule::OrphanExtract,
        file: PathBuf::from(name),
        line: 1,
        col: 1,
        host: guest,
        guest,
        sink: String::new(),
        site: DelimKind::ArgvString,
        why: format!("no host loads this {guest} extract under the extract root `{prefix}`"),
        directions: vec![
            Direction {
                kind: Fix::Judgment,
                action: "load it from the host that should run it, or delete it if nothing \
                         does"
                    .to_owned(),
            },
            Direction {
                kind: Fix::Judgment,
                action: format!(
                    "or keep it with a reason: [graph] exclude = [{{ glob = \"{name}\", \
                     reason = \"...\" }}]"
                ),
            },
        ],
    }
}

/// The compiled-in guest that reads `file`, if any (`src/lint` §I
/// targets): a shebang decides, and one naming no compiled-in guest
/// decides "none"; without one, the extension a guest gives extracts.
pub(crate) fn reader(guests: &[&dyn Guest], file: &Path, head: &str) -> Option<LangId> {
    if let Some(bang) = shebang::parse(head) {
        let id = shebang::guest_of(&bang)?;
        return guests.iter().any(|g| g.id() == id).then_some(id);
    }
    let ext = file.extension()?.to_str()?;
    let env = xenolith_lang_api::GuestEnv::default();
    guests
        .iter()
        .find(|g| g.extension(&env) == ext)
        .map(|g| g.id())
}

/// 1-based line and column of byte `offset`, the column in characters.
pub(crate) fn position(src: &str, offset: usize) -> (usize, usize) {
    let before = src.get(..offset).unwrap_or(src);
    let line = before.matches('\n').count() + 1;
    let col = before
        .rsplit('\n')
        .next()
        .map_or(0, |last| last.chars().count())
        + 1;
    (line, col)
}

/// The first line of the file, read without reading the rest.
pub(crate) fn head(path: &Path) -> String {
    let mut buf = Vec::new();
    if let Ok(file) = fs::File::open(path) {
        let _ = file.take(1024).read_to_end(&mut buf);
    }
    let first = buf.split(|b| *b == b'\n').next().unwrap_or_default();
    String::from_utf8_lossy(first).into_owned()
}
