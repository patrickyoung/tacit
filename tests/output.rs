//! What a view draws and an export prints. Each is a pure function of an artifact, so it is
//! tested like the reducer: a structure goes in and what comes out is read. No model is asked
//! anywhere here.
use std::collections::BTreeMap;
use tacit::artifact::{self, Artifact, Link, Node, Op, Question};
use tacit::expert::cause::CAUSE;
use tacit::expert::decision::DECISION;
use tacit::expert::increment::INCREMENT;
use tacit::expert::okrs::OKRS;
use tacit::expert::planner::PLANNER;
use tacit::expert::process::DESIGNER;
use tacit::expert::risks::RISKS;
use tacit::expert::swot::SWOT;
use tacit::expert::writer::WRITER;
use tacit::expert::{self, Axis, Cell, Expert, Family, Grid, View, day};
use tacit::knowledge::{Library, Note};
use tacit::output::{
    self, Arrow, Flow, Format, Place, Tick, Tile, csv, graph, markdown, table, ticks, timeline,
};

fn node(id: &str, kind: &str, label: &str, parent: Option<&str>, cites: &[u64]) -> Node {
    Node {
        id: id.into(),
        kind: kind.into(),
        label: label.into(),
        parent: parent.map(Into::into),
        cites: cites.to_vec(),
        ..Default::default()
    }
}
fn add(id: &str, kind: &str, label: &str, parent: Option<&str>, cites: &[u64]) -> Op {
    Op::Add(node(id, kind, label, parent, cites))
}
/// A node added holding these attributes.
fn with(pairs: &[(&str, &str)], node: Node) -> Op {
    let pair = |(key, value): &(&str, &str)| (key.to_string(), value.to_string());
    Op::Add(Node {
        attrs: pairs.iter().map(pair).collect::<BTreeMap<_, _>>(),
        ..node
    })
}
/// A node added with text under its name.
fn saying(body: &str, node: Node) -> Op {
    Op::Add(Node {
        body: body.into(),
        ..node
    })
}
/// A task that stands alone, named as its id is.
fn task(id: &str, pairs: &[(&str, &str)]) -> Op {
    with(pairs, node(id, "task", id, None, &[1]))
}
fn link(from: &str, to: &str, kind: &str, label: &str) -> Op {
    Op::Link(Link {
        from: from.into(),
        to: to.into(),
        kind: kind.into(),
        label: label.into(),
    })
}
fn depends(from: &str, to: &str) -> Op {
    link(from, to, "depends_on", "")
}
fn ask(id: &str, about: &[&str], text: &str, cites: &[u64]) -> Op {
    Op::Ask(Question {
        id: id.into(),
        about: about.iter().map(|id| id.to_string()).collect(),
        text: text.into(),
        cites: cites.to_vec(),
        follows: vec![],
    })
}
fn title(title: &str) -> Op {
    Op::Title {
        title: title.into(),
    }
}
fn fresh() -> Artifact {
    Artifact {
        expert: "planner".into(),
        ..Default::default()
    }
}
/// A plan made of these edits, whatever the planner would say of them.
fn made(ops: &[Op]) -> Artifact {
    artifact::replay(&fresh(), ops).unwrap()
}
fn on(date: &str) -> i64 {
    day::of(date).unwrap()
}

/// A small plan with something of everything: two goals, a risk, three tasks of which one
/// spans days, one names a day and one names none, a dependency and three questions.
fn plan() -> Artifact {
    let (meetings, hosting) = (Some("fewer-meetings"), Some("hosting"));
    made(&[
        title("Giving the week back"),
        saying(
            "Meetings take more of the week than they give back.",
            node(
                "fewer-meetings",
                "goal",
                "Give meeting time back to the work",
                None,
                &[1, 7],
            ),
        ),
        with(
            &[("owner", "Dana"), ("due", "2026-11-20")],
            node(
                "one-owner",
                "task",
                "Name one owner for each decision",
                meetings,
                &[2, 4],
            ),
        ),
        with(
            &[("start", "2026-11-23"), ("due", "2026-12-04")],
            node(
                "gather-input",
                "task",
                "Collect updates and input before each meeting",
                meetings,
                &[6, 8],
            ),
        ),
        add(
            "left-out",
            "risk",
            "People feel left out when fewer are invited",
            meetings,
            &[3, 5],
        ),
        add(
            "hosting",
            "goal",
            "Bring hosting costs back down",
            None,
            &[9],
        ),
        with(
            &[("owner", "Sam"), ("effort", "2 days")],
            node(
                "audit-servers",
                "task",
                "Audit unused servers",
                hosting,
                &[10],
            ),
        ),
        link(
            "gather-input",
            "one-owner",
            "depends_on",
            "Owners named first",
        ),
        ask(
            "audit-when",
            &["audit-servers"],
            "By when should the unused servers be audited?",
            &[10],
        ),
        ask(
            "who-collects",
            &["gather-input"],
            "Who collects the updates before each meeting?",
            &[6],
        ),
        ask(
            "hybrid-days",
            &["fewer-meetings"],
            "Do hybrid days change how the team should meet?",
            &[12],
        ),
    ])
}
/// The planner's view of a name.
fn view(name: &str) -> &'static View {
    let named = PLANNER.views.iter().find(|view| view.name == name);
    named.unwrap_or_else(|| panic!("the planner has no view {name}"))
}
/// A plan on the axis the planner binds: tasks and milestones from start to due, with what
/// each depends on.
fn dated(plan: &Artifact) -> output::Timeline<'_> {
    timeline(plan, &["task", "milestone"], "start", "due", "depends_on")
}
fn places<'a>(timeline: &'a output::Timeline) -> Vec<(&'a str, Place<'a>)> {
    let place = |row: &'a output::Dated| (row.node.id.as_str(), row.place.clone());
    timeline.rows.iter().map(place).collect()
}
fn apart(why: &str) -> Place<'static> {
    Place::Apart(why.into())
}
fn labels(ticks: &[Tick]) -> Vec<&str> {
    ticks.iter().map(|tick| tick.label.as_str()).collect()
}

#[test]
fn a_name_reads_as_words() {
    assert_eq!(output::words("depends_on"), "depends on");
    assert_eq!(output::titled("depends_on"), "Depends on");
    assert_eq!(output::titled("task"), "Task");
    assert_eq!(output::titled(""), "");
}

#[test]
fn a_table_holds_a_row_for_each_node_of_its_kinds_in_reading_order() {
    let plan = plan();
    let table = table(&plan, &["task"], &["owner", "start", "due", "effort"]);
    let rows = table.rows.iter().map(|row| {
        let under = row.under.map(|under| under.id.clone());
        (row.node.id.clone(), under, row.values.clone())
    });
    let rows: Vec<_> = rows.collect();
    let meetings = Some("fewer-meetings".to_string());
    assert_eq!(
        rows,
        [
            (
                "one-owner".to_string(),
                meetings.clone(),
                vec![Some("Dana"), None, Some("2026-11-20"), None]
            ),
            (
                "gather-input".to_string(),
                meetings,
                vec![None, Some("2026-11-23"), Some("2026-12-04"), None]
            ),
            (
                "audit-servers".to_string(),
                Some("hosting".to_string()),
                vec![Some("Sam"), None, None, Some("2 days")]
            ),
        ]
    );
    assert_eq!(
        table.heads(),
        ["Task", "Under", "Owner", "Start", "Due", "Effort"]
    );
    let goal = "Give meeting time back to the work";
    assert_eq!(
        table.lines(),
        [
            vec![
                "Name one owner for each decision",
                goal,
                "Dana",
                "",
                "2026-11-20",
                ""
            ],
            vec![
                "Collect updates and input before each meeting",
                goal,
                "",
                "2026-11-23",
                "2026-12-04",
                ""
            ],
            vec![
                "Audit unused servers",
                "Bring hosting costs back down",
                "Sam",
                "",
                "",
                "2 days"
            ],
        ]
    );
}

#[test]
fn a_table_of_several_kinds_says_which_each_row_is() {
    let plan = made(&[
        add("ship", "task", "Ship it", None, &[1]),
        with(
            &[("due", "2026-12-04")],
            node("live", "milestone", "Live", None, &[1]),
        ),
        add("why", "goal", "Not a row", None, &[1]),
    ]);
    let table = table(&plan, &["task", "milestone"], &["due"]);
    assert_eq!(table.heads(), ["Kind", "Item", "Under", "Due"]);
    assert_eq!(
        table.lines(),
        [
            vec!["Task", "Ship it", "", ""],
            vec!["Milestone", "Live", "", "2026-12-04"]
        ]
    );
}

#[test]
fn a_timeline_places_what_holds_days_and_lists_the_rest_apart_with_the_reason() {
    let plan = made(&[
        task("spans", &[("start", "2026-11-23"), ("due", "2026-12-04")]),
        task("ends", &[("due", "2026-11-20")]),
        task("begins", &[("start", "2026-12-07")]),
        task("one-day", &[("start", "2026-12-01"), ("due", "2026-12-01")]),
        task("undated", &[("owner", "Dana")]),
        task("unread", &[("due", "next Friday")]),
        task("unread-start", &[("start", "soon"), ("due", "2026-12-01")]),
        task(
            "backwards",
            &[("start", "2026-12-10"), ("due", "2026-12-01")],
        ),
        add("why", "goal", "Not a row", None, &[1]),
    ]);
    let timeline = dated(&plan);
    assert_eq!(
        places(&timeline),
        [
            ("spans", Place::Bar(on("2026-11-23"), on("2026-12-04"))),
            ("ends", Place::Mark(on("2026-11-20"), "due")),
            ("begins", Place::Mark(on("2026-12-07"), "start")),
            ("one-day", Place::Bar(on("2026-12-01"), on("2026-12-01"))),
            ("undated", apart("No dates")),
            ("unread", apart("due “next Friday” is not a day")),
            ("unread-start", apart("start “soon” is not a day")),
            (
                "backwards",
                apart("start 10 Dec 2026 is after due 1 Dec 2026")
            ),
        ]
    );
    // The axis runs from the first day anything is placed on through the last.
    assert_eq!(timeline.span(), Some((on("2026-11-20"), on("2026-12-07"))));
    assert_eq!(Place::Bar(3, 9).days(), Some((3, 9)));
    assert_eq!(Place::Mark(5, "due").days(), Some((5, 5)));
    assert_eq!(apart("No dates").days(), None);
}

#[test]
fn an_arrow_runs_from_what_is_waited_for_to_what_waits() {
    let plan = made(&[
        task("design", &[("start", "2026-11-16"), ("due", "2026-11-20")]),
        task("build", &[("start", "2026-11-23"), ("due", "2026-12-04")]),
        // It begins on the day the design is over: that is not too early.
        task("docs", &[("start", "2026-11-20"), ("due", "2026-11-27")]),
        // It begins while the build still runs.
        task("tests", &[("start", "2026-11-30")]),
        task("launch", &[]),
        add("why", "goal", "Why", None, &[1]),
        add("how", "goal", "How", None, &[1]),
        depends("build", "design"),
        depends("docs", "design"),
        depends("tests", "build"),
        // One end is not on the axis: a task with no dates, and a goal, which is no row.
        depends("launch", "build"),
        depends("build", "why"),
        // Neither end is a row here: not this view's to show.
        depends("how", "why"),
        // Another kind of link is not drawn.
        link("docs", "build", "informs", ""),
    ]);
    let timeline = dated(&plan);
    let arrow = |from, to, early| Arrow { from, to, early };
    assert_eq!(
        timeline.arrows,
        [arrow(0, 1, false), arrow(0, 2, false), arrow(1, 3, true)]
    );
    let end = |link: &&Link| (link.from.clone(), link.to.clone());
    let loose: Vec<_> = timeline.loose.iter().map(end).collect();
    assert_eq!(
        loose,
        [
            ("launch".to_string(), "build".to_string()),
            ("build".to_string(), "why".to_string())
        ]
    );
}

#[test]
fn a_timeline_prints_every_row_with_its_days_and_what_it_waits_for() {
    let plan = plan();
    let timeline = dated(&plan);
    assert_eq!(
        places(&timeline),
        [
            ("one-owner", Place::Mark(on("2026-11-20"), "due")),
            (
                "gather-input",
                Place::Bar(on("2026-11-23"), on("2026-12-04"))
            ),
            ("audit-servers", apart("No dates")),
        ]
    );
    let waited = Arrow {
        from: 0,
        to: 1,
        early: false,
    };
    assert_eq!(timeline.arrows, [waited]);
    assert!(timeline.loose.is_empty());
    assert_eq!(
        timeline.heads(),
        ["Kind", "Item", "Under", "Start", "Due", "Depends on"]
    );
    let goal = "Give meeting time back to the work";
    let owner = "Name one owner for each decision";
    assert_eq!(
        timeline.lines(&plan),
        [
            vec!["Task", owner, goal, "", "2026-11-20", ""],
            vec![
                "Task",
                "Collect updates and input before each meeting",
                goal,
                "2026-11-23",
                "2026-12-04",
                owner
            ],
            vec![
                "Task",
                "Audit unused servers",
                "Bring hosting costs back down",
                "",
                "",
                ""
            ],
        ]
    );
    // A row that waits for several names each.
    let plan = made(&[
        task("a", &[]),
        task("b", &[]),
        task("c", &[]),
        depends("c", "a"),
        depends("c", "b"),
    ]);
    assert_eq!(
        dated(&plan).lines(&plan)[2],
        ["Task", "c", "", "", "", "a; b"]
    );
}

#[test]
fn an_axis_is_ruled_in_days_while_they_fit() {
    let days = ticks(on("2026-11-28"), on("2026-12-02"), 8);
    assert_eq!(
        labels(&days),
        ["28 Nov", "29 Nov", "30 Nov", "1 Dec", "2 Dec"]
    );
    assert_eq!(days[0].day, on("2026-11-28"));
    assert_eq!(days[4].day, on("2026-12-02"));
    // As many days as there may be lines are still days.
    assert_eq!(ticks(on("2026-11-13"), on("2026-11-20"), 8).len(), 8);
    assert_eq!(
        labels(&ticks(on("2026-11-13"), on("2026-11-13"), 8)),
        ["13 Nov"]
    );
    // No axis, and no room for a line.
    assert_eq!(ticks(on("2026-11-13"), on("2026-11-12"), 8), []);
    assert_eq!(ticks(on("2026-11-13"), on("2026-11-20"), 0), []);
}

#[test]
fn a_longer_axis_is_ruled_in_weeks_that_begin_on_monday() {
    // Six weeks from a Friday.
    let weeks = ticks(on("2026-11-13"), on("2026-12-24"), 8);
    assert_eq!(
        labels(&weeks),
        ["16 Nov", "23 Nov", "30 Nov", "7 Dec", "14 Dec", "21 Dec"]
    );
    for week in &weeks {
        assert_eq!(day::weekday(week.day), "Monday");
    }
    // An axis that begins on a Monday is ruled from its first day.
    let weeks = ticks(on("2026-11-16"), on("2026-12-06"), 3);
    assert_eq!(labels(&weeks), ["16 Nov", "23 Nov", "30 Nov"]);
    // The year turns without being said: the rows say it.
    let weeks = ticks(on("2026-12-21"), on("2027-01-10"), 3);
    assert_eq!(labels(&weeks), ["21 Dec", "28 Dec", "4 Jan"]);
}

#[test]
fn a_long_axis_is_ruled_in_months_quarters_or_years() {
    let line = |tick: &Tick| (day::iso(tick.day), tick.label.clone());
    let lines = |ticks: Vec<Tick>| ticks.iter().map(line).collect::<Vec<_>>();
    let expected = |lines: &[(&str, &str)]| {
        let line = |(day, label): &(&str, &str)| (day.to_string(), label.to_string());
        lines.iter().map(line).collect::<Vec<_>>()
    };
    // A month's line stands on its first day. The year is said where the axis begins and
    // where a year does.
    assert_eq!(
        lines(ticks(on("2026-11-13"), on("2027-04-10"), 8)),
        expected(&[
            ("2026-12-01", "Dec 2026"),
            ("2027-01-01", "Jan 2027"),
            ("2027-02-01", "Feb"),
            ("2027-03-01", "Mar"),
            ("2027-04-01", "Apr"),
        ])
    );
    // An axis that begins with a month is ruled from its first day.
    assert_eq!(
        lines(ticks(on("2026-11-01"), on("2027-01-31"), 3)),
        expected(&[
            ("2026-11-01", "Nov 2026"),
            ("2026-12-01", "Dec"),
            ("2027-01-01", "Jan 2027"),
        ])
    );
    // Quarters begin in January, April, July and October.
    assert_eq!(
        lines(ticks(on("2026-11-13"), on("2028-06-30"), 8)),
        expected(&[
            ("2027-01-01", "Jan 2027"),
            ("2027-04-01", "Apr"),
            ("2027-07-01", "Jul"),
            ("2027-10-01", "Oct"),
            ("2028-01-01", "Jan 2028"),
            ("2028-04-01", "Apr"),
        ])
    );
    assert_eq!(
        lines(ticks(on("2026-11-13"), on("2031-03-01"), 8)),
        expected(&[
            ("2027-01-01", "2027"),
            ("2028-01-01", "2028"),
            ("2029-01-01", "2029"),
            ("2030-01-01", "2030"),
            ("2031-01-01", "2031"),
        ])
    );
    // Years by fives stand on the years a five divides.
    assert_eq!(
        lines(ticks(on("2026-11-13"), on("2040-01-01"), 4)),
        expected(&[
            ("2030-01-01", "2030"),
            ("2035-01-01", "2035"),
            ("2040-01-01", "2040"),
        ])
    );
    // Whatever the room, there are never more lines than asked for.
    let (first, last) = (on("2026-11-13"), on("2033-02-14"));
    for most in 1..40 {
        let ticks = ticks(first, last, most);
        assert!(!ticks.is_empty() && ticks.len() <= most, "{most}");
        let within = |tick: &Tick| first <= tick.day && tick.day <= last;
        assert!(ticks.iter().all(within), "{most}");
    }
}

#[test]
fn an_axis_with_no_line_of_its_own_is_named_by_its_first_day() {
    // Tuesday to Saturday: too many days for the room, and no Monday among them.
    let lone = ticks(on("2026-11-17"), on("2026-11-21"), 3);
    assert_eq!(labels(&lone), ["17 Nov"]);
    assert_eq!(lone[0].day, on("2026-11-17"));
    // Four weeks inside one month: too many Mondays, and no month begins among them.
    let lone = ticks(on("2026-11-02"), on("2026-11-29"), 2);
    assert_eq!(labels(&lone), ["2 Nov"]);
}

#[test]
fn markdown_prints_the_tree_with_what_each_node_holds() {
    let expected = "\
# Giving the week back

## Open questions

- By when should the unused servers be audited? (Audit unused servers)
- Who collects the updates before each meeting? (Collect updates and input before each meeting)
- Do hybrid days change how the team should meet? (Give meeting time back to the work)

## Work breakdown

- **Goal:** Give meeting time back to the work

  Meetings take more of the week than they give back.

  - **Task:** Name one owner for each decision · owner Dana · due 2026-11-20
  - **Task:** Collect updates and input before each meeting · start 2026-11-23 · due 2026-12-04 · depends on Name one owner for each decision (Owners named first)
  - **Risk:** People feel left out when fewer are invited
- **Goal:** Bring hosting costs back down
  - **Task:** Audit unused servers · owner Sam · effort 2 days
";
    assert_eq!(
        markdown(&PLANNER, &plan(), "Work breakdown", None),
        expected
    );
}

#[test]
fn markdown_says_what_nobody_said() {
    let plan = made(&[
        add("why", "goal", "Ship it", None, &[]),
        // A phase is a grouping of the planner's own: it need not rest on anything said.
        add("first", "phase", "The first month", Some("why"), &[]),
        add("draft", "task", "Draft it", Some("first"), &[4]),
        // What the user decided is theirs, whether or not anything said backs it.
        add("sign", "task", "Sign it off", Some("first"), &[]),
        Op::Keep {
            id: "sign".into(),
            parts: Default::default(),
        },
        ask("whole", &[], "Is there a budget?", &[2]),
        ask("two", &["why", "draft"], "Which comes first?", &[4]),
    ]);
    let expected = "\
# Plan

## Open questions

- Is there a budget?
- Which comes first? (Ship it · Draft it)

## Work breakdown

- **Goal:** Ship it · *assumed*
  - **Phase:** The first month
    - **Task:** Draft it
    - **Task:** Sign it off
";
    assert_eq!(markdown(&PLANNER, &plan, "Work breakdown", None), expected);
}

#[test]
fn markdown_shows_what_was_written_and_reads_none_of_it_as_markup() {
    let body = "# Not a heading\n- not a list\n+ nor this\n> nor a quote\n1. nor numbered\n\
                2) either way\n---\n|---|---|\n===\n* a star\n2026 was long\n\n\n  A second paragraph.";
    let plan = made(&[
        title("Launch *the* plan #"),
        saying(
            body,
            node(
                "ship",
                "goal",
                "Ship [v2] with snake_case & <b>bold</b> _now_",
                None,
                &[1],
            ),
        ),
        with(
            &[("owner", "A*B at AT&amp;T")],
            node(
                "paths",
                "task",
                r"Move C:\temp to `tmp` ~soon~",
                Some("ship"),
                &[],
            ),
        ),
        ask("first", &[], "1. Who signs off?", &[1]),
        ask("both", &["ship", "paths"], "# of people?", &[1]),
    ]);
    let expected = r"# Launch \*the\* plan \#

## Open questions

- 1\. Who signs off?
- \# of people? (Ship \[v2\] with snake_case & \<b>bold\</b> \_now\_ · Move C:\\temp to \`tmp\` \~soon\~)

## Work breakdown

- **Goal:** Ship \[v2\] with snake_case & \<b>bold\</b> \_now\_

  \# Not a heading
  \- not a list
  \+ nor this
  \> nor a quote
  1\. nor numbered
  2\) either way
  \---
  \|---|---|
  \===
  \* a star
  2026 was long

  A second paragraph.

  - **Task:** Move C:\\temp to \`tmp\` \~soon\~ · owner A\*B at AT\&amp;T · *assumed*
";
    assert_eq!(markdown(&PLANNER, &plan, "Work breakdown", None), expected);
}

#[test]
fn csv_quotes_what_would_break_a_row() {
    let row = |fields: &[&str]| fields.iter().map(|field| field.to_string()).collect();
    let heads: Vec<String> = row(&["Task", "Note"]);
    let lines: Vec<Vec<String>> = vec![
        row(&["Plain", ""]),
        row(&["Has, a comma", "Says \"hi\""]),
        row(&["Two\nlines", "=SUM(A1)"]),
    ];
    assert_eq!(
        csv(&heads, &lines),
        "Task,Note\r\nPlain,\r\n\"Has, a comma\",\"Says \"\"hi\"\"\"\r\n\"Two\nlines\",=SUM(A1)\r\n"
    );
    assert_eq!(csv(&heads, &[]), "Task,Note\r\n");
}

#[test]
fn a_view_is_saved_as_its_family_prints() {
    let plan = plan();
    let saved = |name: &str| output::print(&PLANNER, &plan, view(name), None);
    assert_eq!(
        saved("Work breakdown"),
        markdown(&PLANNER, &plan, "Work breakdown", None)
    );
    assert_eq!(
        saved("Tasks"),
        "Task,Under,Owner,Start,Due,Effort\r\n\
         Name one owner for each decision,Give meeting time back to the work,Dana,,2026-11-20,\r\n\
         Collect updates and input before each meeting,Give meeting time back to the work,,2026-11-23,2026-12-04,\r\n\
         Audit unused servers,Bring hosting costs back down,Sam,,,2 days\r\n"
    );
    assert_eq!(
        saved("Timeline"),
        "Kind,Item,Under,Start,Due,Depends on\r\n\
         Task,Name one owner for each decision,Give meeting time back to the work,,2026-11-20,\r\n\
         Task,Collect updates and input before each meeting,Give meeting time back to the work,2026-11-23,2026-12-04,Name one owner for each decision\r\n\
         Task,Audit unused servers,Bring hosting costs back down,,,\r\n"
    );
    assert_eq!(
        saved("Risks"),
        "Risk,Under,Likelihood,Impact,Owner\r\n\
         People feel left out when fewer are invited,Give meeting time back to the work,,,\r\n"
    );
    // Markdown prints the tree, CSV prints a table.
    let format = |name: &str| Format::of(&view(name).family);
    assert_eq!(format("Work breakdown"), Format::Markdown);
    assert_eq!(format("Tasks"), Format::Csv);
    assert_eq!(format("Timeline"), Format::Csv);
    assert_eq!(Format::of(&Family::Outline).name(), "Markdown");
    assert_eq!(Format::Markdown.extension(), "md");
    assert_eq!(
        (Format::Csv.name(), Format::Csv.extension()),
        ("CSV", "csv")
    );
}

#[test]
fn any_valid_structure_is_drawn_whatever_method_made_it() {
    // Nothing is made yet.
    let blank = fresh();
    assert_eq!(
        markdown(&PLANNER, &blank, "Work breakdown", None),
        "# Plan\n"
    );
    assert!(table(&blank, &["task"], &["owner"]).rows.is_empty());
    assert!(dated(&blank).rows.is_empty());
    assert_eq!(dated(&blank).span(), None);
    for view in PLANNER.views {
        output::print(&PLANNER, &blank, view, None);
    }
    // Words no planner defines, as an older method or a later one might have left them.
    let plan = made(&[
        with(
            &[("colour", "red"), ("due", "someday")],
            node("epic", "epic", "A big thing", None, &[]),
        ),
        with(
            &[("zeta", "1"), ("owner", "Dana"), ("alpha", "2")],
            node("chore", "task", "A chore", Some("epic"), &[3]),
        ),
        link("chore", "epic", "blocks", ""),
    ]);
    // What the method names comes first, in its order. The rest follows as it is held.
    let expected = "\
# Plan

## Work breakdown

- **Epic:** A big thing · colour red · due someday · *assumed*
  - **Task:** A chore · owner Dana · alpha 2 · zeta 1 · blocks A big thing
";
    assert_eq!(markdown(&PLANNER, &plan, "Work breakdown", None), expected);
    let table = table(&plan, &["epic", "task"], &["colour", "owner"]);
    assert_eq!(
        table.lines(),
        [
            vec!["Epic", "A big thing", "", "red", ""],
            vec!["Task", "A chore", "A big thing", "", "Dana"]
        ]
    );
    let timeline = timeline(&plan, &["epic"], "start", "due", "blocks");
    assert_eq!(
        places(&timeline),
        [("epic", apart("due “someday” is not a day"))]
    );
    assert_eq!(timeline.span(), None);
    assert!(timeline.arrows.is_empty());
    assert_eq!(timeline.loose.len(), 1);
    for view in PLANNER.views {
        output::print(&PLANNER, &plan, view, None);
    }
}

/// A note the user keeps, under the id it is filed by.
fn filed(id: &str, title: &str) -> Note {
    Note {
        id: id.into(),
        title: title.into(),
        topic: "Retail".into(),
        ..Note::default()
    }
}

#[test]
fn markdown_names_the_note_an_item_follows() {
    let follower = |id: &str, label: &str, cites: &[u64], follows: &[&str]| {
        Op::Add(Node {
            follows: follows.iter().map(|note| note.to_string()).collect(),
            ..node(id, "task", label, Some("open"), cites)
        })
    };
    let plan = made(&[
        add("open", "goal", "Open the shop", None, &[1]),
        follower("insure", "Take out insurance", &[], &["k4d1aa"]),
        follower("lease", "Sign the lease", &[2], &["k4d1aa", "k9e0b2"]),
        follower("till", "Set up a till", &[], &["gone", "k9e0b2"]),
        follower("alarm", "Fit an alarm", &[], &["gone"]),
        follower("paint", "Paint the front", &[], &[]),
    ]);
    let notes = Library::of(vec![
        filed("k4d1aa", "Shop opening checklist"),
        filed("k9e0b2", "Lease *terms*"),
    ]);
    // A note is named as the user filed it, also beside what was said; one they no longer
    // keep is not named; and what follows a note is not something the expert assumed.
    assert_eq!(
        markdown(&PLANNER, &plan, "Work breakdown", Some(&notes)),
        concat!(
            "# Plan\n\n## Work breakdown\n\n",
            "- **Goal:** Open the shop\n",
            "  - **Task:** Take out insurance · *follows “Shop opening checklist”*\n",
            "  - **Task:** Sign the lease · *follows “Shop opening checklist”, “Lease \\*terms\\*”*\n",
            "  - **Task:** Set up a till · *follows “Lease \\*terms\\*”*\n",
            "  - **Task:** Fit an alarm · *follows a note*\n",
            "  - **Task:** Paint the front · *assumed*\n",
        )
    );
    // Without the notes at hand it still says that a note is followed.
    let bare = markdown(&PLANNER, &plan, "Work breakdown", None);
    assert_eq!(bare.matches(" · *follows a note*\n").count(), 4, "{bare}");
    assert_eq!(bare.matches("*assumed*").count(), 1, "{bare}");
    assert!(!bare.contains('“'), "{bare}");
    // The other outputs of a plan say nothing of notes.
    let tasks = output::print(&PLANNER, &plan, view("Tasks"), Some(&notes));
    assert_eq!(tasks, output::print(&PLANNER, &plan, view("Tasks"), None));
    assert!(!tasks.contains("checklist"), "{tasks}");
}

/// A process made of these edits, whatever the process designer would say of them.
fn flowing(ops: &[Op]) -> Artifact {
    let blank = Artifact {
        expert: "process-designer".into(),
        ..Default::default()
    };
    artifact::replay(&blank, ops).unwrap()
}
/// A step that stands alone, named as its id is.
fn step(id: &str) -> Op {
    add(id, "step", id, None, &[1])
}
fn then(from: &str, to: &str, label: &str) -> Op {
    link(from, to, "then", label)
}
/// How an expense claim is paid, with something of everything: a stage holding a step and a
/// decision, two decisions with a way on for each answer, a way back, a way on that skips a
/// rank, an outcome, a step nothing joins and a link no flow can draw.
fn claims() -> Artifact {
    let checking = Some("checking");
    let clerk = [
        ("role", "Finance clerk"),
        ("tool", "Ledger"),
        ("takes", "10 minutes"),
    ];
    flowing(&[
        title("Paying an expense claim"),
        add("claim", "trigger", "A claim comes in", None, &[1]),
        add("checking", "stage", "Checking the claim", None, &[]),
        with(
            &clerk,
            node("check", "step", "Check the receipts", checking, &[2]),
        ),
        add(
            "complete",
            "decision",
            "Are the receipts complete?",
            checking,
            &[3],
        ),
        add("send-back", "step", "Send the claim back", None, &[3]),
        add("over", "decision", "Is it over 500?", None, &[4]),
        with(
            &[("role", "Line manager")],
            node("sign", "step", "Sign the claim off", None, &[4]),
        ),
        add("pay", "step", "Pay the claim", None, &[5]),
        add("paid", "outcome", "The claim is paid", None, &[5]),
        add("file", "step", "File the receipts", None, &[6]),
        then("claim", "check", ""),
        then("check", "complete", ""),
        then("complete", "send-back", "no"),
        then("complete", "over", "yes"),
        then("send-back", "check", ""),
        then("over", "sign", "yes"),
        then("over", "pay", "no"),
        then("sign", "pay", ""),
        then("pay", "paid", ""),
        then("paid", "checking", ""),
    ])
}
/// The process designer's view of a name.
fn reading(name: &str) -> &'static View {
    let named = DESIGNER.views.iter().find(|view| view.name == name);
    named.unwrap_or_else(|| panic!("the process designer has no view {name}"))
}
/// A process as the process designer's flow binds it: each point of it a box, joined by what
/// follows what.
fn flow(process: &Artifact) -> output::Graph<'_> {
    graph(process, &["trigger", "step", "decision", "outcome"], "then")
}
/// Where each box stands: its rank, and its place in that rank.
fn stands<'a>(graph: &'a output::Graph) -> Vec<(&'a str, usize, usize)> {
    let stand = |boxed: &'a output::Boxed| (boxed.node.id.as_str(), boxed.rank, boxed.slot);
    graph.boxes.iter().map(stand).collect()
}
/// Each arrow as it runs: its ends, the answer it is for, the places it passes on its way
/// down, and whether it runs back up.
fn runs(graph: &output::Graph) -> Vec<String> {
    let id = |at: usize| graph.boxes[at].node.id.as_str();
    let run = |flow: &Flow| {
        let label = match flow.label {
            "" => String::new(),
            label => format!(" ({label})"),
        };
        let through = match flow.through.as_slice() {
            [] => String::new(),
            places => format!(" through {places:?}"),
        };
        let back = if flow.back { " back" } else { "" };
        format!("{} > {}{label}{through}{back}", id(flow.from), id(flow.to))
    };
    graph.arrows.iter().map(run).collect()
}
fn ids<'a>(nodes: &[&'a Node]) -> Vec<&'a str> {
    nodes.iter().map(|node| node.id.as_str()).collect()
}
/// The links a graph could not draw, as their ends.
fn loose<'a>(graph: &'a output::Graph) -> Vec<(&'a str, &'a str)> {
    let links = graph.loose.iter();
    let ends = links.map(|link| (link.from.as_str(), link.to.as_str()));
    ends.collect()
}

#[test]
fn a_graph_stands_each_box_a_rank_below_what_leads_to_it() {
    let process = claims();
    let graph = flow(&process);
    assert_eq!((graph.kinds.len(), graph.link), (4, "then"));
    // What starts the process stands at the top, and each box stands a rank below the last
    // of what leads to it: paying comes after signing off, though a small claim skips that.
    // Of the two ways on from one decision, the one that leads back up stands last.
    assert_eq!(
        stands(&graph),
        [
            ("claim", 0, 0),
            ("check", 1, 0),
            ("complete", 2, 0),
            ("send-back", 3, 1),
            ("over", 3, 0),
            ("sign", 4, 0),
            ("pay", 5, 0),
            ("paid", 6, 0),
        ]
    );
    // A rank is as wide as its boxes and the arrows that pass it.
    assert_eq!(graph.ranks, [1, 1, 1, 2, 2, 1, 1]);
    // What no link joins is listed apart, and so is a link to what is no box: neither is
    // dropped.
    assert_eq!(ids(&graph.apart), ["file"]);
    assert_eq!(loose(&graph), [("paid", "checking")]);

    // A box stands below the lowest of what leads to it, whichever of them was linked first.
    let process = flowing(&[
        step("short"),
        step("long"),
        step("mid"),
        step("far"),
        step("end"),
        then("short", "end", ""),
        then("long", "mid", ""),
        then("mid", "far", ""),
        then("far", "end", ""),
    ]);
    let graph = flow(&process);
    assert_eq!(
        stands(&graph),
        [
            ("short", 0, 0),
            ("long", 0, 1),
            ("mid", 1, 1),
            ("far", 2, 1),
            ("end", 3, 0),
        ]
    );
    assert_eq!(
        runs(&graph),
        [
            "short > end through [0, 0]",
            "long > mid",
            "mid > far",
            "far > end",
        ]
    );
    assert_eq!(graph.ranks, [2, 2, 2, 1]);
}

#[test]
fn an_arrow_that_closes_a_loop_runs_back_and_a_long_one_passes_each_rank_between() {
    let process = claims();
    assert_eq!(
        runs(&flow(&process)),
        [
            "claim > check",
            "check > complete",
            "complete > send-back (no)",
            "complete > over (yes)",
            "send-back > check back",
            "over > sign (yes)",
            "over > pay (no) through [1]",
            "sign > pay",
            "pay > paid",
        ]
    );
    // A loop nothing leads into still has a top: the first of it in reading order.
    let round = flowing(&[
        step("count"),
        step("recount"),
        then("recount", "count", ""),
        then("count", "recount", ""),
    ]);
    let graph = flow(&round);
    assert_eq!(stands(&graph), [("count", 0, 0), ("recount", 1, 0)]);
    assert_eq!(runs(&graph), ["recount > count back", "count > recount"]);
    assert_eq!(graph.ranks, [1, 1]);
    // A loop something leads into has its top where the way down enters it, whichever of its
    // boxes was made first.
    let entered = flowing(&[
        step("redo"),
        step("check"),
        step("begin"),
        then("begin", "check", ""),
        then("check", "redo", ""),
        then("redo", "check", ""),
    ]);
    let graph = flow(&entered);
    assert_eq!(
        stands(&graph),
        [("redo", 2, 0), ("check", 1, 0), ("begin", 0, 0)]
    );
    assert_eq!(
        runs(&graph),
        ["begin > check", "check > redo", "redo > check back"]
    );
}

#[test]
fn a_box_stands_under_what_leads_to_it() {
    // Two paths side by side stay side by side, whatever order their ends were made in.
    let process = flowing(&[
        step("left"),
        step("right"),
        step("under-right"),
        step("under-left"),
        then("left", "under-left", ""),
        then("right", "under-right", ""),
    ]);
    assert_eq!(
        stands(&flow(&process)),
        [
            ("left", 0, 0),
            ("right", 0, 1),
            ("under-right", 1, 1),
            ("under-left", 1, 0),
        ]
    );
    // What several lead to stands under the middle of them, not beyond the last.
    let process = flowing(&[
        step("a"),
        step("b"),
        step("c"),
        step("after-c"),
        step("after-all"),
        then("c", "after-c", ""),
        then("a", "after-all", ""),
        then("b", "after-all", ""),
        then("c", "after-all", ""),
    ]);
    assert_eq!(
        stands(&flow(&process))[3..],
        [("after-c", 1, 1), ("after-all", 1, 0)]
    );
}

#[test]
fn a_box_at_the_end_of_an_arrow_back_stands_last_of_those_it_ties_with() {
    // Two ways on from one decision tie for their place, and reading order settles it.
    let ways = |more: Vec<Op>| {
        let mut ops = vec![
            step("ask"),
            step("again"),
            step("go"),
            then("ask", "again", "no"),
            then("ask", "go", "yes"),
        ];
        ops.extend(more);
        flowing(&ops)
    };
    let plain = ways(vec![]);
    assert_eq!(stands(&flow(&plain))[1..], [("again", 1, 0), ("go", 1, 1)]);
    // But the one an arrow runs back up from stands last. That arrow runs round the far side,
    // and from there it crosses no arrow of the other.
    let looped = ways(vec![then("again", "ask", "")]);
    let graph = flow(&looped);
    assert_eq!(stands(&graph)[1..], [("again", 1, 1), ("go", 1, 0)]);
    assert_eq!(
        runs(&graph),
        ["ask > again (no)", "ask > go (yes)", "again > ask back"]
    );
    // So does the box the arrow runs back to, and what it leads to stands under it.
    let process = flowing(&[
        step("start"),
        step("other"),
        step("work"),
        step("done"),
        then("start", "work", ""),
        then("work", "start", ""),
        then("other", "done", ""),
    ]);
    assert_eq!(
        stands(&flow(&process)),
        [
            ("start", 0, 1),
            ("other", 0, 0),
            ("work", 1, 1),
            ("done", 1, 0),
        ]
    );
    // An arrow that passes the rank keeps the near side as well.
    let process = flowing(&[
        step("ask"),
        step("again"),
        step("mid"),
        step("end"),
        then("ask", "again", "no"),
        then("ask", "mid", ""),
        then("mid", "end", ""),
        then("ask", "end", ""),
        then("again", "ask", ""),
    ]);
    let graph = flow(&process);
    assert_eq!(
        stands(&graph),
        [("ask", 0, 0), ("again", 1, 2), ("mid", 1, 0), ("end", 2, 0),]
    );
    assert_eq!(runs(&graph)[3], "ask > end through [1]");
    assert_eq!(graph.ranks, [1, 3, 1]);
    // Only a tie is settled so: a box that turns still stands under what leads to it.
    let process = flowing(&[
        step("a"),
        step("b"),
        step("under-a"),
        step("under-b"),
        step("redo"),
        then("a", "under-a", ""),
        then("b", "under-b", ""),
        then("under-a", "redo", ""),
        then("redo", "under-a", ""),
    ]);
    let graph = flow(&process);
    assert_eq!(
        stands(&graph)[..4],
        [
            ("a", 0, 0),
            ("b", 0, 1),
            ("under-a", 1, 0),
            ("under-b", 1, 1),
        ]
    );
    assert_eq!(runs(&graph)[3], "redo > under-a back");
}

#[test]
fn a_graph_draws_the_links_of_its_kind_between_its_boxes_and_no_others() {
    // The same process with only its steps as boxes. A link is drawn where both its ends are
    // boxes, is listed where one is, and is no part of the picture where neither is.
    let process = claims();
    let steps = graph(&process, &["step"], "then");
    assert_eq!(
        stands(&steps),
        [
            ("check", 1, 0),
            ("send-back", 0, 0),
            ("sign", 0, 1),
            ("pay", 1, 1),
        ]
    );
    assert_eq!(runs(&steps), ["send-back > check", "sign > pay"]);
    assert_eq!(ids(&steps.apart), ["file"]);
    assert_eq!(steps.ranks, [2, 2]);
    assert_eq!(
        loose(&steps),
        [
            ("claim", "check"),
            ("check", "complete"),
            ("complete", "send-back"),
            ("over", "sign"),
            ("over", "pay"),
            ("pay", "paid"),
        ]
    );
    // Rows of one kind need no column for it.
    assert_eq!(steps.heads(), ["Step", "Under", "Then"]);
    assert_eq!(
        steps.lines(&process)[0],
        [
            "Check the receipts",
            "Checking the claim",
            "Are the receipts complete?",
        ]
    );
    // A link of another kind is no arrow, and nothing a flow should have drawn.
    let process = flowing(&[step("one"), step("two"), link("one", "two", "see", "")]);
    let other = flow(&process);
    assert!(other.boxes.is_empty() && other.arrows.is_empty());
    assert_eq!(ids(&other.apart), ["one", "two"]);
    assert!(other.loose.is_empty() && other.ranks.is_empty());
    assert_eq!(other.lines(&process)[0], ["Step", "one", "", ""]);
    // Nothing is made yet.
    let blank = flowing(&[]);
    let none = flow(&blank);
    assert!(none.boxes.is_empty() && none.apart.is_empty() && none.ranks.is_empty());
    for view in DESIGNER.views {
        output::print(&DESIGNER, &blank, view, None);
    }
}

#[test]
fn a_graph_prints_every_node_with_what_it_leads_to() {
    let process = claims();
    let saved = |name: &str| output::print(&DESIGNER, &process, reading(name), None);
    assert_eq!(Format::of(&reading("Flow").family), Format::Csv);
    // One row for each node of its kinds, joined or not, and each way on with the answer it
    // is for.
    assert_eq!(
        saved("Flow"),
        "Kind,Item,Under,Then\r\n\
         Trigger,A claim comes in,,Check the receipts\r\n\
         Step,Check the receipts,Checking the claim,Are the receipts complete?\r\n\
         Decision,Are the receipts complete?,Checking the claim,Send the claim back (no); Is it over 500? (yes)\r\n\
         Step,Send the claim back,,Check the receipts\r\n\
         Decision,Is it over 500?,,Sign the claim off (yes); Pay the claim (no)\r\n\
         Step,Sign the claim off,,Pay the claim\r\n\
         Step,Pay the claim,,The claim is paid\r\n\
         Outcome,The claim is paid,,Checking the claim\r\n\
         Step,File the receipts,,\r\n"
    );
    // Who does each step, with what and how long is the table's to print.
    assert_eq!(
        saved("Steps"),
        "Kind,Item,Under,Role,Tool,Takes\r\n\
         Step,Check the receipts,Checking the claim,Finance clerk,Ledger,10 minutes\r\n\
         Decision,Are the receipts complete?,Checking the claim,,,\r\n\
         Step,Send the claim back,,,,\r\n\
         Decision,Is it over 500?,,,,\r\n\
         Step,Sign the claim off,,Line manager,,\r\n\
         Step,Pay the claim,,,,\r\n\
         Step,File the receipts,,,,\r\n"
    );
    // The procedure reads the same links in words.
    assert_eq!(
        saved("Procedure"),
        "\
# Paying an expense claim

## Procedure

- **Trigger:** A claim comes in · then Check the receipts
- **Stage:** Checking the claim
  - **Step:** Check the receipts · role Finance clerk · tool Ledger · takes 10 minutes · then Are the receipts complete?
  - **Decision:** Are the receipts complete? · then Send the claim back (no) · then Is it over 500? (yes)
- **Step:** Send the claim back · then Check the receipts
- **Decision:** Is it over 500? · then Sign the claim off (yes) · then Pay the claim (no)
- **Step:** Sign the claim off · role Line manager · then Pay the claim
- **Step:** Pay the claim · then The claim is paid
- **Outcome:** The claim is paid · then Checking the claim
- **Step:** File the receipts
"
    );
}

/// Two objectives, three key results, work under one of them and work that serves none.
fn goals() -> Artifact {
    kept(
        &OKRS,
        &[
            add("onboarding", "objective", "Onboarding", None, &[1]),
            add(
                "activation",
                "key_result",
                "Activation",
                Some("onboarding"),
                &[1],
            ),
            add(
                "invoice",
                "key_result",
                "First invoice",
                Some("onboarding"),
                &[1],
            ),
            add("wizard", "initiative", "Wizard", Some("activation"), &[1]),
            add("accountants", "objective", "Accountants", None, &[1]),
            add(
                "signups",
                "key_result",
                "Sign-ups",
                Some("accountants"),
                &[1],
            ),
            add("webinars", "initiative", "Webinars", None, &[1]),
        ],
    )
}

#[test]
fn a_tree_leads_each_box_from_the_box_it_sits_under() {
    let okrs = goals();
    let kinds = &["objective", "key_result", "initiative"];
    let tree = graph(&okrs, kinds, artifact::PARENT);
    // Each box stands a rank below what it sits under, and what sits under nothing heads a
    // tree of its own.
    assert_eq!(
        stands(&tree),
        [
            ("onboarding", 0, 0),
            ("activation", 1, 0),
            ("wizard", 2, 0),
            ("invoice", 1, 1),
            ("accountants", 0, 1),
            ("signups", 1, 2),
        ]
    );
    assert_eq!(
        runs(&tree),
        [
            "onboarding > activation",
            "activation > wizard",
            "onboarding > invoice",
            "accountants > signups",
        ]
    );
    assert_eq!(tree.ranks, [2, 3, 1]);
    // Work that sits under nothing and holds nothing is joined to nothing.
    assert_eq!(ids(&tree.apart), ["webinars"]);
    assert!(tree.loose.is_empty());
    // A box sits under the nearest box above it, past a kind that is not drawn.
    let work = graph(&okrs, &["objective", "initiative"], artifact::PARENT);
    assert_eq!(stands(&work), [("onboarding", 0, 0), ("wizard", 1, 0)]);
    assert_eq!(runs(&work), ["onboarding > wizard"]);
    assert_eq!(ids(&work.apart), ["accountants", "webinars"]);
    // Printed, each node says what sits straight under it among the boxes.
    assert_eq!(Format::of(&shown(&OKRS, "Tree").family), Format::Csv);
    assert_eq!(
        output::print(&OKRS, &okrs, shown(&OKRS, "Tree"), None),
        "Kind,Item,Under,Holds\r\n\
         Objective,Onboarding,,Activation; First invoice\r\n\
         Key result,Activation,Onboarding,Wizard\r\n\
         Initiative,Wizard,Activation,\r\n\
         Key result,First invoice,Onboarding,\r\n\
         Objective,Accountants,,Sign-ups\r\n\
         Key result,Sign-ups,Accountants,\r\n\
         Initiative,Webinars,,\r\n"
    );
}

/// What this expert keeps, made of these edits.
fn kept(expert: &Expert, ops: &[Op]) -> Artifact {
    let blank = Artifact {
        expert: expert.id.into(),
        ..Default::default()
    };
    artifact::replay(&blank, ops).unwrap()
}
/// The view of this name among an expert's own.
fn shown<'a>(expert: &'a Expert, name: &str) -> &'a View {
    expert.views.iter().find(|view| view.name == name).unwrap()
}
fn cell(at: (u8, u8), size: (u8, u8)) -> Cell {
    Cell {
        title: "",
        kinds: &[],
        at,
        size,
    }
}
fn named(nodes: &[&Node]) -> Vec<String> {
    nodes.iter().map(|node| node.label.clone()).collect()
}

#[test]
fn a_grid_of_cells_is_cut_into_rows_and_columns() {
    let Family::Board { cells } = &shown(&SWOT, "SWOT").family else {
        panic!("the SWOT is a board");
    };
    // Two by two over a band as wide as both: three bands down, the first two cut across.
    let pair = |left, right| Tile::Row(vec![(1, Tile::Cell(left)), (1, Tile::Cell(right))]);
    let cut = Tile::Column(vec![(1, pair(0, 1)), (1, pair(2, 3)), (1, Tile::Cell(4))]);
    assert_eq!(output::tiles(cells), Some(cut));

    // A column as tall as two rows beside it: cut across first, then the rest down.
    let beside = [
        cell((0, 0), (1, 2)),
        cell((1, 0), (2, 1)),
        cell((1, 1), (2, 1)),
    ];
    let rest = Tile::Column(vec![(1, Tile::Cell(1)), (1, Tile::Cell(2))]);
    let cut = Tile::Row(vec![(1, Tile::Cell(0)), (2, rest)]);
    assert_eq!(output::tiles(&beside), Some(cut));
    assert_eq!(output::tiles(&[cell((0, 0), (3, 2))]), Some(Tile::Cell(0)));
}

#[test]
fn a_grid_that_does_not_tile_is_not_cut() {
    // A gap: nothing lies at the bottom right.
    let gap = [
        cell((0, 0), (1, 1)),
        cell((1, 0), (1, 1)),
        cell((0, 1), (1, 1)),
    ];
    assert_eq!(output::tiles(&gap), None);
    // Two cells on the same ground.
    let over = [cell((0, 0), (2, 1)), cell((1, 0), (1, 1))];
    assert_eq!(output::tiles(&over), None);
    // A cell of no size, and no cells at all.
    assert_eq!(output::tiles(&[cell((0, 0), (1, 0))]), None);
    assert_eq!(output::tiles(&[]), None);
    // A pinwheel fills its square, and no straight cut crosses it.
    let pinwheel = [
        cell((0, 0), (2, 1)),
        cell((2, 0), (1, 2)),
        cell((1, 2), (2, 1)),
        cell((0, 1), (1, 2)),
        cell((1, 1), (1, 1)),
    ];
    assert_eq!(output::tiles(&pinwheel), None);
}

/// A SWOT with two strengths, a weakness, a threat and what to do about it; no opportunity.
fn swot() -> Artifact {
    kept(
        &SWOT,
        &[
            title("Selling direct"),
            add("list", "strength", "A mailing list of 4,000", None, &[1]),
            add(
                "thin",
                "weakness",
                "One person packs every order",
                None,
                &[2],
            ),
            add("repeat", "strength", "Half of buyers come back", None, &[3]),
            add(
                "fees",
                "threat",
                "The marketplace raises its fees",
                None,
                &[4],
            ),
            saying(
                "Before the fees change in March.",
                node(
                    "move",
                    "response",
                    "Move repeat buyers to the shop",
                    None,
                    &[],
                ),
            ),
            ask(
                "chances",
                &[],
                "What could the shop gain that it has not?",
                &[4],
            ),
        ],
    )
}

#[test]
fn a_board_puts_each_card_in_the_cell_of_its_kind() {
    let swot = swot();
    let Family::Board { cells } = &shown(&SWOT, "SWOT").family else {
        panic!("the SWOT is a board");
    };
    let board = output::board(&swot, cells);
    let held = |(cell, nodes): &(&Cell, Vec<&Node>)| (cell.title, named(nodes));
    assert_eq!(
        board.cells.iter().map(held).collect::<Vec<_>>(),
        [
            (
                "Strengths",
                vec![
                    "A mailing list of 4,000".to_owned(),
                    "Half of buyers come back".to_owned()
                ]
            ),
            (
                "Weaknesses",
                vec!["One person packs every order".to_owned()]
            ),
            ("Opportunities", vec![]),
            (
                "Threats",
                vec!["The marketplace raises its fees".to_owned()]
            ),
            (
                "What to do about it",
                vec!["Move repeat buyers to the shop".to_owned()]
            ),
        ]
    );
    assert_eq!(board.tile, output::tiles(cells));
}

#[test]
fn a_board_is_printed_a_section_to_a_cell() {
    let printed = output::print(&SWOT, &swot(), shown(&SWOT, "SWOT"), None);
    // A cell says its kind, so its cards do not; a cell nothing fell in says so.
    let reads = "# Selling direct

## Open questions

- What could the shop gain that it has not?

## Strengths

- A mailing list of 4,000
- Half of buyers come back

## Weaknesses

- One person packs every order

## Opportunities

*Nothing was said.*

## Threats

- The marketplace raises its fees

## What to do about it

- Move repeat buyers to the shop · *assumed*

  Before the fees change in March.
";
    assert_eq!(printed, reads);
}

/// A decision between two ways to host, one with a point each way and one with nothing
/// said, with a criterion and a point that sits under no option.
fn choice() -> Artifact {
    kept(
        &DECISION,
        &[
            title("Where the shop is hosted"),
            with(
                &[("decider", "Dana"), ("due", "2026-12-01")],
                node("host", "decision", "Where to host the shop", None, &[1]),
            ),
            add(
                "cost",
                "criterion",
                "Costs less than now",
                Some("host"),
                &[1],
            ),
            with(
                &[("standing", "favoured")],
                node("own", "option", "Our own server", Some("host"), &[2]),
            ),
            add("cheap", "pro", "A third of the price", Some("own"), &[2]),
            add(
                "upkeep",
                "con",
                "Someone has to keep it running",
                Some("own"),
                &[3],
            ),
            add("stay", "option", "Stay where we are", Some("host"), &[4]),
            add("stray", "con", "Moving takes a week", None, &[4]),
            ask("who", &["own"], "Who would keep the server running?", &[3]),
        ],
    )
}

#[test]
fn lanes_hold_the_cards_under_their_heads() {
    let choice = choice();
    let lanes = output::lanes(&choice, &["option"], &["pro", "con"]);
    assert_eq!(
        named(&lanes.over),
        ["Where to host the shop", "Costs less than now"]
    );
    let held = |lane: &output::Lane| (lane.head.label.clone(), named(&lane.cards));
    assert_eq!(
        lanes.lanes.iter().map(held).collect::<Vec<_>>(),
        [
            (
                "Our own server".to_owned(),
                vec![
                    "A third of the price".to_owned(),
                    "Someone has to keep it running".to_owned()
                ]
            ),
            ("Stay where we are".to_owned(), vec![]),
        ]
    );
    assert_eq!(named(&lanes.loose), ["Moving takes a week"]);
}

#[test]
fn lanes_are_printed_a_section_to_a_lane() {
    let printed = output::print(&DECISION, &choice(), shown(&DECISION, "Options"), None);
    // What the lanes are of comes first; a card under no lane is kept, apart.
    let reads = "# Where the shop is hosted

## Open questions

- Who would keep the server running? (Our own server)

- **Decision:** Where to host the shop · decider Dana · due 2026-12-01
- **Criterion:** Costs less than now

## Our own server

standing favoured

- **Pro:** A third of the price
- **Con:** Someone has to keep it running

## Stay where we are

*Nothing was said.*

## Apart

- **Con:** Moving takes a week
";
    assert_eq!(printed, reads);
}

/// Why orders went out late: two families of causes, one with a cause behind a cause, a
/// family with none, a cause on no bone and a fix.
fn late() -> Artifact {
    kept(
        &CAUSE,
        &[
            title("Late orders"),
            add(
                "late",
                "problem",
                "Orders went out two days late",
                None,
                &[1],
            ),
            add("people", "category", "People", Some("late"), &[]),
            add(
                "one",
                "cause",
                "One person packs every order",
                Some("people"),
                &[2],
            ),
            add("leave", "cause", "They were on leave", Some("one"), &[2]),
            add("tools", "category", "Tools", Some("late"), &[]),
            add(
                "printer",
                "cause",
                "The label printer jammed",
                Some("tools"),
                &[3],
            ),
            add("stock", "category", "Stock", Some("late"), &[]),
            add(
                "rush",
                "cause",
                "A sale doubled the orders",
                Some("late"),
                &[4],
            ),
            add(
                "spike",
                "cause",
                "Nobody warned the warehouse",
                Some("rush"),
                &[4],
            ),
            with(
                &[("owner", "Sam"), ("due", "2026-11-30")],
                node("second", "fix", "Train a second packer", Some("late"), &[5]),
            ),
        ],
    )
}

#[test]
fn a_fishbone_lays_each_cause_along_the_bone_of_its_family() {
    let late = late();
    let bones = output::fishbone(&late, "problem", "category", "cause");
    assert_eq!(bones.head.map(|head| head.id.as_str()), Some("late"));
    let deep = |causes: &[(usize, &Node)]| -> Vec<(usize, String)> {
        let each = causes.iter().map(|(deep, cause)| (*deep, cause.id.clone()));
        each.collect()
    };
    let along = |bone: &output::Bone| (bone.head.label.clone(), deep(&bone.causes));
    assert_eq!(
        bones.bones.iter().map(along).collect::<Vec<_>>(),
        [
            (
                "People".to_owned(),
                vec![(0, "one".to_owned()), (1, "leave".to_owned())]
            ),
            ("Tools".to_owned(), vec![(0, "printer".to_owned())]),
            ("Stock".to_owned(), vec![]),
        ]
    );
    // A cause under no family hangs off the spine, and what is behind it is still behind it.
    assert_eq!(
        deep(&bones.loose),
        [(0, "rush".to_owned()), (1, "spike".to_owned())]
    );
    // Nothing explained: the bones stand without a head.
    let headless = kept(&CAUSE, &[add("people", "category", "People", None, &[])]);
    assert_eq!(
        output::fishbone(&headless, "problem", "category", "cause").head,
        None
    );
}

#[test]
fn a_fishbone_is_printed_as_the_tree_it_draws() {
    let late = late();
    let printed = output::print(&CAUSE, &late, shown(&CAUSE, "Fishbone"), None);
    assert_eq!(printed, markdown(&CAUSE, &late, "Fishbone", None));
    let reads = "# Late orders

## Fishbone

- **Problem:** Orders went out two days late
  - **Category:** People
    - **Cause:** One person packs every order
      - **Cause:** They were on leave
  - **Category:** Tools
    - **Cause:** The label printer jammed
  - **Category:** Stock
  - **Cause:** A sale doubled the orders
    - **Cause:** Nobody warned the warehouse
  - **Fix:** Train a second packer · owner Sam · due 2026-11-30
";
    assert_eq!(printed, reads);
}

#[test]
fn a_document_is_printed_a_heading_to_a_node_with_its_text_under_it() {
    let brief = kept(
        &WRITER,
        &[
            title("Moving the shop"),
            saying(
                "The shop moves to its own server in December.\n\nIt costs a third of what we pay now.",
                node("point", "summary", "Summary", None, &[1]),
            ),
            saying(
                "Fees went up twice this year.",
                node("why", "section", "Why move", None, &[2]),
            ),
            saying(
                "Nobody has said who keeps the server running.",
                node("upkeep", "section", "Upkeep", Some("why"), &[]),
            ),
            ask("who", &["upkeep"], "Who keeps the server running?", &[2]),
        ],
    );
    let printed = output::print(&WRITER, &brief, shown(&WRITER, "Document"), None);
    // A heading is as deep as its node sits. What rests on nothing said is marked, and what
    // is still asked closes the document.
    let reads = "# Moving the shop

## Summary

The shop moves to its own server in December.

It costs a third of what we pay now.

## Why move

Fees went up twice this year.

### Upkeep

Nobody has said who keeps the server running.

*assumed*

## Open questions

- Who keeps the server running? (Upkeep)
";
    assert_eq!(printed, reads);
}

#[test]
fn every_view_of_every_expert_is_saved_in_a_form_that_suits_it() {
    let mut forms = vec![];
    for each in expert::ALL {
        for view in each.views {
            let form = Format::of(&view.family);
            let reads = match view.family {
                Family::Table { .. }
                | Family::Timeline { .. }
                | Family::Graph { .. }
                | Family::Matrix(_)
                | Family::Cross { .. } => Format::Csv,
                _ => Format::Markdown,
            };
            assert_eq!(form, reads, "{} of the {}", view.name, each.artifact);
            // Nothing made yet prints without a fault, whatever the view.
            let blank = kept(each, &[]);
            let printed = output::print(each, &blank, view, None);
            assert!(
                !printed.is_empty(),
                "{} of the {}",
                view.name,
                each.artifact
            );
            forms.push(form);
        }
    }
    assert!(forms.contains(&Format::Csv) && forms.contains(&Format::Markdown));
}

fn lands(from: &str, to: &str) -> Op {
    link(from, to, "lands_in", "")
}
/// A small increment: two teams over three iterations, a milestone of the whole train, a
/// feature in no iteration, and one that lands before what it waits for.
fn increment() -> Artifact {
    let sized = |points: &str, feature: Node| with(&[("size", points)], feature);
    let team = |id: &str, name: &str| node(id, "team", name, None, &[1]);
    kept(
        &INCREMENT,
        &[
            with(&[("capacity", "20")], team("pay", "Payments")),
            Op::Add(team("web", "Web")),
            add("it-1", "iteration", "Iteration 1", None, &[1]),
            add("it-2", "iteration", "Iteration 2", None, &[1]),
            add("it-3", "iteration", "Iteration 3", None, &[1]),
            add(
                "safe",
                "objective",
                "Cards are tokenised",
                Some("pay"),
                &[1],
            ),
            sized(
                "8",
                node("vault", "feature", "Token vault", Some("safe"), &[1]),
            ),
            sized("5", node("api", "feature", "Token API", Some("safe"), &[1])),
            add("refunds", "feature", "Refunds", Some("pay"), &[1]),
            sized(
                "13",
                node("checkout", "feature", "New checkout", Some("web"), &[1]),
            ),
            add("wallet", "feature", "Wallet, button", Some("web"), &[1]),
            add("beta", "milestone", "Beta opens", None, &[1]),
            lands("vault", "it-1"),
            lands("api", "it-1"),
            lands("refunds", "it-2"),
            lands("checkout", "it-1"),
            lands("beta", "it-3"),
            depends("checkout", "refunds"),
            depends("wallet", "refunds"),
            depends("beta", "checkout"),
        ],
    )
}
/// The program board: a row to the team a card sits under, a column to where it lands.
const BOARD: Grid = Grid {
    rows: Axis::Above(&["team"]),
    columns: Axis::Led {
        by: "lands_in",
        to: &["iteration"],
    },
    cards: &["feature", "milestone"],
    arrows: Some("depends_on"),
    ..Grid::BASE
};
fn board(increment: &Artifact) -> output::Matrix<'_> {
    output::matrix(&INCREMENT, increment, &BOARD)
}
/// What heads the lines of a side, as each is told from the others.
fn heads<'a>(heads: &[output::Head<'a>]) -> Vec<&'a str> {
    heads.iter().map(|head| head.id()).collect()
}
/// Each row of a matrix: whose it is, and the cards in each of its cells.
fn bands(matrix: &output::Matrix) -> Vec<(String, Vec<Vec<String>>)> {
    let band = |band: &output::Band| {
        let head = band.head.map_or("", |head| head.id());
        let cells = band.cells.iter().map(|cell| ids(cell).join(" "));
        (head.to_owned(), vec![cells.collect::<Vec<_>>()])
    };
    matrix.rows.iter().map(band).collect()
}

#[test]
fn a_matrix_puts_each_card_where_its_row_and_its_column_meet() {
    let increment = increment();
    let matrix = board(&increment);
    assert_eq!(heads(&matrix.columns), ["it-1", "it-2", "it-3"]);
    // A card is in the row of the nearest team above it, however deep it sits. What sits
    // under no team has a row of its own, and that row comes first.
    let cells = |cells: [&str; 3]| vec![cells.map(str::to_owned).to_vec()];
    assert_eq!(
        bands(&matrix),
        [
            (String::new(), cells(["", "", "beta"])),
            ("pay".to_owned(), cells(["vault api", "refunds", ""])),
            ("web".to_owned(), cells(["checkout", "", ""])),
        ]
    );
    // What no link puts in a column is listed apart, and so are its links.
    assert_eq!(ids(&matrix.loose), ["wallet"]);
    let slack: Vec<&str> = matrix.slack.iter().map(|link| link.from.as_str()).collect();
    assert_eq!(slack, ["wallet"]);
    // A thread runs from what is waited for to what waits, and says when that is too early.
    let thread = |thread: &output::Thread| {
        let (from, to) = (thread.from.id.as_str(), thread.to.id.as_str());
        format!("{from} > {to}{}", if thread.early { " early" } else { "" })
    };
    let threads: Vec<String> = matrix.threads.iter().map(thread).collect();
    assert_eq!(threads, ["refunds > checkout early", "checkout > beta"]);

    // Linked to two columns, a card lies in the later one.
    let mut moved = increment.clone();
    artifact::step(&mut moved, &lands("checkout", "it-3")).unwrap();
    let matrix = board(&moved);
    assert_eq!(bands(&matrix)[2].1, cells(["", "", "checkout"]));
    assert!(matrix.threads.iter().all(|thread| !thread.early));
    // With every card under a row, there is no row for the rest.
    let mut headed = increment.clone();
    artifact::step(&mut headed, &Op::Remove { id: "beta".into() }).unwrap();
    assert!(board(&headed).rows.iter().all(|band| band.head.is_some()));
    // Nothing made yet is a matrix of nothing.
    let blank = kept(&INCREMENT, &[]);
    let matrix = board(&blank);
    assert!(matrix.columns.is_empty() && matrix.rows.is_empty() && matrix.loose.is_empty());
}

#[test]
fn a_cell_comes_to_the_sum_of_what_its_cards_hold() {
    let increment = increment();
    let matrix = board(&increment);
    let (pay, web) = (&matrix.rows[1], &matrix.rows[2]);
    assert_eq!(pay.load(0, "size"), Some(13));
    assert_eq!(web.load(0, "size"), Some(13));
    // A card that holds no number adds nothing, and a cell of such cards comes to nothing.
    assert_eq!(pay.load(1, "size"), None);
    assert_eq!(pay.load(2, "size"), None);
    assert_eq!(pay.load(9, "size"), None);
    assert_eq!(pay.load(0, "owner"), None);
    // Only a whole number counts.
    let mut odd = increment.clone();
    let half = Op::Edit {
        id: "api".into(),
        kind: None,
        label: None,
        body: None,
        attrs: [("size".to_owned(), "about 5".to_owned())].into(),
        cites: None,
        follows: None,
    };
    artifact::step(&mut odd, &half).unwrap();
    assert_eq!(board(&odd).rows[1].load(0, "size"), Some(8));
}

#[test]
fn a_matrix_prints_every_card_with_its_row_its_column_and_what_it_waits_for() {
    let increment = increment();
    let printed = output::print(
        &INCREMENT,
        &increment,
        shown(&INCREMENT, "Program board"),
        None,
    );
    let reads = "\
Kind,Item,Team,Iteration,Depends on
Milestone,Beta opens,,Iteration 3,New checkout
Feature,Token vault,Payments,Iteration 1,
Feature,Token API,Payments,Iteration 1,
Feature,Refunds,Payments,Iteration 2,
Feature,New checkout,Web,Iteration 1,Refunds
Feature,\"Wallet, button\",Web,,Refunds
";
    assert_eq!(printed, reads.replace('\n', "\r\n"));
    assert_eq!(
        Format::of(&shown(&INCREMENT, "Program board").family),
        Format::Csv
    );
}

/// The increment laid out by another grid, with what the program board draws.
fn laid(increment: &Artifact, rows: Axis, columns: Axis) -> output::Matrix<'_> {
    let grid = Grid {
        rows,
        columns,
        ..BOARD
    };
    output::matrix(&INCREMENT, increment, Box::leak(Box::new(grid)))
}
const LANDS: Axis = Axis::Led {
    by: "lands_in",
    to: &["iteration"],
};

#[test]
fn a_card_lies_in_the_line_of_the_nearest_node_above_it() {
    // A column to an objective: a feature lies in the one it sits under, however deep, and
    // one under none is in no column.
    let increment = increment();
    let matrix = laid(
        &increment,
        Axis::Above(&["team"]),
        Axis::Above(&["objective"]),
    );
    assert_eq!(heads(&matrix.columns), ["safe"]);
    let cells = |cell: &str| vec![vec![cell.to_owned()]];
    assert_eq!(
        bands(&matrix),
        [
            ("pay".to_owned(), cells("vault api")),
            ("web".to_owned(), cells("")),
        ]
    );
    assert_eq!(
        ids(&matrix.loose),
        ["refunds", "checkout", "wallet", "beta"]
    );
}

#[test]
fn a_card_lies_in_the_line_a_link_leads_it_to() {
    // The board turned on its side: a row to an iteration, a column to a team. A card no link
    // leads to an iteration has the row of its own, and one under no team is in no column.
    let increment = increment();
    let matrix = laid(&increment, LANDS, Axis::Above(&["team"]));
    assert_eq!(heads(&matrix.columns), ["pay", "web"]);
    let cells = |cells: [&str; 2]| vec![cells.map(str::to_owned).to_vec()];
    assert_eq!(
        bands(&matrix),
        [
            (String::new(), cells(["", "wallet"])),
            ("it-1".to_owned(), cells(["vault api", "checkout"])),
            ("it-2".to_owned(), cells(["refunds", ""])),
            ("it-3".to_owned(), cells(["", ""])),
        ]
    );
    assert_eq!(ids(&matrix.loose), ["beta"]);
    // A thread runs between two columns as the columns are now.
    let threads = matrix.threads.iter().map(|thread| {
        let (from, to) = (thread.from.id.as_str(), thread.to.id.as_str());
        format!("{from} > {to}{}", if thread.early { " early" } else { "" })
    });
    let threads: Vec<String> = threads.collect();
    assert_eq!(threads, ["refunds > checkout", "refunds > wallet"]);
}

#[test]
fn a_card_lies_in_the_line_of_its_own_kind() {
    let increment = increment();
    let matrix = laid(&increment, Axis::Kind, LANDS);
    // A line for each kind of card, in the order the grid names them, whatever it holds.
    let cells = |cells: [&str; 3]| vec![cells.map(str::to_owned).to_vec()];
    assert_eq!(
        bands(&matrix),
        [
            (
                "feature".to_owned(),
                cells(["vault api checkout", "refunds", ""])
            ),
            ("milestone".to_owned(), cells(["", "", "beta"])),
        ]
    );
    assert_eq!(ids(&matrix.loose), ["wallet"]);
    // A word heads its line as a reader meets it.
    let named: Vec<String> = matrix
        .rows
        .iter()
        .filter_map(|band| band.head)
        .map(|head| head.name())
        .collect();
    assert_eq!(named, ["Feature", "Milestone"]);
    assert_eq!(matrix.rows[0].head.and_then(output::Head::node), None);
    assert_eq!(
        matrix.heads(),
        ["Kind", "Item", "Kind", "Iteration", "Depends on"]
    );
    assert_eq!(
        matrix.lines(&increment)[0],
        ["Feature", "Token vault", "Feature", "Iteration 1", ""]
    );
}

#[test]
fn a_card_lies_in_the_line_of_what_its_attribute_holds_either_way_about() {
    // A heat map of the risk register: the worst impact at the top, the likeliest at the
    // right.
    let risk = |id: &str, pairs: &[(&str, &str)]| with(pairs, node(id, "risk", id, None, &[1]));
    let register = kept(
        &RISKS,
        &[
            risk("r1", &[("impact", "high"), ("likelihood", "low")]),
            risk("r2", &[("impact", "medium"), ("likelihood", "high")]),
            risk("r3", &[("impact", "high"), ("likelihood", "high")]),
            risk("r4", &[("likelihood", "medium")]),
            risk("r5", &[("impact", "low")]),
        ],
    );
    let grid = Grid {
        rows: Axis::Holds {
            attr: "impact",
            down: true,
        },
        columns: Axis::Holds {
            attr: "likelihood",
            down: false,
        },
        cards: &["risk"],
        ..Grid::BASE
    };
    let matrix = output::matrix(&RISKS, &register, &grid);
    assert_eq!(heads(&matrix.columns), ["low", "medium", "high"]);
    // A card that holds no impact has the row of its own, and one of no likelihood is in no
    // column.
    let cells = |cells: [&str; 3]| vec![cells.map(str::to_owned).to_vec()];
    assert_eq!(
        bands(&matrix),
        [
            (String::new(), cells(["", "r4", ""])),
            ("high".to_owned(), cells(["r1", "", "r3"])),
            ("medium".to_owned(), cells(["", "", "r2"])),
            ("low".to_owned(), cells(["", "", ""])),
        ]
    );
    assert_eq!(ids(&matrix.loose), ["r5"]);
    assert!(matrix.threads.is_empty() && matrix.slack.is_empty());
    // With no arrows, nothing is printed of what a card waits for.
    assert_eq!(matrix.heads(), ["Risk", "Impact", "Likelihood"]);
    assert_eq!(
        matrix.lines(&register),
        [
            ["r4", "", "Medium"],
            ["r1", "High", "Low"],
            ["r3", "High", "High"],
            ["r2", "Medium", "High"],
            ["r5", "Low", ""],
        ]
    );
    // The other way about, the lowest impact is first.
    let rising = Grid {
        rows: Axis::Holds {
            attr: "impact",
            down: false,
        },
        ..grid
    };
    let matrix = output::matrix(&RISKS, &register, &rising);
    let rows: Vec<&str> = matrix
        .rows
        .iter()
        .filter_map(|band| band.head)
        .map(|head| head.id())
        .collect();
    assert_eq!(rows, ["low", "medium", "high"]);
}

#[test]
fn a_run_of_columns_is_headed_by_the_node_they_sit_under() {
    // A column to a key result, under a head to its objective: each head spans the columns in
    // a row that sit under it.
    let okrs = goals();
    let grid = Grid {
        rows: Axis::Kind,
        columns: Axis::Above(&["key_result"]),
        cards: &["initiative"],
        groups: &["objective"],
        ..Grid::BASE
    };
    let matrix = output::matrix(&OKRS, &okrs, &grid);
    assert_eq!(heads(&matrix.columns), ["activation", "invoice", "signups"]);
    let runs = |matrix: &output::Matrix| {
        let run = |(head, long): &(Option<&Node>, usize)| (head.map(|head| head.id.clone()), *long);
        matrix.groups.iter().map(run).collect::<Vec<_>>()
    };
    let headed = |id: &str, long| (Some(id.to_owned()), long);
    assert_eq!(
        runs(&matrix),
        [headed("onboarding", 2), headed("accountants", 1)]
    );
    // Columns under no node of those kinds are a run with no head.
    let increment = increment();
    let lands = Grid {
        groups: &["team"],
        ..BOARD
    };
    let matrix = output::matrix(&INCREMENT, &increment, &lands);
    assert_eq!(runs(&matrix), [(None, 3)]);
    // With no kinds to head them, or with no columns, there are no runs.
    assert!(board(&increment).groups.is_empty());
    let blank = kept(&OKRS, &[]);
    assert!(output::matrix(&OKRS, &blank, &grid).groups.is_empty());
}

/// Who does what, as a grid of links reads it: two people, a team with one of them in it, two
/// tasks, and how each person stands to each task.
fn raci() -> Artifact {
    made(&[
        add("ops", "team", "Operations", None, &[1]),
        add("lena", "person", "Lena", Some("ops"), &[1]),
        add("sam", "person", "Sam", None, &[1]),
        add("lease", "task", "Sign the lease", None, &[2]),
        add("stock", "task", "Order the stock", None, &[3]),
        link("lena", "lease", "accountable", ""),
        link("lena", "lease", "responsible", ""),
        link("sam", "stock", "responsible", ""),
        link("lena", "stock", "consulted", ""),
        // A task that answers to a team: the team is no row, so no cell can say it.
        link("ops", "stock", "accountable", ""),
        // A kind of link the grid does not mark.
        link("sam", "lease", "informed", ""),
    ])
}
const MARKS: &[(&str, &str)] = &[
    ("responsible", "R"),
    ("accountable", "A"),
    ("consulted", "C"),
];

#[test]
fn a_grid_of_links_marks_each_cell_with_the_links_from_its_row_to_its_column() {
    let raci = raci();
    let grid = output::cross(&raci, &["person"], &["task"], MARKS);
    assert_eq!(ids(&grid.rows), ["lena", "sam"]);
    assert_eq!(ids(&grid.columns), ["lease", "stock"]);
    // The letters stand in the order the binding names their links, whatever order the links
    // were made in.
    let none: Vec<&str> = vec![];
    assert_eq!(
        grid.cells,
        [
            vec![vec!["R", "A"], vec!["C"]],
            vec![none.clone(), vec!["R"]]
        ]
    );
    // A marked link from no row is listed apart; a link the grid does not mark is not.
    let loose: Vec<(&str, &str)> = grid.loose.iter().map(|l| (&*l.from, &*l.to)).collect();
    assert_eq!(loose, [("ops", "stock")]);
    // It is saved as a row to each row of the grid, a column to each column.
    assert_eq!(
        grid.heads(),
        ["Person", "Sign the lease", "Order the stock"]
    );
    let view = View {
        name: "Who does what",
        family: Family::Cross {
            rows: &["person", "team"],
            columns: &["task"],
            marks: MARKS,
        },
    };
    assert_eq!(Format::of(&view.family), Format::Csv);
    let printed = output::print(&PLANNER, &raci, &view, None);
    let lines = [
        "Kind,Item,Sign the lease,Order the stock",
        "Team,Operations,,A",
        "Person,Lena,R A,C",
        "Person,Sam,,R",
        "",
    ];
    assert_eq!(printed, lines.join("\r\n"));
    // With nothing to place, the grid is empty and says so by having no rows.
    let blank = fresh();
    let empty = output::cross(&blank, &["person"], &["task"], MARKS);
    assert!(empty.rows.is_empty() && empty.cells.is_empty() && empty.loose.is_empty());
}
