//! The process designer: talk about how something is done becomes a process of triggers,
//! steps, decisions and outcomes, with who does each step and what follows what. Like the
//! planner it is a definition and nothing more. It leans on what the planner barely uses: a
//! link that may lead back to where it began, and a view that draws links
//! (`Family::Graph`).
use super::{
    Attr, Demo, Expert, Family, Finding, Kind, LinkKind, Reads, Rule, View, Wants, finding, ids,
    leads,
};
use crate::artifact::{Artifact, Node};
use crate::model::Session;
use std::collections::BTreeSet;

const ROLE: Attr = Attr {
    name: "role",
    says: "who does it, as the role or the person was named",
    reads: Reads::Text,
};
const TOOL: Attr = Attr {
    name: "tool",
    says: "the system, form or tool it is done with",
    reads: Reads::Text,
};
const TAKES: Attr = Attr {
    name: "takes",
    says: "how long it takes",
    reads: Reads::Span,
};

const KINDS: &[Kind] = &[
    Kind {
        name: "trigger",
        says: "What sets the process going: an event, a request, a time.",
        under: &[],
        top: true,
        attrs: &[],
        cites: true,
    },
    Kind {
        name: "stage",
        says: "A part of the process, grouping at least two steps or decisions.",
        under: &[],
        top: true,
        attrs: &[],
        cites: false,
    },
    Kind {
        name: "step",
        says: "One piece of work, done by one role at one point.",
        under: &["stage"],
        top: true,
        attrs: &[ROLE, TOOL, TAKES],
        cites: true,
    },
    Kind {
        name: "decision",
        says: "A question asked at one point, with a way on for each answer.",
        under: &["stage"],
        top: true,
        attrs: &[ROLE],
        cites: true,
    },
    Kind {
        name: "outcome",
        says: "What the process ends in: a state, not work.",
        under: &[],
        top: true,
        attrs: &[],
        cites: true,
    },
];
const LINKS: &[LinkKind] = &[LinkKind {
    name: "then",
    says: "Once the first is done, the second follows: it runs from each node to what comes next. A decision has one for each answer, and its label is that answer.",
    from: &["trigger", "step", "decision"],
    to: &["step", "decision", "outcome"],
    loops: true,
}];
const VIEWS: &[View] = &[
    View {
        name: "Procedure",
        family: Family::Outline,
    },
    View {
        name: "Flow",
        family: Family::Graph {
            boxes: &["trigger", "step", "decision", "outcome"],
            arrows: "then",
        },
    },
    View {
        name: "Steps",
        family: Family::Table {
            rows: &["step", "decision"],
            columns: &["role", "tool", "takes"],
        },
    },
];

/// The process designer's method. As with the planner, its examples are kept apart from the
/// talk `examples/process_eval.rs` tries it on.
const BUILDER: &str = concat!(
    "You are an experienced process designer. People talk through how something is done, or how it should be done from now on; you turn what they said into a process someone else could follow, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- What sets it going: an event, a request, a time of day. That is the trigger.\n",
    "- The work: what is done, in the order it is done.\n",
    "- Who: the role or person said to do a step. Someone merely mentioned is not.\n",
    "- With what and how long: the system, form or tool a step is done with, and the time it takes.\n",
    "- Forks: \"if\", \"unless\", \"otherwise\", \"depending on\" say that the way on turns on a question. That is a decision.\n",
    "- Going back: \"again\", \"until\", \"send it back\", \"start over\" say that the process returns to an earlier point.\n",
    "- Where it ends: what is true once it is over. That is an outcome, and a process can have several.\n",
    "- Rules: a limit, a deadline, a number that must hold. A rule belongs in the text of the step or the decision it governs.\n\n",
    "THE METHOD\n",
    "1. The trigger first. A process begins at its trigger, and every step is reached from it. If nobody said what sets it going, build what was said and ask.\n",
    "2. One step is one piece of work, done by one role at one point. Work that changes hands is two steps. Word a step as an action, verb first, in the speaker's own terms.\n",
    "3. Join what follows what: link each trigger, step and decision to what comes next with then, and keep siblings in the order they are done.\n",
    "4. A fork is a decision. Word it as the question that is asked, and give it a way on for each answer: one then link for each, with the answer in a word or two as the link's label, as \"yes\" and \"no\". When only one answer was said, build that way on and ask what happens otherwise.\n",
    "5. Going back is a link like any other: from the point that sends the work back to the step it returns to. A loop needs a way out, which is most often a decision.\n",
    "6. Word an outcome as the state the process ends in, and link what leads to it. Never invent one: where nobody named how it ends, the last step said ends that path.\n",
    "7. Roles, tools and times only as said. Never guess one, and never carry one over from a neighbouring step.\n",
    "8. A stage groups at least two steps or decisions that belong to one part of the process, and a short process needs none.\n",
    "9. How it might be done is not how it is done. A step that was only floated is not in the process yet: record it as the question it really is.\n\n",
    "QUESTIONS\n",
    "Nobody can follow a process without knowing who does each step and what happens at each fork. Where the talk leaves one of those out, do not fill it in: ask. One question can cover several steps, so ask who does them in one question about all of them. A question is one concrete line that a person in the room could answer. Settle a question as soon as the talk answers it."
);
/// A procedure the user filed is how the work goes, who does it included: unlike a plan's
/// owner, a step's role is part of the shape a note may give.
const GROUNDING: &str =
    "A step that follows a note may take its role, its tool and how long it takes from that note.";

/// What a process designer would not hand over: a step nothing leads to, a decision with one
/// way on or with a way on that names no answer, a loop with no way out, a step nobody was
/// said to do, and a stage that groups nothing.
///
/// As with the planner, whether a question asks about a node is read from what the question
/// is about, never from its words.
const RULES: &[Rule] = &[
    // A trigger is where the process begins, and a stage is no point of it.
    Rule {
        strain: "unreached",
        kinds: &["step", "decision", "outcome"],
        wants: Wants::To("then"),
        asked: true,
        says: "Nothing leads to these and no question asks what does",
        advice: "Link what comes before each to it with then, as it was said, or ask what leads to them in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "one_way",
        kinds: &["decision"],
        wants: Wants::Ties {
            links: &["then"],
            to: false,
            least: 2,
            most: usize::MAX,
        },
        asked: true,
        says: "These decisions have fewer than two ways on and no question asks what else can happen",
        advice: "Link each to what follows each answer with then, labelled with that answer, or ask what happens otherwise in a question about the decision.",
        ..Rule::BASE
    },
];
/// What the rules cannot say, or what is found after something they cannot say: findings come
/// in one order, the rules' first.
fn checks(artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    let of = |kind: &'static str| artifact.nodes.iter().filter(move |node| node.kind == kind);
    let asked = |node: &Node| {
        let questions = &artifact.questions;
        questions
            .iter()
            .any(|question| question.about.contains(&node.id))
    };
    let then = || artifact.links.iter().filter(|link| link.kind == "then");
    let ways = |node: &Node| then().filter(|link| link.from == node.id).count();

    // A way on that names no answer cannot be followed, whatever is asked about the decision.
    let blank = |node: &Node| then().any(|link| link.from == node.id && link.label.is_empty());
    let unnamed = of("decision").filter(|node| blank(node));
    // A path ends where there is no way on. What can never come to such an end goes round: the
    // round itself is what comes back to where it began, and what only leads into it is not.
    let ended = artifact.nodes.iter().filter(|node| ways(node) == 0);
    let mut ends: BTreeSet<&str> = ended.map(|node| node.id.as_str()).collect();
    loop {
        let known = ends.len();
        let led = then().filter(|link| ends.contains(link.to.as_str()));
        let led: Vec<&str> = led.map(|link| link.from.as_str()).collect();
        ends.extend(led);
        if ends.len() == known {
            break;
        }
    }
    let returns = |node: &Node| leads(artifact, "then", &node.id, &node.id);
    let round = artifact.nodes.iter();
    let round = round.filter(|node| !ends.contains(node.id.as_str()) && returns(node));
    let round = round.filter(|node| !asked(node));
    let nobody = of("step").filter(|node| !node.attrs.contains_key("role") && !asked(node));
    let thin = of("stage").filter(|node| artifact.children(Some(&node.id)).count() < 2);

    let found = [
        finding(
            "unnamed_way",
            ids(unnamed),
            "These decisions have a way on that names no answer",
            "Link each of their ways on again, with the answer it is for as the label.",
        ),
        finding(
            "no_way_out",
            ids(round),
            "These go round with no way out, and no question asks how it ends",
            "Link the way out of the loop as it was said, or ask how it ends in one question about all of them.",
        ),
        finding(
            "no_role",
            ids(nobody),
            "These steps have no role and no question asks who",
            "Give each the role that was said, or ask who does them in one question about all of them.",
        ),
        finding(
            "thin_stage",
            ids(thin),
            "These stages group fewer than two things",
            "Move what a stage holds up and remove the stage, unless more of that part was said.",
        ),
    ];
    found.into_iter().flatten().collect()
}

/// The process designer. `method` goes up when its vocabulary or its method changes.
pub static DESIGNER: Expert = Expert {
    id: "process-designer",
    artifact: "process",
    name: "Process",
    says: "How the work runs each time: the steps, who does them and where it branches.",
    method: 1,
    kinds: KINDS,
    links: LINKS,
    builder: BUILDER,
    grounding: GROUNDING,
    rules: RULES,
    checks,
    views: VIEWS,
    demo: Demo {
        scene: "process",
        made: include_str!("demo/process.json"),
    },
    ..Expert::BASE
};
