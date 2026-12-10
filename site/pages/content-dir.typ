#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "content-dir")

= Content directory 

By default, Rheo will search your entire project directory for Typst documents.
You can, however, indicate a specific subdirectory that Rheo should use if you prefer. 
This can be helpful for structuring projects, as it allows you, for example, to keep a separate `drafts` folder that Rheo will not compile.

The default content directory is the same path as the Rheo project directory.
There is one exception.
If you set no `content_dir` and a `content/` folder at the project root holds every `.typ` file in the project, Rheo picks it up as the content directory automatically.
Handles are then relative to `content/`.
`rheo init` scaffolds exactly this layout.

If you specify a custom content directory, the `spine` globs and `[spine] prelude` operate _relative to the content directory_.
The `build_dir` and the `copy` globs stay relative to the project directory (see #link(<assets>)[assets]).

= Configuration
== `rheo.toml` 
A custom content directory can be specified at the top level of the `rheo.toml`.
The path is calculated relative to the project directory:

```toml
content_dir = "pages"
```


