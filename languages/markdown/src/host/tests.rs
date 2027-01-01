//! The markdown host: the mirror of `src/host.rs` (`src:C139`).
//!
//! What is pinned (`languages/markdown:V361`): which info words give
//! explicit shell context and which dialect, and that detection only
//! removes candidates (`languages:V81`).

use xenolith_lang_api::LangId;

use super::{context, guest};

#[test]
fn shell_words_name_shell_and_their_dialect() {
    assert_eq!(
        context(Some("sh")),
        (Some(&[LangId::Shell][..]), Some("sh"))
    );
    assert_eq!(
        context(Some("bash")),
        (Some(&[LangId::Shell][..]), Some("bash"))
    );
    assert_eq!(
        context(Some("zsh")),
        (Some(&[LangId::Shell][..]), Some("zsh"))
    );
    assert_eq!(context(Some("shell")), (Some(&[LangId::Shell][..]), None));
    assert_eq!(context(Some("console")), (Some(&[LangId::Shell][..]), None));
}

#[test]
fn another_word_leaves_no_candidate_and_none_leaves_all() {
    assert_eq!(context(Some("python")), (Some(&[][..]), None));
    assert_eq!(context(None), (None, None));
}

#[test]
fn the_guest_is_shell_unless_something_removes_it() {
    assert_eq!(guest(None, "echo one\n"), Some(LangId::Shell));
    assert_eq!(guest(Some("sh"), "echo one\n"), Some(LangId::Shell));
    assert_eq!(guest(Some("ruby"), "echo one\n"), None);
    assert_eq!(guest(None, "#!/usr/bin/env python3\n"), None);
    assert_eq!(guest(None, "#!/usr/bin/env bash\n"), Some(LangId::Shell));
    // An interpreter the shebang map does not know removes nothing.
    assert_eq!(
        guest(None, "#!/usr/bin/env unknown-tool\n"),
        Some(LangId::Shell)
    );
}

/// Another info word is no site whatever the shebang says
/// (`languages/markdown:B14`).
#[test]
#[ignore = "RED: fails until the fix for languages/markdown:B14"]
fn a_shebang_does_not_restore_shell_under_another_word() {
    assert_eq!(guest(Some("text"), "#!/bin/sh\necho one\n"), None);
    assert_eq!(guest(Some("text"), "#!/usr/bin/env bash\n"), None);
    assert_eq!(guest(Some("sh"), "#!/bin/sh\n"), Some(LangId::Shell));
    assert_eq!(guest(None, "#!/bin/sh\n"), Some(LangId::Shell));
}
