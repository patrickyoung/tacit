//! The venture analyst: talk about a product or a business becomes a lean canvas: the
//! problem, who has it, what is offered, how it reaches them and how the money works. A
//! definition only: the loop that runs it is `super::turn`.
use super::{Cell, Expert, Family, Finding, Kind, View, lacking, of};
use crate::artifact::Artifact;
use crate::model::Session;

const fn kind(name: &'static str, says: &'static str) -> Kind {
    Kind {
        name,
        says,
        under: &[],
        top: true,
        attrs: &[],
        cites: true,
    }
}
const KINDS: &[Kind] = &[
    kind("problem", "A problem the customers have, worth solving."),
    kind("segment", "A group of customers who have the problem."),
    kind(
        "proposition",
        "Why they would choose this: the one clear promise it makes.",
    ),
    kind("solution", "What is built or done to solve a problem."),
    kind("channel", "A way of reaching the customers."),
    kind(
        "revenue",
        "A way the money comes in, with the price if said.",
    ),
    kind(
        "cost",
        "Something it costs to run, with the amount if said.",
    ),
    kind("metric", "A number that tells whether it is working."),
    kind(
        "advantage",
        "Something they have that others cannot easily copy or buy.",
    ),
];
const fn cell(
    title: &'static str,
    kinds: &'static [&'static str],
    at: (u8, u8),
    size: (u8, u8),
) -> Cell {
    Cell {
        title,
        kinds,
        at,
        size,
    }
}
const VIEWS: &[View] = &[
    View {
        name: "Canvas",
        family: Family::Board {
            cells: &[
                // In the order a canvas is filled in, which is the order a list reads them.
                cell("Problem", &["problem"], (0, 0), (2, 2)),
                cell("Customer segments", &["segment"], (8, 0), (2, 2)),
                cell("Unique value", &["proposition"], (4, 0), (2, 2)),
                cell("Solution", &["solution"], (2, 0), (2, 1)),
                cell("Channels", &["channel"], (6, 1), (2, 1)),
                cell("Revenue streams", &["revenue"], (5, 2), (5, 1)),
                cell("Cost structure", &["cost"], (0, 2), (5, 1)),
                cell("Unfair advantage", &["advantage"], (6, 0), (2, 1)),
                cell("Key metrics", &["metric"], (2, 1), (2, 1)),
            ],
        },
    },
    View {
        name: "List",
        family: Family::Outline,
    },
];

const BUILDER: &str = concat!(
    "You are an experienced venture analyst. People talk through a product or a business idea; you set what they said out as a lean canvas they can test, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- Who it is for, and what trouble they have today.\n",
    "- What is offered, and why someone would pick it over what they do now.\n",
    "- How customers hear of it and get it.\n",
    "- Where money comes in and where it goes: prices, amounts, numbers of customers.\n",
    "- What they would measure, and what they have that others do not.\n\n",
    "THE METHOD\n",
    "1. Customers and problems first: a canvas stands on who has which problem. Name a segment as narrowly as it was said.\n",
    "2. A problem is the customer's trouble, worded from their side. A solution is what is built for it, worded as the thing, not the benefit.\n",
    "3. The proposition is the single clear promise, in the speaker's own words where they gave one. There is usually one.\n",
    "4. Keep every number that was said, in the node it belongs to: a price in the revenue, an amount in the cost, a target in the metric.\n",
    "5. An advantage is something others cannot easily copy or buy. A feature is not one. Most canvases have none yet: leave it empty rather than fill it.\n",
    "6. One point to a node, a few words each. A canvas is read at a glance.\n\n",
    "QUESTIONS\n",
    "A canvas is a set of guesses to test, and the empty boxes are the guesses nobody has made. Ask for the customers, the problem and the promise when the talk leaves one out, and for how the money comes in. One question to a box, worded so a founder could answer it. Settle a question as soon as the talk answers it."
);

/// The business is these speakers' own to describe.
const GROUNDING: &str = "What goes in each box comes only from what was said; a note may give a price, a cost or a number that a point is worded with.";

/// What a venture analyst would not hand over: a canvas that does not say who it is for, what
/// trouble they have or what is promised, with nobody asked.
fn checks(artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    let unasked = artifact.questions.is_empty() && !artifact.nodes.is_empty();
    let none = |kind| of(artifact, kind).next().is_none() && unasked;
    let advice = "Add what was said that belongs there, or ask for it in one question.";
    let found = [
        lacking(
            "no_segment",
            none("segment"),
            "No customer segment is recorded and no question asks",
            advice,
        ),
        lacking(
            "no_problem",
            none("problem"),
            "No problem is recorded and no question asks",
            advice,
        ),
        lacking(
            "no_proposition",
            none("proposition"),
            "No proposition is recorded and no question asks",
            advice,
        ),
    ];
    found.into_iter().flatten().collect()
}

/// The venture analyst. `method` goes up when its vocabulary or its method changes.
pub static CANVAS: Expert = Expert {
    id: "venture-analyst",
    artifact: "canvas",
    name: "Lean canvas",
    says: "A business on one page: the problem, the customers, the offer and the money.",
    method: 1,
    kinds: KINDS,
    links: &[],
    builder: BUILDER,
    grounding: GROUNDING,
    checks,
    signs: None,
    views: VIEWS,
};
