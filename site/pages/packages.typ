#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "packages")

= Packages

A Rheo package is a standard #link("https://typst.app/universe/")[Typst Universe] package that ships its own web assets --- CSS, JavaScript, or files to copy --- alongside its Typst code.

== Using packages

To use a Rheo-compatible package, import it in your Typst source files as you normally would:

```typ
#import "@rheo/tooltip:0.1.0": tooltip
```

That's all!
`@rheo` packages are fetched from rheo's own releases on first use, and any namespace's source can be changed with `[packages.<namespace>]` --- see #link(<package-namespaces>)[Namespaces].
The #link("https://tangled.org/fcl.ohrg.org/rheo/tree/main/packages")[existing packages] live in the rheo repository.
When Rheo compiles your project, it reads every `#import` statement in your content files, identifies any Typst Universe and Rheo packages, and makes them available in your project.

A Rheo package is essentially a Typst package that can also provide #link(<assets>)[assets] and #link(<marrow>)[marrow].
This means that a Rheo package can provide a Typst interface to custom functionality in any given format supported by Rheo, and/or abstract the same source Typst across multiple formats to gracefully degrade an interactive modal from HTML to PDF, for example.

See the #link(<pkg-slides>)[slides package] for an example exposing #link("https://revealjs.com/")[RevealJS] by way of a Typst API to downstream projects.

=== Turning off automatic detection

Rheo handles asset and marrow import for every `#import` in your content files by default.
If you don't want this auto-detection of Rheo packages, set `auto_detect_packages = false` on a format's own table in your `rheo.toml` (`[html]`, `[pdf]` or `[epub]`).
The key turns detection off for that format alone:

```toml
[html]
auto_detect_packages = false
```

== Creating a Rheo-compatible package

If you are authoring a Typst Universe package and want to ship assets that integrate with Rheo's HTML output, add a `[tool.rheo.html]` section to your package's `typst.toml`:

```toml
[package]
name = "rheo-tooltip"
version = "0.1.0"
entrypoint = "lib.typ"

[tool.rheo.html]
js_scripts = "dist/index.js"
css_stylesheet = "dist/index.css"
```

The `[tool.rheo.html]` section accepts the same fields as `[[html.assets]]`:

- `js_scripts` --- path to a JavaScript file to inject into HTML pages.
- `css_stylesheet` --- path to a CSS file to inject into HTML pages.
- `copy` --- glob patterns for additional files to copy into the HTML build.

Paths are relative to the package root and are resolved against the package's own root, wherever it was resolved from.
When a user imports your package and builds their Rheo project, your assets are injected without any extra steps on their part.

=== Surviving live edits

`rheo watch` patches the open page in place after a content edit (see #link(<format-html>)[the HTML format]), but a morph doesn't re-run the page's scripts.
A package whose script does work at boot, such as hiding filtered rows or setting an attribute its stylesheet keys off, would be left half-drawn after a morph, with nothing thrown to tell you so.
So a page carrying a script reloads, as it always has, unless the package behind that script declares that it can cope.

Opting in has two halves, and a package needs both.
The first is `js_rehydrate`, which defaults to `false`, in the `[tool.rheo.html]` block:

```toml
[tool.rheo.html]
js_scripts = "dist/index.js"
js_rehydrate = true
```

Rheo then renders that block's script tags with a `data-rheo-rehydrate` attribute.
The second is for the script itself to register a callback:

```js
(window.__rheoRehydrate ??= []).push(() => {
  document.querySelectorAll(".widget").forEach((el) => {
    el.controller?.abort();
    el.controller = new AbortController();
    el.addEventListener("click", toggle, { signal: el.controller.signal });
  });
});
```

The `??=` is required, because neither rheo's live-reload client nor your script can assume which of them loads first.
Callbacks run after each morph in registration order, and if one throws the page reloads.
Since registration order follows the order a project imported its packages in, no callback may rely on another having run first.

Every script on the page counts.
One that hasn't opted in sends the whole page back to a full reload, because a page is a single DOM and patching it for the widgets that cope would break those that don't.

A callback also has to be idempotent on a morphed DOM.
Idiomorph, the library doing the morphing, mutates elements in place, so listeners on surviving nodes survive too, and naively attaching them again makes each fire twice.
The example above keeps an `AbortController` per widget, aborts the previous one, and re-wires with its signal.
A package that hasn't done this work should leave `js_rehydrate` unset and accept the reload.
The protocol is experimental, and its names may still change.

=== Requiring a minimum Rheo version

A package can also declare the oldest Rheo it works with, in a `[tool.rheo]` table alongside (or instead of) the format-specific asset section above:

```toml
[tool.rheo]
min_version = "0.6.0"
```

Rheo will only check a package if this attribute exists.
Where a project imports a package whose declared floor is above the running Rheo, the build will fail before any Typst compile even starts.
```
@acme/widgets:1.0 needs rheo >= 0.8.0, but this is rheo 0.6.0
@acme/charts:2.0 needs rheo >= 0.9.0, but this is rheo 0.6.0
Upgrade rheo: https://rheo.ohrg.org
```

A package that isn't resolved locally, has no manifest, or simply never sets `min_version` will never throw this kind of error.
`min_version` is only checked from Rheo `>=0.6.0`.

=== Ligaments <ligaments>

A package that reads across pages --- tags, backlinks, a list of every post --- can tell Rheo which pages depend on which by declaring *ligaments*.
On each vertebra, it attaches values under keys of its own choosing, and binds to the keys that vertebra reads; joining one page's binds against another's attaches gives the dependency between them.
Rheo harvests the ligaments after every compile and never interprets a key, so what `"tag:post"` means is up to the package that minted it.

Ligaments are what make #link(<watch-config>)[`[watch] narrow`] possible.
A narrowed rebuild recompiles only the edited page and the pages bound to what it changed, and feeds the last compile's ligaments back in on `sys.inputs.rheo-ligaments`, so that a page can still read what an uncompiled page attached.
That value is opaque, read only through its `get(key)` method, which returns the array of `(page, value)` pairs attached under a key, or `none` on a full build that fed nothing in.
The fed value is the whole cached harvest, including the entries of the very page being compiled, so a package should prefer what it finds live and drop that page's own fed entries that it no longer produces.

Labels beginning `rheo-ligament:` are reserved, and authoring one in a vertebra is a build error.
The protocol itself --- the two `#metadata` shapes a package emits, and the `rheo-ligament-attach`, `rheo-ligament-bind` and `rheo-ligament-get` helpers for code inside a project --- is set out in the "Ligaments" section of #link("https://tangled.org/fcl.ohrg.org/rheo/blob/main/docs/contract.md")[`docs/contract.md`].
