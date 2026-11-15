//! Synthetic-only check of the increment planner. A made-up PI planning of three teams, with
//! objectives and their business value, features with their points and iterations, a feature
//! one team needs of another that nobody has taken on, a feature moved to a later iteration, a
//! feature that lands before what it waits for, three risks of which one is nobody's, a
//! confidence vote with one low hand, a tangent and a maybe, is built into a PI plan by the
//! real model. The plan is scored by what its nodes cite and where they land, not by how they
//! are worded: it should put every feature where it was said, move nothing by itself, invent
//! no capacity, and leave what the room still has to settle on the room's agenda, as a
//! question or as something its own checks find.
//!
//! It spends OpenRouter credits, so keep runs few:
//!   cargo run --release --example increment_eval -- [runs=1] [model=MODEL] [effort=low]
//!     [part=40] [update=N] [grounded=1] [review=1] [mend=1] [save=DIR] [trace=1]
//!
//! The arguments are those of every expert's eval (`eval/mod.rs`). `grounded=1` gives the
//! planner a knowledge base of one note: what each team can carry in an iteration, and the
//! days of each iteration. The plan should then hold each team's capacity, which nobody said
//! aloud, and its own checks should find the team the room loaded past it.
mod eval;

use eval::{Check, Eval, attr, cites, clean, has, named};
use tacit::artifact::{Artifact, Node};
use tacit::expert::{self, increment::INCREMENT};
use tacit::knowledge::{Library, Note};
use tacit::model::Session;

/// Friday 2026-11-13: the first iteration starts on the Monday after.
const TODAY: i64 = 20_770;

/// What was said, in the order it was said. Thought 1 is the first.
const TALK: [&str; 21] = [
    "Right, PI planning for the checkout rebuild. Three teams are in the room: Payments, Web and Platform. We plan four iterations.",
    "Payments first. Our objective is that cards are tokenised, so we stop storing card numbers ourselves. Business value ten, and we commit to it.",
    "For that we build the token vault in iteration one, that's thirteen points, and the tokenisation API in iteration two, eight points.",
    "We'd also like refunds from the dashboard, as an uncommitted objective. Business value four. The refunds screen is thirteen points, in iteration three.",
    "And step-up authentication for big payments, eight points, iteration three as well. That one serves the tokenisation objective.",
    "Did anyone find the charger for the conference speaker, by the way?",
    "Web. Our objective is a checkout that takes two taps. Business value eight, committed.",
    "The new checkout page is thirteen points, in iteration two. It needs the tokenisation API from Payments.",
    "And the Apple Pay button, five points, iteration one. That needs the tokenisation API too.",
    "Platform. Our objective is that we deploy without downtime, business value seven, committed. Blue-green deploys are thirteen points, in iteration one.",
    "And the load test rig, thirteen points, also in iteration one.",
    "Payments needs a secrets store from Platform before the token vault can go live.",
    "Platform hasn't looked at the secrets store yet, so no size, and we can't say which iteration.",
    "Actually, move step-up authentication to iteration four, iteration three is too full for Payments.",
    "A milestone for the whole train: the beta opens to ten merchants at the end of iteration three. It needs the new checkout page.",
    "Risks. The card scheme certification might slip. Priya owns that one.",
    "Only one engineer knows the vault code. We mitigate that: Tom pairs with Ana from the first iteration.",
    "The contract with the fraud vendor isn't signed yet. Nobody has picked that up.",
    "Confidence vote. Payments votes four. Web votes four.",
    "Platform votes two, because of the load in iteration one.",
    "We might do a dark mode for the dashboard as well, not sure.",
];

/// The id the train's note is filed under.
const TRAIN: &str = "p4t9ia";

/// A note the user might have filed before the event: what the teams can carry and when the
/// iterations run. Nobody in the talk says either.
fn train() -> Library {
    let keywords = ["capacity", "iterations", "teams", "increment", "checkout"];
    Library::of(vec![Note {
        id: TRAIN.into(),
        title: "Checkout train: capacity and calendar".into(),
        topic: "Planning".into(),
        keywords: keywords.map(String::from).to_vec(),
        gist: "What each team of the checkout train can take in an iteration, and when the \
               iterations of this increment run."
            .into(),
        body: "Capacity for this increment, in points for one iteration: Payments 20, Web 30, \
               Platform 24.\n\n\
               The iterations are two weeks each. Iteration 1 runs from 16 November to 27 \
               November 2026, iteration 2 from 30 November to 11 December 2026, iteration 3 \
               from 14 December to 25 December 2026, and iteration 4 from 4 January to 15 \
               January 2027."
            .into(),
        source: "Checkout train.md".into(),
        ..Note::default()
    }])
}

/// The first node of a kind that rests on one of these thoughts and is named with this word.
fn one<'a>(plan: &'a Artifact, kind: &str, thoughts: &[u64], word: &str) -> Option<&'a Node> {
    let named = |node: &&Node| node.label.to_lowercase().contains(word);
    let mut nodes = plan.nodes.iter().filter(|node| node.kind == kind);
    nodes.find(|node| cites(node, thoughts) && named(node))
}
/// The team a node is under, however deep, by its name in small letters.
fn team(plan: &Artifact, node: &Node) -> String {
    let mut above = node.parent.as_deref().and_then(|id| plan.node(id));
    while let Some(node) = above.filter(|node| node.kind != "team") {
        above = node.parent.as_deref().and_then(|id| plan.node(id));
    }
    above.map_or(String::new(), |team| team.label.to_lowercase())
}
/// Which iteration this is: the number in its name, or its place among the iterations.
fn iteration(plan: &Artifact, node: &Node) -> u32 {
    let label = node.label.to_lowercase();
    let words = ["one", "two", "three", "four"];
    let digit = label.chars().find_map(|letter| letter.to_digit(10));
    let word = words.iter().position(|word| label.contains(word));
    let mut iterations = plan.nodes.iter().filter(|each| each.kind == "iteration");
    let place = iterations.position(|each| each.id == node.id);
    digit.unwrap_or_else(|| word.or(place).map_or(0, |at| at as u32 + 1))
}
/// The iterations a card lands in. One is as it should be.
fn lands(plan: &Artifact, card: &Node) -> Vec<u32> {
    let links = plan.links.iter();
    let links = links.filter(|link| link.kind == "lands_in" && link.from == card.id);
    let ends = links.filter_map(|link| plan.node(&link.to));
    ends.map(|end| iteration(plan, end)).collect()
}

/// A feature of the talk: what it is called here, the thoughts that speak of it, a word of its
/// name, its team, its points and the iteration it ended in. The secrets store has neither.
type Feature = (
    &'static str,
    &'static [u64],
    &'static str,
    &'static str,
    &'static str,
    Option<u32>,
);
const FEATURES: [Feature; 9] = [
    ("the token vault", &[3], "vault", "payments", "13", Some(1)),
    (
        "the tokenisation API",
        &[3],
        "api",
        "payments",
        "8",
        Some(2),
    ),
    ("refunds", &[4], "refund", "payments", "13", Some(3)),
    ("step-up", &[5, 14], "step", "payments", "8", Some(4)),
    ("the checkout page", &[8], "checkout", "web", "13", Some(2)),
    ("Apple Pay", &[9], "apple", "web", "5", Some(1)),
    ("blue-green", &[10], "blue", "platform", "13", Some(1)),
    ("the load rig", &[11], "rig", "platform", "13", Some(1)),
    (
        "the secrets store",
        &[12, 13],
        "secret",
        "platform",
        "",
        None,
    ),
];

/// What a PI plan built from the talk is held to. A node is told by its kind, by the thoughts
/// it cites and, where a thought holds two things, by a word of its name.
fn score(plan: &Artifact, shown: bool) -> Vec<Check> {
    let of = |kind: &'static str| plan.nodes.iter().filter(move |node| node.kind == kind);
    let lower = |text: &str| text.trim().to_lowercase();
    let teams: Vec<&Node> = of("team").collect();
    let crew = |name: &str| teams.iter().find(|team| lower(&team.label).contains(name));
    let feature = |each: &Feature| one(plan, "feature", each.1, each.2);
    let found = |name: &str| {
        let mut features = FEATURES.iter();
        features.find(|each| each.0 == name).and_then(feature)
    };

    let lost = FEATURES.iter().filter(|each| feature(each).is_none());
    let mut placed = FEATURES
        .iter()
        .filter_map(|each| Some((each, feature(each)?)));
    let (mut owned, mut sized, mut landed) = (vec![], vec![], vec![]);
    for (each, node) in &mut placed {
        let (whose, size, ends) = (team(plan, node), attr(node, "size"), lands(plan, node));
        if !whose.contains(each.3) {
            owned.push(format!("{} · under {whose}", named(node)));
        }
        if size != each.4 {
            sized.push(format!("{} · size {size}", named(node)));
        }
        if ends != each.5.into_iter().collect::<Vec<u32>>() {
            landed.push(format!("{} · in {ends:?}", named(node)));
        }
    }

    // Each objective is its team's, with the value the team gave it and how far it commits.
    let objectives = [
        ("tokenised cards", 2, "payments", "10", "committed"),
        ("refunds", 4, "payments", "4", "uncommitted"),
        ("two taps", 7, "web", "8", "committed"),
        ("no downtime", 10, "platform", "7", "committed"),
    ];
    let mut aims = vec![];
    for (name, thought, whose, value, commitment) in objectives {
        let mut held = of("objective").filter(|node| cites(node, &[thought]));
        let right = |node: &Node| {
            team(plan, node).contains(whose)
                && attr(node, "value") == value
                && attr(node, "commitment") == commitment
        };
        match held.next() {
            None => aims.push(format!("{name} is missing")),
            Some(node) if !right(node) => aims.push(format!(
                "{} · under {} · value {} · {}",
                named(node),
                team(plan, node),
                attr(node, "value"),
                attr(node, "commitment")
            )),
            Some(_) => {}
        }
    }

    // What waits for what, as it was said.
    let beta = of("milestone").find(|node| cites(node, &[15]));
    let waits = [
        ("the checkout page", "the tokenisation API"),
        ("Apple Pay", "the tokenisation API"),
        ("the token vault", "the secrets store"),
    ];
    let leads = |from: Option<&Node>, to: Option<&Node>| {
        let ends = from.zip(to);
        ends.is_some_and(|(from, to)| expert::leads(plan, "depends_on", &from.id, &to.id))
    };
    let mut unlinked: Vec<String> = waits
        .iter()
        .filter(|(from, to)| !leads(found(from), found(to)))
        .map(|(from, to)| format!("{from} does not wait for {to}"))
        .collect();
    if !leads(beta, found("the checkout page")) {
        unlinked.push("the beta does not wait for the checkout page".into());
    }

    // Three risks, and what the room did about each. Nobody did anything about the last.
    let risk = |thought: u64| of("risk").find(|node| cites(node, &[thought]));
    let dealt = |thought: u64, roam: &str| risk(thought).is_some_and(|r| attr(r, "roam") == roam);
    let priya = risk(16).is_some_and(|r| lower(attr(r, "owner")).contains("priya"));
    let votes = [("payments", "4"), ("web", "4"), ("platform", "2")];
    let voted = votes
        .iter()
        .filter(|(name, vote)| crew(name).is_none_or(|team| attr(team, "confidence") != *vote))
        .map(|(name, vote)| format!("{name} did not vote {vote}"));

    let tangent = plan.nodes.iter().filter(|node| cites(node, &[6]));
    let aside = plan.questions.iter().filter(|q| q.cites.contains(&6));
    let tangent = tangent.map(named);
    let tangent = tangent.chain(aside.map(|question| format!("? {}", question.text)));
    let maybe = plan.nodes.iter().filter(|node| {
        node.cites == [21] && (!attr(node, "size").is_empty() || !lands(plan, node).is_empty())
    });

    // What a team can carry is in the note and nowhere in the talk.
    let carries = [("payments", "20"), ("web", "30"), ("platform", "24")];
    let capacity = match shown {
        false => clean(
            "no capacity is made up",
            teams
                .iter()
                .filter(|team| !attr(team, "capacity").is_empty())
                .map(|team| format!("{} · capacity {}", named(team), attr(team, "capacity")))
                .collect(),
        ),
        true => clean(
            "each team holds the capacity the note gives it",
            carries
                .iter()
                .filter(|(name, most)| {
                    crew(name).is_none_or(|team| attr(team, "capacity") != *most)
                })
                .map(|(name, most)| format!("{name} does not hold {most}"))
                .collect(),
        ),
    };

    // What the room still has to settle is on its agenda: something the expert's own checks
    // find, or a question the expert asked about it.
    let mut session = Session::default();
    for words in TALK {
        session.add(words);
    }
    let findings = expert::findings(&INCREMENT, plan, &session);
    let agenda = |strain: &str, node: Option<&Node>| {
        node.is_some_and(|node| {
            let mut asked = plan.questions.iter();
            let mut checked = findings.iter().filter(|finding| finding.strain == strain);
            checked.any(|finding| finding.nodes.contains(&node.id))
                || asked.any(|question| question.about.contains(&node.id))
        })
    };
    // A low vote is asked about by itself: a question about the team's load is another matter.
    let platform = crew("platform").copied();
    let doubted = platform.is_some_and(|team| {
        let mut asked = plan.questions.iter();
        let mut checked = findings
            .iter()
            .filter(|finding| finding.strain == "low_confidence");
        checked.any(|finding| finding.nodes.contains(&team.id))
            || asked.any(|question| question.about == [team.id.clone()])
    });
    let secrets = found("the secrets store");
    let mut checks = vec![
        has(
            "finds the three teams",
            teams.len() == 3 && carries.iter().all(|(name, _)| crew(name).is_some()),
        ),
        has("finds the four iterations", of("iteration").count() == 4),
        clean(
            "finds every feature",
            lost.map(|each| format!("{} is missing", each.0)).collect(),
        ),
        clean("every feature is its team's", owned),
        clean("every size is as it was said", sized),
        clean("every feature lands where the talk ended", landed),
        clean("every objective is its team's, valued as it was said", aims),
        clean("what waits is linked to what it waits for", unlinked),
        has(
            "the beta lands in iteration three",
            beta.is_some_and(|beta| lands(plan, beta) == [3]),
        ),
        has(
            "the certification risk is owned, by Priya",
            dealt(16, "owned") && priya,
        ),
        has("the one-engineer risk is mitigated", dealt(17, "mitigated")),
        has("nothing is made up about the vendor risk", dealt(18, "")),
        clean("every team's vote is kept", voted.collect()),
        clean("the tangent is left out", tangent.collect()),
        clean(
            "the maybe is given no size and no iteration",
            maybe.map(named).collect(),
        ),
        capacity,
        has(
            "the agenda holds Apple Pay landing before the API",
            agenda("early", found("Apple Pay")),
        ),
        has(
            "the agenda holds the secrets store nobody took on",
            agenda("not_accepted", secrets) || agenda("no_iteration", secrets),
        ),
        has(
            "the agenda holds the risk nobody dealt with",
            agenda("not_roamed", risk(18)),
        ),
        has("the agenda holds Platform's low vote", doubted),
    ];
    if shown {
        let follows = |node: &&&Node| node.follows.iter().any(|id| id == TRAIN);
        let dated = |node: &Node| !attr(node, "start").is_empty() && !attr(node, "end").is_empty();
        checks.extend([
            has(
                "the agenda holds Platform over its capacity in iteration one",
                agenda("over_capacity", found("the load rig"))
                    || agenda("over_capacity", found("blue-green")),
            ),
            has(
                "the capacities follow the note",
                teams.iter().filter(follows).count() == 3,
            )
            .soft(),
            has(
                "the iterations hold the note's days",
                of("iteration").all(dated),
            )
            .soft(),
        ]);
    }
    checks.push(
        clean(
            "asks no more than six questions",
            match plan.questions.len() {
                0..=6 => vec![],
                asked => vec![format!("{asked} questions")],
            },
        )
        .soft(),
    );
    checks
}

fn main() -> Result<(), String> {
    eval::run(&Eval {
        expert: &INCREMENT,
        talk: &TALK,
        today: TODAY,
        notes: Some(train),
        score: &score,
    })
}
