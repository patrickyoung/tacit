//! Builds off the UI thread. The app sends what a build needs, as it stood when the build was
//! asked for, and hears back what the expert is doing, each finished part to journal, and how
//! the build ended. Builds run one at a time, in the order they were asked for.
use super::{Calendar, Expert, Job, Part, Progress, build, turn};
use crate::agent::Usage;
use crate::artifact::Artifact;
use crate::ingest::Reader;
use crate::knowledge::Library;
use crate::model::Session;
use crate::organizer::CloudConfig;
use openrouter_rs::api::chat::Message;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

pub struct Request {
    pub job: u64,
    pub expert: &'static Expert,
    /// The conversation and the artifact as they were when the build was asked for.
    pub session: Session,
    pub current: Option<Arc<Artifact>>,
    pub calendar: Calendar,
    /// What the user asks of the artifact, when the build is their instruction carried out.
    pub instruction: Option<String>,
    /// The user's knowledge base as it was then, when they keep one.
    pub knowledge: Option<Arc<Library>>,
    /// Raised by the app to end the build early: nothing more is asked of the model.
    pub stop: Arc<AtomicBool>,
}
pub enum Outcome {
    /// What the expert is doing now, for the user to read.
    Doing(String),
    /// A finished part. It is journaled before it is shown.
    Built(Part),
    /// The build is over: why it stopped short, if it did, and what it spent.
    Done {
        failure: Option<String>,
        spent: String,
    },
}
pub struct Response {
    pub job: u64,
    pub outcome: Outcome,
}
pub struct Worker {
    pub send: Sender<Request>,
    pub receive: Receiver<Response>,
}

const STOPPED: &str = "The build was stopped";

/// One build from start to end: why it stopped short, if it did, and what it spent.
fn run(
    reader: &Reader,
    request: &Request,
    report: &dyn Fn(Outcome) -> bool,
) -> (Option<String>, String) {
    let expert = request.expert;
    let stopped = || request.stop.load(Ordering::Relaxed);
    if stopped() {
        return (Some(STOPPED.into()), String::new());
    }
    if !reader.connected() {
        let failure = format!("{} needs OpenRouter", expert.who());
        return (Some(failure), String::new());
    }
    let mut usage = Usage::default();
    let job = Job {
        expert,
        session: &request.session,
        current: request.current.as_deref(),
        calendar: &request.calendar,
        part: turn::PART,
        instruction: request.instruction.as_deref(),
        knowledge: request.knowledge.as_deref(),
    };
    let (directed, informed) = (job.instruction.is_some(), job.informed());
    let mut ask = |messages: Vec<Message>| {
        if stopped() {
            return Err(STOPPED.into());
        }
        let request = |config: &CloudConfig| {
            let (model, effort) = (&config.build_model, &config.build_effort);
            turn::request(expert, directed, informed, model, effort, messages)
        };
        let answer = reader.answer(request, turn::PATIENCE, &mut usage);
        let answer = answer.unwrap_or_else(|| Err(format!("{} is unavailable", expert.who())));
        answer.map_err(|error| turn::reword(expert, &error))
    };
    let mut tell = |progress: Progress| {
        let outcome = match progress {
            Progress::Doing(doing) => Outcome::Doing(doing),
            Progress::Built(part) => Outcome::Built(part),
        };
        match !stopped() && report(outcome) {
            true => Ok(()),
            false => Err(STOPPED.into()),
        }
    };
    let failure = build(&job, &mut ask, &mut tell).err();
    let spent = match usage.calls {
        0 => String::new(),
        _ => usage.spent(),
    };
    (failure, spent)
}

impl Worker {
    pub fn start(config: Option<CloudConfig>, wake: impl Fn() + Send + 'static) -> Self {
        let (send, requests) = mpsc::channel::<Request>();
        let (responses, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let reader = Reader::new(config);
            while let Ok(request) = requests.recv() {
                let job = request.job;
                let report = |outcome| {
                    let sent = responses.send(Response { job, outcome }).is_ok();
                    wake();
                    sent
                };
                let (failure, spent) = run(&reader, &request, &report);
                if !report(Outcome::Done { failure, spent }) {
                    break;
                }
            }
        });
        Self { send, receive }
    }
}
