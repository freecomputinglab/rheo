#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "marrow")

= Marrow

Rheo projects treat `.marrow.typ` as a special file that allows you to programmatically generate extra files beyond the one-page-per-vertebra default.
In contrast to vertebrae, which are treated as normal Typst compiled to PDF or HTML, marrow is Typst run at the #link("https://typst.app/docs/reference/bundle/")[bundle root], meaning that you can write Typst in it to generate new documents and assets.
You can use marrow to programmatically derive artifacts such as feeds, sitemaps, search indexes, and generated pages.

== Crafting marrow

Create a file named `.marrow.typ` at the top of your content directory, next to your ordinary pages.
Inside this file (and only there), `document()` and `asset()` are in scope:

```typ
#document("extra/hello.html", format: "html", title: [Extra])[Hello from the bundle root.]
#asset("extra/hello.txt", "root-level asset")
```

Compiling this produces `extra/hello.html` and `extra/hello.txt` in your build output, sitting alongside whatever your ordinary vertebrae produce.
For more information on what is valid Typst in marrow, see the #link("https://typst.app/docs/reference/bundle/")[Typst bundle documentation].

If you'd rather call the file something else, set `file` in the `[marrow]` table of `rheo.toml`, resolved against `content_dir`:

```toml
[marrow]
file = "bundle-root.typ"
```

Note that marrow will never produce a `.marrow.html` of its own, and it never appears in the #link(<spines>)[spine], the sidebar navigation, or a template's prev/next pager.

Marrow runs once per *per-page* output format on every compile and every dev-server rebuild.
The combined PDF target skips it entirely, because `document()` and `asset()` both hard-error there.
Typst reserves them for the bundle target, and a combined PDF has no bundle to speak of.

A page marrow mints is still a first-class Rheo page in every other sense.
It receives the same head-asset injection as an ordinary vertebra, and any root-level `#set`/`#show` rule from your template still applies inside it.

== Marrow positions

Marrow splices into the bundle root in one of two positions, relative to the vertebrae.
Two explicit filenames name them:

- `.marrow.prologue.typ` is spliced _before_ every `#document(...)` block at the bundle root. A `#show` or `#set` rule in it reaches vertebrae that already exist.
- `.marrow.epilogue.typ` is spliced _after_ them. A rule in it affects only what marrow goes on to mint, and does not reach back into the vertebrae.

A bare `.marrow.typ` is a fallback for whichever position the explicit files leave open.
Either explicit name outranks it, and when one is present the bare file is not read at all.

Where a bare `.marrow.typ` lands is set by `position` in the `[marrow]` table, which defaults to `"epilogue"`:

```toml
[marrow]
position = "prologue"
```

`position` governs only the bare file; it never moves an explicitly named one.
A project's `position` also never moves a package's bare marrow, which is always an epilogue, since one project's key has no business relocating a dependency's splice.
A package can ship its own marrow this way, as `@rheo/feeds` does to mint Atom feeds.

== Reading across the spine

A Rheo bundle compiles in a single Typst pass, and Typst's own bundle mechanism shares one introspector across every file in it.
That means marrow can read `state(...)` and query labels registered by ordinary vertebrae elsewhere in the project.
Marrow thus lets a package or project turn data scattered across many pages into pages of its own, without a stub `.typ` file per entry:

```typ
// across various vertebrae in the spine...
#state("notes", ()).update(old => old + (my-note,))

// in .marrow.typ
#context {
  for n in state("notes", ()).final() {
    document("notes/" + n.name + ".html", format: "html", title: [Note])[#n.body]
  }
}
```

Typst has no facility for enumerating files on disk, so marrow can never discover content by scanning your project directory itself---only by reading `state`, labels, or `sys.inputs` (the spine is on `sys.inputs.rheo-spine`), all of which have to have been populated by something else in the bundle first.

// A `#show` rule written inside marrow only affects content declared *after* it---in practice, the pages marrow itself goes on to mint---and does not reach back into vertebrae that already exist elsewhere in the project, because marrow is spliced in after every ordinary page, not before it.

== Reading every page's metadata

Inside a `.marrow.typ`, rheo provides two helpers for reading the values each page sets with `#set document(...)`:

- `rheo-metadata(handle)` returns a dictionary of whichever of `title`, `author`, `description`, `keywords` and `date` that page set. Keys the page did not set are omitted. It is the same function as `rheo-context().metadata-of` (see #link(<vertebra-metadata>)[metadata-of]), and is in scope in every page as well as at the marrow root.
- `rheo-metadata-all()` is in scope at the marrow root only. It returns one dictionary per clickable page in spine order, each `(handle: ..., path: ..., ..that page's metadata)`.

Both query the compiled bundle, so they need `#context`.
`title` and `description` come back as Typst content, `author` and `keywords` as arrays, and `date` as a `datetime`.
Both return nothing for the combined PDF, which has no per-page metadata.

This is how you build an archive or index page from what your pages already declare:

```typ
#context document("archive.html", format: "html", title: [Archive])[
  #for m in rheo-metadata-all().filter(m => "date" in m) [
    - #m.at("title", default: m.handle) --- #m.date.display()
  ]
]
```
