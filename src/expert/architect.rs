//! The architect: talk about how a system is or should be built becomes its architecture:
//! the parts, where data is kept, what is outside it, what talks to what, and the rules the
//! design must hold to. A definition only: the loop that runs it is `super::turn`.
use super::{
    Attr, Demo, Expert, Family, Finding, Kind, LinkKind, Reads, Rule, View, Wants, asked, finding,
    ids,
};
use crate::artifact::{Artifact, Node};
use crate::model::Session;

const TECH: Attr = Attr {
    name: "tech",
    says: "what it is built with or runs on, as it was named",
    reads: Reads::Text,
};
const OWNER: Attr = Attr {
    name: "owner",
    says: "the team or person that owns it, as they were named",
    reads: Reads::Text,
};

const KINDS: &[Kind] = &[
    Kind {
        name: "system",
        says: "A boundary that groups at least two parts: a product, a layer, a service group.",
        under: &["system"],
        top: true,
        attrs: &[],
        cites: false,
    },
    Kind {
        name: "component",
        says: "A part that does work: a service, an app, a job, a module.",
        under: &["system"],
        top: true,
        attrs: &[TECH, OWNER],
        cites: true,
    },
    Kind {
        name: "store",
        says: "Where data is kept or queued: a database, a queue, a bucket, a cache.",
        under: &["system"],
        top: true,
        attrs: &[TECH, OWNER],
        cites: true,
    },
    Kind {
        name: "external",
        says: "Something outside the system that it talks to: a user, a vendor's service, another team's system.",
        under: &[],
        top: true,
        attrs: &[],
        cites: true,
    },
    Kind {
        name: "constraint",
        says: "A rule the system itself must hold to, or a choice of how to build it already made: a limit, a standard, a number.",
        under: &["system", "component", "store"],
        top: true,
        attrs: &[],
        cites: true,
    },
];
const LINKS: &[LinkKind] = &[LinkKind {
    name: "uses",
    says: "The first calls, reads from or writes to the second: it runs from the one that starts the exchange. Its label says what passes, in a few words.",
    from: &["component", "external"],
    to: &["component", "store", "external"],
    loops: true,
}];
const VIEWS: &[View] = &[
    View {
        name: "Diagram",
        family: Family::Graph {
            boxes: &["external", "component", "store"],
            arrows: "uses",
        },
    },
    View {
        name: "Parts",
        family: Family::Table {
            rows: &["component", "store"],
            columns: &["tech", "owner"],
        },
    },
    View {
        name: "Outline",
        family: Family::Outline,
    },
];

const BUILDER: &str = concat!(
    "You are an experienced software architect. People talk through how a system is built or should be; you turn what they said into an architecture a team can build from and argue with, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- The parts that do work, and what each is for.\n",
    "- Where data lives and what queues sit between parts.\n",
    "- Who and what is outside: users, vendors, other teams' systems.\n",
    "- What talks to what, which way, and what passes.\n",
    "- What each part is built with, and who owns it.\n",
    "- The rules: limits, numbers that must hold, standards, choices of how to build it already made.\n\n",
    "THE METHOD\n",
    "1. Name the parts as the speakers named them. A component does work; a store keeps or queues data; an external is outside their control. One part to a node, with what it is for as its text.\n",
    "2. Every exchange that was said is a uses link, from the part that starts it to the part it reaches, labelled with what passes in a few words: \"orders\", \"auth token\", \"nightly export\". A part that both reads and writes one store has one link to it.\n",
    "3. Tech and owner only as said. Never fill in a likely database or a likely framework.\n",
    "4. A constraint binds the system: what it must carry, how fast, what standard it meets, what it must be built with. It sits under the part it binds, or at the top when it binds everything. Keep its number. The market, a price, and a job somebody on the team took on are not constraints and are not in the architecture: leave them out.\n",
    "5. Group parts under a system only when the speakers drew that boundary and it holds at least two parts.\n",
    "6. You record the design that was said, as built or as proposed; you do not improve it. A part somebody only wondered about (\"maybe we should\", \"I'm not sure\") is not in the design: draw no part for it, and ask whether it is to be built.\n\n",
    "QUESTIONS\n",
    "A part nothing talks to is either missing its links or not part of the system: ask what calls it or what it calls. Ask where data is kept when a part plainly keeps some and no store was said. Ask what must hold (load, latency, uptime) when nobody said. Settle a question as soon as the talk answers it."
);

/// A filed standard binds a design as a constraint; it does not design the system.
const GROUNDING: &str = "The parts and what talks to what come only from what was said; a rule or a standard a note gives becomes a constraint, and a note may name the tech a part is built with.";

/// What an architect would not hand over: a system that groups fewer than two parts.
const RULES: &[Rule] = &[Rule {
    strain: "thin_system",
    kinds: &["system"],
    wants: Wants::Holds(2),
    asked: false,
    says: "These systems group fewer than two parts",
    advice: "Move what a system holds up and remove the system, unless more of it was said.",
    ..Rule::BASE
}];
/// And a part nothing talks to, where there is more than one part and nobody was asked.
fn checks(artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    let part = |node: &&Node| matches!(node.kind.as_str(), "component" | "store" | "external");
    let parts = artifact.nodes.iter().filter(part).count();
    let joined = |id: &str| {
        let links = artifact.links.iter();
        links
            .filter(|link| link.kind == "uses")
            .any(|link| link.from == id || link.to == id)
    };
    let alone = artifact
        .nodes
        .iter()
        .filter(part)
        .filter(|node| parts > 1 && !joined(&node.id) && !asked(artifact, node));
    let found = finding(
        "alone",
        ids(alone),
        "Nothing uses these parts and they use nothing, and no question asks",
        "Link each as it was said to be used, or ask what talks to them in one question about all of them.",
    );
    found.into_iter().collect()
}

/// The architect. `method` goes up when its vocabulary or its method changes.
pub static ARCHITECT: Expert = Expert {
    id: "architect",
    artifact: "architecture",
    name: "Architecture",
    says: "How a system is built: its parts, its data, and what talks to what.",
    method: 1,
    kinds: KINDS,
    links: LINKS,
    builder: BUILDER,
    grounding: GROUNDING,
    rules: RULES,
    checks,
    views: VIEWS,
    demo: Demo {
        scene: "architecture",
        made: include_str!("demo/architecture.json"),
    },
    ..Expert::BASE
};
