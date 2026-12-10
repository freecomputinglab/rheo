#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "beacons")

= Using beacons

Marrow runs inside the same Typst compile as every ordinary vertebra, but it runs before any of their HTML exists.
This is a problem if you want to interpolate a page's _compiled_ content into some asset that you program using marrow, such as an Atom entry's `<content>` or a search index's stored body.
Rheo therefore allows you to specify a placeholder element called a *beacon*, which is resolved only once every ordinary page has actually compiled in a post-compilation pass:

```typ
<rheo-content page="notes/etal.html" select="main" as="escaped"/>
```

The `page` attribute is required, and names another page's compiled output path relative to the format's build directory.
Write `notes/etal.html`, not `notes/etal.typ`.
The `select` attribute is optional, and picks the region of that page to pull in: a bare tag name (`main`, `article`) or a leading-dot class (`.rheo-content`).
Left out, the first match wins in this order: the page's `<main>` element, else the first element with the `rheo-content` class, else the first element with the `rheo-feed-content` class, else the whole `<body>`.#footnote[The `rheo-feed-content` step is a compatibility alias for templates written for Rheo's retired Rust feed generator. Prefer `rheo-content` in new work. #link(<atom-feeds>)[Feeds] tells the story in full.]
The `as` attribute is optional, and chooses how the selected HTML lands in your asset text.
`escaped` is the default and entity-escapes `&`, `<` and `>`, which suits an Atom `<content type="html">`.
`raw` inserts the HTML verbatim, which suits `<content type="xhtml">`.
`json` escapes it as the body of a JSON string, which suits a JSON Feed's `content_html`.
A placeholder written inside a JSON string may backslash-escape its own attribute quotes, and Rheo unescapes them.

The placeholder is replaced by the inner HTML of the selected element.
Relative links inside it are not rewritten, so a nested page's `../x.html` link will be wrong in an absolute-URL context like a feed.
A placeholder only resolves inside assets that marrow mints, never in an ordinary page's own body.
A malformed placeholder is a build error naming the asset: either the `page` attribute is missing, or a `>` character appears inside an attribute value.


You can specify a beacon in marrow like so:

```typ
#asset(
  "excerpt.xml",
  "<entry><body><rheo-content page=\"notes/etal.html\"/></body></entry>",
)
```
