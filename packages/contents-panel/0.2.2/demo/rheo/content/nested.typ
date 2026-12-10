// Three levels, with the default `separator: heading`. Every level is a real
// tree level: the `===` rows below must appear, nested under the `==` they
// follow and numbered beneath it (1.1.1), since a reader cannot jump to an
// entry that is not listed.
#set document(title: "Nested demo")
#import "@rheo/contents-panel:0.2.2": contents

#show: contents

// A centred 42rem column, the way a real site sets one. `reserve:` pads `body`
// on the panel's side, and the script seats the box beside that padding, so
// column and box are one group centred in the viewport. `check.sh` measures it.
#html.elem("style", "body { max-width: 42rem; margin: 0 auto; }")

= First

Filler under the first top-level section, long enough that the section
occupies a band of the page rather than a line of it.

== One point one

Filler beneath a second-level heading.

=== One point one point one

A THIRD-level heading. With the earlier behaviour, which kept only the two
shallowest depths a page used, this row vanished from the box with no error
anywhere — the section was unreachable from the contents and nothing said so.

=== One point one point two

A second third-level heading, so the nesting is visible as a run rather
than as a single row that could be a coincidence.

== One point two

Back up to the second level, which must reset the numbering beneath it.

= Second

A second top-level section, so the top level advances and everything below it
starts again.

== Two point one

Filler beneath it.

=== Two point one point one

And a third level under the second top-level section.
