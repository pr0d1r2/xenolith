# xenolith-lang-markdown

Markdown support for xenolith: finds shell held in fenced and indented
code blocks, for callers of the library. The `xnl` binary never claims a
Markdown file, because to it a code block is documentation.

```rust
use xenolith_lang_api::{Host, LangId};
use xenolith_lang_markdown::MarkdownHost;

let text = "Install:\n\n```sh\necho hello\n```\n";
for site in MarkdownHost.sites(text).unwrap_or_default() {
    if site.guest == LangId::Shell {
        let raw = site.delim.body.of(text).unwrap_or_default();
        // What the shell reads: container prefixes dropped, and for a
        // `console` block, prompts removed and output lines emptied.
        let shell = MarkdownHost.unescape(&site.delim, raw);
        assert_eq!(shell.as_deref(), Ok("echo hello\n"));
    }
}
```

Part of [xenolith](https://github.com/pr0d1r2/xenolith), which finds
code of one language embedded in a file of another and moves it into
its own file.

License: MIT
