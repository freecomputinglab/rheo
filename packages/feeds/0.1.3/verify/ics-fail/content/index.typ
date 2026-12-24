// A calendar feed that must fail to build; `case` picks the malformation.
// ../../run.sh asserts each failure carries the package's own message.
#import "@rheo/feeds:0.1.3": feed, configure

#let case = sys.inputs.at("case")

#let entry(title, calendar) = (
  title: title,
  url: "https://ics.example.org/" + title,
  updated: datetime(year: 2027, month: 1, day: 5),
  calendar: calendar,
)

#let one(calendar) = (cfg => (entry("one", calendar),),)

#let (sources, limit) = if case == "zoned-until" {
  (one((
    "@type": "Event",
    start: "2027-03-01T18:00:00",
    timeZone: "Europe/Lisbon",
    recurrenceRules: ((frequency: "weekly", until: "2027-06-01T23:59:59"),),
  )), none)
} else if case == "no-start" {
  (one(("@type": "Event", duration: "PT1H")), none)
} else if case == "ics-limit" {
  (one(("@type": "Task", due: "2027-03-04T00:00:00")), 3)
} else if case == "group-no-uid" {
  (one((
    "@type": "Group",
    uid: "g",
    entries: (("@type": "Task", title: "Essay", due: "2027-10-01T23:59:00"),),
  )), none)
} else if case == "duplicate-uid" {
  ((cfg => (
    entry("one", ("@type": "Task", uid: "same", due: "2027-03-04T00:00:00")),
    entry("two", ("@type": "Task", uid: "same", due: "2027-03-05T00:00:00")),
  ),), none)
} else {
  panic("ics-fail: unknown case " + repr(case))
}

#configure(feeds: (
  feed(
    path: "calendar.ics",
    title: "ICS Fail",
    base-url: "https://ics.example.org",
    sources: sources,
    format: "ics",
    content: none,
    limit: limit,
  ),
))

= ICS Fail
