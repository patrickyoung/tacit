//! The goal setter's eval as it was written by hand before it was a case, kept to show that
//! the case in `okrs_eval.rs` says the same: of the two builds saved on 2026-11-15, one built
//! whole and one as a build and an update, as they were and spoiled by hand.
use super::eval::{self, Check, attr, cites, clean, has, named};
use super::{CASE, TALK};
use tacit::artifact::{Artifact, Node, Question};
use tacit::expert::okrs::OKRS;

#[path = "agree.rs"]
mod agree;
use agree::{Spoil, hold, id, node, on};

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

/// The builds `okrs_eval runs=1 save=DIR`, and the same with `update=6`, saved.
const BUILDS: [(&str, &str); 2] = [
    ("okrs-1", include_str!("okrs-1.json")),
    ("okrs-2", include_str!("okrs-2.json")),
];

/// Faults planted by hand, one at a time.
const SPOILS: [Spoil; 9] = [
    ("the activation result loses its target", |okrs| {
        on(okrs, "key_result", 3).attrs.remove("to");
    }),
    (
        "the tickets result moves under the second objective",
        |okrs| {
            let second = id(okrs, "objective", 6);
            on(okrs, "key_result", 4).parent = Some(second);
        },
    ),
    ("a node rests on the tangent", |okrs| {
        okrs.nodes
            .push(node("offsite", "initiative", "Book the offsite", &[5]));
    }),
    ("the checklist is lost", |okrs| {
        okrs.nodes
            .retain(|node| !(node.kind == "initiative" && node.cites == [9]));
    }),
    ("the website is made a key result", |okrs| {
        on(okrs, "initiative", 10).kind = "key_result".into();
    }),
    (
        "referrals get a number, and nobody asks about them",
        |okrs| {
            let mut referrals = node("referrals", "key_result", "Agency referrals", &[8]);
            referrals.parent = Some(id(okrs, "objective", 6));
            referrals.attrs.insert("to".into(), "20".into());
            okrs.nodes.push(referrals);
            okrs.questions
                .retain(|question| !question.cites.contains(&8));
        },
    ),
    (
        "the tickets result is given a confidence nobody said",
        |okrs| {
            on(okrs, "key_result", 4)
                .attrs
                .insert("confidence".into(), "medium".into());
        },
    ),
    ("the first objective loses its owner", |okrs| {
        on(okrs, "objective", 2).attrs.remove("owner");
    }),
    ("seven questions are asked", |okrs| {
        for at in 0..7 {
            let text = format!("Question {at}?");
            okrs.questions.push(Question {
                id: format!("q{at}"),
                text,
                ..Question::default()
            });
        }
    }),
];

#[test]
fn the_case_says_what_the_code_said_of_every_build_as_saved_and_spoiled() {
    hold(&BUILDS, &SPOILS, score, &|okrs, shown| {
        CASE.score(okrs, shown)
    });
}
