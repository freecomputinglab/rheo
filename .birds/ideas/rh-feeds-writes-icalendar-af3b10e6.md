---
id: rh-feeds-writes-icalendar-af3b10e6
short-id: af3
title: Feeds writes iCalendar
created-at: 2026-12-24T10:08:45+01:00
priority: 3
labels:
- feat-feeds-calendar
deps: []
closed: true
closed-at: 2026-12-24T10:35:21+01:00
---
## Goal

`@rheo/feeds` gains a fourth format, `format: "ics"`, which writes an iCalendar file (RFC 5545) a calendar application can subscribe to. An entry gains an optional `calendar` field holding a JSCalendar object (RFC 8984, the JSON form of iCalendar); the `ics` serializer lowers each entry's `calendar` to a `VTODO` (for `@type: "Task"`) or `VEVENT` (for `@type: "Event"`). Atom, RSS and JSON ignore `calendar`. This bird cuts `feeds/0.1.2` and handles single, non-recurring objects; recurrence, `Group` and time zones are the bird "Feeds lowers JSCalendar recurrence, groups and zones".

Why in feeds: a calendar subscription is syndication like Atom, and it needs exactly what feeds already owns: one `configure(..)` call, a `path` per output, and the autodiscovery `<link>`s in `.rheo/head.html`. rheo keeps only ONE `.rheo/head.html` per build (`ControlAssets::extract` in `crates/core/src/transclude.rs` stores it in an `Option<String>`, so a second writer silently replaces the first), so a separate calendar package could not advertise its files beside feeds's. The first consumer is `@rookery` (`/home/lox/code/_tangled/fcl.ohrg.org/rookery`), whose `idea-source(kind: K, calendar: true)` attaches each note kind's JSCalendar `Task`/`Event` as `calendar`.

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo/packages`. Read `feeds/0.1.1/readme.md` (whole) and the "Comment style" rules in `/home/lox/code/_tangled/fcl.ohrg.org/rheo/CLAUDE.md` / `packages/CLAUDE.md` first.

## Facts (anchors run at filing, in `feeds/0.1.1/src/lib.typ`)

- 0.1.1 is released (`https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages/feeds-0.1.1/feeds-0.1.1.tar.gz` returns 200), so it is frozen. `packages/Justfile` has `bump PKG OLD NEW` (comment above it, around lines 87-104): it cuts `<pkg>/<new>/` from `<pkg>/<old>/`, rewrites the versions the package writes by hand, and PRINTS sibling pins rather than rewriting them. Read `just --list` and that comment before running it.
- `#let feed(` (around line 229): parameters `path, title, base-url, sources, author, subtitle, content: "html", limit, format: "atom"`. The format assert is `format == "atom" or format == "rss" or format == "json"` (around line 272); `format != "json" or content == none` (around line 292) is the pattern for a format that carries no content.
- `#let _normalize-entry(e, cfg)` (around line 427) reads known keys with `e.at(k, default: ..)`, ignores unknown keys, and returns `(id, title, url, page, select, published, updated, summary, categories, author)`. An entry with neither `published` nor `updated` returns `none` (around line 449). A new field needs a line here.
- `#let _serialize(cfg, entries: none)` (around line 1470) and `#let _feed-mime(cfg)` (around line 1480) dispatch on `cfg.format`; `rss`, `json-feed`, `atom` each take `(cfg, entries: none)` and resolve entries themselves when `entries` is `none` (see the first line of `#let rss(`, around line 1250). Each returns `none` when there is nothing to write, and `_mint-plan` then skips the file.
- `#let _esc-text(s)` (line 919) is XML escaping; iCalendar needs its own. `#let _rfc3339(d)` (around line 943) shows how the package formats a Typst datetime.
- Tests: `feeds/0.1.1/test/units.typ`, top-level `#assert.eq(..)`, run by `just test` (`typst compile --features html --root . --format pdf test/units.typ /dev/null`, then prints "units OK"). Panics are not testable there; the file's header comment lists panic paths as documentation. `verify/run.sh` builds fixture directories (`no-title`, `no-configure`, `override`) with `rheo compile <dir>` and asserts with `note "..."`; fixtures need rheo >= 0.6.0 on `PATH`.

## The lowering (RFC 8984 -> RFC 5545)

Input values are JSCalendar JSON: dates are STRINGS. `LocalDateTime` is `YYYY-MM-DDTHH:MM:SS`; `UTCDateTime` ends in `Z`.

| JSCalendar | iCalendar |
| --- | --- |
| `@type: "Task"` / `"Event"` | `BEGIN:VTODO` / `BEGIN:VEVENT`; any other `@type` fails the build naming the entry (Group arrives in the follow-up bird) |
| `uid` | `UID` (fallback: the entry's `id`) |
| `title` | `SUMMARY` (fallback: the entry's title as plain text) |
| `description` | `DESCRIPTION` (fallback: the entry's `summary`) |
| `start` | `DTSTART` |
| `due` (Task) | `DUE` |
| `duration` (Event) | `DURATION`, verbatim (both use ISO 8601 durations); omit `PT0S` |
| `showWithoutTime: true` | dates written `;VALUE=DATE:YYYYMMDD` |
| otherwise | floating `YYYYMMDDTHHMMSS`; a `Z` value stays UTC (`...Z`) |
| `priority` (0-9) | `PRIORITY`, omitted when 0 |
| `progress` (Task) | `STATUS`: needs-action, in-process, completed, cancelled -> `NEEDS-ACTION`, `IN-PROCESS`, `COMPLETED`, `CANCELLED`; `failed` -> `CANCELLED` |
| `status` (Event) | `STATUS`: confirmed, tentative, cancelled -> upper case |
| `keywords` (object name -> true) | one `CATEGORIES` line, names comma-joined (fallback: the entry's `categories`) |
| `locations` (object of `{name}`) | `LOCATION`, names joined with `, ` |
| `participants` (object id -> `{name, email?}`) | `ATTENDEE;CN=<name>:mailto:<email>` when `email` is present, else `ATTENDEE;CN=<name>:urn:x-feeds:<id>` |
| `created` / `updated` | `CREATED` / `LAST-MODIFIED` (UTC) |
| keys with a `:` (vendor properties) | dropped |

Envelope and rules: `BEGIN:VCALENDAR`, `VERSION:2.0`, `PRODID:-//rheo//feeds//EN`, `X-WR-CALNAME:<feed title>`, components, `END:VCALENDAR`. `DTSTAMP` is required on every component and Typst has no clock: use the entry's `updated` (as UTC, a date-only one at `T000000Z`), which RFC 5545 §3.8.7.2 permits for a calendar without `METHOD`. Add `URL:<entry url>`. Every line ends in CRLF. TEXT values escape `\` `;` `,` and newline as `\\` `\;` `\,` `\n`. Lines are folded at 75 OCTETS (UTF-8 bytes, not characters; never split a multi-byte character), continuation lines beginning with one space.

## Steps

1. From `packages/`, run `just bump feeds 0.1.1 0.1.2`. Repin anything it prints that lives inside `feeds/0.1.2/` (readme imports, the `emit` doc comment) to 0.1.2. Do not edit `feeds/0.1.1/`. All further edits are in `feeds/0.1.2/`.
2. `feed(..)`: accept `format: "ics"`, update the format assert's message, and add `format != "ics" or content == none` beside the JSON one, message saying a calendar carries no page content.
3. `_normalize-entry`: read `calendar` (default `none`); assert it is `none` or a dictionary whose `@type` is a string, naming the field like the other checks; add `calendar` to the returned dictionary.
4. Add `#let ics(cfg, entries: none)` (own header comment above it, in the style of `rss`/`json-feed`) implementing the table above, plus small helpers `_ics-text(s)`, `_ics-fold(line)`, `_ics-date(prop, value, date-only)`. Entries without `calendar` are skipped; return `none` when none remain.
5. Dispatch: `_serialize` calls `ics` for `"ics"`; `_feed-mime` returns `text/calendar`.
6. Tests in `test/units.typ`: a `feed(format: "ics", content: none, ..)` config builds; `ics(cfg, entries: (..))` with hand-written entries yields text starting `BEGIN:VCALENDAR\r\n` and ending `END:VCALENDAR\r\n`; a Task with `due: "2027-03-04T00:00:00", showWithoutTime: true` gives `DUE;VALUE=DATE:20270304`; an Event with `start: "2027-03-04T16:00:00", duration: "PT1H"` gives `DTSTART:20270304T160000` and `DURATION:PT1H`; a title `a, b; c` is escaped; a 100-character ASCII `SUMMARY` folds after 75 octets; an entry without `calendar` is absent; `DTSTAMP` equals the entry's `updated`. List the new panic paths (bad format/content pairing, malformed `calendar`, unknown `@type`) in the header comment.
7. Add a verify fixture `verify/ics/` (copy `verify/override/`'s shape: `rheo.toml` and `content/index.typ`) configuring one `format: "ics"` feed over a hand-written source of one Task and one Event, and a row in `verify/run.sh` asserting `ics/build/html/calendar.ics` exists, starts `BEGIN:VCALENDAR`, has one `BEGIN:VTODO` and one `BEGIN:VEVENT`, and that `index.html` carries `type="text/calendar"`. Record the row in `verify/EXPECTED.md`.
8. Readme: add `"ics"` to the feed-config `format` row, a `calendar` row to the entry table, and a section "Calendars" after "Three formats, and what does not transfer between them" giving the mapping table, the DTSTAMP rule, and that a subscription URL is usually offered as `webcal://`.

## Non-goals

- No `recurrenceRules`, `recurrenceOverrides`, `Group`, `timeZone` or `relatedTo` (the follow-up bird).
- No `VTIMEZONE`, no `METHOD`, no `VALARM`.
- Do not change Atom, RSS or JSON output for any input.

## Touches

Touches: feeds/0.1.2/ (new, via `just bump`), feeds/0.1.2/src/lib.typ, feeds/0.1.2/test/units.typ, feeds/0.1.2/verify/ics/, feeds/0.1.2/verify/run.sh, feeds/0.1.2/verify/EXPECTED.md, feeds/0.1.2/readme.md

## Verify

1. `cd feeds/0.1.2 && just test` prints "units OK".
2. With rheo >= 0.6.0 on `PATH`: `cd feeds/0.1.2 && just verify` reports no `FAIL:` line, and `just check` passes.
3. `cd packages && just check-versions` succeeds.
4. `bd status <this bird>` after alighting reports `retired`.