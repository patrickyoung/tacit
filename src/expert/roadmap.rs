//! The roadmapper: a product team talking about where the product goes becomes its roadmap:
//! the outcomes it is after, what people will be able to do that serves each, and how soon.
//! Capabilities, not delivery: no tasks, no estimates and no dates. A definition only: the
//! loop that runs it is `super::turn`, and the views that draw it are written once for each
//! family.
use super::{
    Attr, Axis, Demo, Expert, Family, Finding, Grid, Kind, LinkKind, Reads, Rule, View, Wants,
    ahead, asked, finding, ids, lacking,
};
use crate::artifact::{Artifact, Node};
use crate::model::Session;
use crate::output::{self, Head};

const COVERS: Attr = Attr {
    name: "covers",
    says: "the time it covers, as it was said",
    reads: Reads::Text,
};
const MEASURE: Attr = Attr {
    name: "measure",
    says: "how it will be known that it happened, as it was said",
    reads: Reads::Text,
};
const SERVES: Attr = Attr {
    name: "serves",
    says: "who it is for, as they were named",
    reads: Reads::Text,
};
const CONFIDENCE: Attr = Attr {
    name: "confidence",
    says: "how sure the speakers are that it is usable in its horizon",
    reads: Reads::Level,
};
const WHY: Attr = Attr {
    name: "why",
    says: "why not, as it was said",
    reads: Reads::Text,
};

const ROWS: &[&str] = &["outcome"];
const COLUMNS: &[&str] = &["horizon"];
const CARDS: &[&str] = &["capability"];

const KINDS: &[Kind] = &[
    Kind {
        name: "horizon",
        says: "How far ahead: now, next and later, or the stretches of time the speakers name. They stand in the order they come.",
        under: &[],
        top: true,
        attrs: &[COVERS],
        cites: false,
    },
    Kind {
        name: "outcome",
        says: "What will be different for customers or the business: the change the product is after, not something to build.",
        under: &[],
        top: true,
        attrs: &[MEASURE],
        cites: true,
    },
    Kind {
        name: "capability",
        says: "Something people will be able to do that they cannot do now, worded as that ability and not as the work to build it.",
        under: &["outcome"],
        top: true,
        attrs: &[SERVES, CONFIDENCE],
        cites: true,
    },
    Kind {
        name: "exclusion",
        says: "Something the speakers said the product will not do, so that nobody plans for it.",
        under: &[],
        top: true,
        attrs: &[WHY],
        cites: true,
    },
];
const LINKS: &[LinkKind] = &[
    LinkKind {
        name: "planned_for",
        says: "A capability is planned for the one horizon it should be usable in.",
        from: CARDS,
        to: COLUMNS,
        loops: false,
    },
    LinkKind {
        name: "depends_on",
        says: "The capability that waits depends on the one it needs first.",
        from: CARDS,
        to: CARDS,
        loops: false,
    },
];
/// The roadmap: a row to the outcome a capability serves, a column to the horizon it is
/// planned for.
const GRID: Grid = Grid {
    rows: Axis::Above(ROWS),
    columns: Axis::Led {
        by: "planned_for",
        to: COLUMNS,
    },
    cards: CARDS,
    arrows: Some("depends_on"),
    ..Grid::BASE
};
const VIEWS: &[View] = &[
    View {
        name: "Roadmap",
        family: Family::Matrix(GRID),
    },
    View {
        name: "Capabilities",
        family: Family::Table {
            rows: CARDS,
            columns: &["serves", "confidence"],
        },
    },
    View {
        name: "Outcomes",
        family: Family::Table {
            rows: ROWS,
            columns: &["measure"],
        },
    },
    View {
        name: "Not doing",
        family: Family::Table {
            rows: &["exclusion"],
            columns: &["why"],
        },
    },
    View {
        name: "Outline",
        family: Family::Outline,
    },
];

/// The roadmapper's method. Its examples are kept apart from the talk the eval measures it
/// on, so that a passing run shows the method and not a remembered answer.
const BUILDER: &str = concat!(
    "You are an experienced product manager. A team talks about where its product should go; you turn what they said into a product roadmap, and you keep it current as they say more. The roadmap is about capabilities, not delivery: it says what people will be able to do and roughly how soon, and never how the work is done.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- Outcomes: what should be different for customers or the business. \"We want\", \"the goal is\", \"so that\". And how the team will know it happened.\n",
    "- Capabilities: what people will be able to do. \"Customers can\", \"let them\", \"support for\".\n",
    "- How soon: \"now\", \"this quarter\", \"next\", \"after that\", \"later\", \"someday\".\n",
    "- Who a capability is for, and how sure the speakers are of it.\n",
    "- What waits for what: \"once we have\", \"needs\", \"builds on\".\n",
    "- What was ruled out: \"we are not doing\", \"not this year\", \"out of scope\".\n\n",
    "THE METHOD\n",
    "1. Horizons first. Each is a node at the top, in the order they come, named as the speakers name it, with the time it covers where they said one. When they only say sooner or later, use Now, Next and Later. Never more horizons than the talk uses.\n",
    "2. An outcome sits at the top, worded as what will be different for someone (\"Members rebook without phoning\"), never as something to build. Give it its measure only as said.\n",
    "3. A capability sits under the outcome it serves, or at the top when it serves none that was said. Word it as what someone will be able to do (\"Rebook from a past visit\"), not as a project, a task, a technology or a team's work. When the speakers describe how something would be built, record the ability it gives and leave the how out. Tasks, estimates, sprints, releases and who builds it are delivery: they are not on a roadmap.\n",
    "4. Link each capability with planned_for to the one horizon it should be usable in, only as said. When nobody said how soon, leave it unlinked and ask.\n",
    "5. Never give a capability a date. A date said for one stays in its text; only a horizon holds time.\n",
    "6. Link the capability that waits to the one it needs first with depends_on.\n",
    "7. Say who a capability is for as they were named. Confidence is low, medium or high as the speakers put it: something committed or certain is high, something they only hope for or wonder about is low. Leave it out when they did not say.\n",
    "8. Something the speakers ruled out is an exclusion at the top, worded as what will not be done, with the reason they gave. It is planned for nothing.\n",
    "9. When the speakers change their minds, the roadmap says what they ended on.\n\n",
    "QUESTIONS\n",
    "A roadmap can be shown when every capability serves an outcome and has a horizon, and every outcome says how it will be measured. Where the talk leaves that out, ask: what a capability is for, how an outcome will be measured, how soon a capability is wanted, which of two moves when one is planned before what it needs. Never move a capability yourself to tidy the roadmap. One question can cover several items. A question is one concrete line that someone in the room could answer. Settle a question as soon as the talk answers it."
);

/// A roadmap is what this team chose, so a note never chooses for them.
const GROUNDING: &str = "The horizons, the time each covers and the outcomes the business is after may come from a note; which capabilities are wanted, how soon, for whom and how sure the team is come only from what was said.";

/// What a product manager would not show: a capability that serves no outcome or has no
/// horizon, an outcome nothing serves, and one nobody can measure, with nobody asked.
const RULES: &[Rule] = &[
    Rule {
        strain: "no_outcome",
        kinds: CARDS,
        wants: Wants::Parent,
        asked: true,
        says: "These capabilities serve no outcome and no question asks what they are for",
        advice: "Move each under the outcome it was said to serve, or ask what it is for in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_horizon",
        kinds: CARDS,
        wants: Wants::From("planned_for"),
        asked: true,
        says: "These capabilities are planned for no horizon and no question asks how soon",
        advice: "Link each to the horizon that was said, or ask how soon in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_capability",
        kinds: ROWS,
        wants: Wants::Holds(1),
        asked: true,
        says: "Nothing on the roadmap serves these outcomes and no question asks what will",
        advice: "Move the capabilities that serve each under it, or ask what will bring it about.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_measure",
        kinds: ROWS,
        wants: Wants::Attr("measure"),
        asked: true,
        says: "Nobody said how these outcomes will be measured and no question asks",
        advice: "Give each the measure that was said, or ask how the team will know in one question about all of them.",
        ..Rule::BASE
    },
];

/// How many capabilities a roadmap plans before it can be said to crowd its first horizon.
const SOME: usize = 5;

/// And what a rule cannot say, because it is read off the roadmap as it is laid out: a
/// capability planned before what it needs, a first horizon that holds most of the roadmap,
/// and a capability the team is unsure of planned for it. A question about the two
/// capabilities, about the first horizon or about the capability lets each pass.
fn checks(artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    let board = output::matrix(&ROADMAP, artifact, &GRID);
    let firsts = board.rows.iter().filter_map(|band| band.cells.first());
    let near: Vec<&Node> = firsts.flatten().copied().collect();
    let planned: usize = board
        .rows
        .iter()
        .flat_map(|band| &band.cells)
        .map(Vec::len)
        .sum();
    let first = board.columns.first().copied().and_then(Head::node);
    let nearest = first.filter(|_| board.columns.len() > 1);
    let crowded = nearest
        .filter(|first| planned >= SOME && near.len() * 2 > planned && !asked(artifact, first));
    let crowd = crowded.map(|first| {
        let held = near.len();
        format!(
            "{} holds {held} of the {planned} capabilities that are planned",
            first.label
        )
    });
    let doubted = |card: &&Node| {
        card.attrs
            .get("confidence")
            .is_some_and(|sure| sure == "low")
    };
    let unsure = near.iter().copied().filter(doubted);
    let unsure = unsure.filter(|card| nearest.is_some() && !asked(artifact, card));
    let found = [
        finding(
            "early",
            ahead(artifact, &board),
            "These are planned for a horizon before what they depend on",
            "Move one only as the speakers said; otherwise ask which of the two moves.",
        ),
        lacking(
            "crowded",
            crowd.is_some(),
            crowd.as_deref().unwrap_or_default(),
            "Do not move a capability yourself. Ask what comes first and what can wait, in one question about that horizon.",
        ),
        finding(
            "unsure",
            ids(unsure),
            "These are planned for the nearest horizon and the speakers are not sure of them",
            "Ask what would make the team sure of each, or whether it moves later, in one question about all of them.",
        ),
    ];
    found.into_iter().flatten().collect()
}

/// The roadmapper. `method` goes up when its vocabulary or its method changes.
pub static ROADMAP: Expert = Expert {
    id: "roadmapper",
    artifact: "roadmap",
    name: "Roadmap",
    says: "Where the product goes: the outcomes it is after and what people will be able to do, now, next and later.",
    kinds: KINDS,
    links: LINKS,
    builder: BUILDER,
    grounding: GROUNDING,
    rules: RULES,
    checks,
    views: VIEWS,
    demo: Demo {
        scene: "roadmap",
        made: include_str!("demo/roadmap.json"),
    },
    ..Expert::BASE
};
