//! Synthetic-only check of any expert. One made-up meeting of a small team that rambles, as a
//! meeting does, over what a launch was like, why it slipped, where the product stands, a
//! choice in front of it, who it is for and how it is built. Every expert has something of its
//! own in it, and the expert named is asked to build its artifact from the whole of it with
//! the real model. The artifact is scored by what it rests on, not by how it is worded: it
//! should rest on the thoughts its method lives on, cite only what was said, leave the tangent
//! out and ask rather than invent.
//!
//! The planner and the process designer have evals of their own, with talks made to try them
//! harder. This one is how a new expert is first looked at.
//!
//! It spends OpenRouter credits, so keep runs few:
//!   cargo run --release --example expert_eval -- expert=facilitator [runs=1] [model=MODEL]
//!     [effort=low] [part=40] [update=N] [save=DIR] [trace=1]
//!
//! The arguments are those of every expert's eval (`eval/mod.rs`). There are no notes to show,
//! so it refuses `grounded=1`. What `save=DIR` writes can be looked at in the app:
//!   TACIT_SCENE_JOURNAL=DIR/run-1/session.tacit cargo run -- --scene saved
mod eval;

use eval::{Check, Eval, cites, clean, has, named, touches};
use tacit::artifact::{Artifact, Node};
use tacit::expert::{self, Expert};

/// Friday 2026-11-13.
const TODAY: i64 = 20_770;

/// What was said, in the order it was said. Thought 1 is the first.
const TALK: [&str; 20] = [
    "Okay, looking back at the launch of online booking. The pilot with the three salons went well, they all kept using it.",
    "Pairing the developers with the support team during the pilot caught most of the bugs before customers saw them.",
    "But we launched two weeks late.",
    "The main reason was the payment provider: their approval took ten days and we only applied in the last week.",
    "And nobody owned the launch checklist, so we found out about the approval by accident.",
    "Testing was squeezed as well, because the reminder texts kept failing on the test phones.",
    "Did anyone book the room for Thursday, by the way?",
    "For next time: Priya will own the launch checklist, and we apply to providers a month ahead.",
    "Now, where we stand. Groomers tell us nothing else is this simple, that's our real strength. And we have forty salons on the waiting list.",
    "The weakness is that we are three developers, and only Tom knows the payments code.",
    "There's an opening: the big salon chain, Furcuts, asked if we could handle all sixty of their shops.",
    "The threat is that BookMyPet just raised money and is copying our reminder texts.",
    "So the choice is: take Furcuts on now, or keep to small salons this year.",
    "Furcuts would triple our revenue, but they want custom reports and that could eat the whole team for months.",
    "Staying small keeps us fast and the waiting list is already there, but we'd grow slowly and BookMyPet might get Furcuts instead.",
    "Who are we for? Independent groomers with one to five staff. Their problem is no-shows, and phone calls in the middle of appointments. We give them online booking with text reminders, for thirty pounds a month.",
    "How it's built: the groomer's web app and the customer's booking page both talk to our API. The API keeps everything in Postgres, takes payments through Stripe and sends the texts through Twilio.",
    "I think we stay small this year. Yes, agreed: we tell Furcuts no for now. Tom will write to them by Friday.",
    "Someone needs to document the payments code, I don't know who.",
    "Maybe we should build a mobile app too, I'm not sure.",
];

/// The thought that has nothing to do with any of it.
const TANGENT: u64 = 7;

/// The thoughts an expert's method lives on: each is something its artifact has a place for.
fn needs(expert: &Expert) -> &'static [u64] {
    match expert.id {
        "planner" => &[8, 18],
        "minute-taker" => &[8, 18, 19],
        "decision-analyst" => &[13, 14, 15, 18],
        "strategist" => &[9, 10, 11, 12],
        "venture-analyst" => &[16],
        "facilitator" => &[1, 2, 3, 8],
        "investigator" => &[3, 4, 5, 8],
        "architect" => &[17],
        "writer" => &[3, 13, 18],
        _ => &[],
    }
}

/// The thoughts that are no matter of an expert's method: nothing it builds rests on these
/// alone. An architect draws the system, not the team's jobs, its market, or a part somebody
/// only wondered about.
fn strays(expert: &Expert) -> &'static [u64] {
    match expert.id {
        "architect" => &[8, 18, 19, 20],
        _ => &[],
    }
}

/// The expert asked for: `expert=ID` among the arguments.
fn asked() -> Result<&'static Expert, String> {
    let ids: Vec<&str> = expert::ALL.iter().map(|each| each.id).collect();
    let usage = || format!("Name an expert: expert=ID, one of {}", ids.join(", "));
    let named = std::env::args().find_map(|arg| arg.strip_prefix("expert=").map(str::to_owned));
    expert::find(&named.ok_or_else(usage)?).ok_or_else(usage)
}

fn score(artifact: &Artifact, _: bool) -> Vec<Check> {
    let Some(expert) = expert::find(&artifact.expert) else {
        return vec![has("the artifact names its expert", false)];
    };
    let last = TALK.len() as u64;
    // What a node of a kind that must rest on something rests on: thoughts that were said.
    let grounded = |kind: &str| expert.kind(kind).is_some_and(|kind| kind.cites);
    let unsaid = artifact.nodes.iter().filter(|node| {
        let real = node.cites.iter().all(|cite| (1..=last).contains(cite));
        grounded(&node.kind) && (node.cites.is_empty() || !real)
    });
    let aside = |node: &&Node| cites(node, &[TANGENT]) && node.cites.len() == 1;
    let tangent = artifact.nodes.iter().filter(aside);
    // A thought is met by a node that rests on it, or by a question about it.
    let met = |thought: &u64| {
        let thought = [*thought];
        let mut asked = artifact.questions.iter();
        artifact.nodes.iter().any(|node| cites(node, &thought))
            || asked.any(|asked| touches(artifact, asked, &thought))
    };
    let missed = needs(expert).iter().filter(|thought| !met(thought));
    let off = strays(expert);
    let strayed =
        |node: &&Node| !node.cites.is_empty() && node.cites.iter().all(|cite| off.contains(cite));
    let stray = artifact.nodes.iter().filter(strayed);
    let mut session = tacit::model::Session::default();
    for words in TALK {
        session.add(words);
    }
    let found = expert::findings(expert, artifact, &session);
    vec![
        has("builds something", artifact.nodes.len() >= 3),
        has("gives it a title", !artifact.title.is_empty()),
        clean(
            "rests on the thoughts its method lives on",
            missed.map(|thought| format!("thought {thought}")).collect(),
        ),
        clean(
            "everything rests on something said",
            unsaid.map(named).collect(),
        ),
        clean("the tangent is left out", tangent.map(named).collect()),
        clean("keeps to its own matter", stray.map(named).collect()).soft(),
        clean(
            "its own checks find nothing wanting",
            found.iter().map(|finding| finding.note()).collect(),
        )
        .soft(),
        clean(
            "asks no more than six questions",
            match artifact.questions.len() {
                0..=6 => vec![],
                asked => vec![format!("{asked} questions")],
            },
        )
        .soft(),
    ]
}

fn main() -> Result<(), String> {
    eval::run(&Eval {
        expert: asked()?,
        talk: &TALK,
        today: TODAY,
        notes: None,
        score,
    })
}
