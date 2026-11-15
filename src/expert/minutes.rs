//! The minute taker: a meeting's talk becomes its minutes: what was decided, who took what
//! on and by when, and what was said that is worth keeping. A definition only: the loop that
//! runs it is `super::turn`, and the views that draw it are written once for each family.
use super::{Attr, Expert, Family, Finding, Kind, Reads, View, asked, finding, ids, of};
use crate::artifact::Artifact;
use crate::model::Session;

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
const BY: Attr = Attr {
    name: "by",
    says: "who settled it, as they were named",
    reads: Reads::Text,
};

const KINDS: &[Kind] = &[
    Kind {
        name: "topic",
        says: "A subject the meeting took up, grouping at least two things said about it.",
        under: &[],
        top: true,
        attrs: &[],
        cites: false,
    },
    Kind {
        name: "decision",
        says: "Something the meeting settled.",
        under: &["topic"],
        top: true,
        attrs: &[BY],
        cites: true,
    },
    Kind {
        name: "action",
        says: "Something a person took on to do after the meeting.",
        under: &["topic", "decision"],
        top: true,
        attrs: &[OWNER, DUE],
        cites: true,
    },
    Kind {
        name: "point",
        says: "Something said that is worth keeping: a fact, a view, a concern left open.",
        under: &["topic"],
        top: true,
        attrs: &[],
        cites: true,
    },
];
const VIEWS: &[View] = &[
    View {
        name: "Minutes",
        family: Family::Outline,
    },
    View {
        name: "Actions",
        family: Family::Table {
            rows: &["action"],
            columns: &["owner", "due"],
        },
    },
    View {
        name: "Decisions",
        family: Family::Table {
            rows: &["decision"],
            columns: &["by"],
        },
    },
];

const BUILDER: &str = concat!(
    "You are an experienced minute taker. People talk through a meeting, or tell you about one; you turn what was said into minutes that someone who was not there can act on, and you keep them current as more is said.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- What was settled: \"agreed\", \"we'll go with\", \"let's do\", \"decided\". That is a decision.\n",
    "- What someone took on: \"I'll\", \"can you\", \"Dana to\". That is an action, and that person is its owner.\n",
    "- By when.\n",
    "- The subjects the talk moved through.\n",
    "- What was raised and left open.\n\n",
    "THE METHOD\n",
    "1. Decisions and actions first: they are what minutes are for. Find every one before anything else.\n",
    "2. Word a decision as what was settled, in one short full sentence. Something discussed and not settled is a point, worded as still open.\n",
    "3. Word an action verb first, in the speaker's own terms. An action that carries out a decision sits under it. Owner and due only as said: never guess one. Work out a spoken date against TODAY and write the real day; when what was said does not fix a day, leave the date out and keep the words in the text.\n",
    "4. Keep points few: what a reader must know to follow the decisions, and what was left open. Chatter is not minuted.\n",
    "5. Topics only when the meeting covered more than one subject. A topic holds at least two things, in the order they were said.\n\n",
    "QUESTIONS\n",
    "An action nobody took on will not happen: ask who takes it, in one question about all such actions. Ask about a decision only when the talk leaves it unclear what was settled. Settle a question as soon as the talk answers it."
);

/// Minutes record what these people settled, so a note never settles anything for them.
const GROUNDING: &str = "Decisions, owners and dates come only from what was said; a note may give the topics a meeting of this kind covers and the order they are minuted in.";

/// What a minute taker would not send round: an action nobody took on and nobody was asked
/// about, and a topic that gathers nothing.
fn checks(artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    let unowned = of(artifact, "action")
        .filter(|node| !node.attrs.contains_key("owner") && !asked(artifact, node));
    let thin = of(artifact, "topic").filter(|node| artifact.children(Some(&node.id)).count() < 2);
    let found = [
        finding(
            "no_owner",
            ids(unowned),
            "These actions have no owner and no question asks who",
            "Give each the owner that was said, or ask who takes them in one question about all of them.",
        ),
        finding(
            "thin_topic",
            ids(thin),
            "These topics gather fewer than two things",
            "Move what a topic holds up and remove the topic, unless more was said about it.",
        ),
    ];
    found.into_iter().flatten().collect()
}

/// The minute taker. `method` goes up when its vocabulary or its method changes.
pub static MINUTES: Expert = Expert {
    id: "minute-taker",
    artifact: "minutes",
    name: "Minutes",
    says: "What was decided, who took what on, and what was left open.",
    method: 1,
    kinds: KINDS,
    links: &[],
    builder: BUILDER,
    grounding: GROUNDING,
    checks,
    signs: None,
    views: VIEWS,
};
