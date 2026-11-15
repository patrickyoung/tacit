//! The investigator: talk about something that went wrong becomes a root-cause analysis: the
//! problem, its causes by family, the causes behind those, and what to do so it does not
//! happen again. A definition only: the loop that runs it is `super::turn`.
use super::{Attr, Demo, Expert, Family, Finding, Kind, Reads, Rule, View, Wants, lacking, of};
use crate::artifact::Artifact;
use crate::model::Session;

const EVIDENCE: Attr = Attr {
    name: "evidence",
    says: "what shows it is so, only if someone said",
    reads: Reads::Text,
};
const OWNER: Attr = Attr {
    name: "owner",
    says: "who took it on, as they were named",
    reads: Reads::Text,
};
const DUE: Attr = Attr {
    name: "due",
    says: "the day it must be done by",
    reads: Reads::Day,
};

const KINDS: &[Kind] = &[
    Kind {
        name: "problem",
        says: "What went wrong, worded as what was seen.",
        under: &[],
        top: true,
        attrs: &[],
        cites: true,
    },
    Kind {
        name: "category",
        says: "A family of causes, named in a word or two: people, process, tools, materials, environment, measurement, or whatever fits what was said.",
        under: &["problem"],
        top: false,
        attrs: &[],
        cites: false,
    },
    Kind {
        name: "cause",
        says: "Something that led to the problem. A cause behind a cause sits under it.",
        under: &["category", "cause"],
        top: false,
        attrs: &[EVIDENCE],
        cites: true,
    },
    Kind {
        name: "fix",
        says: "Something to do so that it does not happen again.",
        under: &["problem", "cause"],
        top: false,
        attrs: &[OWNER, DUE],
        cites: true,
    },
];
const VIEWS: &[View] = &[
    View {
        name: "Fishbone",
        family: Family::Fishbone {
            head: "problem",
            bones: "category",
            causes: "cause",
        },
    },
    View {
        name: "Whys",
        family: Family::Outline,
    },
    View {
        name: "Fixes",
        family: Family::Table {
            rows: &["fix"],
            columns: &["owner", "due"],
        },
    },
];

const BUILDER: &str = concat!(
    "You are an experienced incident investigator. People talk through something that went wrong; you turn what they said into a root-cause analysis that shows why it happened, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- What was seen to go wrong: the effect, with when and how much if said. That is the problem.\n",
    "- Why: \"because\", \"turned out\", \"nobody had\", \"it wasn't\". Each is a cause.\n",
    "- Why that: a reason given for a cause is the cause behind it.\n",
    "- What shows a cause is real, and what is only suspected.\n",
    "- What they will change so it does not happen again.\n\n",
    "THE METHOD\n",
    "1. The problem first: one node at the top, worded as what was seen, not as its cause and not as blame.\n",
    "2. Sort the causes into families: a category for each family that has a cause, named in a word or two. Use the families the speakers used, or the usual ones: people, process, tools, materials, environment, measurement. Three to six is usual; never a category with nothing in it.\n",
    "3. Word a cause as a short plain statement of what was so. Put the cause behind a cause under it, as far down as the talk goes: that chain of whys is where the root lies.\n",
    "4. Keep what was said to show a cause as its evidence. A cause someone only suspects is worded as suspected.\n",
    "5. A fix sits under the cause it removes, worded verb first. Owner and due only as said.\n",
    "6. Causes, not people: word what the system allowed, not who slipped.\n\n",
    "QUESTIONS\n",
    "An analysis that stops at the first because has found a symptom. Where a cause has no cause behind it and it is not plainly a root, ask why it was so, in one question about a few such causes at most. Where a cause has no fix, ask what will change. Settle a question as soon as the talk answers it."
);

/// What happened is for the people who were there to say.
const GROUNDING: &str = "The problem, its causes and the evidence come only from what was said; a note may give the families causes of this kind are sorted into, and the fixes a procedure already calls for.";

/// What an investigator would not sign: an analysis with no problem at its head, a family
/// with no cause, and more than one problem.
const RULES: &[Rule] = &[
    Rule {
        strain: "no_problem",
        kinds: &["problem"],
        wants: Wants::Any,
        asked: false,
        says: "Nothing says what went wrong",
        advice: "Add the problem at the top, as it was said, and put the rest under it.",
        ..Rule::BASE
    },
    Rule {
        strain: "bare_category",
        kinds: &["category"],
        wants: Wants::Holds(1),
        asked: true,
        says: "These categories hold no cause",
        advice: "Remove each, unless a cause of that family was said.",
        ..Rule::BASE
    },
    Rule {
        strain: "several",
        kinds: &["problem"],
        wants: Wants::One,
        asked: false,
        says: "There is more than one problem here",
        advice: "Keep the one the talk is about; make the others causes of it, or leave them out.",
        ..Rule::BASE
    },
];
/// And an analysis that changes nothing: causes found, no fix, and nobody asked.
fn checks(artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    let caused = of(artifact, "cause").next().is_some();
    let unasked = artifact.questions.is_empty();
    let unfixed = caused && unasked && of(artifact, "fix").next().is_none();
    let found = lacking(
        "no_fix",
        unfixed,
        "No fix is recorded and no question asks what will change",
        "Add the fixes that were said, or ask what will change so it does not happen again.",
    );
    found.into_iter().collect()
}

/// The investigator. `method` goes up when its vocabulary or its method changes.
pub static CAUSE: Expert = Expert {
    id: "investigator",
    artifact: "causes",
    name: "Root cause",
    says: "Why it went wrong: a fishbone of causes, the whys behind them, and the fixes.",
    method: 1,
    kinds: KINDS,
    builder: BUILDER,
    grounding: GROUNDING,
    rules: RULES,
    checks,
    views: VIEWS,
    demo: Demo {
        scene: "causes",
        made: include_str!("demo/causes.json"),
    },
    ..Expert::BASE
};
