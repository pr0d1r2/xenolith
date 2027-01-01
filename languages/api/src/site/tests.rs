//! Unit tests for `site` (`src:C139`): the one function the site types
//! carry, [`DelimKind::runs_line_by_line`] (`languages/api/src/site` §I).

use super::{DelimKind, Detection, detect_guest};
use crate::LangId;

/// Every delimiter kind, one of each; the `match` stops compiling when a
/// kind is added, which is when its answer has to be decided.
fn every_kind() -> Vec<DelimKind> {
    let kinds = vec![
        DelimKind::NixIndented,
        DelimKind::NixString,
        DelimKind::Heredoc {
            tag: "EOF".into(),
            quoted: false,
            strip_indent: true,
        },
        DelimKind::PklMultiline { pounds: 0 },
        DelimKind::YamlBlock {
            literal: true,
            chomp: None,
        },
        DelimKind::HtmlElement {
            tag: "script".into(),
        },
        DelimKind::RustRawString { pounds: 1 },
        DelimKind::RubyHeredoc {
            tag: "SQL".into(),
            squiggly: true,
        },
        DelimKind::ArgvString,
        DelimKind::JustRecipe,
        DelimKind::JustShebangRecipe,
        DelimKind::MarkdownFence {
            info: "sh".into(),
            strip: vec![2],
        },
        DelimKind::MarkdownIndented { strip: vec![4] },
    ];
    for kind in &kinds {
        match kind {
            DelimKind::NixIndented
            | DelimKind::NixString
            | DelimKind::Heredoc { .. }
            | DelimKind::PklMultiline { .. }
            | DelimKind::YamlBlock { .. }
            | DelimKind::HtmlElement { .. }
            | DelimKind::RustRawString { .. }
            | DelimKind::RubyHeredoc { .. }
            | DelimKind::ArgvString
            | DelimKind::JustRecipe
            | DelimKind::JustShebangRecipe
            | DelimKind::MarkdownFence { .. }
            | DelimKind::MarkdownIndented { .. } => {}
        }
    }
    kinds
}

#[test]
fn a_just_recipe_body_runs_line_by_line() {
    // just hands each line of a recipe without a shebang to a fresh
    // shell (`languages/ci/just:V180`).
    assert!(DelimKind::JustRecipe.runs_line_by_line());
}

#[test]
fn a_shebang_recipe_is_one_script() {
    // The `#!` makes the whole body one file for one interpreter.
    assert!(!DelimKind::JustShebangRecipe.runs_line_by_line());
}

#[test]
fn only_the_just_recipe_body_runs_line_by_line() {
    let line_by_line: Vec<DelimKind> = every_kind()
        .into_iter()
        .filter(DelimKind::runs_line_by_line)
        .collect();
    assert_eq!(line_by_line, vec![DelimKind::JustRecipe]);
}

fn detection(
    candidates: &[LangId],
    context: Option<&[LangId]>,
    shebang: Option<LangId>,
    tag: Option<LangId>,
) -> Option<LangId> {
    detect_guest(Detection {
        candidates,
        forced: None,
        context,
        shebang,
        tag,
        rejects: &[],
    })
}

#[test]
fn shebang_overrides_explicit_context() {
    let candidates = [LangId::Shell, LangId::Python];
    let context = [LangId::Shell];
    assert_eq!(
        detection(&candidates, Some(&context), Some(LangId::Python), None),
        Some(LangId::Python)
    );
}

#[test]
fn shebang_cannot_override_forced_detection() {
    let candidates = [LangId::Shell, LangId::Python];
    assert_eq!(
        detect_guest(Detection {
            candidates: &candidates,
            forced: Some(LangId::Shell),
            context: None,
            shebang: Some(LangId::Python),
            tag: None,
            rejects: &[],
        }),
        None
    );
}

#[test]
fn heredoc_tag_narrows_candidates() {
    let candidates = [LangId::Shell, LangId::Python, LangId::Sql];
    assert_eq!(
        detection(&candidates, None, None, Some(LangId::Sql)),
        Some(LangId::Sql)
    );
}

#[test]
fn ambiguous_detection_keeps_host_order() {
    let candidates = [LangId::Python, LangId::Shell];
    assert_eq!(
        detection(&candidates, None, None, None),
        Some(LangId::Python)
    );
}

#[test]
fn candidate_set_is_explicit_not_inferred_from_site_context() {
    // Tree-sitter injection queries describe editor highlighting ranges; they
    // do not replace the host's ordered, sink-specific candidate contract.
    // Detection must therefore consume exactly the candidates the host gives
    // it, even when the context contains no additional signal.
    let candidates = [LangId::Sql];
    assert_eq!(detection(&candidates, None, None, None), Some(LangId::Sql));
}

#[test]
fn no_candidate_is_unknown() {
    let candidates = [LangId::Shell];
    let rejects = [LangId::Shell];
    assert_eq!(
        detect_guest(Detection {
            candidates: &candidates,
            forced: None,
            context: None,
            shebang: None,
            tag: None,
            rejects: &rejects
        }),
        None
    );
}
