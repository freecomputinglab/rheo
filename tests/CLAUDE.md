# CLAUDE.md

This directory is rheo's integration-test suite. Its path dependencies are
`../crates/*`, and it runs from `tests/` as:

```bash
TYPST_IGNORE_SYSTEM_FONTS=1 cargo test ...
```

## Browser testing

Browser testing is always in Chrome (`chromium` on this machine), never
Firefox or whatever the desktop default is. rheo's `--open` goes through the
`webbrowser` crate, which honours `$BROWSER`, so set `BROWSER=chromium` for
any run that opens a page; screenshots, devtools and headless checks of served
HTML use `chromium` too.
