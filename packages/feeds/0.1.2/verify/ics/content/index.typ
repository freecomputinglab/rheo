// One calendar feed over a hand-written source: a Task and an Event, each
// carrying a JSCalendar `calendar`. ../../run.sh asserts the written file.
#import "@rheo/feeds:0.1.2": feed, configure

#let source(cfg) = (
  (
    title: "File the report",
    url: "https://ics.example.org/report",
    updated: datetime(year: 2027, month: 1, day: 5),
    calendar: ("@type": "Task", due: "2027-03-04T00:00:00", showWithoutTime: true),
  ),
  (
    title: "Talk",
    url: "https://ics.example.org/talk",
    updated: datetime(year: 2027, month: 1, day: 6),
    calendar: ("@type": "Event", start: "2027-03-04T16:00:00", duration: "PT1H"),
  ),
)

#configure(feeds: (
  feed(
    path: "calendar.ics",
    title: "ICS Demo",
    base-url: "https://ics.example.org",
    sources: (source,),
    content: none,
    format: "ics",
  ),
))

= ICS Demo

One calendar feed, one Task and one Event.
