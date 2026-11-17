//! The goal setter: a team talking about what it is after this quarter becomes its OKRs: a few
//! objectives, each with the key results that would show it was reached, and the work kept
//! apart under the key result it serves. A definition only: the loop that runs it is
//! `super::turn`, and the views that draw it are written once for each family.
use super::{Attr, Demo, Expert, Family, Kind, LinkKind, Reads, Rule, View, Wants};
use crate::artifact;

const OWNER: Attr = Attr {
    name: "owner",
    says: "who answers for it, as they were named",
    reads: Reads::Text,
};
const FROM: Attr = Attr {
    name: "from",
    says: "where the measure stands now, with its unit, as it was said",
    reads: Reads::Text,
};
const TO: Attr = Attr {
    name: "to",
    says: "where the measure should stand at the end, with its unit, as it was said",
    reads: Reads::Text,
};
const CONFIDENCE: Attr = Attr {
    name: "confidence",
    says: "how sure the speakers are it will be reached",
    reads: Reads::Level,
};

const OBJECTIVES: &[&str] = &["objective"];
const RESULTS: &[&str] = &["key_result"];

const KINDS: &[Kind] = &[
    Kind {
        name: "objective",
        says: "What the team is after this period, worded as a change in the world and not as work to do.",
        under: &[],
        top: true,
        attrs: &[OWNER],
        cites: true,
    },
    Kind {
        name: "key_result",
        says: "A measure that would show an objective was reached, with where it stands now and where it should stand.",
        under: OBJECTIVES,
        top: false,
        attrs: &[FROM, TO, OWNER, CONFIDENCE],
        cites: true,
    },
    Kind {
        name: "initiative",
        says: "Work the team will do to move a key result. It is kept apart from the result it serves, which it does not measure.",
        under: RESULTS,
        top: true,
        attrs: &[],
        cites: true,
    },
];
const LINKS: &[LinkKind] = &[];
const VIEWS: &[View] = &[
    View {
        name: "Outline",
        family: Family::Outline,
    },
    View {
        name: "Objectives",
        family: Family::Lanes {
            lanes: OBJECTIVES,
            // The work is a card too, in the lane of the objective its key result measures.
            cards: &["key_result", "initiative"],
        },
    },
    View {
        name: "Key results",
        family: Family::Table {
            rows: RESULTS,
            columns: &["from", "to", "owner", "confidence"],
        },
    },
    View {
        name: "Tree",
        // Each box is led to by the one it sits under: an objective, its key results, the
        // work under each.
        family: Family::Graph {
            boxes: &["objective", "key_result", "initiative"],
            arrows: artifact::PARENT,
        },
    },
];

/// The goal setter's method. Its examples are kept apart from the talk an eval would measure
/// it on, so that a passing run shows the method and not a remembered answer.
const BUILDER: &str = concat!(
    "You are an experienced coach of objectives and key results. A team talks about what it wants to achieve in a period; you turn what they said into its OKRs, and you keep them current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- Objectives: what the team is after. \"We want\", \"the goal is\", \"the big thing this quarter\".\n",
    "- Key results: how they will know. A measure, where it stands now and where it should be: \"from 31 to 50\", \"down to ten minutes\".\n",
    "- Who answers for each, and how sure they are that it can be reached.\n",
    "- The work they plan to do to get there: \"we are building\", \"we will run\", \"the project is\".\n\n",
    "THE METHOD\n",
    "1. An objective sits at the top, worded as a change that someone would notice (\"Onboarding stops losing people\"), never as work to do. Give its owner only as said.\n",
    "2. A key result sits under the one objective it measures. Word it as the measure (\"Activation within a week\"), never as work. Give from and to as they were said, each with its unit. A key result without a measure and a target is not yet one: ask for them.\n",
    "3. Never work out a target, a baseline or a progress figure yourself. Where the speakers gave only one of the two, set that one and ask for the other.\n",
    "4. Owner is the person named for it, never the speaker by guess. Confidence is low, medium or high as the speakers put it: certain or sure is high, doubtful or stretching is low. Leave it out when they did not say.\n",
    "5. Work to do is an initiative, under the key result it was said to move. When the work serves two key results, put it under the one the speakers named first and say the other in its text. Work said with no key result stays at the top, and is asked about.\n",
    "6. Do not turn work into a key result, nor a key result into work. \"Launch the new wizard\" is an initiative; \"activation reaches 50 percent\" is a key result.\n",
    "7. Keep few: no more than five objectives, and no more than five key results under one. Where the speakers named more, keep what they stressed and ask which of the rest matter most.\n",
    "8. When the speakers change their minds, the OKRs say what they ended on.\n\n",
    "QUESTIONS\n",
    "OKRs can be shown when every objective has two to five key results, every key result has a target and an owner, and every initiative serves a key result. Where the talk leaves that out, ask: what else would show an objective was reached, where a measure should end up, who answers for it, which key result a piece of work is meant to move. One question can cover several items. A question is one concrete line that someone in the room could answer. Settle a question as soon as the talk answers it."
);

/// Goals are what this team chose, so a note never chooses them.
const GROUNDING: &str = "The measures the business already reports and where they stand now may come from a note; what the team is after, the targets, the owners, how sure they are and the work they plan come only from what was said.";

/// What a coach would not hand over: an objective with too few key results or too many, a key
/// result with no target or nobody to answer for it, too many objectives, and work that serves
/// no key result, with nobody asked.
const RULES: &[Rule] = &[
    Rule {
        strain: "few_results",
        kinds: OBJECTIVES,
        wants: Wants::Under {
            of: RESULTS,
            least: 2,
            most: usize::MAX,
        },
        asked: true,
        says: "These objectives have fewer than two key results and no question asks what else would show them reached",
        advice: "Add the key results that were said, or ask what else would show each reached, in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "many_results",
        kinds: OBJECTIVES,
        wants: Wants::Under {
            of: RESULTS,
            least: 0,
            most: 5,
        },
        asked: true,
        says: "These objectives have more than five key results and no question asks which matter most",
        advice: "Keep the five the speakers stressed, or ask which matter most in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "many_objectives",
        kinds: OBJECTIVES,
        wants: Wants::Most(5),
        says: "There are more than five objectives",
        advice: "Keep the five the speakers stressed and ask which of the rest matter most; a question does not excuse the sixth.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_target",
        kinds: RESULTS,
        wants: Wants::Attr("to"),
        asked: true,
        says: "These key results have no target and no question asks where they should end",
        advice: "Give each the target that was said, or ask where it should end in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_owner",
        kinds: &["objective", "key_result"],
        wants: Wants::Attr("owner"),
        asked: true,
        says: "Nobody was said to answer for these and no question asks who",
        advice: "Give each the owner that was said, or ask who answers for them in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_key_result",
        kinds: &["initiative"],
        wants: Wants::Parent,
        asked: true,
        says: "This work serves no key result and no question asks which it moves",
        advice: "Move each under the key result it was said to move, or ask which it moves in one question about all of them.",
        ..Rule::BASE
    },
];

/// The goal setter. `method` goes up when its vocabulary or its method changes.
pub static OKRS: Expert = Expert {
    id: "goal-setter",
    artifact: "okrs",
    name: "OKRs",
    says: "What the team is after: objectives, the key results that would show them reached, and the work behind each.",
    kinds: KINDS,
    links: LINKS,
    builder: BUILDER,
    grounding: GROUNDING,
    rules: RULES,
    views: VIEWS,
    demo: Demo {
        scene: "okrs",
        made: include_str!("demo/okrs.json"),
    },
    ..Expert::BASE
};
