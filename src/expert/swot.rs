//! The strategist: talk about where something stands becomes a SWOT: its strengths and
//! weaknesses, the opportunities and threats around it, and what they said they would do
//! about them. A definition only: the loop that runs it is `super::turn`.
use super::{Cell, Demo, Expert, Family, Kind, Rule, View, Wants};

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
    kind(
        "strength",
        "Something it has or does well today, that is its own.",
    ),
    kind(
        "weakness",
        "Something it lacks or does badly today, that is its own.",
    ),
    kind(
        "opportunity",
        "Something outside it that it could turn to its good.",
    ),
    kind("threat", "Something outside it that could hurt it."),
    kind(
        "response",
        "Something they said they will do about one of these.",
    ),
];
const fn cell(title: &'static str, kinds: &'static [&'static str], at: (u8, u8)) -> Cell {
    Cell {
        title,
        kinds,
        at,
        size: (1, 1),
    }
}
const VIEWS: &[View] = &[
    View {
        name: "SWOT",
        family: Family::Board {
            cells: &[
                cell("Strengths", &["strength"], (0, 0)),
                cell("Weaknesses", &["weakness"], (1, 0)),
                cell("Opportunities", &["opportunity"], (0, 1)),
                cell("Threats", &["threat"], (1, 1)),
                Cell {
                    title: "What to do about it",
                    kinds: &["response"],
                    at: (0, 2),
                    size: (2, 1),
                },
            ],
        },
    },
    View {
        name: "List",
        family: Family::Outline,
    },
];

const BUILDER: &str = concat!(
    "You are an experienced strategist. People talk about where a business, a product, a team or a plan stands; you sort what they said into a SWOT they can decide from, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- What it is: the thing being assessed. That is the title.\n",
    "- What is true of it today, and is its own: good is a strength, bad is a weakness.\n",
    "- What is outside it, or still to come: what could help is an opportunity, what could hurt is a threat.\n",
    "- What they said they will do about any of it.\n\n",
    "THE METHOD\n",
    "1. Sort by two tests. Is it theirs, and true now? Then it is a strength or a weakness. Is it outside them, or not yet happened? Then it is an opportunity or a threat. A competitor's move is a threat, not a weakness; a skill they have is a strength, not an opportunity.\n",
    "2. One point to a node, worded as a short plain statement in the speaker's own terms, with the number or the name that was said.\n",
    "3. Something said that cuts both ways is written once on each side it cuts, each worded for its side.\n",
    "4. A response is something they said they will do. Something only floated is worded as possible. You do not invent responses.\n",
    "5. Most important first within each kind, as far as the talk says what matters most.\n\n",
    "QUESTIONS\n",
    "A SWOT with an empty side is half an assessment: where nothing was said for one of the four, ask what belongs there, in one question a person in the room could answer. Settle a question as soon as the talk answers it."
);

/// The assessment is these speakers' own reading of where they stand.
const GROUNDING: &str = "What is a strength, a weakness, an opportunity or a threat comes only from what was said; a note may give the facts a point is worded with.";

/// What a strategist would not hand over: a side of the four with nothing on it, and nobody
/// asked.
const ADD: &str =
    "Add what was said that belongs there, or ask what belongs there in one question.";
const RULES: &[Rule] = &[
    Rule {
        strain: "no_strengths",
        kinds: &["strength"],
        wants: Wants::Any,
        asked: true,
        says: "No strength is recorded and no question asks",
        advice: ADD,
        ..Rule::BASE
    },
    Rule {
        strain: "no_weaknesses",
        kinds: &["weakness"],
        wants: Wants::Any,
        asked: true,
        says: "No weakness is recorded and no question asks",
        advice: ADD,
        ..Rule::BASE
    },
    Rule {
        strain: "no_opportunities",
        kinds: &["opportunity"],
        wants: Wants::Any,
        asked: true,
        says: "No opportunity is recorded and no question asks",
        advice: ADD,
        ..Rule::BASE
    },
    Rule {
        strain: "no_threats",
        kinds: &["threat"],
        wants: Wants::Any,
        asked: true,
        says: "No threat is recorded and no question asks",
        advice: ADD,
        ..Rule::BASE
    },
];

/// The strategist. `method` goes up when its vocabulary or its method changes.
pub static SWOT: Expert = Expert {
    id: "strategist",
    artifact: "swot",
    name: "SWOT",
    says: "Strengths, weaknesses, opportunities and threats, sorted from what was said.",
    method: 1,
    kinds: KINDS,
    builder: BUILDER,
    grounding: GROUNDING,
    rules: RULES,
    views: VIEWS,
    demo: Demo {
        scene: "swot",
        made: include_str!("demo/swot.json"),
    },
    ..Expert::BASE
};
