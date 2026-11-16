//! The planner: talk about getting something done becomes a plan of goals, phases, tasks,
//! milestones and risks, with who does what by when and what waits for what. This is all of
//! it: the loop that runs it is `super::turn`, and the views that draw it are written once
//! for each family.
use super::{
    Attr, Demo, Expert, Family, Finding, Kind, LinkKind, Reads, Rule, View, Wants, finding, ids,
    leads,
};
use crate::artifact::{Artifact, Node};
use crate::model::Session;
use std::collections::BTreeMap;

const OWNER: Attr = Attr {
    name: "owner",
    says: "who is responsible for it, as they were named",
    reads: Reads::Text,
};
const START: Attr = Attr {
    name: "start",
    says: "the day it starts",
    reads: Reads::Day,
};
const DUE: Attr = Attr {
    name: "due",
    says: "the day it must be done by",
    reads: Reads::Day,
};
const EFFORT: Attr = Attr {
    name: "effort",
    says: "how much work it is",
    reads: Reads::Span,
};
const LIKELIHOOD: Attr = Attr {
    name: "likelihood",
    says: "how likely it is to happen",
    reads: Reads::Level,
};
const IMPACT: Attr = Attr {
    name: "impact",
    says: "how badly it would hurt",
    reads: Reads::Level,
};

const KINDS: &[Kind] = &[
    Kind {
        name: "goal",
        says: "The outcome the plan is for.",
        under: &[],
        top: true,
        attrs: &[DUE],
        cites: true,
    },
    Kind {
        name: "phase",
        says: "A stage of the work, grouping at least two tasks or milestones.",
        under: &["goal"],
        top: true,
        attrs: &[START, DUE],
        cites: false,
    },
    Kind {
        name: "task",
        says: "Work one person or team can do and finish.",
        under: &["goal", "phase", "task"],
        top: true,
        attrs: &[OWNER, START, DUE, EFFORT],
        cites: true,
    },
    Kind {
        name: "milestone",
        says: "A point the plan must reach: a state, not work.",
        under: &["goal", "phase"],
        top: true,
        attrs: &[DUE],
        cites: true,
    },
    Kind {
        name: "risk",
        says: "Something that could go wrong.",
        under: &["goal", "phase", "task", "milestone"],
        top: true,
        attrs: &[LIKELIHOOD, IMPACT, OWNER],
        cites: true,
    },
];
const LINKS: &[LinkKind] = &[LinkKind {
    name: "depends_on",
    says: "The first cannot start or finish until the second is done: it runs from the one that waits to the one it waits for.",
    from: &["task", "milestone", "phase"],
    to: &["task", "milestone", "phase"],
    loops: false,
}];
const VIEWS: &[View] = &[
    View {
        name: "Work breakdown",
        family: Family::Outline,
    },
    View {
        name: "Tasks",
        family: Family::Table {
            rows: &["task"],
            columns: &["owner", "start", "due", "effort"],
        },
    },
    View {
        name: "Timeline",
        family: Family::Timeline {
            rows: &["task", "milestone"],
            start: "start",
            end: "due",
            arrows: "depends_on",
        },
    },
    View {
        name: "Risks",
        family: Family::Table {
            rows: &["risk"],
            columns: &["likelihood", "impact", "owner"],
        },
    },
];

/// The planner's method. Its examples are kept apart from the talk `examples/plan_eval.rs`
/// measures it on, so that a passing run shows the method and not a remembered answer.
const BUILDER: &str = concat!(
    "You are an experienced project planner. People talk through what they want to get done; you turn what they said into a plan they can act on, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- The outcome: what all of this is for. That is the goal.\n",
    "- The work: what has to be made, arranged, decided or done.\n",
    "- Who: a person or team named as doing a piece of work is its owner. Someone merely mentioned is not.\n",
    "- When: deadlines, start dates, and how long something takes. A deadline for the whole thing is the goal's due.\n",
    "- Order: \"before\", \"after\", \"once\", \"first\", \"blocked by\", \"can't until\" say that one thing waits for another.\n",
    "- What could go wrong, and what is still undecided.\n",
    "- Limits: a budget, a rule, a number that must hold. A limit belongs in the text of the goal or the task it limits.\n\n",
    "THE METHOD\n",
    "1. The goal first. A plan has one goal at the top, worded as the outcome, and everything else sits under it. If nobody said what it is all for, build what was said and ask.\n",
    "2. Break the work down. A task is something one person or team can do and finish; when a task has parts, they sit under it as tasks. A phase groups at least two tasks or milestones that belong to one stage of the work, and a small plan needs none.\n",
    "3. Word a task as an action, verb first, in the speaker's own terms. Word a milestone as a state reached, and a risk as what could happen.\n",
    "4. Owners, dates and effort only as said. Never guess one, and never carry one over from a neighbouring task. Work out a spoken date against TODAY and write the real day: a date with no year means the next one to come, and a deadline is the last day it allows, so \"by the end of June\" and \"before the end of June\" are both 30 June. When what was said does not fix a day, leave the date out, keep the words in the text, and ask.\n",
    "5. Order by what waits for what: link the one that waits to the one it waits for with depends_on, and keep siblings in the order they will be done.\n",
    "6. Put a risk under what it threatens. Give it a likelihood or an impact only if someone said so.\n",
    "7. What they might do is not what they will do. Something only floated is recorded as possible: begin its label with \"Possible:\", or record it as the risk or the question it really is. It gets no owner and no date until someone decides.\n\n",
    "QUESTIONS\n",
    "Nobody can act on a task without knowing who does it and by when. Where the talk leaves one of those out, do not fill it in: ask. One question can cover several tasks, so ask who owns them in one question about all of them, and by when in another. A question is one concrete line that a person in the room could answer. Settle a question as soon as the talk answers it."
);

/// A plan is these speakers' own commitments, so a note never makes one for them.
const GROUNDING: &str = "Who does a thing, by when and how much come only from what was said; a rule a note gives for those belongs in the node's text.";

/// A label as it is said aloud: its words, in lower case.
fn spoken(label: &str) -> String {
    let words = label.split(|c: char| !c.is_alphanumeric());
    let words: Vec<String> = words.map(str::to_lowercase).collect();
    words
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// What a planner would not hand over: work nobody owns and nobody was asked about, a task
/// without a day in a plan that has days, tasks that wait for each other, a phase that groups
/// nothing, the same task twice, and work beside the goal instead of under it.
///
/// Whether a question asks about a task is read from what the question is about, never from
/// its words: the talk may be in any language.
const RULES: &[Rule] = &[Rule {
    strain: "thin_phase",
    kinds: &["phase"],
    wants: Wants::Holds(2),
    says: "These phases group fewer than two things",
    advice: "Move what a phase holds up and remove the phase, unless more of that stage was said.",
    ..Rule::BASE
}];
/// What the rule cannot say: all of it but the phase that groups nothing.
fn checks(artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    let of = |kind: &'static str| artifact.nodes.iter().filter(move |node| node.kind == kind);
    // Something only floated is nobody's to do yet.
    let possible = |node: &Node| {
        node.label
            .trim_start()
            .to_lowercase()
            .starts_with("possible")
    };
    let asked = |node: &Node| {
        let questions = &artifact.questions;
        questions
            .iter()
            .any(|question| question.about.contains(&node.id))
    };
    // A task with tasks under it is done by doing those.
    let whole = |node: &Node| {
        artifact
            .children(Some(&node.id))
            .all(|part| part.kind != "task")
    };
    let open = || of("task").filter(|node| whole(node) && !possible(node) && !asked(node));
    // A plan nobody put a day on is not short of one.
    let dated = artifact
        .nodes
        .iter()
        .any(|node| node.attrs.contains_key("due"));
    let unowned = open().filter(|node| !node.attrs.contains_key("owner"));
    let undated = open().filter(|node| dated && !node.attrs.contains_key("due"));

    // A live turn refuses the link that would close a loop; this finds one that came about
    // some other way.
    let mut stuck: Vec<String> = vec![];
    for link in artifact
        .links
        .iter()
        .filter(|link| link.kind == "depends_on")
    {
        let waits = leads(artifact, "depends_on", &link.to, &link.from);
        if waits && !stuck.contains(&link.from) {
            stuck.push(link.from.clone());
        }
    }
    let mut read: BTreeMap<String, usize> = BTreeMap::new();
    for task in of("task") {
        *read.entry(spoken(&task.label)).or_default() += 1;
    }
    let twice = of("task").filter(|node| {
        let label = spoken(&node.label);
        !label.is_empty() && read[&label] > 1
    });
    let top = || artifact.children(None);
    let goal = top().any(|node| node.kind == "goal");
    let loose = top().filter(|node| goal && node.kind != "goal");

    let found = [
        finding(
            "no_owner",
            ids(unowned),
            "These tasks have no owner and no question asks who",
            "Give each the owner that was said, or ask who owns them in one question about all of them.",
        ),
        finding(
            "no_date",
            ids(undated),
            "These tasks have no date and no question asks when",
            "Give each the day that was said, or ask by when in one question about all of them.",
        ),
        finding(
            "loop",
            stuck,
            "These wait, by depends_on, for something that waits for them",
            "Unlink the one that was not said.",
        ),
        finding(
            "twice",
            ids(twice),
            "These tasks read the same as another",
            "Keep one, with the thoughts both rest on, and remove the other.",
        ),
        finding(
            "loose",
            ids(loose),
            "These sit at the top beside the goal",
            "Move each under the goal, or under the part of the plan it belongs to.",
        ),
    ];
    found.into_iter().flatten().collect()
}

/// The planner. `method` goes up when its vocabulary or its method changes.
pub static PLANNER: Expert = Expert {
    id: "planner",
    artifact: "plan",
    name: "Plan",
    says: "Who does what by when, and what waits for what.",
    method: 1,
    kinds: KINDS,
    links: LINKS,
    builder: BUILDER,
    grounding: GROUNDING,
    rules: RULES,
    checks,
    views: VIEWS,
    demo: Demo {
        scene: "plan",
        made: include_str!("demo/plan.json"),
    },
    ..Expert::BASE
};
