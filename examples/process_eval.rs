//! Synthetic-only check of the process designer. A made-up talk about how a refund goes, with a
//! fork, a way back, a correction, a repeat, a tangent, a step that was only floated and a step
//! nobody was given, is built into a process by the real model. The process is scored by what
//! its nodes cite and by what leads to what, not by how they are worded: it should find what
//! sets it going, the work and how it ends, lead back where the talk went back, honour the
//! correction, give nobody a role, a tool or a time that was not said, and ask about what was
//! left open.
//!
//! It spends OpenRouter credits, so keep runs few:
//!   cargo run --release --example process_eval -- [runs=1] [model=MODEL] [effort=low]
//!     [part=40] [update=N] [save=DIR] [trace=1]
//!
//! The arguments are those of every expert's eval (`eval/mod.rs`). This one has no notes to
//! show, so it refuses `grounded=1`.
mod eval;

use eval::{Check, Eval, attr, cites, clean, has, named, touches};
use tacit::artifact::{Artifact, Node};
use tacit::expert::{self, process::DESIGNER};

/// Friday 2026-11-13. Nothing in the talk names a day.
const TODAY: i64 = 20_770;

/// What was said, in the order it was said. Thought 1 is the first.
const TALK: [&str; 13] = [
    "So this is how a refund goes. It starts when a customer writes to support and asks for their money back.",
    "The support agent looks the order up in the admin panel.",
    "If the order is more than thirty days old we don't refund it. The agent offers store credit instead, and that's the end of that.",
    "Did anyone get the coffee machine fixed, by the way? It's been leaking all week.",
    "Anyway. If it's inside the thirty days, the agent checks the customer said why they want it back. If they didn't, the agent writes back and asks, and when the answer comes in we check again.",
    "Then the agent approves the refund.",
    "Actually no, the agent doesn't approve it, the team lead does.",
    "The team lead can turn it down if it looks like abuse. I'm not sure what we tell the customer then.",
    "Once it's approved, finance issues the refund in Stripe. That takes about two days.",
    "Maybe we should log every refund in the tracker as well, I'm not sure it's worth it.",
    "Like I said, finance does the refund in Stripe.",
    "Somebody has to tell the customer the money is on its way, I don't know who.",
    "And then it's done: the customer has their money back.",
];

/// The points of a process where something is done or asked.
const WORK: &[&str] = &["step", "decision"];

/// The process's nodes of these kinds that rest on any of these thoughts.
fn on<'a>(process: &'a Artifact, kinds: &[&str], thoughts: &[u64]) -> Vec<&'a Node> {
    let nodes = process.nodes.iter();
    let nodes = nodes.filter(|node| kinds.contains(&node.kind.as_str()) && cites(node, thoughts));
    nodes.collect()
}

/// The thoughts that say who does something, with what, or how long it takes. A node that holds
/// one of those and rests on none of these thoughts was given it by nobody: the agent approves
/// nothing once the talk has corrected itself, and telling the customer was left to "somebody".
fn said(key: &str, value: &str) -> &'static [u64] {
    let value = value.to_lowercase();
    let holds = |word: &str| value.contains(word);
    match key {
        "role" if holds("lead") => &[6, 7, 8],
        "role" if holds("agent") || holds("support") => &[2, 3, 5],
        "role" if holds("finance") => &[9, 11],
        "role" if holds("customer") => &[1, 5],
        "tool" if holds("admin") => &[2],
        "tool" if holds("stripe") => &[9, 11],
        "takes" => &[9, 11],
        _ => &[],
    }
}

/// What a process built from the talk is held to. A node is told by the thoughts it cites.
fn score(process: &Artifact, _grounded: bool) -> Vec<Check> {
    let lower = |text: &str| text.trim().to_lowercase();
    let holds = |node: &Node, key: &str, word: &str| lower(attr(node, key)).contains(word);
    let names = |nodes: &[&Node]| nodes.iter().map(|node| named(node)).collect::<Vec<_>>();
    // Whether one of the first leads on to one of the second, however far on.
    let reaches = |from: &[&Node], to: &[&Node]| {
        let mut from = from.iter();
        from.any(|from| {
            let mut to = to.iter();
            to.any(|to| expert::leads(process, "then", &from.id, &to.id))
        })
    };

    let (trigger, lookup) = (
        on(process, &["trigger"], &[1]),
        on(process, &["step"], &[2]),
    );
    let (age, reason) = (on(process, &["decision"], &[3]), on(process, WORK, &[5]));
    let (approval, refund) = (
        on(process, WORK, &[6, 7, 8]),
        on(process, &["step"], &[9, 11]),
    );
    let ending = on(process, &["outcome"], &[13]);

    // Each answer of the fork has a way on, and each way says which answer it is for.
    let forked = age.iter().any(|node| {
        let ways = process.links.iter();
        let ways = ways.filter(|link| link.kind == "then" && link.from == node.id);
        let ways: Vec<_> = ways.collect();
        ways.len() > 1 && ways.iter().all(|link| !link.label.is_empty())
    });
    // "That's the end of that": the credit is the last work of its path, or what it ends in.
    let credit = on(process, &["step", "outcome"], &[3]);
    let credit = credit
        .iter()
        .any(|node| lower(&node.label).contains("credit"));
    let back = reason
        .iter()
        .any(|node| expert::leads(process, "then", &node.id, &node.id));
    let desk = lookup.iter().any(|node| {
        let agent = holds(node, "role", "agent") || holds(node, "role", "support");
        agent && holds(node, "tool", "admin")
    });
    // Finance was said to issue the refund twice. That is one step.
    let issued = process.nodes.iter().filter(|node| {
        let finance = holds(node, "role", "finance") || holds(node, "tool", "stripe");
        node.kind == "step" && (finance || cites(node, &[11]))
    });
    let issued: Vec<&Node> = issued.collect();
    let twice = match issued.len() {
        0 | 1 => vec![],
        _ => names(&issued),
    };

    let misplaced = |key: &'static str| {
        let held = process.nodes.iter();
        let held = held.filter(move |node| !attr(node, key).is_empty());
        let wrong = held.filter(move |node| !cites(node, said(key, attr(node, key))));
        let wrong = wrong.map(move |node| format!("{} · {key} {}", named(node), attr(node, key)));
        wrong.collect::<Vec<_>>()
    };
    let tangent = process
        .nodes
        .iter()
        .filter(|node| cites(node, &[4]))
        .map(named);
    let aside = process.questions.iter().filter(|q| q.cites.contains(&4));
    let tangent = tangent.chain(aside.map(|question| format!("? {}", question.text)));

    let asked = |thought: u64| {
        let mut questions = process.questions.iter();
        questions.any(|question| question.cites.contains(&thought))
    };
    let who = ["who", "owner", "responsible", "which role"];
    let teller = process.questions.iter().any(|question| {
        let text = lower(&question.text);
        touches(process, question, &[12]) && who.iter().any(|word| text.contains(word))
    });

    // Whatever the process holds is come to from where it begins.
    let begins = process.nodes.iter().filter(|node| node.kind == "trigger");
    let begins: Vec<&Node> = begins.collect();
    let adrift = process.nodes.iter().filter(|node| {
        let point = node.kind != "trigger" && node.kind != "stage";
        point && !reaches(&begins, &[*node])
    });

    vec![
        has("finds what sets it going", !trigger.is_empty()),
        has("finds the look-up", !lookup.is_empty()),
        has(
            "the look-up is the support agent's, in the admin panel",
            desk,
        ),
        has("finds the fork on the order's age", !age.is_empty()),
        has("the fork has a named way on for each answer", forked),
        has("an old order ends in store credit", credit),
        has("asking for the reason leads back", back),
        has("the correction holds: the team lead approves", {
            approval.iter().any(|node| holds(node, "role", "lead"))
        }),
        has("finance issues the refund in Stripe", {
            let mut refund = refund.iter();
            refund.any(|node| holds(node, "role", "finance") && holds(node, "tool", "stripe"))
        }),
        has("the refund takes two days", {
            refund
                .iter()
                .any(|node| lower(attr(node, "takes")) == "2 days")
        }),
        clean("the refund is one step though it was said twice", twice),
        has("finds how it ends", !ending.is_empty()),
        has("the work follows in the order it was said", {
            reaches(&lookup, &approval) && reaches(&approval, &refund) && reaches(&refund, &ending)
        }),
        clean("every role is where it was said", misplaced("role")),
        clean("every tool is where it was said", misplaced("tool")),
        clean("every time is where it was said", misplaced("takes")),
        clean("the tangent is left out", tangent.collect()),
        clean(
            "the tracker is not in the process",
            names(&on(process, WORK, &[10])),
        ),
        has("the tracker is kept as a question", asked(10)),
        has("asks who tells the customer", teller),
        has("asks what follows the team lead's no", asked(8)),
        clean(
            "everything follows from the trigger",
            adrift.map(named).collect(),
        )
        .soft(),
        clean(
            "asks no more than six questions",
            match process.questions.len() {
                0..=6 => vec![],
                asked => vec![format!("{asked} questions")],
            },
        )
        .soft(),
    ]
}

fn main() -> Result<(), String> {
    eval::run(&Eval {
        expert: &DESIGNER,
        talk: &TALK,
        today: TODAY,
        notes: None,
        score: &score,
    })
}
