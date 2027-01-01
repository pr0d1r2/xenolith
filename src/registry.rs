//! The registry: which languages this build carries (`src/registry:V41`).
//!
//! ONE file, and the only one in the root crate that names a language
//! crate or a `lang-*` feature. Every engine iterates [`hosts`] and
//! [`guests`] and never asks "is shell compiled in?" any other way, so
//! the `src:V30` no-leak rule is a property of this file rather than a
//! convention every module has to remember -- and a test
//! (`registry/tests.rs`) greps the rest of `src/` to keep it that way.
//!
//! Each entry sits behind its own `#[cfg(feature = "lang-<lang>")]`, and
//! the lists are sorted by [`LangId`], so the order an engine meets
//! hosts in is the same in every subset build (`src:V11`).
//!
//! A guest a host names but this build lacks is never guessed about
//! (`src/check:V42`): [`require_guest`] says which feature would bring it, and
//! [`on_missing_guest`] applies `[langs] missing_guest` to that answer.

use std::fmt;
use std::path::{Path, PathBuf};

use xenolith_lang_api::{Guest, Host, LangId};

use crate::cli::EXIT_USAGE;
use crate::config::Policy;
use crate::model::Warning;

#[cfg(test)]
mod tests;

/// The warning code for a site whose guest is compiled out, under
/// `[langs] missing_guest = "warn"` (`src/check:V42`). Stable, matched like a
/// rule id.
pub const MISSING_GUEST: &str = "missing-guest";

/// Every compiled-in host, sorted by [`LangId`].
const HOSTS: &[&dyn Host] = &[
    #[cfg(feature = "lang-just")]
    &xenolith_lang_just::JustHost,
    // Claims no file (`languages:C18`): here for `host(LangId::Markdown)`,
    // never scanned by an engine.
    #[cfg(feature = "lang-markdown")]
    &xenolith_lang_markdown::MarkdownHost,
    #[cfg(feature = "lang-nix")]
    &xenolith_lang_nix::NixHost,
    #[cfg(feature = "lang-pkl")]
    &xenolith_lang_pkl::PklHost,
    #[cfg(feature = "lang-shell")]
    &xenolith_lang_shell::ShellHost,
    #[cfg(feature = "lang-tcl")]
    &xenolith_lang_tcl::TclHost,
    #[cfg(feature = "lang-xml")]
    &xenolith_lang_xml::XmlHost,
];

/// Every compiled-in guest, sorted by [`LangId`].
const GUESTS: &[&dyn Guest] = &[
    #[cfg(feature = "lang-python")]
    &xenolith_lang_python::PythonGuest,
    #[cfg(feature = "lang-shell")]
    &xenolith_lang_shell::ShellGuest,
    #[cfg(feature = "lang-tcl")]
    &xenolith_lang_tcl::TclGuest,
];

/// The hosts this build carries, sorted by [`LangId`] (`src/registry:V41`).
#[must_use]
pub fn hosts() -> &'static [&'static dyn Host] {
    HOSTS
}

/// The guests this build carries, sorted by [`LangId`] (`src/registry:V41`).
#[must_use]
pub fn guests() -> &'static [&'static dyn Guest] {
    GUESTS
}

/// The host for `id`, when this build carries one.
#[must_use]
pub fn host(id: LangId) -> Option<&'static dyn Host> {
    hosts().iter().copied().find(|h| h.id() == id)
}

/// The guest for `id`, when this build carries one.
#[must_use]
pub fn guest(id: LangId) -> Option<&'static dyn Guest> {
    guests().iter().copied().find(|g| g.id() == id)
}

/// Whether this build carries the crate for `id`, as a host, a guest or
/// both. A language with no crate yet has no feature and is never
/// compiled in.
#[must_use]
pub fn compiled_in(id: LangId) -> bool {
    host(id).is_some() || guest(id).is_some()
}

/// The Cargo feature that carries `id`: `lang-<id>` (`src:C1`), spelled
/// with `LangId::as_str` like every other name for a language.
#[must_use]
pub fn feature(id: LangId) -> String {
    format!("lang-{id}")
}

/// Every language with a crate, and so a `lang-<id>` feature, whether
/// or not this build turned it on. Names, not `cfg`s: the one list of
/// which features EXIST, kept equal to `Cargo.toml`'s `[features]` by a
/// test, so a message never sends anyone after a feature no crate
/// provides (`src/check:V42`, `src/check:B8`).
const FEATURED: &[LangId] = &[
    LangId::Just,
    LangId::Markdown,
    LangId::Nix,
    LangId::Pkl,
    LangId::Python,
    LangId::Shell,
    LangId::Tcl,
    LangId::Xml,
];

/// The languages whose crate is a guest and no host
/// (`languages/data/python:V59`): their feature exists, but turning it on
/// claims no file, so a message about an unclaimed file must not send
/// anyone after it.
const GUEST_ONLY: &[LangId] = &[LangId::Python];

/// The languages whose crate is a host for library callers only
/// (`languages:C18`): the host is registered with its feature, but it
/// claims no file in any build, so a message about an unclaimed file must
/// not send anyone after the feature either (`src/check:B15`).
const LIBRARY_ONLY: &[LangId] = &[LangId::Markdown];

/// [`feature`] for `id` when that feature exists, else `None`: no crate
/// provides the language yet, and no build can have it.
#[must_use]
pub fn existing_feature(id: LangId) -> Option<String> {
    FEATURED.contains(&id).then(|| feature(id))
}

/// Whether `id`'s crate is a guest only, so no build has a host for it.
#[must_use]
pub fn guest_only(id: LangId) -> bool {
    GUEST_ONLY.contains(&id)
}

/// Whether `id`'s host is for library callers only, so no build claims
/// a file for it (`languages:C18`).
#[must_use]
pub fn library_only(id: LangId) -> bool {
    LIBRARY_ONLY.contains(&id)
}

/// How a message says a build lacks `id`: the feature to rebuild with,
/// or that no build supports it yet.
fn lacking(id: LangId) -> String {
    match existing_feature(id) {
        Some(feature) => format!("this build has no {id} guest: rebuild with feature `{feature}`"),
        None => format!("xenolith has no support for {id} in this build: no crate provides it yet"),
    }
}

/// A site's guest this build does not carry (`src/check:V42`). Exit 2 under
/// the default `[langs] missing_guest = "error"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingGuest {
    /// The guest the host named.
    pub guest: LangId,
    /// The host file holding the site, when the caller knows it.
    pub file: Option<PathBuf>,
}

impl MissingGuest {
    /// The process exit code: always 2 (`src/cli:V24`).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        EXIT_USAGE
    }
}

impl fmt::Display for MissingGuest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{}: ", file.display())?;
        }
        write!(
            f,
            "a site holds {} code, but {}; or set `[langs] missing_guest` to `warn` or \
             `ignore` (src/check:V42)",
            self.guest,
            lacking(self.guest),
        )
    }
}

impl std::error::Error for MissingGuest {}

/// The guest for `id`, or a [`MissingGuest`] naming the feature that
/// would bring it -- never a guess at whether the body is trivial
/// (`src/check:V42`).
///
/// # Errors
///
/// [`MissingGuest`] when this build does not carry `id` as a guest.
pub fn require_guest(id: LangId) -> Result<&'static dyn Guest, MissingGuest> {
    guest(id).ok_or(MissingGuest {
        guest: id,
        file: None,
    })
}

/// The warning for a site whose guest a SHEBANG named -- `interpreter`,
/// when the body's `#!` line gave one -- and this build lacks: always a
/// warning, whatever `[langs] missing_guest` says (`src/check:V42`). The line
/// is the file saying what it is, and a language xenolith cannot check
/// yet must not stop the run or hide the rest of the report.
#[must_use]
pub fn missing_shebang_guest(id: LangId, file: &Path, interpreter: Option<&str>) -> Warning {
    let named = interpreter.map_or_else(String::new, |i| format!(" (`{i}`)"));
    Warning {
        code: MISSING_GUEST.to_owned(),
        file: Some(file.to_path_buf()),
        message: format!(
            "a shebang{named} names {id}, but {}; the site was not checked (src/check:V42)",
            lacking(id)
        ),
    }
}

/// `[langs] missing_guest` applied to a site in `file` whose guest `id`
/// is compiled out (`src/check:V42`, `src/check:T88`): `error` refuses, `warn`
/// returns the warning to report, `ignore` returns nothing. Either way
/// the site is not judged -- the body is neither flagged nor passed.
///
/// # Errors
///
/// [`MissingGuest`] under [`Policy::Error`].
pub fn on_missing_guest(
    policy: Policy,
    id: LangId,
    file: &Path,
) -> Result<Option<Warning>, MissingGuest> {
    let missing = MissingGuest {
        guest: id,
        file: Some(file.to_path_buf()),
    };
    match policy {
        Policy::Error => Err(missing),
        Policy::Warn => Ok(Some(Warning {
            code: MISSING_GUEST.to_owned(),
            file: Some(file.to_path_buf()),
            message: format!(
                "a site holds {id} code, but {}; the site was not checked (src/check:V42)",
                lacking(id)
            ),
        })),
        Policy::Ignore => Ok(None),
    }
}
