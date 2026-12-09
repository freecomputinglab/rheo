// The rheo output format is surfaced through Typst's own `target()`: rheo
// injects a `target()` polyfill (into every file) that returns
// the output format as a literal ("epub"/"html"; PDF keeps Typst's native
// "paged"), falling back to `std.target()` under vanilla Typst. Detect the format with `target() == "epub"`
// etc. There is no `rheo-target()` helper — use `target()` directly.

#let rheo_template(doc) = context {
  doc
}

// rheo's context and spine, each read off `sys.inputs` on exactly one line.
// A compiler that cannot be handed rheo's `sys.inputs` (the language server's)
// gets these two lines rewritten to literals by rheo (`InlineContext`), so
// every other read here goes through them.
#let _rheo-ctx = sys.inputs.at("rheo-context", default: (:))
#let _rheo-spine(key) = { let s = sys.inputs.at("rheo-spine", default: none); if s == none { none } else { s.get(key) } }

// Libertinus Serif is embedded in Typst, so we can rely on it always being available. Any subsequent font declarations will override this.
#set text(font: "Libertinus Serif")

// Synthesized cross-vertebra handle anchors use labeled #figure elements.
// #metadata and bare document labels are not referenceable in Typst 0.15 —
// #figure is the only element that supports cross-document @handle resolution.
// HTML emits an empty div with a literal id: typst only anchors link targets,
// so the id must exist and stay stable whichever links a compile contains.
// Other formats render nothing; fix @ref display to the vertebra title.
#show figure.where(kind: "rheo-handle"): it => {
  if target() == "html" and it.has("label") {
    html.elem("div", attrs: (id: str(it.label)))
  }
}
#show ref: it => {
  if it.element != none and it.element.func() == figure and it.element.kind == "rheo-handle" {
    link(it.target, it.element.body)
  } else {
    it
  }
}

// The vertebrae this bundle is building, by handle, for the link rule below.
// Exactly the set the bundle source synthesizes a `rheo-handle` figure for, so
// membership answers what a `query` for that figure used to — read off
// `_rheo-spine`, which needs no `#context`.
#let _rheo-handles() = {
  let flat = _rheo-spine("spine-flat")
  if flat == none { return () }
  flat.map(v => v.at("handle", default: ""))
}

// Rewrites #link(<handle>) cross-vertebra links into per-format hrefs, as a
// factory applied per #document rather than one global rule — so it needs no
// #context: both handle membership and the current page's depth are answerable
// from its argument plus sys.inputs. See docs/link-rule.md, which records why,
// and what this does NOT fix (convergence warnings).

// The URL scheme a marrow-minted page is addressed by, since Typst cannot
// attach a computed label for such a page to link to. See docs/link-rule.md.
#let _RHEO_PAGE_SCHEME = "rheo-page:"

// The href for `target` as seen from the page whose handle is `from`: one `../`
// per level `from` is nested, and `:` separators become `/`.
#let _rheo-href(from, target, ext) = {
  let depth = from.split(":").len() - 1
  let prefix = if depth == 0 { "./" } else { range(depth).map(x => "../").join() }
  prefix + target.replace(":", "/") + "." + ext
}

#let rheo-link-rule(handle) = it => {
  let ext = _rheo-ctx.at("ext", default: none)
  if ext == none { return it }
  // No membership test here, deliberately: the set of minted handles is not
  // knowable statically, and querying for it would reinstate the #context this
  // rule exists to avoid. A link to a page nothing mints yields a dead href.
  if type(it.dest) == str and it.dest.starts-with(_RHEO_PAGE_SCHEME) {
    let target = it.dest.slice(_RHEO_PAGE_SCHEME.len())
    return link(_rheo-href(handle, target, ext), it.body)
  }
  if type(it.dest) != label { return it }
  let target-handle = repr(it.dest).slice(1, -1)
  // The `<handle.typ>` escape alias resolves to the same vertebra output as the
  // canonical `<handle>`, so drop a trailing `.typ` before building the href —
  // otherwise it would point at a nonexistent `…/x.typ.html`.
  if target-handle.ends-with(".typ") {
    target-handle = target-handle.slice(0, -4)
  }
  if target-handle not in _rheo-handles() { return it }
  link(_rheo-href(handle, target-handle, ext), it.body)
}

// Per-document init hook, called once at the top of each #document block by the
// bundle source (crates/core/src/reticulate/bundle_source.rs). Publishes this
// page's handle to state("rheo-handle") for any PACKAGE that needs it (the link
// rule above takes the handle as an argument instead, and reads no state),
// and — for per-page output (html/epub, where rheo-context carries an `ext`) —
// resets the footnote counter, the three built-in figure kinds (table, image,
// raw) and the equation counter so each page numbers them from 1 (a narrowed
// rebuild then numbers exactly as a full build) — unless the format's
// `reset_footnotes` toggle is set false. The combined PDF has no `ext`, so its
// numbering stays continuous across the book regardless. Figures with a CUSTOM
// `kind:` (string or function) are NOT reset: the kinds are not knowable here.
#let rheo-page-init(handle) = {
  state("rheo-handle").update(handle)
  let per-page = _rheo-ctx.at("ext", default: none) != none
  let reset = _rheo-ctx.at("reset-footnotes", default: true)
  if per-page and reset {
    counter(footnote).update(0)
    counter(figure.where(kind: table)).update(0)
    counter(figure.where(kind: image)).update(0)
    counter(figure.where(kind: raw)).update(0)
    counter(math.equation).update(0)
  }
}

// Ligaments protocol: a package calls these to record the keys a page
// attaches and the keys it binds to, under the reserved `rheo-ligament:`
// label prefix (RESERVED_LIGAMENT_LABEL_PREFIX,
// crates/core/src/util/constants.rs), harvested Rust-side after every
// compile (crates/core/src/build.rs) into the dependency graph documented in
// docs/contract.md's "Ligaments" section. rheo itself never interprets a
// key — that's for whichever package minted it. `page` defaults to the
// calling vertebra's own handle (state("rheo-handle"), set by
// rheo-page-init above), read via #context, but takes an explicit `page:`
// override for marrow code, which runs outside any vertebra's own context
// and so has no state to read.
//
// A bind `key` ending in `*` is a prefix bind: it matches every changed key
// starting with the text before the `*`, so it also catches keys that did not
// exist at the page's last compile.
#let rheo-ligament-attach(key, value, page: none) = context [
  #metadata((page: if page != none { page } else { state("rheo-handle").get() }, key: key, value: value)) <rheo-ligament:attach>
]

#let rheo-ligament-bind(key, page: none) = context [
  #metadata((page: if page != none { page } else { state("rheo-handle").get() }, key: key)) <rheo-ligament:bind>
]

// Binds the `rheo-meta:<handle>` attach that every page makes of its own
// metadata; place it on any page reading that handle's metadata.
#let rheo-metadata-bind(handle, page: none) = rheo-ligament-bind("rheo-meta:" + handle, page: page)

// Reads a previous compile's harvested ligaments back from
// `sys.inputs.rheo-ligaments` — the feed-back half of the protocol above,
// fed by `crates/core/src/world.rs`'s `build_inputs` (see docs/contract.md's
// "Ligaments" section). Project code only: package code cannot import this
// file, so a package reads `sys.inputs.at("rheo-ligaments", default: none)`
// itself and calls `.get(key)` on it — the value is opaque, and `.get` is what
// records a dependency on that one key.
//
// Returns `none` when this compile carries no ligaments (a full build), vs.
// an empty array when ligaments were supplied but `key` was never attached.
// That distinction is load-bearing: `none` means "fall back to a live
// query", an empty array means "ligaments answered and found nothing".
#let rheo-ligament-get(key) = {
  let ligaments = sys.inputs.at("rheo-ligaments", default: none)
  if ligaments == none { return none }
  ligaments.get(key)
}

// Wraps document() with the per-document init a spine vertebra gets for free,
// and installs rheo-link-rule — which it must: the bundle source applies that
// rule per #document and knows nothing about a page minted here. The #show sits
// at the top of the same markup block as #body, which is what scopes it to the
// rest of that block. See docs/link-rule.md.
//
// `owner`, when not none, names the vertebra handle whose compile mints this
// page. It emits a `<rheo-mint:owner>` metadata (rendering nothing) that lets a
// narrowed `rheo watch` rebuild delete the page once that vertebra recompiles
// without minting it. Setting it promises that every compile which compiles
// `owner` emits this page for as long as it should exist — so never set it on a
// page minted from fed (merged) data. See docs/contract.md.
#let rheo-document(path, handle: "", title: [], format: "html", owner: none, body) = {
  document(path, format: format, title: title)[
    #rheo-page-init(handle)
    #show link: rheo-link-rule(handle)
    #body
    #if owner != none [#metadata((path: path, owner: owner)) <rheo-mint:owner>]
  ]
}

// Recursively finds the spine node whose own `handle` matches `handle`,
// searching `nodes` and their descendants (pre-order); `none` if not found.
#let _rheo-index-find(nodes, handle) = {
  for node in nodes {
    if node.handle == handle { return node }
    let found = _rheo-index-find(node.children, handle)
    if found != none { return found }
  }
  none
}

// Default body for a synthesized directory-index page (auto_index in
// [spine]): a plain list of links to `handle`'s own children. Takes the
// handle as an argument rather than reading state — rheo already bakes it
// into each vertebra's rheo-context() binding, a compile-time constant at
// the call site — which also makes this work under a SingleCombined (PDF)
// layout, where every vertebra shares one #document and state("rheo-handle")
// is meaningless. Reads `spine` — the full tree, INCLUDING group nodes,
// unlike spine-flat — off `_rheo-spine` since this function is imported from
// this module (see IndexHelper) rather than defined per vertebra, so it
// cannot capture a vertebra-local rheo-context() binding. A project
// overrides the default by binding its own #let rheo-index() in [spine]
// prelude, spliced after the IndexBinding call site, so it shadows it for
// every vertebra.
#let rheo-index-at(handle) = {
  let ext = _rheo-ctx.at("ext", default: none)
  let node = _rheo-index-find(_rheo-spine("spine"), handle)
  let children = if node == none { () } else { node.children }
  list(..children.map(child => {
    if child.handle == none {
      [#child.title]
    } else if ext != none {
      link(_rheo-href(handle, child.handle, ext))[#child.title]
    } else {
      // No ext means a SingleCombined (PDF) layout: use the same label-link
      // mechanism as ordinary cross-vertebra links, since there is no href.
      link(label(child.handle), child.title)
    }
  }))
}
