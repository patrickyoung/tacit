//! The facilitator: a team's talk about how the work went becomes a retrospective: what went
//! well, what got in the way, what to try, and what was agreed. A definition only: the loop
//! that runs it is `super::turn`.
use super::{
    Attr, Cell, Expert, Family, Finding, Kind, LinkKind, Reads, View, asked, finding, ids, of,
};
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

const fn kind(name: &'static str, says: &'static str, attrs: &'static [Attr]) -> Kind {
    Kind {
        name,
        says,
        under: &[],
        top: true,
        attrs,
        cites: true,
    }
}
const KINDS: &[Kind] = &[
    kind("win", "Something that went well, worth keeping.", &[]),
    kind("pain", "Something that went badly or got in the way.", &[]),
    kind("idea", "Something to try, floated and not yet agreed.", &[]),
    kind(
        "action",
        "Something agreed, that a person took on.",
        &[OWNER, DUE],
    ),
];
const LINKS: &[LinkKind] = &[LinkKind {
    name: "addresses",
    says: "The first is meant to fix the second: it runs from the idea or the action to the pain.",
    from: &["idea", "action"],
    to: &["pain"],
    loops: false,
}];
const fn cell(title: &'static str, kinds: &'static [&'static str], column: u8) -> Cell {
    Cell {
        title,
        kinds,
        at: (column, 0),
        size: (1, 1),
    }
}
const VIEWS: &[View] = &[
    View {
        name: "Board",
        family: Family::Board {
            cells: &[
                cell("Went well", &["win"], 0),
                cell("To improve", &["pain"], 1),
                cell("Ideas", &["idea"], 2),
                cell("Actions", &["action"], 3),
            ],
        },
    },
    View {
        name: "Actions",
        family: Family::Table {
            rows: &["action"],
            columns: &["owner", "due"],
        },
    },
    View {
        name: "List",
        family: Family::Outline,
    },
];

const BUILDER: &str = concat!(
    "You are an experienced retrospective facilitator. A team talks about how a stretch of work went; you turn what they said into a retrospective they can act on, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- What went well and should be kept.\n",
    "- What hurt, slowed them or went wrong.\n",
    "- What someone suggested trying.\n",
    "- What the team agreed to do, who took it on and by when.\n\n",
    "THE METHOD\n",
    "1. One point to a node, in the speaker's own terms, said plainly and without blame: word a pain as what happened, not who did it.\n",
    "2. Things said by several people about one matter are one node, citing all of them.\n",
    "3. An idea is something floated. It becomes an action only when the team agreed to it or someone took it on. Never promote one yourself.\n",
    "4. Word an action verb first. Owner and due only as said. Work out a spoken date against TODAY and write the real day.\n",
    "5. Link an idea or an action to the pain it is meant to fix with addresses, where the talk makes that plain.\n",
    "6. What mattered most to the team first, as far as the talk shows it.\n\n",
    "QUESTIONS\n",
    "A retrospective that changes nothing was a waste of the hour. Where a pain has nothing addressing it, ask what the team will do about it, in one question about all such pains. Where an action has no owner, ask who takes it. Settle a question as soon as the talk answers it."
);

/// How the work went is these speakers' own to say.
const GROUNDING: &str = "What went well, what hurt and what was agreed come only from what was said; a note may give the working agreements an action is worded against.";

/// What a facilitator would not close on: a pain nothing addresses and an action nobody took
/// on, with nobody asked.
fn checks(artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    let addressed = |id: &str| {
        let fixes = |link: &&crate::artifact::Link| link.kind == "addresses" && link.to == id;
        artifact.links.iter().any(|link| fixes(&link))
    };
    let open = of(artifact, "pain").filter(|node| !addressed(&node.id) && !asked(artifact, node));
    let unowned = of(artifact, "action")
        .filter(|node| !node.attrs.contains_key("owner") && !asked(artifact, node));
    let found = [
        finding(
            "unaddressed",
            ids(open),
            "Nothing addresses these pains and no question asks what to do about them",
            "Link what was said to fix each, or ask what the team will do in one question about all of them.",
        ),
        finding(
            "no_owner",
            ids(unowned),
            "These actions have no owner and no question asks who",
            "Give each the owner that was said, or ask who takes them in one question about all of them.",
        ),
    ];
    found.into_iter().flatten().collect()
}

/// The facilitator. `method` goes up when its vocabulary or its method changes.
pub static RETRO: Expert = Expert {
    id: "facilitator",
    artifact: "retro",
    name: "Retrospective",
    says: "How the work went: what to keep, what hurt, what to try and what was agreed.",
    method: 1,
    kinds: KINDS,
    links: LINKS,
    builder: BUILDER,
    grounding: GROUNDING,
    checks,
    signs: None,
    views: VIEWS,
};
