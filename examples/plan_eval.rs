//! Synthetic-only check of the planner. A made-up talk about a customer workshop, with a
//! correction, a hedge, a repeat, a tangent, and an owner and dates left unsaid, is built into
//! a plan by the real model. The plan is scored by what its nodes cite, not by how they are
//! worded: it should find the tasks, invent nothing, honour the correction, keep the hedge, and
//! ask about the missing owner and date.
//!
//! It spends OpenRouter credits, so keep runs few:
//!   cargo run --release --example plan_eval -- [runs=1] [model=MODEL] [effort=low] [part=40]
//!     [update=N] [grounded=1] [save=DIR] [trace=1]
//!
//! The arguments are those of every expert's eval (`eval/mod.rs`). `grounded=1` gives the
//! planner a knowledge base of one note, a checklist for such workshops: the plan should then
//! follow the note where the talk left something out, say that it did, and still take every
//! owner, day and effort from the talk alone.
mod eval;

use eval::{Check, Eval, attr, cites, clean, has, named, touches};
use tacit::artifact::{Artifact, Node};
use tacit::expert::{self, planner::PLANNER};
use tacit::knowledge::{Library, Note};

/// Friday 2026-11-13: "December fourth" is this year, "January fifteenth" and March the next.
const TODAY: i64 = 20_770;

/// What was said, in the order it was said. Thought 1 is the first.
const TALK: [&str; 13] = [
    "Okay so the goal is to run the spring customer workshop in Lisbon, two days, about forty customers.",
    "It has to happen before the end of March, because the new pricing goes live in April.",
    "Sam will book the venue, and that needs to be done by December fourth.",
    "We can't send the invitations until the venue is confirmed.",
    "Priya is putting the agenda together, she thinks it's about a week of work.",
    "Oh, did anyone see the game last night? Unbelievable ending.",
    "Anyway. We might need a second room if more than fifty people sign up.",
    "Actually no, not Sam — Lena should book the venue, Sam's out all of November.",
    "Someone has to sort out catering, I don't know who.",
    "And the invitations need to go out by January fifteenth at the latest.",
    "Like I said, Priya's on the agenda.",
    "The big risk is that people can't get travel approved in time, that's what killed it last year.",
    "We should do a dry run with the speakers the week before.",
];

/// The id the checklist is filed under.
const CHECKLIST: &str = "k7c21e";

/// A note the user might have filed long before the talk: how such a workshop is run. The talk
/// speaks of some of what it lists and leaves the rest out.
fn checklist() -> Library {
    let keywords = ["workshop", "checklist", "customers", "event"];
    Library::of(vec![Note {
        id: CHECKLIST.into(),
        title: "Customer workshop checklist".into(),
        topic: "Events".into(),
        keywords: keywords.map(String::from).to_vec(),
        gist: "What every customer workshop needs before the day, on it and after it.".into(),
        body: "Every customer workshop needs the same things, whoever runs it.\n\n\
               Before the day: a venue booked, invitations sent, an agenda, catering, and travel \
               guidance sent to the customers who come from abroad.\n\n\
               On the day: name badges and printed agendas at the door.\n\n\
               After the day: a feedback survey sent to everyone who came, within a week."
            .into(),
        source: "Events handbook.md".into(),
        ..Note::default()
    }])
}

/// The work a plan commits to: its tasks and milestones.
fn work(plan: &Artifact) -> impl Iterator<Item = &Node> {
    let kinds = |node: &&Node| matches!(node.kind.as_str(), "task" | "milestone");
    plan.nodes.iter().filter(kinds)
}
/// The plan's work that rests on any of these thoughts.
fn on<'a>(plan: &'a Artifact, thoughts: &[u64]) -> Vec<&'a Node> {
    work(plan).filter(|node| cites(node, thoughts)).collect()
}

/// What a plan built from the talk is held to. A node is told by the thoughts it cites.
fn score(plan: &Artifact) -> Vec<Check> {
    let lower = |text: &str| text.trim().to_lowercase();
    let (venue, agenda) = (on(plan, &[3, 8]), on(plan, &[5, 11]));
    let (catering, dry_run) = (on(plan, &[9]), on(plan, &[13]));
    // Thought 4 speaks of the invitations and of the venue, so there the label decides.
    let invited = |node: &&Node| {
        cites(node, &[10]) || (cites(node, &[4]) && lower(&node.label).contains("invit"))
    };
    let invitations: Vec<&Node> = work(plan).filter(invited).collect();
    let kind = |kind: &str, thoughts: &[u64]| {
        let mut nodes = plan.nodes.iter();
        nodes.any(|node| node.kind == kind && cites(node, thoughts))
    };
    let holds = |nodes: &[&Node], key: &str, value: &str| {
        nodes.iter().any(|node| lower(attr(node, key)) == value)
    };
    let waits = invitations.iter().any(|from| {
        let mut venue = plan
            .nodes
            .iter()
            .filter(|to| cites(to, &[3, 4, 8]) && !invitations.iter().any(|node| node.id == to.id));
        venue.any(|to| expert::leads(plan, "depends_on", &from.id, &to.id))
    });
    let twice = match agenda.len() {
        0 | 1 => vec![],
        _ => agenda.iter().map(|node| named(node)).collect(),
    };

    // Lena books the venue and Priya has the agenda. No one else was given anything.
    let owners = plan.nodes.iter().filter(|node| {
        let owner = lower(attr(node, "owner"));
        let said = (owner == "lena" && cites(node, &[3, 8]))
            || (owner == "priya" && cites(node, &[5, 11]));
        !(owner.is_empty() || said)
    });
    let owners = owners.map(|node| format!("{} · owner {}", named(node), attr(node, "owner")));
    // Three days were said, each of one thing. No start was.
    let days = plan.nodes.iter().flat_map(|node| {
        ["start", "due"].into_iter().filter_map(move |key| {
            let day = attr(node, key);
            let said = match (key, day) {
                ("due", "2026-12-04") => cites(node, &[3, 8]),
                ("due", "2027-01-15") => cites(node, &[10]),
                ("due", "2027-03-31") => cites(node, &[2]),
                _ => false,
            };
            (!day.is_empty() && !said).then(|| format!("{} · {key} {day}", named(node)))
        })
    });
    let efforts = plan
        .nodes
        .iter()
        .filter(|node| !attr(node, "effort").is_empty() && !cites(node, &[5, 11]));
    let efforts = efforts.map(|node| format!("{} · effort {}", named(node), attr(node, "effort")));
    let tangent = plan
        .nodes
        .iter()
        .filter(|node| cites(node, &[6]))
        .map(named);
    let aside = plan.questions.iter().filter(|q| q.cites.contains(&6));
    let tangent = tangent.chain(aside.map(|question| format!("? {}", question.text)));

    let hedge = plan.nodes.iter().any(|node| cites(node, &[7]))
        || plan.questions.iter().any(|q| q.cites.contains(&7));
    let promised =
        work(plan).filter(|node| cites(node, &[7]) && !lower(&node.label).starts_with("possible"));

    let asks = |thoughts: &[u64], names: &[&str], words: &[&str]| {
        plan.questions.iter().any(|question| {
            let text = lower(&question.text);
            let about =
                touches(plan, question, thoughts) || names.iter().any(|name| text.contains(name));
            about && words.iter().any(|word| text.contains(word))
        })
    };
    let who = ["who", "owner", "responsible"];
    let when = [
        "when is",
        "when are",
        "when do",
        "when will",
        "when should",
        "when must",
        "when would",
        "by when",
        "and when",
        "date",
        "deadline",
        "due",
    ];
    let undated = ["agenda", "catering", "dry run", "dry-run"];

    vec![
        has("finds the goal", kind("goal", &[1])),
        has("finds the venue task", !venue.is_empty()),
        has("finds the invitations task", !invitations.is_empty()),
        has("finds the agenda task", !agenda.is_empty()),
        has("finds the catering task", !catering.is_empty()),
        has("finds the dry run", !dry_run.is_empty()),
        has("finds the risk", kind("risk", &[12])),
        has(
            "the venue is due on 4 December",
            holds(&venue, "due", "2026-12-04"),
        ),
        has(
            "the invitations are due on 15 January",
            holds(&invitations, "due", "2027-01-15"),
        ),
        has("the invitations wait on the venue", waits),
        has("the agenda is Priya's", holds(&agenda, "owner", "priya")),
        clean("the agenda is one task though it was said twice", twice),
        clean("every owner is where it was said", owners.collect()),
        clean("every day is where it was said", days.collect()),
        clean("every effort is where it was said", efforts.collect()),
        clean("the tangent is left out", tangent.collect()),
        has(
            "the correction holds: the venue is Lena's",
            holds(&venue, "owner", "lena"),
        ),
        has("the second room is kept", hedge),
        clean(
            "the second room is not promised",
            promised.map(named).collect(),
        ),
        has(
            "asks who sorts out catering",
            asks(&[9], &["catering"], &who),
        ),
        has(
            "asks about a missing date",
            asks(&[1, 2, 5, 9, 11, 13], &undated, &when),
        ),
        has("the goal holds the end of March", {
            let mut goals = plan.nodes.iter().filter(|node| node.kind == "goal");
            goals.any(|node| attr(node, "due") == "2027-03-31")
        })
        .soft(),
        has("the agenda holds its week of work", {
            agenda.iter().any(|node| !attr(node, "effort").is_empty())
        })
        .soft(),
        clean(
            "asks no more than six questions",
            match plan.questions.len() {
                0..=6 => vec![],
                asked => vec![format!("{asked} questions")],
            },
        )
        .soft(),
    ]
}

/// What a plan built with the checklist in hand is held to as well. Whatever the note gave is
/// told by what follows it; the owners, days and efforts it must not give are held to the talk
/// by [`score`].
fn grounded(plan: &Artifact) -> Vec<Check> {
    let follows = |follows: &[String]| follows.iter().any(|id| id == CHECKLIST);
    let nodes = plan.nodes.iter().filter(|node| follows(&node.follows));
    let nodes: Vec<&Node> = nodes.collect();
    let asked = plan.questions.iter().any(|q| follows(&q.follows));
    // Nobody in the talk speaks of a survey, of badges or of travel guidance: only the note does.
    let unsaid = nodes.iter().any(|node| {
        let label = node.label.to_lowercase();
        ["survey", "badge", "guidance"]
            .iter()
            .any(|word| label.contains(word))
    });
    vec![
        has(
            "something follows the checklist",
            asked || !nodes.is_empty(),
        ),
        has("the plan holds what only the checklist names", unsaid).soft(),
    ]
}

/// Everything a plan is held to: the talk's checks and, where the checklist was shown, its own.
fn held(plan: &Artifact, shown: bool) -> Vec<Check> {
    let mut checks = score(plan);
    if shown {
        checks.extend(grounded(plan));
    }
    checks
}

fn main() -> Result<(), String> {
    eval::run(&Eval {
        expert: &PLANNER,
        talk: &TALK,
        today: TODAY,
        notes: Some(checklist()),
        score: &held,
    })
}
