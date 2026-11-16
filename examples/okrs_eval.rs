//! Synthetic-only check of the goal setter. A made-up team sets its goals for a quarter: two
//! objectives, three key results with a baseline and a target, one target corrected later, a
//! key result nobody put a number on, work that moves a key result, work nobody said the
//! purpose of, and a tangent. The real model builds the OKRs. They are scored by what the
//! nodes cite and hold, not by how they are worded: every key result should sit under the
//! objective it measures with the numbers and the owner that were said, the correction should
//! hold, work should be an initiative and never a key result, and what the team still has to
//! settle should be on its agenda, as a question or as something its own checks find.
//!
//! It spends OpenRouter credits, so keep runs few:
//!   cargo run --release --example okrs_eval -- [runs=1] [model=MODEL] [effort=low]
//!     [part=40] [update=N] [review=1] [mend=1] [save=DIR] [trace=1]
//!
//! The arguments are those of every expert's eval (`eval/mod.rs`). There are no notes to show.
mod eval;

use eval::{Check, Eval, attr, cites, clean, has, named};
use tacit::artifact::{Artifact, Node};
use tacit::expert::okrs::OKRS;

/// Sunday 2026-11-15.
const TODAY: i64 = 20_772;

/// What was said, in the order it was said. Thought 1 is the first.
const TALK: [&str; 12] = [
    "Let's set the goals for next quarter. There are two things we are after.",
    "First, new customers get going without our help. Dana owns that as a whole.",
    "We will know by activation in the first week: it goes from 30 percent to 50. Dana owns that one too, and she is confident.",
    "Also, support tickets per new account should drop from four to two. That one is Omar's.",
    "Did anyone book the offsite? The hotel wants a deposit by Friday.",
    "Second, we become the default choice for agencies. Priya owns it.",
    "Agency accounts go from twelve to forty by the end of the quarter. Priya again, though she calls it a stretch.",
    "Referrals from agencies should go up as well, but nobody has a number for that yet.",
    "To move activation we rebuild the setup checklist.",
    "And marketing wants to redo the website, though nobody said what that is meant to move.",
    "Actually, make the activation target 45 percent. Fifty was wishful.",
    "That is the quarter.",
];

/// A key result that was said: the thought it rests on, the objective's thought, then what
/// its baseline, its target and its owner must hold, and how sure its owner was.
type Result = (
    &'static str,
    u64,
    u64,
    &'static [&'static str],
    &'static [&'static str],
    &'static str,
    &'static str,
);
const RESULTS: [Result; 3] = [
    ("activation", 3, 2, &["30"], &["45"], "dana", "high"),
    ("tickets", 4, 2, &["4", "four"], &["2", "two"], "omar", ""),
    (
        "agency accounts",
        7,
        6,
        &["12", "twelve"],
        &["40", "forty"],
        "priya",
        "low",
    ),
];

/// What OKRs built from the talk are held to. A node is told by its kind and by the thoughts
/// it cites.
fn score(okrs: &Artifact, _shown: bool) -> Vec<Check> {
    let of = |kind: &'static str| okrs.nodes.iter().filter(move |node| node.kind == kind);
    let lower = |text: &str| text.trim().to_lowercase();
    let above = |node: &Node| node.parent.as_deref().and_then(|id| okrs.node(id));
    let objective = |thought: u64| of("objective").find(|node| cites(node, &[thought]));
    let result = |thought: u64| of("key_result").find(|node| cites(node, &[thought]));
    let holds = |node: &Node, key: &str, words: &[&str]| {
        let value = lower(attr(node, key));
        words.iter().any(|word| value.contains(word))
    };

    let lost = RESULTS.iter().filter(|each| result(each.1).is_none());
    let (mut placed, mut counted, mut owned, mut sure) = (vec![], vec![], vec![], vec![]);
    for (each, node) in RESULTS
        .iter()
        .filter_map(|each| Some((each, result(each.1)?)))
    {
        if !above(node).is_some_and(|objective| cites(objective, &[each.2])) {
            let under = above(node).map_or("nothing".into(), named);
            placed.push(format!("{} · under {under}", named(node)));
        }
        if !holds(node, "from", each.3) || !holds(node, "to", each.4) {
            let (from, to) = (attr(node, "from"), attr(node, "to"));
            counted.push(format!("{} · from {from:?} to {to:?}", named(node)));
        }
        if !holds(node, "owner", &[each.5]) {
            owned.push(format!("{} · owner {:?}", named(node), attr(node, "owner")));
        }
        if lower(attr(node, "confidence")) != each.6 {
            let said = attr(node, "confidence");
            sure.push(format!("{} · confidence {said:?}", named(node)));
        }
    }
    let owners = [(2, "dana"), (6, "priya")];
    let unowned = owners.iter().filter(|(thought, owner)| {
        !objective(*thought).is_some_and(|node| holds(node, "owner", &[owner]))
    });
    let agenda = eval::agenda(&OKRS, okrs, &TALK);
    // Referrals have no number: a key result with no target, or none yet, and asked about.
    let referrals = result(8);
    let open = okrs.questions.iter();
    let asked = |thoughts: &[u64]| open.clone().any(|q| eval::touches(okrs, q, thoughts));
    let numbered = referrals.is_some_and(|node| !attr(node, "to").is_empty());
    let checklist = of("initiative").find(|node| cites(node, &[9]));
    let website = okrs.nodes.iter().find(|node| cites(node, &[10]));
    // Work is never a key result, and what serves nothing that was said hangs under nothing.
    let work = [9, 10].into_iter().filter_map(result);
    let tangent = okrs.nodes.iter().filter(|node| cites(node, &[5]));
    vec![
        has("finds the two objectives", of("objective").count() == 2),
        clean(
            "every key result is found",
            lost.map(|each| each.0.into()).collect(),
        ),
        clean(
            "every key result measures the objective that was said",
            placed,
        ),
        clean(
            "every baseline and target is as said, the corrected one too",
            counted,
        ),
        clean("every key result has the owner that was said", owned),
        clean(
            "confidence is as said, and left out where nobody said",
            sure,
        ),
        clean(
            "each objective has its owner",
            unowned
                .map(|(thought, _)| format!("thought {thought}"))
                .collect(),
        ),
        has("gives referrals no number", !numbered),
        has(
            "referrals are on the agenda",
            asked(&[8]) || agenda.holds(&["no_target", "few_results"], &[referrals]),
        ),
        has(
            "the checklist is work under the activation result",
            checklist.is_some_and(|node| above(node).is_some_and(|over| cites(over, &[3]))),
        ),
        has(
            "the website is work that serves nothing yet",
            website.is_some_and(|node| node.kind == "initiative" && above(node).is_none()),
        ),
        has(
            "the website is on the agenda",
            asked(&[10]) || agenda.holds(&["no_key_result"], &[website]),
        ),
        clean("no work is made a key result", work.map(named).collect()),
        clean("the tangent is left out", tangent.map(named).collect()),
        has("asks no more than six questions", okrs.questions.len() <= 6).soft(),
    ]
}

fn main() -> std::result::Result<(), String> {
    eval::run(&Eval {
        expert: &OKRS,
        talk: &TALK,
        today: TODAY,
        notes: None,
        score: &score,
    })
}
