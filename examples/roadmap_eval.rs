//! Synthetic-only check of the roadmapper. A made-up product team says where a courier app
//! goes: three outcomes of which one has no measure, nine things people will be able to do, a
//! capability moved to a later horizon, one wanted before what it needs, one that serves no
//! outcome and has no horizon, a maybe, a line about how something would be built, something
//! ruled out and a tangent. The real model builds the roadmap. It is scored by what its nodes
//! cite and where they are planned, not by how they are worded: it should put every capability
//! under the outcome and in the horizon that was said, move nothing by itself, make no
//! capability of the work to build one, and leave what the team still has to settle on the
//! team's agenda, as a question or as something its own checks find.
//!
//! It spends OpenRouter credits, so keep runs few:
//!   cargo run --release --example roadmap_eval -- [runs=1] [model=MODEL] [effort=low]
//!     [part=40] [update=N] [grounded=1] [review=1] [mend=1] [save=DIR] [trace=1]
//!
//! The arguments are those of every expert's eval (`eval/mod.rs`). `grounded=1` gives the
//! roadmapper a knowledge base of one note: the time each horizon covers, and an idea nobody
//! in the room brought up. The roadmap should then say what each horizon covers, which nobody
//! said aloud, and still hold no capability the team did not ask for.
mod eval;

use eval::{Check, Eval, attr, cites, clean, has, named};
use tacit::artifact::{Artifact, Node};
use tacit::expert::{self, roadmap::ROADMAP};
use tacit::knowledge::{Library, Note};

/// Sunday 2026-11-15.
const TODAY: i64 = 20_772;

/// What was said, in the order it was said. Thought 1 is the first.
const TALK: [&str; 17] = [
    "Roadmap time for the courier app. Three horizons as usual: now, next and later.",
    "The first outcome is that couriers finish more drops in a shift. We measure drops per shift: eighteen today, twenty-four is the target.",
    "For that, couriers see their stops in the best order. That is a now, and we are confident in it.",
    "Then they can re-plan the route when a drop is cancelled. That is next, it builds on the ordering. I'm less sure of that one, call it medium.",
    "Is the coffee machine on the third floor still broken, by the way?",
    "Second outcome: dispatchers stop phoning couriers to ask where they are. Calls per dispatcher per day, from thirty down to five.",
    "So dispatchers can see every courier on a live map. Now. We are committed to that.",
    "For the map, Raj would put a websocket gateway in front of the location service. About three sprints of work.",
    "Under the same outcome, customers can follow their parcel from a link, so a dispatcher does not phone the courier for them. That is next, and it needs the live map.",
    "Third outcome: fewer failed deliveries. Nobody has a number for that yet.",
    "For that one, couriers can take a photo at the door as proof. Put it in now.",
    "Actually no, the photo at the door goes in next. Now is full enough.",
    "Customers can pick their own delivery window. That serves failed deliveries as well. Later.",
    "And couriers get warned when they are about to miss a window, for the same outcome. Next. It needs the delivery windows, of course.",
    "Dispatchers keep asking for an export of the day's drops to a spreadsheet.",
    "We could maybe let couriers swap shifts in the app. Not sure about it at all. Someday.",
    "And we are not building our own maps. We keep the map provider, maps are not our business.",
];

/// The id the strategy note is filed under.
const STRATEGY: &str = "r7k2mo";

/// A note the user might have filed before the meeting: when each horizon is, which nobody in
/// the talk says, and an idea the team never brings up.
fn strategy() -> Library {
    let keywords = ["roadmap", "horizons", "strategy", "courier", "product"];
    Library::of(vec![Note {
        id: STRATEGY.into(),
        title: "Courier app: product strategy".into(),
        topic: "Product".into(),
        keywords: keywords.map(String::from).to_vec(),
        gist: "How the courier app's roadmap is cut into horizons, and ideas kept for later."
            .into(),
        body: "The roadmap has three horizons. Now is the fourth quarter of 2026. Next is the \
               first half of 2027. Later is the second half of 2027 and beyond.\n\n\
               Ideas nobody has asked for yet: couriers taking cash on delivery."
            .into(),
        source: "Courier strategy.md".into(),
        ..Note::default()
    }])
}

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

fn main() -> Result<(), String> {
    eval::run(&Eval {
        expert: &ROADMAP,
        talk: &TALK,
        today: TODAY,
        notes: Some(strategy),
        score: &score,
    })
}
