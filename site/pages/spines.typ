#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "spines")

= Spines

A spine in Rheo is the backbone or 'table of contents' of Typst source files that should be compiled to an output format.
It takes its name from the #link("https://www.edrlab.org/open-standards/anatomy-of-an-epub-3-file/")[EPUB specification], in which the spine articulates---or _reticulates_--- the set and order of chapters included.

== Directory-scan default

With no configuration at all, the spine is built from `content_dir`'s own directory structure:

- Every `.typ` file is included, ordered alphabetically within each directory level.
- A subdirectory with a landing file --- `index.typ`, or a file named after the directory itself (e.g. `chapters/chapters.typ`) --- becomes a group with its own page and handle.
- A subdirectory *without* a landing file gets a synthesized landing page that lists its children, titled from the directory name. See #link(<spine-auto-index>)[`[spine] auto_index`] for the detail and the opt-out.
- A leading numeric prefix on a directory or section name orders it among its siblings but is stripped from the displayed title: `01-intro/` → "Intro". The raw name, prefix included, is kept in the handle. Files are not prettified this way --- a file's title comes from its own content, not its filename.

This default is enough for most projects: name your files and folders in the order you want them read, and the spine follows.

== `[spine] auto_index` <spine-auto-index>

A subdirectory with children but no landing file gets a synthesized landing page by default.
The page is an empty vertebra whose whole body is a call to `rheo-index()`, which renders that directory's own children as a list of links.
Because it is a real vertebra, it is a new file in the build output and a new entry in `spine-flat`, so it reaches any navigation, feed, or sitemap derived from the spine.
A directory left with no children at all, once `exclude` has run, is still dropped rather than given an empty index.

Set `auto_index = false` to restore the previous behaviour exactly: such a directory becomes a group node with a prettified title and no page of its own.

```toml
[spine]
auto_index = false   # a directory with no landing file gets no page (default: true)
```

Like every other spine key, `auto_index` falls back one field at a time, so `[pdf.spine] auto_index = false` turns it off for the combined PDF alone.

`rheo-index()` is in scope in every vertebra, so a hand-written `index.typ` can call it too.
To restyle every directory index at once, bind your own `#let rheo-index() = ...` in #link(<spine-prelude>)[`[spine] prelude`] --- it is spliced in after rheo's definition and shadows it --- rather than writing an `index.typ` per directory.

== `[spine] exclude`

To omit files or folders from the scan without moving them out of `content_dir`, list glob patterns (relative to `content_dir`) under `[spine] exclude`:

```toml
[spine]
exclude = ["drafts/**", "TODO.typ"]
```

Excluded paths are dropped from every format's spine.

== `[spine] include`

`[spine] include` is an ordered list of glob patterns that becomes that spine's definitive order, replacing the alphabetical directory scan outright.
Patterns are matched in the order you list them.
Within a single pattern, matches are sorted lexicographically.
_A file matched by none of the listed patterns is dropped from the spine entirely_, thus `include` makes a separate `exclude` for the same files unnecessary.

```toml
[spine]
include = ["index.typ", "install.typ", "ideas.typ", "flights.typ"]
```

The `include` attribute is one way of restructuring the order in which vertebrae appear in the spine.
For finer-grained control, read on to the next section.

== `[[spine.section]]`

Using `[[spine.section]]` allows you to group files under virtual directories for the purpose of order and structure in the Rheo spine without actually moving the files on disk.
This is useful for reshaping the spine's structure independently of your folder layout:

```toml
[[spine.section]]
name = "chapters"
include = ["ch-*.typ"]
```

- Files matching `include` get pulled under a virtual `chapters` group, gaining a namespaced handle exactly as if they lived in a `chapters/` directory: `ch-1.typ` → `<chapters:ch-1>`.
- A section's `title` defaults to a prettified version of `name`, and can be overridden explicitly.
- Sections can be nested via `[[spine.section.section]]` to arbitrary depth.
- When `include` lists more than one glob, matches are gathered in glob order and lexicographically within each glob --- so listing globs in the order you want lets you control ordering explicitly, not just alphabetically.

== `[spine] prelude` <spine-prelude>

`[spine] prelude` is a path, relative to `content_dir`, to a Typst file that rheo prepends inside every vertebra, after that vertebra's own `rheo-context()` binding.
Because it is part of the vertebra's own source, a `#let` in it binds a name the page can use --- which the marrow cannot do, since a vertebra is `#include`d and Typst scopes an included file's bindings to itself.
And because it follows the context binding, it can call `rheo-context()`, so you derive per-page facts once instead of restating them in every file.

```toml
[spine]
prelude = "_lib/prelude.typ"
```

`pages/_lib/prelude.typ` might then import a template module and bind two names from `rheo-context()`:

```typ
#import "/_lib/template.typ": shout
#let page-handle = rheo-context().handle
```

Imports in the prelude must be root-absolute --- `"/_lib/template.typ"`, not `"template.typ"` --- because the same text is spliced into vertebrae at every directory depth.
The prelude's text is inlined into every vertebra, so its cost is the page count times its own size.
Keep it to a few `#let`s that import from a module, which Typst evaluates once, rather than putting a template's worth of code in it.

rheo excludes the prelude's own path from the spine scan, so the file does not compile as a page of its own.
The splice is keyed per vertebra: it reaches neither a partial pulled in by `#include` nor the library file the prelude imports.

== Per-format overrides

A format-specific table via `[pdf.spine]`, `[html.spine]`, or `[epub.spine]` will override the global `[spine]` one field at a time.

```toml
[spine]
exclude = ["drafts/**"]

[pdf.spine]
title = "My Book"   # combined-output title, PDF/EPUB only
```

Here PDF still inherits the global `exclude`, even though it only sets its own `title`.

Each format uses its spine slightly differently.
See the #link(<format-pdf>)[PDF], #link(<format-html>)[HTML], and #link(<format-epub>)[EPUB] format pages for details on how spines are configured and what defaults are applied for each output.
