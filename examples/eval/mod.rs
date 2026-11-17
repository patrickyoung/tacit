//! What every expert's eval shares. A made-up talk is built into an artifact by the real model,
//! in one go or as a build and an update, shown with what each node holds and rests on, and
//! held to the eval's own checks. An eval is a talk and what is expected of it: nothing here
//! knows one expert from another.
//!
//! The arguments are the same for all of them:
//!   [runs=1] [model=MODEL] [effort=low] [part=40] [update=N] [grounded=1] [review=1] [mend=1]
//!     [alongside=ID] [mapped=1] [map=FILE] [save=DIR] [load=DIR] [trace=1]
//!
//! `update=N` builds from the first N thoughts and then updates with the rest, as a talk that
//! went on would. `grounded=1` shows the expert the eval's notes, where it has any. `review=1`
//! has the second reader check what was built (`expert::critic`), and `mend=1` then has the
//! expert mend what the review found and scores the artifact again. `alongside=ID` first has
//! another expert build from the same talk and shows its artifact to this one, as the app
//! does. `mapped=1` first has the real map agent lay the talk out as a mind map, as the app
//! would while it was said (`map.rs`), and the expert builds from that session, its branches
//! and parked thoughts with it; what the map cost is said apart from the expert's. With
//! `map=FILE` the map is saved there the first time and read from there afterwards, so that
//! every run builds from the same map. `save=DIR` writes each run as a session a renderer can read, and `load=DIR` scores the
//! runs it wrote again, as they were saved, with no model asked and nothing spent: give it
//! `grounded=1` where the runs were. `trace=1` prints what goes to the model and what it answers.
//!
//! An eval of an expert's own is a [`case::Case`]: the talk and a table of what is wanted.
// An eval takes what it needs of the helpers here, and none needs them all.
#![allow(dead_code)]
pub mod case;
pub mod map;
pub mod talks;

use openrouter_rs::{OpenRouterClient, api::chat::Message};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use tacit::artifact::{Artifact, ArtifactEvent, Node, Question, Remark};
use tacit::ask::Usage;
use tacit::expert::{self, Calendar, Expert, Finding, Job, Progress, critic};
use tacit::knowledge::Library;
use tacit::model::Session;
use tacit::organizer::CloudConfig;
use tacit::timeline::{Event, Journal};

/// One expert's eval.
pub struct Eval<'a> {
    pub expert: &'static Expert,
    /// What was said, in the order it was said. Thought 1 is the first.
    pub talk: &'static [&'static str],
    /// The day the talk is held on, counted from the first of 1970.
    pub today: i64,
    /// The knowledge base a grounded run is shown, where the eval has one.
    pub notes: Option<Library>,
    /// What the artifact built from the talk is held to; a grounded run can be held to more.
    pub score: &'a dyn Fn(&Artifact, bool) -> Vec<Check>,
}

/// What one run came to.
pub struct Outcome {
    /// The checks the artifact must meet and did not, as it was first built.
    pub short: Vec<&'static str>,
    /// What a review remarked on, where the run had one.
    pub remarks: Option<usize>,
    /// The same checks once the expert had mended what a review found, where it did.
    pub mended: Option<Vec<&'static str>>,
    pub cost: f64,
}
impl Outcome {
    /// Whether the artifact the run ended with met everything it must.
    pub fn met(&self) -> bool {
        self.mended.as_ref().unwrap_or(&self.short).is_empty()
    }
}

struct Args {
    runs: usize,
    /// Thoughts read in one part.
    part: usize,
    /// Thoughts the first build reads; the rest arrive as an update.
    update: usize,
    /// The expert is shown the eval's notes.
    grounded: bool,
    /// The second reader checks what was built.
    review: bool,
    /// The expert mends what the review found.
    mend: bool,
    /// Another expert builds first, and this one is shown its artifact.
    alongside: Option<&'static Expert>,
    /// The talk is laid out as a mind map by the map agent before the expert builds.
    mapped: bool,
    /// Where that map is kept, to be read again by every later run.
    map: Option<String>,
    save: Option<String>,
    /// Where runs saved before are read from, to be scored with no model asked.
    load: Option<String>,
    trace: bool,
    /// The model and the effort asked for, where they are not the configured ones.
    model: Option<String>,
    effort: Option<String>,
}

/// `key=value` arguments; a bare number is the run count.
fn args(eval: &Eval) -> Result<Args, String> {
    let mut args = Args {
        runs: 1,
        part: expert::turn::PART,
        update: eval.talk.len(),
        grounded: false,
        review: false,
        mend: false,
        alongside: None,
        mapped: false,
        map: None,
        save: None,
        load: None,
        trace: false,
        model: None,
        effort: None,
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
            "model" => args.model = Some(value.into()),
            "effort" => args.effort = Some(value.into()),
            "part" => args.part = number()?.max(1),
            "update" => args.update = number()?.clamp(1, eval.talk.len()),
            "grounded" => args.grounded = value != "0",
            "review" => args.review = value != "0",
            "mend" => args.mend = value != "0",
            "alongside" => {
                let other = expert::find(value).filter(|other| other.id != eval.expert.id);
                args.alongside = Some(other.ok_or(format!("No other expert in {arg}"))?);
            }
            "mapped" => args.mapped = value != "0",
            "map" => args.map = Some(value.into()),
            "save" => args.save = Some(value.into()),
            "load" => args.load = Some(value.into()),
            "trace" => args.trace = value != "0",
            // Which expert is asked, and of which talk, is the eval's own to read, where it
            // has a choice.
            "expert" | "talk" => {}
            _ => return Err(format!("Unknown argument {arg}")),
        }
    }
    if args.grounded && eval.notes.is_none() {
        return Err("This eval has no notes to show its expert".into());
    }
    if args.map.is_some() && !args.mapped {
        return Err("map=FILE keeps the map of mapped=1".into());
    }
    if args.mapped && args.update < eval.talk.len() {
        return Err("The map is laid out of the whole talk, so mapped=1 takes no update".into());
    }
    if args.mapped && args.load.is_some() {
        return Err("A run that is loaded is scored on the session it saved".into());
    }
    if args.load.is_some() && args.save.is_some() {
        return Err("A run that is loaded is not built, so there is nothing to save".into());
    }
    Ok(args)
}

/// What every build of a run needs to reach the model.
struct Bench<'a> {
    eval: &'a Eval<'a>,
    client: &'a OpenRouterClient,
    config: &'a CloudConfig,
    runtime: &'a tokio::runtime::Runtime,
    args: &'a Args,
    /// The knowledge base the expert is shown, when the run is grounded.
    library: Option<&'a Library>,
    /// The talk as the map agent laid it out, when the run is mapped.
    map: Option<&'a Session>,
}

/// The talk as it was said, with no map.
fn said(talk: &[&str]) -> Session {
    let mut session = Session::default();
    for words in talk {
        session.add(words);
    }
    session
}

/// A message's words, as they go to the model.
fn text(message: &Message) -> String {
    let message = serde_json::to_value(message).unwrap_or_default();
    message["content"].as_str().unwrap_or_default().to_owned()
}

/// What a run adds up as it goes: what it spent, and what the app would have journaled.
#[derive(Default)]
struct Made {
    usage: Usage,
    events: Vec<Event>,
}
impl Made {
    fn keep(&mut self, expert: &Expert, change: ArtifactEvent) {
        self.events.push(Event::ArtifactChanged {
            artifact: expert.artifact.into(),
            change,
        });
    }
}

fn calendar(eval: &Eval) -> Calendar {
    Calendar {
        today: Some(eval.today),
        ..Default::default()
    }
}

/// One build of an expert's artifact from what the session holds, on top of what was built so
/// far and beside what other experts made. Each part is kept as the app would journal it.
fn build(
    bench: &Bench,
    expert: &'static Expert,
    session: &Session,
    (current, others): (Option<&Artifact>, &[Arc<Artifact>]),
    made: &mut Made,
) -> Result<Artifact, String> {
    let (args, config) = (bench.args, bench.config);
    let who = expert.id.replace('-', " ");
    let calendar = calendar(bench.eval);
    let Made { usage, events } = made;
    let job = Job {
        expert,
        session,
        current,
        calendar: &calendar,
        part: args.part,
        instruction: None,
        knowledge: bench.library,
        others,
    };
    let informed = job.informed();
    let mut ask = |messages: Vec<Message>| -> Result<String, String> {
        if args.trace {
            let said = messages.last().map(text).unwrap_or_default();
            println!("\n--- to the {who} ---\n{said}");
        }
        let (model, effort) = (&config.build_model, &config.build_effort);
        let request = expert::turn::request(expert, false, informed, model, effort, messages)?;
        let call = tacit::ask::call(bench.client, &request, expert::turn::PATIENCE, usage);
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
                events.push(Event::ArtifactChanged {
                    artifact: expert.artifact.into(),
                    change: part.event(expert),
                });
            }
        }
        Ok(())
    };
    expert::build(&job, &mut ask, &mut report)
}

/// The second reader's review of an artifact as built, printed as it is kept.
fn review(
    bench: &Bench,
    session: &Session,
    artifact: &Artifact,
    usage: &mut Usage,
) -> Result<Vec<Remark>, String> {
    let (args, expert) = (bench.args, bench.eval.expert);
    let (model, effort) = bench.config.reviewer();
    let mut ask = |messages: Vec<Message>| -> Result<String, String> {
        if args.trace {
            let said = messages.last().map(text).unwrap_or_default();
            println!("\n--- to the reviewer ---\n{said}");
        }
        let request = critic::request(model, effort, messages)?;
        let call = tacit::ask::call(bench.client, &request, expert::turn::PATIENCE, usage);
        let answer = bench.runtime.block_on(call);
        if args.trace {
            println!("\n--- the reviewer ---\n{answer:?}");
        }
        answer
    };
    let remarks = critic::review(expert, session, artifact, &calendar(bench.eval), &mut ask)?;
    println!(
        "\nA second reader ({model}) found {} thing(s).",
        remarks.len()
    );
    for remark in &remarks {
        let (strain, about, cites) = (&remark.strain, &remark.about, &remark.cites);
        println!(
            "  ? {strain} · about {about:?} · cites {cites:?}\n      {}",
            remark.text
        );
    }
    Ok(remarks)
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

/// What whoever reads an artifact still has to settle: what the expert's own checks find in
/// it, and what the expert asked. An eval that plants a trouble in its talk asks whether the
/// trouble is here, and leaves the expert free to find it or to ask about it.
pub struct Agenda<'a> {
    artifact: &'a Artifact,
    findings: Vec<Finding>,
}
/// The agenda of an artifact built from this talk.
pub fn agenda<'a>(expert: &Expert, artifact: &'a Artifact, talk: &[&str]) -> Agenda<'a> {
    let mut session = Session::default();
    for words in talk {
        session.add(words);
    }
    let findings = expert::findings(expert, artifact, &session);
    Agenda { artifact, findings }
}
impl Agenda<'_> {
    /// Whether the checks find this kind of trouble with the node.
    pub fn finds(&self, strain: &str, node: &Node) -> bool {
        let mut checked = self
            .findings
            .iter()
            .filter(|finding| finding.strain == strain);
        checked.any(|finding| finding.nodes.contains(&node.id))
    }
    /// Whether it holds one of the nodes: the checks find one of these kinds of trouble with
    /// it, or a question is about it.
    pub fn holds(&self, strains: &[&str], nodes: &[Option<&Node>]) -> bool {
        nodes.iter().flatten().any(|node| {
            let mut asked = self.artifact.questions.iter();
            strains.iter().any(|strain| self.finds(strain, node))
                || asked.any(|question| question.about.contains(&node.id))
        })
    }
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
    /// What it came to: its name, whether a run that misses it falls short, and whether it
    /// was met.
    pub fn verdict(&self) -> (&'static str, bool, bool) {
        (self.name, self.must, self.pass)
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

/// Passes when two artifacts made from one talk agree on who does a thing and by when: where
/// a node of each rests on the same thought and both name an owner or a day, some pair of them
/// names the same. It is reported and no more: two methods may each be right about a thought
/// that holds two things.
fn agrees(artifact: &Artifact, other: &Artifact) -> Check {
    let mut wrong = vec![];
    for key in ["owner", "due"] {
        for node in artifact
            .nodes
            .iter()
            .filter(|node| !attr(node, key).is_empty())
        {
            let beside = |peer: &&Node| cites(peer, &node.cites) && !attr(peer, key).is_empty();
            let peers: Vec<&Node> = other.nodes.iter().filter(beside).collect();
            let same = |peer: &&Node| attr(peer, key).eq_ignore_ascii_case(attr(node, key));
            if let Some(peer) = peers.first().filter(|_| !peers.iter().any(same)) {
                let (here, there) = (attr(node, key), attr(peer, key));
                wrong.push(format!(
                    "{}: {key} {here}, beside {key} {there}",
                    named(node)
                ));
            }
        }
    }
    clean("agrees with the artifact beside it on who and when", wrong).soft()
}

/// Writes the talk and what a run would have journaled as a session journal, for a renderer
/// to read.
fn save(dir: &Path, session: &Session, events: Vec<Event>) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("Could not save the session: {error}");
    std::fs::create_dir_all(dir).map_err(failed)?;
    let mut journal = Journal::open(&dir.join("session.json"), session.clone()).map_err(failed)?;
    for (at, event) in events.into_iter().enumerate() {
        journal.append(at as u64 + 1, event).map_err(failed)?;
    }
    Ok(())
}

/// Shows an artifact and holds it to the eval's checks, with more of them where the run was
/// shown the eval's notes. Returns those it must meet and did not.
fn hold(
    (eval, grounded): (&Eval, bool),
    session: &Session,
    artifact: &Artifact,
    others: &[Arc<Artifact>],
) -> Vec<&'static str> {
    show(eval, artifact);
    let found = expert::findings(eval.expert, artifact, session);
    println!("\nThe checks still find {} thing(s).", found.len());
    for finding in &found {
        println!("  - {}", finding.note());
    }
    println!();
    let mut checks = (eval.score)(artifact, grounded);
    checks.extend(others.iter().map(|other| agrees(artifact, other)));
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
    let short = checks.iter().filter(|check| check.must && !check.pass);
    short.map(|check| check.name).collect()
}

/// One run: the talk is built into an artifact, in one go or as a build and an update, and the
/// artifact is scored; then reviewed and mended, where that was asked for, and scored again.
fn talk(bench: &Bench, run: usize) -> Result<Outcome, String> {
    let (args, eval) = (bench.args, bench.eval);
    let keep = args.save.as_ref();
    let keep = keep.map(|dir| Path::new(dir).join(format!("run-{run}")));
    if let Some(taken) = keep
        .as_ref()
        .filter(|dir| dir.join("session.tacit").exists())
    {
        return Err(format!("{} already holds a session", taken.display()));
    }
    let mut made = Made::default();
    let started = Instant::now();
    // What another expert made of the whole talk stands beside this one's from the start.
    let mut others = vec![];
    if let Some(other) = args.alongside {
        let whole = bench.map.cloned().unwrap_or_else(|| said(eval.talk));
        println!("--- first, {} ---", other.who().to_lowercase());
        others.push(Arc::new(build(
            bench,
            other,
            &whole,
            (None, &[]),
            &mut made,
        )?));
        println!("\n--- then, {} ---", eval.expert.who().to_lowercase());
    }
    let mut session = match bench.map {
        Some(map) => map.clone(),
        None => said(&eval.talk[..args.update]),
    };
    let mut artifact = build(bench, eval.expert, &session, (None, &others), &mut made)?;
    if args.update < eval.talk.len() {
        for words in &eval.talk[args.update..] {
            session.add(words);
        }
        println!("\n--- the talk goes on ---");
        artifact = build(
            bench,
            eval.expert,
            &session,
            (Some(&artifact), &others),
            &mut made,
        )?;
    }
    let held = (eval, args.grounded);
    let short = hold(held, &session, &artifact, &others);
    let (mut remarks, mut mended) = (None, None);
    if args.review || args.mend {
        let found = review(bench, &session, &artifact, &mut made.usage)?;
        remarks = Some(found.len());
        // As the app journals it: a review that found nothing is remembered and not written.
        if !found.is_empty() {
            let (expert, remarks) = (eval.expert.id.into(), found.clone());
            made.keep(eval.expert, ArtifactEvent::Reviewed { expert, remarks });
        }
        if args.mend && !found.is_empty() {
            println!("\n--- the review is mended ---");
            artifact.remarks = found;
            artifact = build(
                bench,
                eval.expert,
                &session,
                (Some(&artifact), &others),
                &mut made,
            )?;
            mended = Some(hold(held, &session, &artifact, &others));
        }
    }
    let Made { mut usage, events } = made;
    usage.elapsed = started.elapsed();
    println!(
        "\n{} call(s), {} tokens in, {} out, ${:.4}, {:.1}s",
        usage.calls,
        usage.prompt_tokens,
        usage.completion_tokens,
        usage.cost,
        usage.elapsed.as_secs_f64()
    );
    if let Some(dir) = keep {
        save(&dir, &session, events)?;
        let journal = dir.join("session.tacit");
        println!(
            "Saved. To read it: cargo run --example render_text -- {}",
            journal.display()
        );
    }
    Ok(Outcome {
        short,
        remarks,
        mended,
        cost: usage.cost,
    })
}

/// Runs the eval as its arguments ask, and fails when a run fell short.
pub fn run(eval: &Eval) -> Result<(), String> {
    let outcomes = outcomes(eval)?;
    let short = outcomes.iter().filter(|outcome| !outcome.met()).count();
    match short {
        0 => Ok(()),
        short => Err(format!("{short} of {} run(s) fell short", outcomes.len())),
    }
}

/// The runs `save=DIR` wrote, scored as they were saved: each artifact the expert made, with
/// what other experts made beside it. No model is asked.
fn saved(eval: &Eval, args: &Args, dir: &Path) -> Result<Vec<Outcome>, String> {
    let unread = |error: std::io::Error| format!("Could not read {}: {error}", dir.display());
    let mut runs: Vec<(u64, std::path::PathBuf)> = vec![];
    for entry in std::fs::read_dir(dir).map_err(unread)? {
        let path = entry.map_err(unread)?.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if let Some(run) = name.strip_prefix("run-").and_then(|run| run.parse().ok()) {
            runs.push((run, path.join("session.tacit")));
        }
    }
    runs.sort();
    if runs.is_empty() {
        return Err(format!("{} holds no saved run", dir.display()));
    }
    let mut outcomes = vec![];
    for (run, path) in runs {
        println!("\n=== run {run}, as saved ===");
        let unread = |error: std::io::Error| format!("Could not read {}: {error}", path.display());
        let journal = Journal::read(&path).map_err(unread)?;
        let mut made = journal.at(journal.duration()).map_err(unread)?;
        let name = eval.expert.artifact;
        let artifact = made.artifacts.remove(name);
        let artifact = artifact.ok_or(format!("{} holds no {name}", path.display()))?;
        let others: Vec<Arc<Artifact>> = made.artifacts.into_values().collect();
        let short = hold((eval, args.grounded), &made.session, &artifact, &others);
        outcomes.push(Outcome {
            short,
            remarks: None,
            mended: None,
            cost: 0.0,
        });
    }
    println!("\nScored as saved: no model was asked and nothing was spent.");
    Ok(outcomes)
}

/// Runs the eval as its arguments ask, and says what each run came to.
pub fn outcomes(eval: &Eval) -> Result<Vec<Outcome>, String> {
    let args = args(eval)?;
    if let Some(dir) = &args.load {
        return saved(eval, &args, Path::new(dir));
    }
    let mut config = CloudConfig::from_env()?.ok_or("OpenRouter is not configured")?;
    if let Some(model) = &args.model {
        config.build_model = model.clone();
    }
    if let Some(effort) = &args.effort {
        config.build_effort = effort.clone();
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Could not start the runtime")?;
    let client = config.client()?;
    println!(
        "{:<8} {} (effort {:?})",
        eval.expert.id, config.build_model, config.build_effort
    );
    let library = eval.notes.as_ref().filter(|_| args.grounded);
    for note in library.iter().flat_map(|library| library.notes()) {
        println!("shown    the note [{}] {}", note.id, note.title);
    }
    for (at, words) in eval.talk.iter().enumerate() {
        println!("{:>3}. {words}", at + 1);
    }
    let map = match args.mapped {
        true => {
            let file = args.map.as_deref().map(Path::new);
            let cloud = (&client, &config);
            Some(map::session(eval.talk, file, cloud, &runtime)?)
        }
        false => None,
    };
    let bench = Bench {
        eval,
        client: &client,
        config: &config,
        runtime: &runtime,
        args: &args,
        library,
        map: map.as_ref(),
    };
    let mut outcomes = vec![];
    for run in 1..=args.runs {
        println!("\n=== run {run} of {} ===", args.runs);
        outcomes.push(talk(&bench, run)?);
    }
    Ok(outcomes)
}
