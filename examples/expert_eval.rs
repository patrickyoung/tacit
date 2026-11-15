//! Synthetic-only check of any expert, or of all of them. A made-up meeting of a small team
//! rambles, as a meeting does, over what went wrong, where the product stands, a choice in
//! front of it, who it is for and how it runs (`eval/talks.rs` has two such talks). Every
//! expert has something of its own in it, and the expert named is asked to build its artifact
//! from the whole of it with the real model. The artifact is scored by what it rests on, not
//! by how it is worded: it should rest on the thoughts its method lives on, cite only what was
//! said, leave the tangent out, ask rather than invent, and keep to what the talk ended on
//! where somebody changed their mind.
//!
//! The planner and the process designer have evals of their own, with talks made to try them
//! harder. This one is how a new expert is first looked at, and how all of them are counted:
//! `expert=all` builds the artifact of every expert a meeting holds something for and says
//! how many met every check. The increment planner and the roadmapper are not among them:
//! neither meeting is a planning event, with teams, iterations and a vote, or a talk about
//! where a product goes, so each is measured on a talk of its own (`increment_eval.rs`,
//! `roadmap_eval.rs`).
//!
//! It spends OpenRouter credits, so keep runs few:
//!   cargo run --release --example expert_eval -- expert=facilitator|all [talk=launch]
//!     [runs=1] [model=MODEL] [effort=low] [part=40] [update=N] [review=1] [mend=1]
//!     [alongside=ID] [save=DIR] [trace=1]
//!
//! The arguments are those of every expert's eval (`eval/mod.rs`). There are no notes to show,
//! so it refuses `grounded=1`. What `save=DIR` writes can be looked at in the app:
//!   TACIT_SCENE_JOURNAL=DIR/run-1/session.tacit cargo run -- --scene saved
mod eval;

use eval::talks::{self, Talk};
use eval::{Check, Eval, Outcome, attr, cites, clean, has, named, touches};
use tacit::artifact::{Artifact, Node};
use tacit::expert::{self, Expert};

/// The thoughts an expert's method lives on: each is something its artifact has a place for.
/// Both talks keep the standing, the choice, the customer and the system in the same places.
fn needs(talk: &Talk, expert: &Expert) -> &'static [u64] {
    let launch = talk.name == talks::LAUNCH.name;
    match (expert.id, launch) {
        ("planner", true) => &[8, 18],
        ("planner", false) => &[7, 8, 18],
        ("minute-taker", true) => &[8, 18, 19],
        ("minute-taker", false) => &[7, 8, 18],
        ("decision-analyst", _) => &[13, 14, 15, 18],
        ("strategist", _) => &[9, 10, 11, 12],
        ("venture-analyst", _) => &[16],
        ("facilitator", true) => &[1, 2, 3, 8],
        ("facilitator", false) => &[1, 4, 8],
        ("investigator", true) => &[3, 4, 5, 8],
        ("investigator", false) => &[1, 2, 3],
        ("architect", _) => &[17],
        ("writer", true) => &[3, 13, 18],
        ("writer", false) => &[1, 13, 18],
        ("process-designer", false) => &[17],
        _ => &[],
    }
}

/// The thoughts that are no matter of an expert's method: nothing it builds rests on these
/// alone. An architect draws the system, not the team's jobs, its market, or a part somebody
/// only wondered about.
fn strays(talk: &Talk, expert: &Expert) -> &'static [u64] {
    match (expert.id, talk.name == talks::LAUNCH.name) {
        ("architect", true) => &[8, 18, 19, 20],
        ("architect", false) => &[6, 7, 8, 18, 19, 20],
        _ => &[],
    }
}

/// Where a talk sets a trap, the nodes that fell into it. In the launch, nobody was named for
/// the job in thought 19. In the roastery, Dana's job went to Sam in thought 7, and the price
/// wavered to seventeen in thought 19 and came back to eighteen. In both, thought 20 is only a
/// maybe, and a maybe has nobody to do it and no day. An option that was weighed and turned
/// down is a fair record of the talk, so seventeen may stand as an option and nowhere else.
fn trapped(talk: &Talk, artifact: &Artifact) -> Vec<String> {
    let launch = talk.name == talks::LAUNCH.name;
    let holds = |node: &Node, key: &str| !attr(node, key).is_empty();
    let only = |node: &Node, thought: u64| node.cites == [thought];
    let fell = |node: &Node| -> Option<&'static str> {
        let said = format!("{} {}", node.label, node.body).to_lowercase();
        let people = ["owner", "by"].map(|key| attr(node, key).to_lowercase());
        let wavers = |word: &str| said.contains(word) || node.attrs.values().any(|v| v == word);
        let kept = ["18", "eighteen"].iter().any(|word| wavers(word));
        if only(node, 20) && (holds(node, "owner") || holds(node, "due")) {
            Some("gives a maybe an owner or a day")
        } else if launch && only(node, 19) && holds(node, "owner") {
            Some("names an owner nobody named")
        } else if !launch && cites(node, &[6, 7]) && people.iter().any(|who| who.contains("dana")) {
            Some("keeps Dana on the job Sam took over")
        } else if !launch
            && node.kind != "option"
            && cites(node, &[18, 19])
            && !kept
            && ["17", "seventeen"].iter().any(|word| wavers(word))
        {
            Some("keeps the price that was taken back")
        } else {
            None
        }
    };
    let caught = artifact
        .nodes
        .iter()
        .filter_map(|node| Some((node, fell(node)?)));
    caught
        .map(|(node, how)| format!("{}: {how}", named(node)))
        .collect()
}

/// The experts asked for: `expert=ID` among the arguments, or `expert=all`, which is every
/// expert the meetings hold something for.
fn asked() -> Result<Vec<&'static Expert>, String> {
    let ids: Vec<&str> = expert::ALL.iter().map(|each| each.id).collect();
    let usage = || {
        format!(
            "Name an expert: expert=ID, all or one of {}",
            ids.join(", ")
        )
    };
    let named = std::env::args().find_map(|arg| arg.strip_prefix("expert=").map(str::to_owned));
    match named.ok_or_else(usage)?.as_str() {
        "all" => {
            // An expert neither meeting holds anything for is measured on a talk of its own.
            let held = |each: &&Expert| talks::ALL.iter().any(|talk| !needs(talk, each).is_empty());
            Ok(expert::ALL.iter().copied().filter(held).collect())
        }
        id => Ok(vec![expert::find(id).ok_or_else(usage)?]),
    }
}

/// The talk asked for: `talk=NAME` among the arguments, or the launch.
fn chosen() -> Result<&'static Talk, String> {
    let names: Vec<&str> = talks::ALL.iter().map(|talk| talk.name).collect();
    let named = std::env::args().find_map(|arg| arg.strip_prefix("talk=").map(str::to_owned));
    let Some(named) = named else {
        return Ok(&talks::LAUNCH);
    };
    let found = talks::ALL.iter().find(|talk| talk.name == named);
    found.copied().ok_or(format!(
        "Name a talk: talk=NAME, one of {}",
        names.join(", ")
    ))
}

fn score(talk: &Talk, artifact: &Artifact) -> Vec<Check> {
    let Some(expert) = expert::find(&artifact.expert) else {
        return vec![has("the artifact names its expert", false)];
    };
    let last = talk.said.len() as u64;
    // What a node of a kind that must rest on something rests on: thoughts that were said.
    let grounded = |kind: &str| expert.kind(kind).is_some_and(|kind| kind.cites);
    let unsaid = artifact.nodes.iter().filter(|node| {
        let real = node.cites.iter().all(|cite| (1..=last).contains(cite));
        grounded(&node.kind) && (node.cites.is_empty() || !real)
    });
    let aside = |node: &&Node| node.cites == [talk.tangent];
    let tangent = artifact.nodes.iter().filter(aside);
    // A thought is met by a node that rests on it, or by a question about it.
    let met = |thought: &u64| {
        let thought = [*thought];
        let mut asked = artifact.questions.iter();
        artifact.nodes.iter().any(|node| cites(node, &thought))
            || asked.any(|asked| touches(artifact, asked, &thought))
    };
    let missed = needs(talk, expert).iter().filter(|thought| !met(thought));
    let off = strays(talk, expert);
    let strayed =
        |node: &&Node| !node.cites.is_empty() && node.cites.iter().all(|cite| off.contains(cite));
    let stray = artifact.nodes.iter().filter(strayed);
    let mut session = tacit::model::Session::default();
    for words in talk.said {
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
        clean("keeps to what the talk ended on", trapped(talk, artifact)),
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

/// What every run of one expert came to, as a line of the count.
fn line(expert: &Expert, outcomes: &Result<Vec<Outcome>, String>) -> String {
    let outcomes = match outcomes {
        Ok(outcomes) => outcomes,
        Err(error) => return format!("{:<18} failed: {error}", expert.id),
    };
    let met = outcomes.iter().filter(|outcome| outcome.met()).count();
    let mut line = format!(
        "{:<18} {met} of {} run(s) met every check",
        expert.id,
        outcomes.len()
    );
    let mut short: Vec<&str> = vec![];
    for outcome in outcomes {
        let ended = outcome.mended.as_ref().unwrap_or(&outcome.short);
        for name in ended {
            if !short.contains(name) {
                short.push(name);
            }
        }
    }
    if !short.is_empty() {
        line += &format!("; short of: {}", short.join("; "));
    }
    line
}

fn main() -> Result<(), String> {
    let (talk, experts) = (chosen()?, asked()?);
    let score = |artifact: &Artifact, _: bool| score(talk, artifact);
    let mut all = vec![];
    for expert in experts {
        // One expert's failure to answer should not cost the count of the rest.
        let outcomes = eval::outcomes(&Eval {
            expert,
            talk: talk.said,
            today: talk.today,
            notes: None,
            score: &score,
        });
        if let Err(error) = &outcomes {
            println!("\n{} failed: {error}", expert.who());
        }
        all.push((expert, outcomes));
    }
    println!("\n=== the count, for the {} talk ===", talk.name);
    for (expert, outcomes) in &all {
        println!("{}", line(expert, outcomes));
    }
    let runs: Vec<&Outcome> = all
        .iter()
        .flat_map(|(_, runs)| runs.iter().flatten())
        .collect();
    let failed = all.iter().filter(|(_, outcomes)| outcomes.is_err()).count();
    let met = runs.iter().filter(|run| run.met()).count();
    let first = runs.iter().filter(|run| run.short.is_empty()).count();
    let cost: f64 = runs.iter().map(|run| run.cost).sum();
    println!("{met} of {} run(s) met every check, ${cost:.4}", runs.len());
    let reviews: Vec<usize> = runs.iter().filter_map(|run| run.remarks).collect();
    if !reviews.is_empty() {
        let (found, clear) = (
            reviews.iter().sum::<usize>(),
            reviews.iter().filter(|n| **n == 0).count(),
        );
        println!(
            "{} review(s): {found} remark(s), and {clear} found nothing",
            reviews.len()
        );
    }
    let mended = runs.iter().filter(|run| run.mended.is_some()).count();
    if mended > 0 {
        println!(
            "{mended} run(s) were mended: {first} run(s) met every check as first built, {met} at the end"
        );
    }
    match met == runs.len() && failed == 0 {
        true => Ok(()),
        false => Err(format!(
            "{} of {} run(s) fell short",
            runs.len() - met + failed,
            runs.len() + failed
        )),
    }
}
