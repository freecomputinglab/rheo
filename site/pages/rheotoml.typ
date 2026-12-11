#import "index.typ": code-with-version, rheo-version, sidebar-site
#show: sidebar-site.with(current: "rheotoml")

= Rheo.toml

The directory that holds your Typst source is called the *project directory*, and you can compile it like so:

```bash
rheo compile path/to/projectdirectory
```

In general, there are two ways to configure Rheo:

+ By passing *flags* directly to the CLI command.
+ By specifying configuration in a `rheo.toml` file at the root of the project directory.

If you compile a Rheo project directory without a `rheo.toml` file, the following default settings will be applied to compile your project.

#code-with-version(
  lang: "toml",
  `version = "{version}"
content_dir = "./"
build_dir = "build"
formats = ["pdf", "html", "epub"]

[epub.spine]
title = "[project directory name]"`,
)

Without a #link(<spines>)[spine] config, every Typst file under `content_dir` is included, ordered by the #link(<spines>)[directory-scan default].

To point Rheo to a rheo.toml file that is not at the root of the project directory, specify it directly via the CLI:

```sh
rheo compile path/to/project --config path/to/config
```

== Per-page footnotes

In HTML and EPUB output, Rheo produces one output file per page.
By default it resets the footnote counter to `1` at the start of every page, so each page numbers its footnotes independently.
To let footnotes accumulate continuously across the whole bundle instead, set `reset_footnotes = false` under `[html]` or `[epub]`:

```toml
[html]
reset_footnotes = false   # let footnotes accumulate across pages (default: true)
```

The key is per-format: set it on `[html]` and `[epub]` independently.
It defaults to `true`, and as with other settings the CLI takes precedence over `rheo.toml`, which takes precedence over the default (there is no CLI flag for it).
PDF is unaffected --- it combines your project into a single document, so its footnotes are always continuous regardless of this key.

== Automatic package detection

Rheo scans your content files' `#import` statements and auto-detects assets or marrow declared by any `@rheo`-aware package you use, per format.
Set `auto_detect_packages = false` on a format's own table to turn that off for that format alone:

```toml
[html]
auto_detect_packages = false   # default: true
```

See #link(<packages>)[Packages] for more information.

== Fonts

Because Rheo embeds its own copy of the Typst compiler, it resolves fonts itself rather than deferring to any `typst` binary or font cache already on your system.
Alongside your system fonts, it looks for a `fonts` directory at the root of your project by default and loads anything it finds there.
Set the top-level `font_dirs` key to search different or additional directories instead --- paths are resolved relative to the project root unless absolute, and setting this key switches off the automatic `fonts` autoscan, so include `"fonts"` explicitly if you still want it searched:

```toml
font_dirs = ["fonts", "custom/typefaces"]
```

The repeatable `--font-dir` CLI flag, available on `compile` and `watch`, appends further directories on top of whatever `font_dirs` (or the autoscan) already resolved.

== Rebuilds under `rheo watch` <watch-config>

`rheo watch` keeps the Typst compiler's memo cache between rebuilds, which is why a rebuild after a small edit is quicker than the first build.
The `[watch]` table sets how much of that cache survives, and can opt into recompiling less of the project on each edit:

```toml
[watch]
cache_size = 10   # default: 10
narrow = false    # default: false; also true or "auto"
```

`cache_size` is the number of rebuilds a cache entry survives unused before Rheo drops it.
At the default of 10, a warm rebuild is about three times faster than a cold one, at the cost of memory that on a large project can grow by around 2 GB per rebuild before it levels off.
Smaller values flatten that growth and slow rebuilds down, and `0` clears the cache after every rebuild.

With `narrow = true`, editing one vertebra recompiles only that vertebra, plus any other vertebra whose cross-page reads the edit invalidated, rather than the whole project.
Rheo knows which pages read from which through #link(<ligaments>)[ligaments], and feeds the last compile's ligaments back in so that those reads still resolve.
Any other change --- to the prelude, marrow, `rheo.toml`, package code, or a file outside the spine --- still rebuilds in full, as do the first build of a session and an edit whose dependents grow past a quarter of the spine.
Each rebuild logs which path it took.

*Narrowing is only safe once every package your project uses reads cross-page data through ligaments.*
A package that queries the whole bundle directly instead sees only the pages a narrowed rebuild compiled, and silently produces a page missing whatever it would have gathered from the rest.
Rheo can't detect this from the outside, which is why `narrow` is off by default.

`narrow = "auto"` narrows only where doing so is likely to be faster.
A narrowed round that changes the ligaments it feeds back misses the cache and costs about as much as a full rebuild, so an edit to a page whose ligaments other pages read rebuilds in full until an edit to that page has been seen to leave them unchanged.
That history lasts for one watch session, and `"auto"` carries the same caveat as `true`.

== Reserved project paths

Rheo reserves the `typ/` directory at your project root.
It serves the files under that prefix from memory rather than from disk, so a file of your own at the same path is shadowed and cannot be imported, with no warning and no error.
Two paths are in use today: `typ/rheo.typ` is Rheo's own template module, which holds the injected helpers such as `rheo-index()`, and `typ/metadata.typ` is the metadata-beacon module behind `rheo-context()`.
Later releases may add more paths under `typ/`, so treat the whole prefix as Rheo's rather than only those two names.
Keep your own Typst modules anywhere else --- a `_lib/` directory is a good choice.

`typ/` is reserved on the way in, and the `.rheo/` prefix is reserved on the way out: see #link(<head-control>)[Head control] for the output side.
