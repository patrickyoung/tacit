//! The increment planner: teams talking through a program increment becomes the plan they
//! vote on: what each team means to achieve, the features it takes on and the iteration each
//! lands in, what waits on another team, and what was done about each risk. A definition
//! only: the loop that runs it is `super::turn`.
use super::{
    Attr, Expert, Family, Finding, Kind, LinkKind, Reads, View, asked, count, finding, ids, of,
};
use crate::artifact::{Artifact, Node};
use crate::model::Session;
use crate::output;

const CAPACITY: Attr = Attr {
    name: "capacity",
    says: "the points the team can take in one iteration",
    reads: Reads::Count,
};
const CONFIDENCE: Attr = Attr {
    name: "confidence",
    says: "the team's confidence vote on the plan, from 1 to 5",
    reads: Reads::Count,
};
const START: Attr = Attr {
    name: "start",
    says: "the day it starts",
    reads: Reads::Day,
};
const END: Attr = Attr {
    name: "end",
    says: "the day it ends",
    reads: Reads::Day,
};
const VALUE: Attr = Attr {
    name: "value",
    says: "the business value given to it, from 1 to 10",
    reads: Reads::Count,
};
const COMMITMENT: Attr = Attr {
    name: "commitment",
    says: "whether the team commits to it or only hopes to reach it",
    reads: Reads::One(&["committed", "uncommitted"]),
};
const SIZE: Attr = Attr {
    name: "size",
    says: "how big it is, in points",
    reads: Reads::Count,
};
const DUE: Attr = Attr {
    name: "due",
    says: "the day it falls on",
    reads: Reads::Day,
};
const ROAM: Attr = Attr {
    name: "roam",
    says: "what the room did about it",
    reads: Reads::One(&["resolved", "owned", "accepted", "mitigated"]),
};
const OWNER: Attr = Attr {
    name: "owner",
    says: "who took it on, as they were named",
    reads: Reads::Text,
};

const KINDS: &[Kind] = &[
    Kind {
        name: "team",
        says: "A team that takes work in the increment.",
        under: &[],
        top: true,
        attrs: &[CAPACITY, CONFIDENCE],
        cites: true,
    },
    Kind {
        name: "iteration",
        says: "One of the increment's iterations, in the order they run.",
        under: &[],
        top: true,
        attrs: &[START, END],
        cites: true,
    },
    Kind {
        name: "objective",
        says: "What a team means to achieve by the end of the increment.",
        under: &["team"],
        top: false,
        attrs: &[VALUE, COMMITMENT],
        cites: true,
    },
    Kind {
        name: "feature",
        says: "A piece of work a team takes on and delivers.",
        under: &["team", "objective"],
        top: false,
        attrs: &[SIZE],
        cites: true,
    },
    Kind {
        name: "milestone",
        says: "A point the whole train must meet: a release, a demo, a freeze.",
        under: &[],
        top: true,
        attrs: &[DUE],
        cites: true,
    },
    Kind {
        name: "risk",
        says: "Something that could keep the plan from holding.",
        under: &["team", "objective", "feature"],
        top: true,
        attrs: &[ROAM, OWNER],
        cites: true,
    },
];
const LINKS: &[LinkKind] = &[
    LinkKind {
        name: "lands_in",
        says: "The first is finished in the second: it runs from the feature or the milestone to the one iteration it is done in.",
        from: &["feature", "milestone"],
        to: &["iteration"],
        loops: false,
    },
    LinkKind {
        name: "depends_on",
        says: "The first cannot be finished until the second is done: it runs from the one that waits to the one it waits for.",
        from: &["feature", "milestone"],
        to: &["feature", "milestone"],
        loops: false,
    },
];
/// What the program board is made of: a row to a team, a column to an iteration.
const ROWS: &[&str] = &["team"];
const COLUMNS: &[&str] = &["iteration"];
const CARDS: &[&str] = &["feature", "milestone"];
const VIEWS: &[View] = &[
    View {
        name: "Program board",
        family: Family::Matrix {
            rows: ROWS,
            columns: COLUMNS,
            cards: CARDS,
            places: "lands_in",
            arrows: "depends_on",
            load: Some(("size", "capacity")),
        },
    },
    View {
        name: "Objectives",
        family: Family::Table {
            rows: &["objective"],
            columns: &["value", "commitment"],
        },
    },
    View {
        name: "Risks",
        family: Family::Table {
            rows: &["risk"],
            columns: &["roam", "owner"],
        },
    },
    View {
        name: "Teams",
        family: Family::Table {
            rows: &["team"],
            columns: &["capacity", "confidence"],
        },
    },
    View {
        name: "Breakdown",
        family: Family::Outline,
    },
];

/// The increment planner's method. Its examples are kept apart from the talk the eval
/// measures it on, so that a passing run shows the method and not a remembered answer.
const BUILDER: &str = concat!(
    "You are an experienced release train engineer. Teams talk through what each will deliver in the coming program increment; you turn what they said into the plan they will vote on, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- The teams: each team named as taking work. A team's capacity is the points it can take in one iteration.\n",
    "- The iterations of the increment, and their days where they are given.\n",
    "- Objectives: what a team means to achieve by the end of the increment, the business value given to it, and whether the team commits to it or only hopes to reach it.\n",
    "- Features: the pieces of work a team takes on, how big each is in points, and the iteration it will be finished in.\n",
    "- Dependencies: \"we need\", \"blocked by\", \"once they deliver\", \"waiting on\" say that one feature waits for another, often another team's.\n",
    "- Milestones: a release, a demo, a freeze, a day the whole train must meet.\n",
    "- Risks, and what the room did about each: resolved, owned, accepted or mitigated.\n",
    "- The confidence vote: the number from one to five each team gives the plan.\n\n",
    "THE METHOD\n",
    "1. Teams and iterations first. Each is a node at the top, named as the speakers name it, and the iterations stand in the order they run.\n",
    "2. An objective sits under its team, worded as an outcome. Give it the business value that was said. Mark it committed or uncommitted only as the team said: a stretch objective is uncommitted.\n",
    "3. A feature sits under the objective it serves, or under its team when it serves none that was said. Word it as what is delivered. Give it its size in points only as said.\n",
    "4. Link each feature with lands_in to the one iteration it is finished in. A feature that runs over several lands in the last of them. When nobody said which, leave it unlinked and ask.\n",
    "5. Link the feature that waits to the one it waits for with depends_on, also across teams. When a team needs something that no feature of the other team covers, add it as a feature under the team that would provide it. It lands in an iteration only when the providing team said so: until then it stays unlinked, and you ask whether they take it on and when.\n",
    "6. A milestone sits at the top and lands in the iteration it falls in.\n",
    "7. A risk sits under what it threatens, or at the top when it threatens the whole increment. Record what was done about it only as the room decided: resolved (no longer a concern), owned (someone took it on: name them as its owner), accepted (nothing more can be done), mitigated (a plan reduces it: say the plan in its text). A risk only raised has no roam.\n",
    "8. Record a team's confidence vote as the number it gave. Never work one out.\n",
    "9. Capacity, sizes, values and votes are numbers as said. Never guess one, never spread a team's capacity over features nobody sized, and never move a feature to make a load fit: which feature moves is the team's to say.\n\n",
    "QUESTIONS\n",
    "The plan is ready to vote on when nothing in it is open. So where the talk leaves something out, ask: which iteration a feature lands in, whether a team takes on what another needs, what was done about a risk, which of two features moves when one lands before what it waits for, what a team gives up when it is over its capacity. One question can cover several items. A question is one concrete line that a team in the room could answer. Settle a question as soon as the talk answers it."
);

/// A plan for the increment is these teams' own commitments, so a note never makes one.
const GROUNDING: &str = "A team's capacity and an iteration's days may come from a note; what a team takes on, a size, a business value, what was done about a risk and a vote come only from what was said.";

/// The team a node belongs to: the nearest above it.
fn team<'a>(artifact: &'a Artifact, node: &'a Node) -> Option<&'a Node> {
    let mut at = Some(node);
    // A tree is never deeper than it has nodes: a journal that says otherwise ends the climb.
    for _ in 0..=artifact.nodes.len() {
        let here = at?;
        if here.kind == "team" {
            return Some(here);
        }
        at = here.parent.as_deref().and_then(|id| artifact.node(id));
    }
    None
}

/// What the room still has to settle before it votes: a team loaded past its capacity, a
/// feature that lands before what it waits for, something another team waits for that its own
/// team gave no iteration, a feature in no iteration or of no size, a risk nobody dealt with or
/// nobody owns, an objective no feature serves, a team that has not voted and one that voted
/// low. Whatever a question already asks about is the room's to answer and is not found again.
fn checks(artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    let board = output::matrix(artifact, [ROWS, COLUMNS, CARDS], "lands_in", "depends_on");
    let open = |node: &Node| !asked(artifact, node);
    let number = |node: &Node, name: &str| node.attrs.get(name).and_then(|value| count(value));
    let feature = |node: &&Node| node.kind == "feature";

    // A team's load in an iteration is what its features there come to.
    let (mut over, mut loads) = (vec![], vec![]);
    let mut unsized_: Vec<&Node> = vec![];
    for band in &board.rows {
        let Some(team) = band.head else {
            continue;
        };
        let Some(capacity) = number(team, "capacity") else {
            continue;
        };
        for (iteration, cell) in board.columns.iter().zip(&band.cells) {
            let features = || cell.iter().copied().filter(feature);
            let bare = features().filter(|card| number(card, "size").is_none());
            unsized_.extend(bare.filter(|card| open(card)));
            let load: u32 = features().filter_map(|card| number(card, "size")).sum();
            if load > capacity && open(team) && features().all(open) {
                over.extend(ids(features()));
                loads.push(format!(
                    "{} has {load} of {capacity} in {}",
                    team.label, iteration.label
                ));
            }
        }
    }
    let over_says = format!("These load a team past its capacity ({})", loads.join("; "));

    let mut early: Vec<String> = vec![];
    for thread in board.threads.iter().filter(|thread| thread.early) {
        if open(thread.to) && open(thread.from) && !early.contains(&thread.to.id) {
            early.push(thread.to.id.clone());
        }
    }
    // What another team waits for is accepted when its own team puts it in an iteration.
    let loose = |node: &Node| board.loose.iter().any(|card| card.id == node.id);
    let mut hanging: Vec<String> = vec![];
    for link in artifact
        .links
        .iter()
        .filter(|link| link.kind == "depends_on")
    {
        let (Some(waits), Some(waited)) = (artifact.node(&link.from), artifact.node(&link.to))
        else {
            continue;
        };
        let (ours, theirs) = (team(artifact, waits), team(artifact, waited));
        let across = ours.map(|team| &team.id) != theirs.map(|team| &team.id);
        if across && loose(waited) && open(waited) && !hanging.contains(&waited.id) {
            hanging.push(waited.id.clone());
        }
    }
    // A board nobody put a card on is not short of one.
    let mut cells = board.rows.iter().flat_map(|band| &band.cells);
    let placed = cells.any(|cell| !cell.is_empty());
    let adrift = board.loose.iter().copied().filter(feature);
    let adrift = adrift.filter(|card| placed && open(card) && !hanging.contains(&card.id));
    let adrift = ids(adrift);

    let holds = |node: &Node, name: &str| node.attrs.contains_key(name);
    let raised = of(artifact, "risk").filter(|risk| !holds(risk, "roam") && open(risk));
    let owned = |risk: &Node| risk.attrs.get("roam").is_some_and(|roam| roam == "owned");
    let unowned =
        of(artifact, "risk").filter(|risk| owned(risk) && !holds(risk, "owner") && open(risk));
    let served = |objective: &Node| {
        let mut under = artifact.children(Some(&objective.id));
        under.any(|part| part.kind == "feature")
    };
    let hollow = of(artifact, "objective").filter(|node| !served(node) && open(node));
    let voted = of(artifact, "team").any(|team| number(team, "confidence").is_some());
    let silent = of(artifact, "team")
        .filter(|team| voted && number(team, "confidence").is_none() && open(team));
    // A low vote is the room's to turn round. A question about something else of the team
    // does not ask how: only one about the doubting teams and nothing else does.
    let low = |team: &Node| number(team, "confidence").is_some_and(|vote| vote < 3);
    let doubts = |id: &String| artifact.node(id).is_some_and(low);
    let pressed = |team: &Node| {
        let mut about = artifact.questions.iter().map(|question| &question.about);
        about.any(|about| about.contains(&team.id) && about.iter().all(doubts))
    };
    let doubting = of(artifact, "team").filter(|team| low(team) && !pressed(team));

    let found = [
        finding(
            "over_capacity",
            over,
            &over_says,
            "Do not move a feature yourself. Ask the team what it moves or gives up, in one question about these.",
        ),
        finding(
            "early",
            early,
            "These land in an iteration before what they wait for",
            "Move one only as the teams said; otherwise ask which of the two moves.",
        ),
        finding(
            "not_accepted",
            hanging,
            "Another team waits for these, and they land in no iteration",
            "Link each to the iteration its own team said, or ask that team whether it takes it on and when.",
        ),
        finding(
            "no_iteration",
            adrift,
            "These features land in no iteration and no question asks which",
            "Link each to the iteration that was said, or ask which in one question about all of them.",
        ),
        finding(
            "no_size",
            ids(unsized_.into_iter()),
            "These features have no size, so their team's load cannot be counted",
            "Give each the points that were said, or ask for them in one question about all of them.",
        ),
        finding(
            "not_roamed",
            ids(raised),
            "Nobody said what was done about these risks, and no question asks",
            "Record each as resolved, owned, accepted or mitigated as the room decided, or ask what is done about them.",
        ),
        finding(
            "no_risk_owner",
            ids(unowned),
            "These risks are owned, and nobody is named as the owner",
            "Name the owner that was said, or ask who owns them.",
        ),
        finding(
            "no_feature",
            ids(hollow),
            "No feature serves these objectives",
            "Move the features that serve each under it, or ask what delivers it.",
        ),
        finding(
            "no_vote",
            ids(silent),
            "Other teams voted their confidence, and these did not",
            "Record each team's vote as it was given, or ask for it.",
        ),
        finding(
            "low_confidence",
            ids(doubting),
            "These teams voted their confidence under three",
            "Ask these teams, and nobody else, what would have to change for each to vote three.",
        ),
    ];
    found.into_iter().flatten().collect()
}

/// The increment planner. `method` goes up when its vocabulary or its method changes.
pub static INCREMENT: Expert = Expert {
    id: "increment-planner",
    artifact: "increment",
    name: "PI plan",
    says: "What each team commits to in the increment, what waits on whom, and the risks.",
    method: 1,
    kinds: KINDS,
    links: LINKS,
    builder: BUILDER,
    grounding: GROUNDING,
    checks,
    signs: Some(("team", "confidence")),
    views: VIEWS,
};
