//! The console rule: the mirror of `src/console.rs` (`src:C139`).
//!
//! What is pinned (`languages/markdown:V362`): a `$ ` or `# ` prompt marks
//! a command and is removed; a command ending in an unescaped backslash
//! carries on to the next line; a command left open (a loop, an `if`, a
//! `case`, a group, a heredoc, a quote, a trailing `|`, `&&` or `||`)
//! carries on through its `> ` lines, whose prompt is removed; a `> `
//! line after a closed command is output; every other line is output and
//! is emptied to its newline, so the line count never changes.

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

// ---------------------------------------------------------------------
// an open command carries on (`languages/markdown:B16`)
// ---------------------------------------------------------------------

#[test]
fn a_loop_keeps_its_body_until_done() {
    assert_eq!(
        commands("$ for f in *; do\n>   echo \"$f\"\n> done\nout\n"),
        "for f in *; do\n  echo \"$f\"\ndone\n\n"
    );
    assert_eq!(
        commands("$ while true\n> do\n>   sleep 1\n> done\n"),
        "while true\ndo\n  sleep 1\ndone\n"
    );
}

#[test]
fn an_if_keeps_its_body_until_fi() {
    assert_eq!(
        commands("$ if true; then\n>   echo yes\n> fi\nyes\n"),
        "if true; then\n  echo yes\nfi\n\n"
    );
}

#[test]
fn case_braces_and_parens_stay_open_until_closed() {
    assert_eq!(
        commands("$ case $x in\n> done) echo;;\n> esac\n> out\n"),
        "case $x in\ndone) echo;;\nesac\n\n"
    );
    assert_eq!(
        commands("$ f() {\n>   echo\n> }\n> out\n"),
        "f() {\n  echo\n}\n\n"
    );
    assert_eq!(commands("$ x=$(\n> date)\n> out\n"), "x=$(\ndate)\n\n");
}

#[test]
fn a_heredoc_keeps_its_body_until_its_terminator() {
    assert_eq!(
        commands("$ cat <<EOF\n> it's $HOME\n> EOF\n> out\n"),
        "cat <<EOF\nit's $HOME\nEOF\n\n"
    );
    assert_eq!(
        commands("$ cat <<'EOF' | sh\n> echo $HOME\n> EOF\nout\n"),
        "cat <<'EOF' | sh\necho $HOME\nEOF\n\n"
    );
    assert_eq!(
        commands("$ cat <<\"EOF\"\n> body\n> EOF\n"),
        "cat <<\"EOF\"\nbody\nEOF\n"
    );
}

#[test]
fn a_dash_heredoc_ends_at_a_tab_indented_terminator() {
    assert_eq!(
        commands("$ cat <<-EOF\n> \tbody\n> \tEOF\n> out\n"),
        "cat <<-EOF\n\tbody\n\tEOF\n\n"
    );
    assert_eq!(
        commands("$ cat <<EOF\n> \tEOF\n> EOF\n> out\n"),
        "cat <<EOF\n\tEOF\nEOF\n\n"
    );
}

#[test]
fn a_trailing_pipe_or_list_operator_continues() {
    assert_eq!(commands("$ curl x |\n> sh\nout\n"), "curl x |\nsh\n\n");
    assert_eq!(
        commands("$ make &&\n> make install\nout\n"),
        "make &&\nmake install\n\n"
    );
    assert_eq!(commands("$ a ||\n> b\n"), "a ||\nb\n");
    assert_eq!(commands("$ a |&\n> b\n"), "a |&\nb\n");
}

#[test]
fn an_open_quote_spans_lines() {
    assert_eq!(
        commands("$ echo \"one\n> two\"\nout\n"),
        "echo \"one\ntwo\"\n\n"
    );
    assert_eq!(
        commands("$ echo 'one\n> two \\\n> three'\n> out\n"),
        "echo 'one\ntwo \\\nthree'\n\n"
    );
    assert_eq!(commands("$ echo `date\n> `\n> out\n"), "echo `date\n`\n\n");
}

#[test]
fn only_an_unescaped_backslash_outside_single_quotes_continues() {
    assert_eq!(commands("$ echo \\\\\n> out\n"), "echo \\\\\n\n");
    assert_eq!(commands("$ echo 'a\\'\n> out\n"), "echo 'a\\'\n\n");
    assert_eq!(commands("$ echo # a \\\n> out\n"), "echo # a \\\n\n");
}

// ---------------------------------------------------------------------
// a closed command stays closed (`languages/markdown:V362`)
// ---------------------------------------------------------------------

#[test]
fn a_continuation_prompt_after_a_closed_command_is_output() {
    assert_eq!(commands("$ echo one\n> two\n"), "echo one\n\n");
    assert_eq!(
        commands("$ npm test\n\n> pkg@1.0.0 test\n> jest\n"),
        "npm test\n\n\n\n"
    );
}

#[test]
fn words_that_only_look_open_leave_the_command_closed() {
    assert_eq!(
        commands("$ echo done if for {\n> out\n"),
        "echo done if for {\n\n"
    );
    assert_eq!(commands("$ ls # it's (\n> out\n"), "ls # it's (\n\n");
    assert_eq!(commands("$ echo $((1<<2))\n> out\n"), "echo $((1<<2))\n\n");
    assert_eq!(commands("$ cat <<<word\n> out\n"), "cat <<<word\n\n");
    assert_eq!(commands("$ echo $'it\\'s'\n> out\n"), "echo $'it\\'s'\n\n");
    assert_eq!(commands("$ sleep 1 &\n> out\n"), "sleep 1 &\n\n");
    assert_eq!(commands("$ echo a#'b'\n> out\n"), "echo a#'b'\n\n");
}

#[test]
fn an_open_command_ends_at_a_line_without_the_continuation_prompt() {
    assert_eq!(
        commands("$ for f in *; do\nout\n$ echo two\n> out\n"),
        "for f in *; do\n\necho two\n\n"
    );
}

#[test]
fn redirections_and_arithmetic_leave_the_command_closed() {
    assert_eq!(
        commands("$ sort <in >>out 2>&1 >|f &>log\n> out\n"),
        "sort <in >>out 2>&1 >|f &>log\n\n"
    );
    assert_eq!(
        commands("$ echo $(( (1<<2) ))\n> out\n"),
        "echo $(( (1<<2) ))\n\n"
    );
    assert_eq!(commands("$ echo a ;;\n> out\n"), "echo a ;;\n\n");
}

#[test]
fn case_items_end_in_any_terminator() {
    assert_eq!(
        commands("$ case a in\n> (a|b) echo;;&\n> c) echo;&\n> d) echo;;\n> esac\n> out\n"),
        "case a in\n(a|b) echo;;&\nc) echo;&\nd) echo;;\nesac\n\n"
    );
}

#[test]
fn a_function_body_stays_open_until_its_brace() {
    assert_eq!(
        commands("$ function f {\n> echo\n> }\n> out\n"),
        "function f {\necho\n}\n\n"
    );
    assert_eq!(
        commands("$ f ( ) {\n> echo\n> }\n> out\n"),
        "f ( ) {\necho\n}\n\n"
    );
}

#[test]
fn a_heredoc_word_may_follow_a_blank_or_an_escape() {
    assert_eq!(
        commands("$ cat << EOF\n> body\n> EOF\n> out\n"),
        "cat << EOF\nbody\nEOF\n\n"
    );
    assert_eq!(
        commands("$ cat <<\\EOF\n> body\n> EOF\n> out\n"),
        "cat <<\\EOF\nbody\nEOF\n\n"
    );
}
