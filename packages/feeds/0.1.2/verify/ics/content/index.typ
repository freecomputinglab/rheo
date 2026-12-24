// One calendar feed over a hand-written source: a Task, an Event, a weekly
// Event and a Group of a weekly Event and a Task, each carrying a JSCalendar
// `calendar`. ../../run.sh asserts the written file.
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
  (
    title: "Reading group",
    url: "https://ics.example.org/reading",
    updated: datetime(year: 2027, month: 1, day: 7),
    calendar: (
      "@type": "Event",
      start: "2027-03-01T18:00:00",
      duration: "PT1H30M",
      timeZone: "Europe/Lisbon",
      recurrenceRules: ((frequency: "weekly", byDay: ((day: "mo"),), until: "2027-06-28T18:00:00"),),
      recurrenceOverrides: ("2027-04-05T18:00:00": (excluded: true)),
    ),
  ),
  (
    title: "Course",
    url: "https://ics.example.org/course",
    updated: datetime(year: 2027, month: 1, day: 8),
    calendar: (
      "@type": "Group",
      uid: "course",
      title: "Course",
      entries: (
        (
          "@type": "Event",
          uid: "course/meeting",
          title: "Lecture",
          start: "2027-09-02T09:00:00",
          duration: "PT2H",
          recurrenceRules: ((frequency: "weekly", byDay: ((day: "th"),), count: 14),),
        ),
        ("@type": "Task", uid: "course/essay", title: "Essay", due: "2027-10-01T23:59:00"),
      ),
    ),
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

One calendar feed: two Tasks, three Events, one Group.
