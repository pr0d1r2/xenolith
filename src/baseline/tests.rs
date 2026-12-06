//! The baseline: the mirror of `src/baseline.rs` (`src:C139`).
//!
//! What is pinned: the file's shape (version, one `[[entry]]` per known
//! violation, nothing else -- REFUSE, never skip, `src:V31`), the closed
//! set of baselineable rules (`src:V32`), the quoted write reading back
//! as what it was, and the run state -- what a run consumed, what a
//! writing run records, what is left stale (`src:V33`). The engines'
//! use of it is `src/check/tests.rs`'s and `src/graph/tests.rs`'s.

use std::fs;
use std::path::Path;

use super::{Baseline, BaselineError, Entry, FILE, Key, Run, write};
use crate::discover::{Sandbox, write as put};
use crate::model::Rule;

fn entry(file: &str, rule: Rule, text: &str) -> Entry {
    Entry {
        file: file.to_owned(),
        rule,
        text: text.to_owned(),
    }
}

fn parsed(text: &str) -> Baseline {
    Baseline::parse(text).unwrap_or_else(|e| panic!("fixture baseline parses: {e}"))
}

fn refused(text: &str) -> String {
    Baseline::parse(text)
        .err()
        .unwrap_or_else(|| panic!("the fixture must be refused"))
}

// ---------------------------------------------------------------------
// the file (`src:V31`)
// ---------------------------------------------------------------------

#[test]
fn entries_are_keyed_by_file_rule_and_text() {
    let baseline = parsed(
        "version = 1\n\
         \n\
         [[entry]]\n\
         file = \"a.fake\"\n\
         rule = \"dangling-load\"\n\
         text = \"gone.sh\"\n\
         \n\
         [[entry]]\n\
         file = \"b.fake\"\n\
         rule = \"xenolith\"\n\
         text = \"abc123\"\n",
    );
    assert_eq!(
        baseline.entries,
        [
            entry("a.fake", Rule::DanglingLoad, "gone.sh"),
            entry("b.fake", Rule::Xenolith, "abc123"),
        ]
        .into_iter()
        .collect()
    );
}

#[test]
fn an_entry_may_be_an_orphan_extract() {
    let baseline = parsed(
        "version = 1\n\n[[entry]]\nfile = \"gen/a.sh\"\nrule = \"orphan-extract\"\n\
         text = \"gen/a.sh\"\n",
    );
    assert!(baseline.matches(&entry("gen/a.sh", Rule::OrphanExtract, "gen/a.sh")));
}

#[test]
fn a_file_without_entries_is_an_empty_baseline() {
    assert!(parsed("version = 1\n").entries.is_empty());
}

#[test]
fn duplicate_entries_are_one_entry() {
    let text = "version = 1\n\n[[entry]]\nfile = \"a.fake\"\nrule = \"xenolith\"\ntext = \"h\"\n\
                \n[[entry]]\nfile = \"a.fake\"\nrule = \"xenolith\"\ntext = \"h\"\n";
    assert_eq!(parsed(text).entries.len(), 1);
}

#[test]
fn a_file_without_a_version_is_refused() {
    let e = refused("[[entry]]\nfile = \"a.fake\"\nrule = \"xenolith\"\ntext = \"h\"\n");
    assert!(e.contains("version: missing"), "{e}");
}

#[test]
fn an_unknown_version_is_refused() {
    let e = refused("version = 2\n");
    assert!(e.contains("unknown version 2"), "{e}");
}

#[test]
fn a_version_that_is_not_a_whole_number_is_refused() {
    let e = refused("version = \"one\"\n");
    assert!(e.contains("a whole number"), "{e}");
}

#[test]
fn an_unknown_key_is_refused() {
    // A key the tool half-understands is a rule the user believes is in
    // force (`src/config` §G), so reasons and positions are refused
    // rather than carried.
    for text in [
        "version = 1\nreason = \"why not\"\n",
        "version = 1\n[[entry]]\nfile = \"a.fake\"\nrule = \"xenolith\"\ntext = \"h\"\nline = 3\n",
    ] {
        let e = refused(text);
        assert!(e.contains("unknown key"), "{e}");
    }
}

#[test]
fn an_entry_missing_a_field_is_refused() {
    for text in [
        "version = 1\n[[entry]]\nrule = \"xenolith\"\ntext = \"h\"\n",
        "version = 1\n[[entry]]\nfile = \"a.fake\"\ntext = \"h\"\n",
        "version = 1\n[[entry]]\nfile = \"a.fake\"\nrule = \"xenolith\"\n",
    ] {
        let e = refused(text);
        assert!(e.contains("required"), "{e}");
    }
}

#[test]
fn an_empty_field_is_refused() {
    let e =
        refused("version = 1\n[[entry]]\nfile = \"a.fake\"\nrule = \"xenolith\"\ntext = \"  \"\n");
    assert!(e.contains("must not be empty"), "{e}");
}

#[test]
fn text_that_is_not_toml_is_refused() {
    let e = refused("version = 1\n[[entry]\n");
    assert!(!e.is_empty());
}

// ---------------------------------------------------------------------
// the closed set (`src:V32`)
// ---------------------------------------------------------------------

#[test]
fn an_unknown_rule_id_is_refused() {
    let e = refused(
        "version = 1\n[[entry]]\nfile = \"a.fake\"\nrule = \"dangling_load\"\ntext = \"h\"\n",
    );
    assert!(e.contains("unknown rule `dangling_load`"), "{e}");
    assert!(e.contains("dangling-load"), "{e}");
}

#[test]
fn a_config_feedback_rule_is_refused() {
    // `src:V32`: `stale-*` is feedback about the config itself; a
    // baselined complaint about the config could never shrink.
    let e = refused(
        "version = 1\n[[entry]]\nfile = \"xenolith.toml\"\nrule = \"stale-allow\"\ntext = \"h\"\n",
    );
    assert!(e.contains("cannot be baselined"), "{e}");
}

// ---------------------------------------------------------------------
// matching (`src:V31`)
// ---------------------------------------------------------------------

#[test]
fn matching_is_exact_on_all_three_parts() {
    let baseline =
        parsed("version = 1\n\n[[entry]]\nfile = \"a.fake\"\nrule = \"xenolith\"\ntext = \"h1\"\n");
    assert!(baseline.matches(&entry("a.fake", Rule::Xenolith, "h1")));
    for (file, rule, text) in [
        ("b.fake", Rule::Xenolith, "h1"),
        ("a.fake", Rule::DanglingLoad, "h1"),
        ("a.fake", Rule::Xenolith, "h2"),
    ] {
        assert!(
            !baseline.matches(&entry(file, rule, text)),
            "{file} {rule:?} {text} must not match"
        );
    }
}

#[test]
fn a_file_name_holding_wildcards_is_literal() {
    // A tracked file may be NAMED `a[1].fake`; matching is exact, so the
    // name is data, not a pattern -- a writing run must record it and
    // the next run must read the file back, not refuse it (exit 2).
    let sandbox = Sandbox::new();
    let root = sandbox.plain("r");
    let mut run = Run::load(&root, true, all()).unwrap_or_else(|e| panic!("{e}"));
    assert!(run.known(&Key {
        file: "a[1].fake",
        rule: Rule::Xenolith,
        text: "h1",
    }));
    write(&root, &run).unwrap_or_else(|e| panic!("{e}"));
    let text = fs::read_to_string(root.join(FILE)).unwrap_or_else(|e| panic!("{e}"));
    let baseline = parsed(&text);
    assert!(baseline.matches(&entry("a[1].fake", Rule::Xenolith, "h1")));
    for file in ["a1.fake", "aX1].fake", "*.fake"] {
        assert!(
            !baseline.matches(&entry(file, Rule::Xenolith, "h1")),
            "{file} must not match the literal name a[1].fake"
        );
    }
}

// ---------------------------------------------------------------------
// the run state (`src:V33`)
// ---------------------------------------------------------------------

fn run_with(text: Option<&str>, sandbox: &Sandbox, write: bool, judged: &[Rule]) -> Run {
    let root = sandbox.plain("r");
    if let Some(text) = text {
        put(&root, FILE, text);
    }
    Run::load(&root, write, judged).unwrap_or_else(|e| panic!("baseline loads: {e}"))
}

/// The rules of the engine under test: every baselineable rule, as a
/// test that judges all of them would (`src:V32`).
fn all() -> &'static [Rule] {
    super::BASELINEABLE
}

const ONE: &str =
    "version = 1\n\n[[entry]]\nfile = \"a.fake\"\nrule = \"xenolith\"\ntext = \"h1\"\n";

#[test]
fn a_run_without_a_file_covers_nothing_and_is_never_stale() {
    let sandbox = Sandbox::new();
    let mut run = run_with(None, &sandbox, false, all());
    assert!(!run.known(&Key {
        file: "a.fake",
        rule: Rule::Xenolith,
        text: "h1",
    }));
    assert_eq!(run.stale().count(), 0);
}

#[test]
fn a_covered_violation_is_dropped_and_consumes_its_entry() {
    let sandbox = Sandbox::new();
    let mut run = run_with(Some(ONE), &sandbox, false, all());
    let key = Key {
        file: "a.fake",
        rule: Rule::Xenolith,
        text: "h1",
    };
    assert!(run.known(&key));
    // A second finding at the same key is covered too, and still one
    // entry: the file holds the debt, not the count.
    assert!(run.known(&key));
    assert_eq!(run.stale().count(), 0);
}

#[test]
fn an_unmatched_entry_is_stale() {
    let sandbox = Sandbox::new();
    let mut run = run_with(Some(ONE), &sandbox, false, all());
    assert!(!run.known(&Key {
        file: "a.fake",
        rule: Rule::Xenolith,
        text: "CHANGED",
    }));
    assert_eq!(
        run.stale().cloned().collect::<Vec<_>>(),
        vec![entry("a.fake", Rule::Xenolith, "h1")]
    );
}

#[test]
fn a_writing_run_records_what_it_found() {
    let sandbox = Sandbox::new();
    let mut run = run_with(Some(ONE), &sandbox, true, all());
    // The entry still in the file is matched-and-kept...
    assert!(run.known(&Key {
        file: "a.fake",
        rule: Rule::Xenolith,
        text: "h1",
    }));
    // ...and a fresh violation is recorded as known debt: dropped from
    // the report, written into the file (`src/cli:V103`).
    assert!(run.known(&Key {
        file: "b.fake",
        rule: Rule::DanglingLoad,
        text: "gone.sh",
    }));
    assert_eq!(run.stale().count(), 0);
    assert_eq!(
        run.entries().cloned().collect::<Vec<_>>(),
        vec![
            entry("a.fake", Rule::Xenolith, "h1"),
            entry("b.fake", Rule::DanglingLoad, "gone.sh"),
        ]
    );
}

#[test]
fn a_writing_run_drops_what_it_never_saw() {
    // The rewrite is what makes the file only shrink (`src:V33`): the
    // stale entry is not carried into `entries()`.
    let sandbox = Sandbox::new();
    let mut run = run_with(Some(ONE), &sandbox, true, all());
    assert!(run.known(&Key {
        file: "b.fake",
        rule: Rule::DanglingLoad,
        text: "gone.sh",
    }));
    assert_eq!(run.entries().count(), 1);
}

#[test]
fn an_entry_of_a_rule_the_run_does_not_judge_is_never_stale() {
    // `src:V33`: `check` judges only `xenolith`, so a `dangling-load`
    // entry is the other engine's debt -- outside this run's judgment,
    // never reported stale.
    let sandbox = Sandbox::new();
    let text = "version = 1\n\n[[entry]]\nfile = \"a.fake\"\nrule = \"dangling-load\"\n\
                text = \"gone.sh\"\n";
    let run = run_with(Some(text), &sandbox, false, &[Rule::Xenolith]);
    assert_eq!(run.stale().count(), 0);
}

#[test]
fn a_writing_run_preserves_the_other_engines_entries() {
    // `src:V33`: the rewrite drops what the run judged stale, and
    // carries over what it never judged -- `check`'s refresh keeps the
    // `graph` entries, and the next `graph` run still skips them.
    let sandbox = Sandbox::new();
    let text = "version = 1\n\n[[entry]]\nfile = \"a.fake\"\nrule = \"xenolith\"\ntext = \"h1\"\n\
                \n[[entry]]\nfile = \"b.fake\"\nrule = \"dangling-load\"\ntext = \"gone.sh\"\n";
    let mut run = run_with(Some(text), &sandbox, true, &[Rule::Xenolith]);
    assert!(run.known(&Key {
        file: "a.fake",
        rule: Rule::Xenolith,
        text: "h1",
    }));
    assert_eq!(run.stale().count(), 0);
    assert_eq!(
        run.entries().cloned().collect::<Vec<_>>(),
        vec![
            entry("a.fake", Rule::Xenolith, "h1"),
            entry("b.fake", Rule::DanglingLoad, "gone.sh"),
        ]
    );
}

// ---------------------------------------------------------------------
// the write (`src:V11`, `src/cli:V103`)
// ---------------------------------------------------------------------

#[test]
fn a_written_file_reads_back_as_what_it_holds() {
    let sandbox = Sandbox::new();
    let root = sandbox.plain("r");
    let mut run = Run::load(&root, true, all()).unwrap_or_else(|e| panic!("{e}"));
    let texts = [
        ("a.fake", Rule::Xenolith, "abc123"),
        ("b.fake", Rule::DanglingLoad, "gone.sh"),
        // The quoting is the part everyone gets wrong: a quote, a
        // backslash, a newline in a text must read back as themselves.
        // A carriage return, a byte below a space and DEL go the escape
        // route, not the push route -- a literal DEL is not a basic
        // string character, so the file would not read back at all.
        (
            "c.fake",
            Rule::OrphanExtract,
            "say \"hi\" \\ \n\r\u{1}\t\u{7F}",
        ),
    ];
    for (file, rule, text) in texts {
        assert!(
            run.known(&Key { file, rule, text }),
            "a writing run records every finding"
        );
    }
    let count = write(&root, &run).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(count, texts.len());
    let text = fs::read_to_string(root.join(FILE)).unwrap_or_else(|e| panic!("{e}"));
    let baseline = parsed(&text);
    assert_eq!(
        baseline.entries,
        texts
            .iter()
            .map(|(f, r, t)| entry(f, *r, t))
            .collect::<Vec<_>>()
            .into_iter()
            .collect()
    );
}

#[test]
fn the_written_bytes_are_sorted_and_stable() {
    let sandbox = Sandbox::new();
    let root = sandbox.plain("r");
    let once = {
        let mut run = Run::load(&root, true, all()).unwrap_or_else(|e| panic!("{e}"));
        for (file, rule, text) in [
            ("b.fake", Rule::DanglingLoad, "x.sh"),
            ("a.fake", Rule::Xenolith, "h"),
            ("a.fake", Rule::OrphanExtract, "a.sh"),
        ] {
            assert!(run.known(&Key { file, rule, text }));
        }
        write(&root, &run).unwrap_or_else(|e| panic!("{e}"));
        fs::read_to_string(root.join(FILE)).unwrap_or_else(|e| panic!("{e}"))
    };
    let again = {
        let mut run = Run::load(&root, true, all()).unwrap_or_else(|e| panic!("{e}"));
        for (file, rule, text) in [
            ("a.fake", Rule::OrphanExtract, "a.sh"),
            ("b.fake", Rule::DanglingLoad, "x.sh"),
            ("a.fake", Rule::Xenolith, "h"),
        ] {
            assert!(run.known(&Key { file, rule, text }));
        }
        write(&root, &run).unwrap_or_else(|e| panic!("{e}"));
        fs::read_to_string(root.join(FILE)).unwrap_or_else(|e| panic!("{e}"))
    };
    assert_eq!(once, again);
    let files: Vec<&str> = once
        .lines()
        .filter_map(|l| l.strip_prefix("file = "))
        .collect();
    assert_eq!(
        files,
        vec!["\"a.fake\"", "\"a.fake\"", "\"b.fake\""],
        "entries sorted by file, then rule: {once}"
    );
}

#[test]
fn a_write_refusal_names_the_path() {
    // A directory where the file would go: the write fails, and the
    // error says which path -- never a bare "bad".
    let sandbox = Sandbox::new();
    let root = sandbox.plain("r");
    let mut run = Run::load(&root, true, all()).unwrap_or_else(|e| panic!("{e}"));
    assert!(run.known(&Key {
        file: "a.fake",
        rule: Rule::Xenolith,
        text: "h",
    }));
    std::fs::create_dir_all(root.join(FILE)).unwrap_or_else(|e| panic!("mkdir: {e}"));
    let e = write(&root, &run)
        .err()
        .unwrap_or_else(|| panic!("a directory is not writable as a file"));
    assert_eq!(e.path, Path::new(&root).join(FILE));
    assert!(e.to_string().contains(FILE), "{e}");
}

#[test]
fn an_unreadable_file_is_refused_naming_the_path() {
    let sandbox = Sandbox::new();
    let root = sandbox.plain("r");
    std::fs::create_dir_all(root.join(FILE)).unwrap_or_else(|e| panic!("mkdir: {e}"));
    let e = Run::load(&root, false, all())
        .err()
        .unwrap_or_else(|| panic!("a directory is not readable as a file"));
    assert!(matches!(e, BaselineError { .. }));
    assert_eq!(e.path, Path::new(&root).join(FILE));
}
