//! Builds off the UI thread. The app sends what a build needs, as it stood when the build was
//! asked for, and hears back what the expert is doing, each finished part to journal, and how
//! the build ended. Builds run one at a time, in the order they were asked for.
//!
//! A build that read something new is followed by a review (`super::critic`): a second reader
//! checks what now stands against what was said, and what it finds is reported for the app to
//! journal. The user can also ask for a review alone. A review that fails costs the build
//! nothing: what was built stands.
use super::{Calendar, Expert, Job, Part, Progress, build, critic, turn};
use crate::agent::Usage;
use crate::artifact::{Artifact, Remark};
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
    /// What the session's other experts had made by then.
    pub others: Vec<Arc<Artifact>>,
    /// Nothing is built: the artifact as it stands is checked against what was said.
    pub check: bool,
    /// Raised by the app to end the build early: nothing more is asked of the model.
    pub stop: Arc<AtomicBool>,
}
pub enum Outcome {
    /// What the expert is doing now, for the user to read.
    Doing(String),
    /// A finished part. It is journaled before it is shown.
    Built(Part),
    /// What a second reader found in the artifact as it now stands: nothing, when it found
    /// it true to what was said. It is journaled as the artifact's review.
    Reviewed(Vec<Remark>),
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

/// Who a call is to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// The expert, for one turn: whether it carries out the user's instruction, and whether
    /// it has notes to read.
    Expert { directed: bool, informed: bool },
    /// The second reader, for a review.
    Reviewer,
}

/// One build from start to end: why it stopped short, if it did, and what it spent.
fn run(
    reader: &Reader,
    request: &Request,
    report: &dyn Fn(Outcome) -> bool,
) -> (Option<String>, String) {
    let expert = request.expert;
    if request.stop.load(Ordering::Relaxed) {
        return (Some(STOPPED.into()), String::new());
    }
    if !reader.connected() {
        let failure = format!("{} needs OpenRouter", expert.who());
        return (Some(failure), String::new());
    }
    let mut usage = Usage::default();
    let mut ask = |asked: Asked, messages: Vec<Message>| {
        let request = |config: &CloudConfig| match asked {
            Asked::Expert { directed, informed } => {
                let (model, effort) = (&config.build_model, &config.build_effort);
                turn::request(expert, directed, informed, model, effort, messages)
            }
            Asked::Reviewer => {
                let (model, effort) = config.reviewer();
                critic::request(model, effort, messages)
            }
        };
        let answer = reader.answer(request, turn::PATIENCE, &mut usage);
        let unavailable = || Err(format!("{} is unavailable", expert.who()));
        let answer = answer.unwrap_or_else(unavailable);
        answer.map_err(|error| turn::reword(expert, &error))
    };
    let failure = carry(request, reader.reviews(), &mut ask, report);
    let spent = match usage.calls {
        0 => String::new(),
        _ => usage.spent(),
    };
    (failure, spent)
}

/// What a request asks for, done with `ask` for a model: the build, then the review of what
/// it made, or the review alone. `reviews` is whether a build is reviewed unasked. It gives
/// why the work stopped short, if it did.
pub fn carry(
    request: &Request,
    reviews: bool,
    ask: &mut dyn FnMut(Asked, Vec<Message>) -> Result<String, String>,
    report: &dyn Fn(Outcome) -> bool,
) -> Option<String> {
    let expert = request.expert;
    let stopped = || request.stop.load(Ordering::Relaxed);
    let job = Job {
        expert,
        session: &request.session,
        current: request.current.as_deref(),
        calendar: &request.calendar,
        part: turn::PART,
        instruction: request.instruction.as_deref(),
        knowledge: request.knowledge.as_deref(),
        others: &request.others,
    };
    let (directed, informed) = (job.instruction.is_some(), job.informed());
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
    // What there is to review: the artifact the user asked to have checked, or what a build
    // made of something new. A turn that read nothing new was shown the last review, and is
    // not reviewed again unasked.
    let (mut failure, mut made) = (None, None);
    if request.check {
        made = request.current.as_deref().cloned();
    } else {
        let mut ask = |messages: Vec<Message>| match stopped() {
            true => Err(STOPPED.into()),
            false => ask(Asked::Expert { directed, informed }, messages),
        };
        let before = request.current.as_ref().map(|current| current.seen);
        match build(&job, &mut ask, &mut tell) {
            Ok(built) => {
                let read = !directed && Some(built.seen) != before;
                made = (read && reviews).then_some(built);
            }
            Err(error) => failure = Some(error),
        }
    }
    if let Some(made) = made.filter(|made| !made.nodes.is_empty()) {
        let mut ask = |messages: Vec<Message>| match stopped() {
            true => Err(STOPPED.into()),
            false => ask(Asked::Reviewer, messages),
        };
        let doing = format!("Checking the {} against what was said", expert.noun());
        let found = match tell(Progress::Doing(doing)) {
            Ok(()) => {
                let (session, calendar) = (&request.session, &request.calendar);
                critic::review(expert, session, &made, calendar, &mut ask)
            }
            Err(stopped) => Err(stopped),
        };
        match found {
            Ok(remarks) => {
                report(Outcome::Reviewed(remarks));
            }
            // A review the user asked for says why it failed. One that follows a build is
            // only missed: what was built stands.
            Err(error) if request.check => failure = Some(error),
            Err(_) => {}
        }
    }
    failure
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
