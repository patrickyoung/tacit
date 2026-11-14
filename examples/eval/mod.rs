//! What every expert's eval shares. A made-up talk is built into an artifact by the real model,
//! in one go or as a build and an update, shown with what each node holds and rests on, and
//! held to the eval's own checks. An eval is a talk and what is expected of it: nothing here
//! knows one expert from another.
//!
//! The arguments are the same for all of them:
//!   [runs=1] [model=MODEL] [effort=low] [part=40] [update=N] [grounded=1] [save=DIR] [trace=1]
//!
//! `update=N` builds from the first N thoughts and then updates with the rest, as a talk that
//! went on would. `grounded=1` shows the expert the eval's notes, where it has any. `save=DIR`
//! writes each run as a session a renderer can read. `trace=1` prints what goes to the model
//! and what it answers.
// An eval takes what it needs of the helpers here, and none needs them all.
#![allow(dead_code)]
use openrouter_rs::{OpenRouterClient, api::chat::Message};
use std::path::Path;
use std::time::Instant;
use tacit::agent::Usage;
use tacit::artifact::{Artifact, Node, Question};
use tacit::expert::{self, Calendar, Expert, Job, Part, Progress};
use tacit::knowledge::Library;
use tacit::model::Session;
use tacit::organizer::CloudConfig;
use tacit::timeline::{Event, Journal};

/// One expert's eval.
pub struct Eval {
    pub expert: &'static Expert,
    /// What was said, in the order it was said. Thought 1 is the first.
    pub talk: &'static [&'static str],
    /// The day the talk is held on, counted from the first of 1970.
    pub today: i64,
    /// The knowledge base a grounded run is shown, where the eval has one.
    pub notes: Option<fn() -> Library>,
    /// What the artifact built from the talk is held to; a grounded run can be held to more.
    pub score: fn(&Artifact, bool) -> Vec<Check>,
}

struct Args {
    runs: usize,
    /// Thoughts read in one part.
    part: usize,
    /// Thoughts the first build reads; the rest arrive as an update.
    update: usize,
    /// The expert is shown the eval's notes.
    grounded: bool,
    save: Option<String>,
    trace: bool,
}

/// `key=value` arguments; a bare number is the run count.
fn args(eval: &Eval, config: &mut CloudConfig) -> Result<Args, String> {
    let mut args = Args {
        runs: 1,
        part: expert::turn::PART,
        update: eval.talk.len(),
        grounded: false,
        save: None,
        trace: false,
    };
    for arg in std::env::args().skip(1) {
        let (key, value) = arg.split_once('=').unwrap_or(("runs", &arg));
        let number = || {
            value
                .parse::<usize>()
                .map_err(|_| format!("Bad number in {arg}"))
        };
        match key {
            "runs" => args.runs = number()?.clamp(1, 5),
            "model" => config.build_model = value.into(),
            "effort" => config.build_effort = value.into(),
            "part" => args.part = number()?.max(1),
            "update" => args.update = number()?.clamp(1, eval.talk.len()),
            "grounded" => args.grounded = value != "0",
            "save" => args.save = Some(value.into()),
            "trace" => args.trace = value != "0",
            // Which expert is asked is the eval's own to read, where it has a choice.
            "expert" => {}
            _ => return Err(format!("Unknown argument {arg}")),
        }
    }
    if args.grounded && eval.notes.is_none() {
        return Err("This eval has no notes to show its expert".into());
    }
    Ok(args)
}

/// What every build of a run needs to reach the model.
struct Bench<'a> {
    eval: &'a Eval,
    client: &'a OpenRouterClient,
    config: &'a CloudConfig,
    runtime: &'a tokio::runtime::Runtime,
    args: &'a Args,
    /// The knowledge base the expert is shown, when the run is grounded.
    library: Option<&'a Library>,
}

/// A message's words, as they go to the model.
fn text(message: &Message) -> String {
    let message = serde_json::to_value(message).unwrap_or_default();
    message["content"].as_str().unwrap_or_default().to_owned()
}

/// One build of the artifact from what the session holds, on top of what was built so far.
/// Each part is kept as the app would journal it.
fn build(
    bench: &Bench,
    session: &Session,
    current: Option<&Artifact>,
    usage: &mut Usage,
    parts: &mut Vec<Part>,
) -> Result<Artifact, String> {
    let (args, config, expert) = (bench.args, bench.config, bench.eval.expert);
    let who = expert.id.replace('-', " ");
    let calendar = Calendar {
        today: Some(bench.eval.today),
        ..Default::default()
    };
    let job = Job {
        expert,
        session,
        current,
        calendar: &calendar,
        part: args.part,
        instruction: None,
        knowledge: bench.library,
    };
    let informed = job.informed();
    let mut ask = |messages: Vec<Message>| -> Result<String, String> {
        if args.trace {
            let said = messages.last().map(text).unwrap_or_default();
            println!("\n--- to the {who} ---\n{said}");
        }
        let (model, effort) = (&config.build_model, &config.build_effort);
        let request = expert::turn::request(expert, false, informed, model, effort, messages)?;
        let call = tacit::agent::turn::call(bench.client, &request, expert::turn::PATIENCE, usage);
        let answer = bench.runtime.block_on(call);
        if args.trace {
            match &answer {
                Ok(raw) => println!("\n--- the {who} ---\n{raw}"),
                Err(error) => println!("\n--- the {who} failed: {error} ---"),
            }
        }
        answer.map_err(|error| expert::turn::reword(expert, &error))
    };
    // An update should add to what is there, not redo it: its edits are worth reading.
    let listed = args.trace || current.is_some();
    let mut report = |progress: Progress| -> Result<(), String> {
        match progress {
            Progress::Doing(what) => println!("{what}…"),
            Progress::Built(part) => {
                println!("  {} edit(s). {}", part.ops.len(), part.note);
                for op in part.ops.iter().filter(|_| listed) {
                    println!("    {}", serde_json::to_string(op).unwrap_or_default());
                }
                parts.push(part);
            }
        }
        Ok(())
    };
    expert::build(&job, &mut ask, &mut report)
}

/// A node as a line names it.
pub fn named(node: &Node) -> String {
    format!("[{}] {}", node.id, node.label)
}

/// The artifact, with what each node holds and rests on.
fn show(eval: &Eval, artifact: &Artifact) {
    println!("\n{}", artifact.title);
    for (depth, node) in artifact.outline() {
        print!("{}{}: {}", "  ".repeat(depth + 1), node.kind, named(node));
        for (key, value) in &node.attrs {
            print!(" · {key} {value}");
        }
        print!(" · cites {:?}", node.cites);
        match node.follows.is_empty() {
            true => println!(),
            false => println!(" · follows {:?}", node.follows),
        }
        if !node.body.is_empty() {
            println!("{}  “{}”", "  ".repeat(depth + 1), node.body);
        }
    }
    for link in &artifact.links {
        print!("  {} {} {}", link.from, link.kind, link.to);
        match link.label.is_empty() {
            true => println!(),
            false => println!(" ({})", link.label),
        }
    }
    for question in &artifact.questions {
        let (about, cites) = (&question.about, &question.cites);
        print!("  ? {} · about {about:?} · cites {cites:?}", question.text);
        match question.follows.is_empty() {
            true => println!(),
            false => println!(" · follows {:?}", question.follows),
        }
    }
    let cited = |thought: &u64| {
        let mut nodes = artifact.nodes.iter();
        nodes.any(|node| node.cites.contains(thought))
            || artifact.questions.iter().any(|q| q.cites.contains(thought))
    };
    let uncited: Vec<u64> = (1..=eval.talk.len() as u64).filter(|t| !cited(t)).collect();
    println!("  Thoughts nothing cites: {uncited:?}");
}

/// Whether a node rests on any of these thoughts.
pub fn cites(node: &Node, thoughts: &[u64]) -> bool {
    node.cites.iter().any(|cite| thoughts.contains(cite))
}
/// What a node holds under one attribute, or nothing.
pub fn attr<'a>(node: &'a Node, key: &str) -> &'a str {
    node.attrs.get(key).map_or("", String::as_str)
}
/// Whether a question cites one of these thoughts, or is about a node that does.
pub fn touches(artifact: &Artifact, question: &Question, thoughts: &[u64]) -> bool {
    let about = question.about.iter().filter_map(|id| artifact.node(id));
    question.cites.iter().any(|cite| thoughts.contains(cite))
        || about.into_iter().any(|node| cites(node, thoughts))
}

/// One thing an artifact is held to.
pub struct Check {
    name: &'static str,
    /// Whether a run that misses it fell short. The rest is reported and no more.
    must: bool,
    pass: bool,
    /// What is at fault, where that can be named.
    wrong: Vec<String>,
}
impl Check {
    pub fn soft(mut self) -> Self {
        self.must = false;
        self
    }
}
/// Passes when the artifact has what was looked for.
pub fn has(name: &'static str, pass: bool) -> Check {
    Check {
        name,
        must: true,
        pass,
        wrong: vec![],
    }
}
/// Passes when nothing is at fault.
pub fn clean(name: &'static str, wrong: Vec<String>) -> Check {
    Check {
        name,
        must: true,
        pass: wrong.is_empty(),
        wrong,
    }
}

/// Writes the talk and the artifact's parts as a session journal, for a renderer to read.
fn save(eval: &Eval, dir: &Path, session: &Session, parts: &[Part]) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("Could not save the session: {error}");
    std::fs::create_dir_all(dir).map_err(failed)?;
    let mut journal = Journal::open(&dir.join("session.json"), session.clone()).map_err(failed)?;
    for (at, part) in parts.iter().enumerate() {
        let event = Event::ArtifactChanged {
            artifact: eval.expert.artifact.into(),
            change: part.event(eval.expert),
        };
        journal.append(at as u64 + 1, event).map_err(failed)?;
    }
    Ok(())
}

/// One run: the talk is built into an artifact, in one go or as a build and an update, and the
/// artifact is scored. Says whether it met everything it must.
fn talk(bench: &Bench, run: usize) -> Result<bool, String> {
    let (args, eval) = (bench.args, bench.eval);
    let keep = args.save.as_ref();
    let keep = keep.map(|dir| Path::new(dir).join(format!("run-{run}")));
    if let Some(taken) = keep
        .as_ref()
        .filter(|dir| dir.join("session.tacit").exists())
    {
        return Err(format!("{} already holds a session", taken.display()));
    }
    let (mut session, mut usage, mut parts) = (Session::default(), Usage::default(), vec![]);
    let started = Instant::now();
    for words in &eval.talk[..args.update] {
        session.add(words);
    }
    let mut artifact = build(bench, &session, None, &mut usage, &mut parts)?;
    if args.update < eval.talk.len() {
        for words in &eval.talk[args.update..] {
            session.add(words);
        }
        println!("\n--- the talk goes on ---");
        artifact = build(bench, &session, Some(&artifact), &mut usage, &mut parts)?;
    }
    usage.elapsed = started.elapsed();
    show(eval, &artifact);

    let found = expert::findings(eval.expert, &artifact, &session);
    println!("\nThe checks still find {} thing(s).", found.len());
    for finding in &found {
        println!("  - {}", finding.note());
    }

    println!();
    let checks = (eval.score)(&artifact, args.grounded);
    for check in &checks {
        let mark = match (check.pass, check.must) {
            (true, _) => "pass",
            (false, true) => "FAIL",
            (false, false) => "miss",
        };
        println!("{mark}  {}", check.name);
        for wrong in &check.wrong {
            println!("        {wrong}");
        }
    }
    println!(
        "\n{} call(s), {} tokens in, {} out, ${:.4}, {:.1}s",
        usage.calls,
        usage.prompt_tokens,
        usage.completion_tokens,
        usage.cost,
        usage.elapsed.as_secs_f64()
    );
    if let Some(dir) = keep {
        save(eval, &dir, &session, &parts)?;
        let journal = dir.join("session.tacit");
        println!(
            "Saved. To read it: cargo run --example render_text -- {}",
            journal.display()
        );
    }
    Ok(checks.iter().all(|check| check.pass || !check.must))
}

/// Runs the eval as its arguments ask, and fails when a run fell short.
pub fn run(eval: &Eval) -> Result<(), String> {
    let mut config = CloudConfig::from_env()?.ok_or("OpenRouter is not configured")?;
    let args = args(eval, &mut config)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Could not start the runtime")?;
    let client = config.client()?;
    println!(
        "{:<8} {} (effort {:?})",
        eval.expert.id, config.build_model, config.build_effort
    );
    let library = eval.notes.filter(|_| args.grounded).map(|notes| notes());
    for note in library.iter().flat_map(Library::notes) {
        println!("shown    the note [{}] {}", note.id, note.title);
    }
    for (at, words) in eval.talk.iter().enumerate() {
        println!("{:>3}. {words}", at + 1);
    }
    let bench = Bench {
        eval,
        client: &client,
        config: &config,
        runtime: &runtime,
        args: &args,
        library: library.as_ref(),
    };
    let mut short = 0;
    for run in 1..=args.runs {
        println!("\n=== run {run} of {} ===", args.runs);
        short += usize::from(!talk(&bench, run)?);
    }
    if short > 0 {
        return Err(format!("{short} of {} run(s) fell short", args.runs));
    }
    Ok(())
}
