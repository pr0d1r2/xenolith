//! The console rule: the mirror of `src/console.rs` (`src:C139`).
//!
//! What is pinned (`languages/markdown:V362`): a `$ ` or `# ` prompt marks
//! a command and is removed; a command ending in a backslash carries on
//! to the next line, whose `> ` continuation prompt is removed; every
//! other line is output and is emptied to its newline, so the line count
//! never changes.

use super::commands;

#[test]
fn prompts_are_removed_from_commands() {
    assert_eq!(commands("$ echo one\n"), "echo one\n");
    assert_eq!(commands("# echo one\n"), "echo one\n");
}

#[test]
fn output_lines_are_emptied_and_counted() {
    assert_eq!(commands("$ echo one\none\ntwo\n"), "echo one\n\n\n");
    assert_eq!(commands("output only\n"), "\n");
}

#[test]
fn a_prompt_needs_its_space() {
    assert_eq!(commands("$\n"), "\n");
    assert_eq!(commands("$echo\n"), "\n");
    assert_eq!(commands("#comment\n"), "\n");
}

#[test]
fn a_trailing_backslash_continues_the_command() {
    assert_eq!(
        commands("$ echo one \\\n> two \\\n  three\nout\n"),
        "echo one \\\ntwo \\\n  three\n\n"
    );
}

#[test]
fn a_continuation_line_without_a_prompt_is_kept_verbatim() {
    assert_eq!(
        commands("$ echo \\\n$ not a prompt\n"),
        "echo \\\n$ not a prompt\n"
    );
}

#[test]
fn a_last_line_without_a_newline_stays_without_one() {
    assert_eq!(commands("$ echo one"), "echo one");
    assert_eq!(commands("out"), "");
}

#[test]
fn nothing_in_is_nothing_out() {
    assert_eq!(commands(""), "");
}
