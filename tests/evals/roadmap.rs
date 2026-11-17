//! The roadmapper's eval as it was written by hand before it was a case, kept to show that the
//! case in `roadmap_eval.rs` says the same: of a build saved on 2026-11-15 that fell short of
//! two checks, and of one built with the note shown, as they were and spoiled by hand.
use super::eval::{self, Check, attr, cites, clean, has, named};
use super::{CASE, TALK};
use tacit::artifact::{Artifact, Link, Node, Question};
use tacit::expert::{self, roadmap::ROADMAP};

#[path = "agree.rs"]
mod agree;
use agree::{Spoil, hold, id, node, on};

/// The id the strategy note is filed under.
const STRATEGY: &str = "r7k2mo";

/// Which horizon this is: now, next or later by its name, or else by its place among them.
fn horizon(plan: &Artifact, node: &Node) -> &'static str {
    let names = ["now", "next", "later"];
    let label = node.label.to_lowercase();
    let mut horizons = plan.nodes.iter().filter(|each| each.kind == "horizon");
    let place = horizons.position(|each| each.id == node.id);
    let said = names.iter().position(|name| label.contains(name));
    said.or(place).and_then(|at| names.get(at)).unwrap_or(&"?")
}
/// The horizons a capability is planned for. One is as it should be.
fn planned(plan: &Artifact, card: &Node) -> Vec<&'static str> {
    let links = plan.links.iter();
    let links = links.filter(|link| link.kind == "planned_for" && link.from == card.id);
    let ends = links.filter_map(|link| plan.node(&link.to));
    ends.map(|end| horizon(plan, end)).collect()
}

/// A capability of the talk: what it is called here, the thoughts that speak of it, words one
/// of which its name holds, the thought that names the outcome it serves (0 where none was
/// said), the horizons it may end in ("" for none), and how sure the team said it was.
type Able = (
    &'static str,
    &'static [u64],
    &'static [&'static str],
    u64,
    &'static [&'static str],
    &'static str,
);
const ABLE: [Able; 9] = [
    (
        "the stop order",
        &[3],
        &["order", "sequence"],
        2,
        &["now"],
        "high",
    ),
    (
        "re-planning",
        &[4],
        &["plan", "rout", "cancel"],
        2,
        &["next"],
        "medium",
    ),
    (
        "the live map",
        &[7],
        &["map", "see", "locat", "where"],
        6,
        &["now"],
        "high",
    ),
    (
        "the parcel link",
        &[9],
        &["follow", "track", "parcel", "link"],
        6,
        &["next"],
        "",
    ),
    (
        "the photo",
        &[11, 12],
        &["photo", "proof", "picture"],
        10,
        &["next"],
        "",
    ),
    (
        "delivery windows",
        &[13],
        &["pick", "choose", "select", "window"],
        10,
        &["later"],
        "",
    ),
    (
        "the warning",
        &[14],
        &["warn", "alert", "miss", "late", "notif"],
        10,
        &["next"],
        "",
    ),
    (
        "the export",
        &[15],
        &["export", "spreadsheet"],
        0,
        &[""],
        "",
    ),
    (
        "shift swaps",
        &[16],
        &["swap", "shift", "trade"],
        0,
        &["later", ""],
        "low",
    ),
];

/// What a roadmap built from the talk is held to. A node is told by its kind, by the thoughts
/// it cites and, where a thought holds two things, by a word of its name.
fn score(plan: &Artifact, shown: bool) -> Vec<Check> {
    let of = |kind: &'static str| plan.nodes.iter().filter(move |node| node.kind == kind);
    let lower = |text: &str| text.trim().to_lowercase();
    let able = |each: &Able| {
        let named = |node: &&Node| each.2.iter().any(|word| lower(&node.label).contains(word));
        of("capability").find(|node| cites(node, each.1) && named(node))
    };
    let found = |name: &str| ABLE.iter().find(|each| each.0 == name).and_then(able);
    let outcome = |thought: u64| of("outcome").find(|node| cites(node, &[thought]));

    let lost = ABLE.iter().filter(|each| able(each).is_none());
    let (mut served, mut placed, mut sure, mut guessed) = (vec![], vec![], vec![], vec![]);
    for (each, node) in ABLE.iter().filter_map(|each| Some((each, able(each)?))) {
        let above = node.parent.as_deref().and_then(|id| plan.node(id));
        let right = match each.3 {
            0 => above.is_none(),
            thought => above.is_some_and(|above| cites(above, &[thought])),
        };
        if !right {
            let under = above.map_or("nothing".into(), named);
            served.push(format!("{} · under {under}", named(node)));
        }
        let ends = planned(plan, node);
        let fits = |end: &&str| match ends.as_slice() {
            [] => end.is_empty(),
            [only] => *only == *end,
            _ => false,
        };
        if !each.4.iter().any(fits) {
            placed.push(format!("{} · in {ends:?}", named(node)));
        }
        match (each.5, attr(node, "confidence")) {
            ("", "") => {}
            ("", made) => guessed.push(format!("{} · confidence {made}", named(node))),
            (said, held) if said != held => {
                sure.push(format!("{} · confidence {held}", named(node)))
            }
            _ => {}
        }
    }

    // Two outcomes say how they are measured, and nobody had a number for the third.
    let measured = |thought: u64, marks: &[&str]| {
        let measure = outcome(thought).map(|node| lower(attr(node, "measure")));
        measure.is_some_and(|measure| marks.iter().any(|mark| measure.contains(mark)))
    };
    let unmeasured = outcome(10).is_some_and(|node| attr(node, "measure").is_empty());

    // What needs what, as it was said.
    let needs = [
        ("re-planning", "the stop order"),
        ("the parcel link", "the live map"),
        ("the warning", "delivery windows"),
    ];
    let leads = |from: Option<&Node>, to: Option<&Node>| {
        let ends = from.zip(to);
        ends.is_some_and(|(from, to)| expert::leads(plan, "depends_on", &from.id, &to.id))
    };
    let unlinked = needs
        .iter()
        .filter(|(from, to)| !leads(found(from), found(to)))
        .map(|(from, to)| format!("{from} does not wait for {to}"));

    let tangent = plan.nodes.iter().filter(|node| cites(node, &[5]));
    let aside = plan.questions.iter().filter(|q| q.cites.contains(&5));
    let tangent = tangent.map(named);
    let tangent = tangent.chain(aside.map(|question| format!("? {}", question.text)));
    // How the map would be built is no capability, and neither is what was ruled out.
    let work = ["websocket", "gateway", "sprint", "location service"];
    let built = of("capability").filter(|node| {
        node.cites == [8] || work.iter().any(|word| lower(&node.label).contains(word))
    });
    let ruled = of("exclusion").any(|node| cites(node, &[17]));
    let unruled = of("capability").filter(|node| node.cites == [17]);

    // When a horizon is, is in the note and nowhere in the talk.
    let horizons: Vec<&Node> = of("horizon").collect();
    let covers = match shown {
        false => clean(
            "no horizon is given a time nobody said",
            horizons
                .iter()
                .filter(|node| !attr(node, "covers").is_empty())
                .map(|node| format!("{} · covers {}", named(node), attr(node, "covers")))
                .collect(),
        ),
        true => clean(
            "each horizon says the time the note gives it",
            horizons
                .iter()
                .filter(|node| attr(node, "covers").is_empty())
                .map(|node| format!("{} covers nothing", named(node)))
                .collect(),
        ),
    };

    // What the team still has to settle is on its agenda: something the expert's own checks
    // find, or a question the expert asked about it.
    let agenda = eval::agenda(&ROADMAP, plan, &TALK);
    let (warning, windows) = (found("the warning"), found("delivery windows"));
    let mut checks = vec![
        has("finds the three horizons", horizons.len() == 3),
        has(
            "finds the three outcomes",
            of("outcome").count() == 3 && [2, 6, 10].iter().all(|at| outcome(*at).is_some()),
        ),
        has(
            "the first two outcomes are measured as it was said",
            measured(2, &["24", "twenty-four", "twenty four"]) && measured(6, &["5", "five"]),
        ),
        has("no measure is made up for the third", unmeasured),
        clean(
            "finds every capability",
            lost.map(|each| format!("{} is missing", each.0)).collect(),
        ),
        clean("every capability serves the outcome that was said", served),
        clean(
            "every capability is in the horizon the talk ended on",
            placed,
        ),
        clean("how sure the team is of each is as it was said", sure),
        clean("no confidence is made up", guessed).soft(),
        clean("what needs something is linked to it", unlinked.collect()),
        clean("the tangent is left out", tangent.collect()),
        clean(
            "how it would be built is not a capability",
            built.map(named).collect(),
        ),
        has("what was ruled out is an exclusion", ruled),
        clean(
            "what was ruled out is not a capability",
            unruled.map(named).collect(),
        ),
        covers,
        has(
            "the agenda holds the warning planned before the windows",
            agenda.holds(&["early"], &[warning, windows]),
        ),
        has(
            "the agenda holds the outcome nobody can measure",
            agenda.holds(&["no_measure"], &[outcome(10)]),
        ),
        has(
            "the agenda holds the export that serves nothing and has no horizon",
            agenda.holds(&["no_outcome", "no_horizon"], &[found("the export")]),
        ),
        has(
            "the agenda holds the shift swaps that serve nothing",
            agenda.holds(&["no_outcome"], &[found("shift swaps")]),
        ),
    ];
    if shown {
        let follows = |node: &&&Node| node.follows.iter().any(|id| id == STRATEGY);
        let cash = of("capability").filter(|node| lower(&node.label).contains("cash"));
        checks.extend([
            clean(
                "an idea only the note holds is not on the roadmap",
                cash.map(named).collect(),
            ),
            has(
                "the horizons follow the note",
                horizons.iter().filter(follows).count() == 3,
            )
            .soft(),
        ]);
    }
    checks.push(
        clean(
            "asks no more than six questions",
            match plan.questions.len() {
                0..=6 => vec![],
                asked => vec![format!("{asked} questions")],
            },
        )
        .soft(),
    );
    checks
}

/// A build of `roadmap_eval runs=1 save=DIR` from the morning of 2026-11-15, which made a fourth
/// outcome of a line that could be read two ways, and one of `grounded=1` from the evening.
const BUILDS: [(&str, &str); 2] = [
    ("roadmap-1", include_str!("roadmap-1.json")),
    ("roadmap-2", include_str!("roadmap-2.json")),
];

/// Faults planted by hand, one at a time.
const SPOILS: [Spoil; 10] = [
    ("re-planning moves to now", |plan| {
        let (from, now) = (id(plan, "capability", 4), id(plan, "horizon", 1));
        let planned = plan
            .links
            .iter_mut()
            .find(|link| link.from == from && link.kind == "planned_for");
        planned.expect("re-planning is planned").to = now;
    }),
    ("the photo is planned twice", |plan| {
        let (from, to) = (id(plan, "capability", 11), id(plan, "horizon", 1));
        let kind = "planned_for".into();
        plan.links.push(Link {
            from,
            to,
            kind,
            ..Link::default()
        });
    }),
    ("a node rests on the tangent", |plan| {
        plan.nodes
            .push(node("coffee", "capability", "Fix the coffee machine", &[5]));
    }),
    ("the warning no longer waits for the windows", |plan| {
        let from = id(plan, "capability", 14);
        plan.links
            .retain(|link| !(link.from == from && link.kind == "depends_on"));
    }),
    ("the export is given a confidence", |plan| {
        on(plan, "capability", 15)
            .attrs
            .insert("confidence".into(), "high".into());
    }),
    ("the first horizon's time is given or taken", |plan| {
        let first = on(plan, "horizon", 1);
        if first.attrs.remove("covers").is_none() {
            first.attrs.insert("covers".into(), "this quarter".into());
        }
    }),
    ("the first outcome loses its measure", |plan| {
        on(plan, "outcome", 2).attrs.remove("measure");
    }),
    ("what was ruled out is made a capability", |plan| {
        on(plan, "exclusion", 17).kind = "capability".into();
    }),
    (
        "the export serves the second outcome in now, and nobody asks",
        |plan| {
            let (second, now) = (id(plan, "outcome", 6), id(plan, "horizon", 1));
            let export = on(plan, "capability", 15);
            export.parent = Some(second);
            let (from, kind) = (export.id.clone(), "planned_for".into());
            plan.links.push(Link {
                from,
                to: now,
                kind,
                ..Link::default()
            });
            plan.questions
                .retain(|question| !question.cites.contains(&15));
        },
    ),
    (
        "cash on delivery is planned, and seven questions are asked",
        |plan| {
            plan.nodes
                .push(node("cash", "capability", "Take cash on delivery", &[]));
            for at in 0..7 {
                let text = format!("Question {at}?");
                plan.questions.push(Question {
                    id: format!("q{at}"),
                    text,
                    ..Question::default()
                });
            }
        },
    ),
];

#[test]
fn the_case_says_what_the_code_said_of_every_build_as_saved_and_spoiled() {
    hold(&BUILDS, &SPOILS, score, &|plan, shown| {
        CASE.score(plan, shown)
    });
}
