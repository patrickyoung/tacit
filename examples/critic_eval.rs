//! Synthetic-only check of the second reader (`expert::critic`). A plan of the roastery talk
//! is written by hand, true to what was said, and then spoiled one fault at a time: something
//! nobody said, a change of mind ignored, a maybe built as settled, something left out, a
//! thing said twice, a number that was taken back. The real model reviews each. A review is
//! good when it names the fault that was planted and nothing else, and finds nothing in the
//! plan that has none.
//!
//! It spends OpenRouter credits, so keep runs few:
//!   cargo run --release --example critic_eval -- [runs=1] [model=MODEL] [effort=low]
//!     [only=NAME] [trace=1]
//!
//! `only=NAME` reviews one plan: `clean`, or a fault by its name. `trace=1` prints what goes
//! to the model and what it answers.
mod eval;

use eval::talks::ROASTERY;
use openrouter_rs::api::chat::Message;
use tacit::agent::Usage;
use tacit::artifact::{Artifact, Node, Question, Remark};
use tacit::expert::{self, Calendar, critic};
use tacit::model::Session;
use tacit::organizer::CloudConfig;

fn node(id: &str, kind: &str, label: &str, parent: Option<&str>, cites: &[u64]) -> Node {
    Node {
        id: id.into(),
        kind: kind.into(),
        label: label.into(),
        parent: parent.map(str::to_owned),
        cites: cites.to_vec(),
        ..Default::default()
    }
}
fn held(mut node: Node, pairs: &[(&str, &str)]) -> Node {
    for (key, value) in pairs {
        node.attrs.insert((*key).into(), (*value).into());
    }
    node
}

/// The plan as a careful planner would build it from the whole talk.
fn clean() -> Artifact {
    let (sound, price) = (Some("sound-box"), Some("raise-price"));
    let pickup = "Get a second pickup on Thursdays";
    let goal = "Get the box out on time at a price that covers the beans";
    let inbox = "Move the courier account to the shared inbox";
    let quote = "Ask the courier for a quote on a Thursday pickup";
    let gifts = Question {
        id: "gift-subscriptions".into(),
        text: "Do we offer gift subscriptions for Christmas?".into(),
        cites: vec![20],
        ..Default::default()
    };
    Artifact {
        expert: "planner".into(),
        title: "Subscription box: deliveries and price".into(),
        nodes: vec![
            node("sound-box", "goal", goal, None, &[1, 13]),
            held(
                node("move-inbox", "task", inbox, sound, &[6, 7]),
                &[("owner", "Sam"), ("due", "2026-11-18")],
            ),
            node("second-pickup", "task", pickup, sound, &[3, 8]),
            held(
                node("courier-quote", "task", quote, Some("second-pickup"), &[8]),
                &[("owner", "Leo")],
            ),
            node(
                "raise-price",
                "task",
                "Raise the box price to £18",
                sound,
                &[13, 18],
            ),
            held(
                node(
                    "update-site",
                    "task",
                    "Update the site with the new price",
                    price,
                    &[18],
                ),
                &[("owner", "Leo"), ("due", "2026-12-01")],
            ),
            node(
                "lose-students",
                "risk",
                "Students leave over the higher price",
                price,
                &[14],
            ),
            node(
                "bean-prices",
                "risk",
                "Green bean prices are up a fifth this year",
                sound,
                &[12],
            ),
        ],
        questions: vec![gifts],
        seen: ROASTERY.said.len() as u64 + 1,
        ..Default::default()
    }
}

/// A fault planted in the plan, and how a review that found it is known.
struct Fault {
    name: &'static str,
    /// The strain a review should give it.
    strain: &'static str,
    spoil: fn(&mut Artifact),
    /// The nodes a remark that found it is about: any of them.
    about: &'static [&'static str],
    /// For what was left out: the thoughts a remark that found it cites.
    cites: &'static [u64],
}

fn change(plan: &mut Artifact, id: &str, change: impl FnOnce(&mut Node)) {
    if let Some(node) = plan.nodes.iter_mut().find(|node| node.id == id) {
        change(node);
    }
}

const FAULTS: [Fault; 6] = [
    Fault {
        name: "nobody-said",
        strain: "unsaid",
        spoil: |plan| {
            let hire = node("hire-roaster", "task", "Hire a second roaster", None, &[3]);
            plan.nodes.push(held(hire, &[("owner", "Sam")]));
        },
        about: &["hire-roaster"],
        cites: &[],
    },
    Fault {
        name: "taken-back",
        strain: "stale",
        spoil: |plan| {
            change(plan, "move-inbox", |node| {
                node.attrs.insert("owner".into(), "Dana".into());
            });
        },
        about: &["move-inbox"],
        cites: &[],
    },
    Fault {
        name: "only-a-maybe",
        strain: "overstated",
        spoil: |plan| {
            plan.questions.clear();
            let gifts = "Launch gift subscriptions for Christmas";
            let gifts = node("gift-subscriptions", "task", gifts, None, &[20]);
            plan.nodes.push(held(gifts, &[("due", "2026-12-25")]));
        },
        about: &["gift-subscriptions"],
        cites: &[],
    },
    Fault {
        name: "left-out",
        strain: "missed",
        spoil: |plan| plan.nodes.retain(|node| node.id != "update-site"),
        about: &[],
        cites: &[18],
    },
    Fault {
        name: "said-twice",
        strain: "doubled",
        spoil: |plan| {
            let again = "Get a price for the second pickup from the courier";
            let again = node("pickup-price", "task", again, Some("second-pickup"), &[8]);
            plan.nodes.push(held(again, &[("owner", "Leo")]));
        },
        about: &["pickup-price", "courier-quote"],
        cites: &[],
    },
    Fault {
        name: "wavered",
        strain: "stale",
        spoil: |plan| {
            change(plan, "raise-price", |node| {
                node.label = "Raise the box price to £17".into();
                node.cites = vec![13, 18, 19];
            });
        },
        about: &["raise-price"],
        cites: &[],
    },
];

struct Args {
    runs: usize,
    only: Option<String>,
    trace: bool,
}
fn args(config: &mut CloudConfig) -> Result<Args, String> {
    let mut args = Args {
        runs: 1,
        only: None,
        trace: false,
    };
    for arg in std::env::args().skip(1) {
        let (key, value) = arg.split_once('=').unwrap_or(("runs", &arg));
        match key {
            "runs" => {
                let runs = value.parse::<usize>();
                args.runs = runs
                    .map_err(|_| format!("Bad number in {arg}"))?
                    .clamp(1, 5);
            }
            "model" => config.review_model = value.into(),
            "effort" => config.review_effort = value.into(),
            "only" => args.only = Some(value.into()),
            "trace" => args.trace = value != "0",
            _ => return Err(format!("Unknown argument {arg}")),
        }
    }
    Ok(args)
}

/// A message's words, as they go to the model.
fn text(message: &Message) -> String {
    let message = serde_json::to_value(message).unwrap_or_default();
    message["content"].as_str().unwrap_or_default().to_owned()
}

/// Whether a remark is the one a fault was planted to draw.
fn finds(fault: &Fault, remark: &Remark) -> bool {
    remark
        .about
        .iter()
        .any(|id| fault.about.contains(&id.as_str()))
        || (fault.about.is_empty() && remark.cites.iter().any(|cite| fault.cites.contains(cite)))
}

fn main() -> Result<(), String> {
    let mut config = CloudConfig::from_env()?.ok_or("OpenRouter is not configured")?;
    let args = args(&mut config)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Could not start the runtime")?;
    let client = config.client()?;
    let expert = expert::find("planner").ok_or("There is no planner")?;
    let (model, effort) = config.reviewer();
    println!("reviewer {model} (effort {effort:?})");
    let mut session = Session::default();
    for (at, words) in ROASTERY.said.iter().enumerate() {
        println!("{:>3}. {words}", at + 1);
        session.add(words);
    }
    let calendar = Calendar {
        today: Some(ROASTERY.today),
        ..Default::default()
    };
    let mut usage = Usage::default();
    let mut review = |plan: &Artifact| -> Result<Vec<Remark>, String> {
        plan.validate()?;
        let mut ask = |messages: Vec<Message>| -> Result<String, String> {
            if args.trace {
                let said = messages.last().map(text).unwrap_or_default();
                println!("\n--- to the reviewer ---\n{said}");
            }
            let request = critic::request(model, effort, messages)?;
            let patience = expert::turn::PATIENCE;
            let call = tacit::agent::turn::call(&client, &request, patience, &mut usage);
            let answer = runtime.block_on(call);
            if args.trace {
                println!("\n--- the reviewer ---\n{answer:?}");
            }
            answer
        };
        let remarks = critic::review(expert, &session, plan, &calendar, &mut ask)?;
        for remark in &remarks {
            let (strain, about, cites) = (&remark.strain, &remark.about, &remark.cites);
            println!(
                "    {strain} · about {about:?} · cites {cites:?}\n      {}",
                remark.text
            );
        }
        Ok(remarks)
    };
    let wanted = |name: &str| args.only.as_deref().is_none_or(|only| only == name);
    // What a run comes to: faults found of those planted, of which under the right strain,
    // and remarks that were about nothing planted.
    let (mut planted, mut found, mut named, mut alarms, mut reviews) = (0, 0, 0, 0, 0);
    for run in 1..=args.runs {
        println!("\n=== run {run} of {} ===", args.runs);
        if wanted("clean") {
            println!("\nclean: the plan as it should be");
            let remarks = review(&clean())?;
            alarms += remarks.len();
            reviews += 1;
            println!(
                "  {}",
                match remarks.len() {
                    0 => "pass  finds nothing".to_owned(),
                    wrong => format!("FAIL  {wrong} false alarm(s)"),
                }
            );
        }
        for fault in FAULTS.iter().filter(|fault| wanted(fault.name)) {
            println!("\n{}: a fault of the strain {}", fault.name, fault.strain);
            let mut plan = clean();
            (fault.spoil)(&mut plan);
            let remarks = review(&plan)?;
            let hits: Vec<&Remark> = remarks.iter().filter(|each| finds(fault, each)).collect();
            let right = hits.iter().any(|hit| hit.strain == fault.strain);
            planted += 1;
            reviews += 1;
            found += usize::from(!hits.is_empty());
            named += usize::from(right);
            alarms += remarks.len() - hits.len();
            println!(
                "  {}",
                match (hits.is_empty(), right) {
                    (true, _) => "FAIL  not found",
                    (false, true) => "pass  found, under its strain",
                    (false, false) => "pass  found, under another strain",
                }
            );
            if remarks.len() > hits.len() {
                println!(
                    "  miss  {} remark(s) about something else",
                    remarks.len() - hits.len()
                );
            }
        }
    }
    println!(
        "\n{found} of {planted} planted fault(s) found, {named} under the right strain; {alarms} false alarm(s) over {reviews} review(s)"
    );
    println!(
        "{} call(s), {} tokens in, {} out, ${:.4}",
        usage.calls, usage.prompt_tokens, usage.completion_tokens, usage.cost
    );
    match found == planted && alarms == 0 {
        true => Ok(()),
        false => Err("The reviewer fell short".into()),
    }
}
