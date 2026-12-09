# Study: add-ons for `rheo lsp`, after Ruby LSP

**Recommendation: build package add-ons as declarative data first, and keep an
external-executable shape as the planned second step. A package declares itself
in its own `typst.toml` under `[tool.rheo.lsp]` (the `[tool.rheo]` table rheo
already reads for `min_version` and assets). `rheo lsp` finds add-ons by walking
the packages the project actually imports, through the same resolver `rheo
compile` uses, so a `[packages.<namespace>]` entry, including a `path` source,
works for add-ons with no extra configuration. Static facts (argument
completions for `#todo`'s `priority:` and `deps:`) live in the manifest; dynamic
facts (note titles) are read from `#metadata` the package already emits into the
compiled bundle. Reject WebAssembly for now. With no add-on present the proxy
runs exactly its current code path, and a broken add-on is dropped with a log
line, never an error to the editor.**

This is a research document. It writes no Rust, files no birds, and does not
reverse the decision that `rheo lsp` itself stays package-agnostic: the core
learns a *mechanism*, never a package name.

## How Ruby LSP's add-ons work

Source read: `Shopify/ruby-lsp` at tag **`v0.26.11`** (the newest stable gem
tag; `v0.27.0.beta5` exists but is a prerelease, and the `vscode-ruby-lsp-v…`
tags are the editor extension) and `Shopify/ruby-lsp-rails` at tag **`v0.4.8`**
(`v0.5.0.beta1` is a prerelease). Also read: "An Introduction to the Ruby LSP
Add-on System" on Rails at Scale.

**1. Discovery.** In `lib/ruby_lsp/addon.rb`, `Addon.load_addons` globs the Ruby
load path for every installed gem, and, optionally, the workspace itself:

```ruby
addon_files = Gem.find_files("ruby_lsp/**/addon.rb")
...
project_addons = Dir.glob("#{global_state.workspace_path}/**/ruby_lsp/**/addon.rb")
project_addons.reject! do |path|
  (bundle_path && path.start_with?(bundle_path)) || gem_installation_path?(path)
end
```

It runs once, at server start (`server.rb`, `load_addons`, called from the
`initialized` handling), and is skipped entirely if `Bundler.setup` failed,
because the load path would then list every installed version of an add-on.
Discovery is purely by file-path convention; there is no registry or manifest.
Each file is `require`d, and the `inherited` hook on `Addon` records each
subclass.

**2. Lifecycle.** An add-on subclasses `RubyLsp::Addon` and must implement
`name`, `version`, `activate(global_state, outgoing_queue)` and `deactivate`
(all four raise `AbstractMethodInvokedError` in the base class). The server
instantiates every discovered class, then:

```ruby
addons.each do |addon|
  addon.activate(global_state, outgoing_queue)
rescue => e
  addon.add_error(e)
end
```

`activate` is where an add-on reads state or spawns a process; `deactivate` runs
once at shutdown (`unload_addons`). Optional hooks:
`workspace_did_change_watched_files` (add-ons that respond to it are collected
into `file_watcher_addons`) and `handle_window_show_message_response`.

**3. Contribution points.** The base class defines one overridable factory per
feature: `create_hover_listener`, `create_completion_listener`,
`create_definition_listener`, `create_code_lens_listener`,
`create_document_symbol_listener`, `create_semantic_highlighting_listener`,
`create_discover_tests_listener`, plus `resolve_test_commands`. Merging is by
shared mutable builder, not by post-processing: each request creates its
response builder, hands it to the server's own listener and then to every
add-on's, and they all append to it. From `requests/completion.rb`:

```ruby
Addon.addons.each do |addon|
  addon.create_completion_listener(@response_builder, node_context, dispatcher, document.uri)
end
```

Listeners register for Prism node events on a shared dispatcher, so the AST is
walked once for the server and all add-ons together. To teach the **index**
about DSL-generated names, an add-on defines a `RubyIndexer::Enhancement`
subclass (`lib/ruby_indexer/lib/ruby_indexer/enhancement.rb`), whose
`on_call_node_enter`/`on_call_node_leave` see every call node while the
declaration listener indexes a file. ruby-lsp-rails uses this for `belongs_to`,
`has_many` and `class_methods` (`indexing_enhancement.rb`). Add-ons can also
call each other through `Addon.get(name, *version_constraints)`.

**4. Isolation.** Partly. Activation is isolated per add-on (the `rescue` above;
a failure is recorded, surfaced as a `window/showMessage` warning, and the
server boots). A watched-file handler is rescued per add-on and logged
(`server.rb`: "Error in #{addon.name} add-on while processing watched file
notifications"). Request handling has one outer `rescue StandardError,
LoadError, SystemExit => e` in `server.rb` (`process_message`) which turns an
exception, including one from an add-on's listener, into an error *response* for
that request, so the editor does not hang and the process survives. Two limits
matter. First, the listener loops (`Addon.addons.each`) have no per-add-on
rescue, so one raising add-on loses the *whole* response for that request, not
just its own contribution. Second, add-ons run **in-process, on the request
thread, with no timeout I could find**; a slow or looping add-on stalls
requests. I found no time budget or watchdog in `v0.26.11`. The design's answer
to slowness is the out-of-process pattern in question 6.

**5. Versioning.** Two mechanisms, both opt-in and both in `addon.rb`. A gem
that has a runtime dependency on `ruby-lsp` constrains it through its gemspec
(`ruby-lsp-rails` declares `add_dependency("ruby-lsp", ">= 0.26.0", "< 0.27.0")`,
so it tracks the server's minor). A gem that does not depend on `ruby-lsp` calls
`RubyLsp::Addon.depend_on_ruby_lsp!(">= 0.18.0")` at the top of `addon.rb`,
which raises `IncompatibleApiError` ("Add-on is not compatible with this version
of the Ruby LSP. Skipping its activation"); that is a load error, collected and
reported, and the add-on is skipped. Add-on to add-on compatibility uses
`Addon.get` with `Gem::Requirement`s against the other add-on's `version`.
There is no declared LSP-API version separate from the server's gem version.

**6. Out-of-process add-ons.** `ruby-lsp-rails` starts as a `NullClient` so
`activate` returns at once, then a background thread boots the real
`RunnerClient` (`addon.rb`, `runner_client.rb`):

```ruby
Open3.popen3("bundle", "exec", "rails", "runner",
             "#{__dir__}/server.rb", "start", server_relevant_capabilities(global_state))
```

The child is a full Rails process; the two speak `Content-Length`-framed JSON
over its stdin/stdout (the LSP framing, reused), with the child's stderr read by
a notifier thread that forwards progress notifications into the server's
outgoing queue. Failure degrades: if `bin/rails` is missing, or boot raises
`InitializationError`, the client stays a `NullClient` whose every method is a
no-op, and features that need it simply return nothing ("Server dependent
features will not be available"). Features ask it concrete questions
(`model(name)`, `association_target`, `route_location`), for example the
`where` completion fills in a model's columns from `client.model(...)`
(`completion.rb`). Why a separate process: the answers come from the *running
application* (database schema, routes), which only a booted app, in its own
bundle and environment, can give. Loading that into the language server would
couple their dependencies and make a slow or crashing app boot the server's
problem. The article states the motivation as extending language servers
"with runtime components" to "overcome some of the limitations of static
analysis". The one thing I could not find stated in source is an explicit
design rationale beyond that; the isolation argument above is inference.

## How the others extend (context, not the subject)

The tsserver, JDT LS and rust-analyzer cells below come from the bird's
preliminary summary and the cited TypeScript wiki page. I did not re-verify
them against those projects' source; treat them as context.

| | Ruby LSP | tsserver | Eclipse JDT LS | rust-analyzer |
| --- | --- | --- | --- | --- |
| Discovery | Path convention: `ruby_lsp/**/addon.rb` on the gem load path and in the workspace | Listed by the project in `tsconfig.json` `compilerOptions.plugins` | OSGi extension points (`delegateCommandHandler`, `importers`, ...) read from installed bundles | None per library |
| Distribution | A gem (own, inside the library, or in the app) | An npm package | An OSGi bundle shipped with the server | Built in (proc-macro expansion only) |
| Process model | In-process by default; an add-on may spawn its own child | In-process, wrapping the language service | In-process (OSGi) | Proc-macros run in a separate proc-macro server process |
| Isolation | Per-add-on rescue at activation; request errors become error responses; no timeout found | Plugin wraps and can override; cannot change syntax or type checking | Bundle isolation, aimed at build tools and decompilers, not libraries | n/a |

## Shapes for `rheo lsp`

Where the mapping breaks: a Ruby add-on is code in the server's own language,
loaded into its process, handed its AST and index. A Typst package is Typst, and
`rheo lsp` is a Rust **proxy** that answers some requests itself and forwards
the rest to tinymist (`docs/lsp/architecture.md`). There is no AST and no index
inside rheo to hand an add-on, so "contribute a listener to the traversal" has
no counterpart. What rheo does own is the project (spine, labels, the resolved
package set) and the answers it chooses to compose into tinymist's. The
add-on surface should therefore be **answers about names and arguments**, not
hooks into analysis.

**Discovery: walk what the project imports, through rheo's resolver.** Two
candidates: Typst's own package cache, or rheo's resolver. rheo's is the right
one. `scan_project_package_imports` finds the specs a project imports and
`PackageIndex::resolved(import_paths, resolver)`
(`crates/core/src/packages/manifest.rs`) resolves each `@ns/name:version` to a
directory through the `[packages.<namespace>]` table (`repo`, `releases` or a
`path`), falling back to the built-in sources. That honours exactly what
`rheo compile` honours, so an add-on works for a `path`-sourced package edited
live, and for a package fetched from a git ref, and never for a package the
build would not actually use. Typst's cache alone would miss `path` and repo
sources, and would find packages the project does not import. Only
imported-and-resolved packages are consulted, which is also a trust boundary:
add-on data comes from a package the author already chose to run.
`PackageManifest::load` already reads `[tool.rheo]` (`min_version`, `html` and
`source.html` assets), so `[tool.rheo.lsp]` is one more subtable of a table rheo
owns and rookery's manifests already use. Resolution is triggered at `initialize`
and on `rheo.toml`/`typst.toml` changes (the "project reload" classification
already landed for watched files).

### (a) Declarative data

The package ships facts; rheo interprets them. Two sources:

- **Static**, in the manifest or a file it names: the argument values a function
  accepts, e.g. `[[tool.rheo.lsp.argument]]` entries giving a function, a
  parameter, and a closed list of values or a *kind* ("a note handle").
- **Dynamic**, as `#metadata` elements the package already emits at compile
  time, with a reserved label, which rheo reads by querying the compiled bundle.
  rheo already does this for vertebra metadata (`rheo-metadata`, the "metadata
  beacon"), so the transport exists.

Strengths: no new process, runtime or protocol; add-on data is inert, so it
cannot crash or stall the server; trivially a no-op when absent; it works in
the editors' offline moments; and the package author writes only Typst and TOML.
Weaknesses: it cannot compute; it is only as fresh as the last compile for
dynamic facts (a note defined a moment ago is invisible until the bundle
rebuilds); it expresses only the contribution kinds rheo defines (a closed
vocabulary, the cost of having no "listener" model); and "does the bundle
compile at all" is now on the critical path for dynamic completions, which is
precisely when a user is mid-edit and the buffer is broken. A last-good cache
is the mitigation.

### (b) External executable

The manifest names a command (`[tool.rheo.lsp] command = [...]`), rheo spawns
it and exchanges a small request/response protocol, as ruby-lsp-rails does. The
natural protocol is LSP-shaped JSON with `Content-Length` framing, which
`crates/cli/src/lsp/framing.rs` already speaks. Strengths: arbitrary logic, any
language, can inspect the project (a package could even run `typst query`
itself), and process isolation gives a hard failure boundary and a kill switch.
Weaknesses: this is arbitrary code execution at editor-open time from a package
the user may not have audited, which makes a trust prompt a hard requirement; it
needs a binary to exist on the machine (a real cost on this NixOS setup, where
the package would have to be built and on `PATH` through a devShell or flake,
and a Typst package is a source tree, not a build artifact); Windows and
platform matrices follow; and the protocol is a public surface rheo must
version. Ruby LSP can assume a Ruby runtime is already present because the
add-on *is* Ruby; a Typst package author has no such runtime.

### (c) WebAssembly

Typst itself loads wasm through `plugin()`, so a package already can ship a
`.wasm`. Strengths: sandboxed, portable, no binary distribution problem, no
trust prompt in the same sense, deterministic. Weaknesses: rheo would need to
embed a wasm runtime, which is a new dependency and a large one (this document
adds none); a wasm module executes *inside a Typst compile* by design, with no
view of editor state or the proxy's documents, so reusing the package's own
`plugin()` buys nothing for the editor, and a second, LSP-specific module needs
its own ABI, which is a new public surface of the same size as (b)'s protocol
without (b)'s flexibility. It is the right long-term answer to (b)'s trust
problem, not a first step.

### Comparison

| | (a) Declarative data | (b) External executable | (c) WebAssembly |
| --- | --- | --- | --- |
| Package author writes | TOML and `#metadata` | A program in any language | Rust/C/Zig to wasm |
| Rheo needs | Manifest reader, bundle query | Spawn, framing (exists), protocol | A wasm runtime (new dependency) |
| Arbitrary logic | No | Yes | Yes |
| Trust | Inert data | Runs code: needs consent | Sandboxed |
| Failure containment | Total (nothing runs) | Process boundary, kill | Sandbox, fuel limits |
| Freshness | Last compile | Live | Live |
| Zero add-ons | Identical | Identical | Identical |
| Cost to ship | Lowest | Medium | Highest |

The order follows cost and blast radius: (a) covers every rookery feature
below, (b) is for the day a package needs live computation, (c) is deferred.

## Worked example: rookery

The checkout at `/home/lox/code/_fcl/rookery` was read only. Two facts shape
this section. `#idea` (`core/0.1.0/src/idea.typ`) already emits a `#metadata`
element carrying `title`, `label`, `id`, `tags` and `body` for every note, and
anchors the note with a contentless `#figure(kind: "rheo-idea-anchor")` plus
`#label(id)`, so the title lives in data, not in the label. And the `todos`
package's own `typst.toml` already carries a `[tool.rheo]` table.

**Completing a note reference with its title shown. Shape (a), dynamic.**
Rookery would ship nothing new in logic: it would give the existing `#metadata`
payload a stable, documented shape and a reserved label (or the manifest would
name the existing one), plus a manifest entry saying "elements with this label
are completion candidates, display field `title`, insert field `label`".
`rheo lsp` queries the compiled bundle for those elements (as it already
queries it for labels) and offers one item per note whose label text is the
inserted text and whose title is the match text and detail. *Unverified:*
whether the existing `#metadata` at `idea.typ:333` is queryable as it stands (it
may need a label), which a spike should confirm before any bird is filed. This
unparks the substance of
`rh-reach-rookery-note-titles-for-completion-4a459a71` without making rheo
know rookery: the bird's content becomes rookery's manifest plus a generic
"labelled metadata as completion candidates" feature in rheo. That bird stays
parked; this is a note to whoever revisits it.

**Completing `#todo`'s `priority:`. Shape (a), static.** Declare the parameter
and its candidate values in the manifest. A finding to flag: `todo.typ` gives
`priority: none` as the default and has no `assert` on its domain; the header
example uses `priority: 1`, and the todos package supplies no closed list. The
closed list therefore has to be a package-author decision recorded in the
manifest (say `0` to `3`), not something rheo can extract, and rookery would be
documenting a convention it does not enforce.

**Completing `deps:`. Shape (a), dynamic.** `deps` takes an array of todo
names (`deps: ("fetch",)`), each resolving to a note. The manifest declares the
parameter's kind as "handle of a note carrying tag `todo`", and the same note
beacon, filtered by tag, supplies the candidates. This needs the manifest
vocabulary to express "string drawn from the set of beacons matching X",
which is the most structure any of the three examples asks of the schema.

**What none of (a) delivers:** validating arguments. Rookery checks `#todo`,
`#meeting`'s `on:` and the rest only with runtime `assert`s inside function
bodies, so an editor sees no error until the compile runs. A declarative
schema (`on:` is a `datetime`; `done:` is a date, not a bool) would permit
*diagnostics* too, but that duplicates rookery's own asserts and risks drifting
from them. The honest position: completion first, diagnostics only if the schema
can be generated from, or tested against, the asserts. If a package needs real
checking it is a (b) case.

## What to file

None of these have been created; the operator decides. All depend on this
document being accepted and on the proxy bird `rh-move-analyzer-in-cc599d8f`.

1. Spike: confirm rookery's existing `#metadata` is queryable from a compiled bundle, and that a last-good cache survives a broken buffer.
2. Specify `[tool.rheo.lsp]` schema v0 (argument values, candidate-set kinds, versioning key) as a doc in `docs/lsp/`.
3. Read `[tool.rheo.lsp]` in `PackageManifest` and expose it through `PackageIndex` (no consumer yet, no behaviour change).
4. Add a min `rheo` version and an `lsp-api` version key, skipping add-ons that mismatch with a log line.
5. Add an `AddonSet` in the proxy that is empty when no package declares anything, with a test that the response path is byte-identical when empty.
6. Offer static argument-value completions from a manifest declaration.
7. Offer completions from labelled `#metadata` elements in the bundle, with a title shown, behind a last-good cache.
8. Wrap every add-on contribution so a panic or error drops only that contribution and logs it (Ruby LSP's per-add-on isolation gap, fixed).
9. Re-resolve add-ons on `rheo.toml`/`typst.toml` change, reusing the project-reload classification.
10. Rookery (its own repo): publish and document the note beacon and the `[tool.rheo.lsp]` entries for `todos` and `core`.
11. Later, only if a package needs live computation: design the external-executable protocol and a trust prompt.
