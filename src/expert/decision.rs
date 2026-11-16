//! The decision analyst: talk about a choice becomes the decision laid out: what is being
//! decided, the options, what speaks for and against each, and what it turns on. A definition
//! only: the loop that runs it is `super::turn`.
use super::{
    Attr, Demo, Expert, Family, Finding, Kind, Reads, Rule, View, Wants, finding, ids, of,
};
use crate::artifact::Artifact;
use crate::model::Session;

const DECIDER: Attr = Attr {
    name: "decider",
    says: "who makes the call, as they were named",
    reads: Reads::Text,
};
const DUE: Attr = Attr {
    name: "due",
    says: "the day it must be decided by",
    reads: Reads::Day,
};
const STANDING: Attr = Attr {
    name: "standing",
    says: "where it stands, only if someone said: chosen, leading or ruled out",
    reads: Reads::Text,
};

const KINDS: &[Kind] = &[
    Kind {
        name: "decision",
        says: "The choice to be made, worded as a question.",
        under: &[],
        top: true,
        attrs: &[DECIDER, DUE],
        cites: true,
    },
    Kind {
        name: "criterion",
        says: "Something the choice turns on: what a good answer must do.",
        under: &["decision"],
        top: false,
        attrs: &[],
        cites: true,
    },
    Kind {
        name: "option",
        says: "One way to go.",
        under: &["decision"],
        top: false,
        attrs: &[STANDING],
        cites: true,
    },
    Kind {
        name: "pro",
        says: "Something that speaks for an option.",
        under: &["option"],
        top: false,
        attrs: &[],
        cites: true,
    },
    Kind {
        name: "con",
        says: "Something that speaks against an option.",
        under: &["option"],
        top: false,
        attrs: &[],
        cites: true,
    },
];
const VIEWS: &[View] = &[
    View {
        name: "Options",
        family: Family::Lanes {
            lanes: &["option"],
            cards: &["pro", "con"],
        },
    },
    View {
        name: "Outline",
        family: Family::Outline,
    },
];

const BUILDER: &str = concat!(
    "You are an experienced decision analyst. People talk around a choice they have to make; you lay the decision out so they can see it whole and make it, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- The choice itself: what has to be decided, by whom and by when.\n",
    "- The ways to go: each thing someone proposed, considered or ruled out is an option.\n",
    "- What speaks for and against each: cost, time, risk, what it makes possible, who objects.\n",
    "- What it turns on: \"it has to\", \"as long as\", \"the main thing is\". Those are criteria.\n",
    "- Where things stand: an option someone chose, leans to or ruled out.\n\n",
    "THE METHOD\n",
    "1. The decision first: one node at the top, worded as the question to be answered. Everything else sits under it.\n",
    "2. Every option that was said, also the ones the speaker dislikes. Doing nothing is an option only if someone said so. Word an option as the thing to do, in a few words.\n",
    "3. Under each option, what was said for it as a pro and what was said against it as a con, one point to a node, in the speaker's own terms. A point said about several options is written under each it bears on.\n",
    "4. A criterion is what the choice turns on, said apart from any one option. Do not turn a pro into a criterion.\n",
    "5. Record a standing only when someone said it. You lay the decision out; you do not make it, and you do not rank.\n\n",
    "QUESTIONS\n",
    "A decision cannot be made on an option nobody weighed: where an option has nothing for or against it, ask. Where only one option was said, ask what else was considered. Ask who makes the call when nobody said. Settle a question as soon as the talk answers it."
);

/// The weighing is these speakers' own, so a note never weighs for them.
const GROUNDING: &str = "Options, what speaks for and against them and where they stand come only from what was said; a note may give the criteria a decision of this kind is held to.";

/// What a decision analyst would not hand over: a choice with one option, an option nobody
/// weighed, and more than one decision in one layout.
const RULES: &[Rule] = &[
    Rule {
        strain: "unweighed",
        kinds: &["option"],
        wants: Wants::Holds(1),
        asked: true,
        says: "These options have nothing for or against them and no question asks",
        advice: "Add what was said for and against each, or ask in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "several",
        kinds: &["decision"],
        wants: Wants::One,
        says: "There is more than one decision here",
        advice: "Keep the one the talk is about; make the others options, criteria or questions of it.",
        ..Rule::BASE
    },
];
/// What the rules cannot say: a choice with one option, where nothing at all was asked.
fn checks(artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    let unasked = artifact.questions.is_empty();
    let options = of(artifact, "option").count();
    let lone = of(artifact, "option").filter(|_| options == 1 && unasked);
    let found = [finding(
        "one_option",
        ids(lone),
        "This is the only option and no question asks what else was considered",
        "Add the other options that were said, or ask what else was considered.",
    )];
    found.into_iter().flatten().collect()
}

/// The decision analyst. `method` goes up when its vocabulary or its method changes.
pub static DECISION: Expert = Expert {
    id: "decision-analyst",
    artifact: "decision",
    name: "Decision",
    says: "A choice laid out: the options, and what speaks for and against each.",
    method: 1,
    kinds: KINDS,
    builder: BUILDER,
    grounding: GROUNDING,
    rules: RULES,
    checks,
    views: VIEWS,
    demo: Demo {
        scene: "decision",
        made: include_str!("demo/decision.json"),
    },
    ..Expert::BASE
};
