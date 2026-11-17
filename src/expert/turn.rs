//! One loop for every expert: brief → model → edits → checks → corrections. A conversation is
//! read a part at a time, and each part is one journal event: a build that fails midway keeps
//! the parts it finished, and the next one goes on from there. Nothing here touches the
//! network, the journal or a clock: the caller says how the model is asked ([`Ask`]) and what
//! day it is, and journals each part as it is reported.
//!
//! The user can also say how they want the artifact changed. That is one turn of its own, which
//! reads nothing new: it carries out the instruction, and what it sets is kept from then on.
//!
//! A user who keeps a knowledge base has it shown to every turn, a level at a time, as the map
//! agent is shown it (`crate::agent::brief::levels`): a turn may open notes before it answers,
//! and what it builds may follow a note it opened. A note says how such work is done. It never
//! says what was decided: that is the conversation's.
use super::{
    Calendar, Expert, Finding, Rejection, Shown, apply, borrowed, brief, findings, prompt, voiced,
    wire,
};
use crate::artifact::{self, Artifact, ArtifactEvent, Op, Remark};
use crate::knowledge::Library;
use crate::model::Session;
use openrouter_rs::{
    api::chat::{ChatCompletionRequest, Message},
    types::Role,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

/// How a turn reaches its model: the messages so far go in, the answer comes out.
pub type Ask<'a> = &'a mut dyn FnMut(Vec<Message>) -> Result<String, String>;

/// Thoughts read in one part, unless the caller says otherwise.
pub const PART: usize = 40;
/// Characters of their words in one part.
const WORDS: usize = 16_000;
/// Thoughts already built in that a brief repeats.
const RECENT: usize = 6;
/// Model calls one part may take, the first included.
const CALLS: usize = 3;
/// Times one turn may ask to open notes before it answers. They are not counted as calls.
const CONSULTS: usize = 2;
/// Refusals one correction names.
const NAMED: usize = 24;
/// Thoughts a review points to that a brief repeats beside the recent ones.
const POINTED: usize = 16;
/// Reasoning is billed as completion, so the budget leaves it room.
pub const BUDGET: u32 = 16_000;
pub const PATIENCE: Duration = Duration::from_secs(180);

/// What one part of the conversation came to: the edits that took effect, how far the
/// artifact has now read, and the expert's account of it. A turn made on the user's
/// instruction is a part too, and says so.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub ops: Vec<Op>,
    pub seen: u64,
    pub note: String,
    /// What the user asked for, when the turn was made on their instruction.
    pub instruction: Option<String>,
    /// That instruction is a standing one: it is kept as guidance even if nothing changed.
    pub remember: bool,
}
impl Part {
    /// Whether there is anything to record. An instruction that changed nothing, and is not
    /// one to remember, leaves the artifact and its journal as they were.
    pub fn records(&self) -> bool {
        self.instruction.is_none() || self.remember || !self.ops.is_empty()
    }
    /// The event that records it.
    pub fn event(&self, expert: &Expert) -> ArtifactEvent {
        let (expert, method) = (expert.id.into(), expert.method);
        let (ops, note) = (self.ops.clone(), self.note.clone());
        match self.instruction.clone() {
            Some(instruction) => ArtifactEvent::Guided {
                expert,
                method,
                instruction,
                ops,
                note,
            },
            None => ArtifactEvent::Built {
                expert,
                method,
                ops,
                seen: self.seen,
                note,
            },
        }
    }
}
/// What a build reports as it goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    /// What it is doing now, for the user to read.
    Doing(String),
    /// A part is finished. Journal it before the next one is asked for.
    Built(Part),
}

/// One build: an expert, what was said, and the artifact it has made so far.
pub struct Job<'a> {
    pub expert: &'a Expert,
    pub session: &'a Session,
    /// The artifact as it stands; `None` for a first build.
    pub current: Option<&'a Artifact>,
    pub calendar: &'a Calendar,
    /// Thoughts read in one part: [`PART`].
    pub part: usize,
    /// What the user asks of the artifact now. The build is then one turn that carries it
    /// out, and nothing new is read.
    pub instruction: Option<&'a str>,
    /// The user's knowledge base, when they keep one.
    pub knowledge: Option<&'a Library>,
    /// What the session's other experts have made of the same conversation. A turn is shown
    /// it beside its own work (`brief::alongside`), so that the artifacts agree.
    pub others: &'a [Arc<Artifact>],
}
/// What a turn is shown beside its own work: the map first, read as an artifact, where it holds
/// a branch, then what the other experts made. A map with no branch adds nothing, so the brief
/// of a session that has none is what it was before the map was read.
fn beside(job: &Job) -> Vec<Arc<Artifact>> {
    let map = super::map::read(job.session);
    let branched = map.nodes.iter().any(|node| node.kind == "branch");
    let map = branched.then(|| Arc::new(map));
    map.into_iter().chain(job.others.iter().cloned()).collect()
}
impl<'a> Job<'a> {
    /// The knowledge base its turns are shown: the user's, when it holds a note.
    fn library(&self) -> Option<&'a Library> {
        self.knowledge.filter(|library| !library.is_empty())
    }
    /// Whether its turns are shown a knowledge base. The prompt and the answer format say
    /// more then, so whoever sends the request ([`request`]) is told.
    pub fn informed(&self) -> bool {
        self.library().is_some()
    }
}

/// The thoughts in parts of at most `most`, none with more words than a turn should read.
fn cut<'a, 'b>(new: &'b [(u64, &'a str)], most: usize) -> Vec<&'b [(u64, &'a str)]> {
    let (mut parts, mut from, mut size) = (vec![], 0, 0);
    for (at, (_, words)) in new.iter().enumerate() {
        let length = words.chars().count().min(brief::SPOKEN);
        if at > from && (at - from >= most.max(1) || size + length > WORDS) {
            parts.push(&new[from..at]);
            (from, size) = (at, 0);
        }
        size += length;
    }
    if from < new.len() {
        parts.push(&new[from..]);
    }
    parts
}

/// What goes back to an expert once its edits were tried: what was refused and why, and what
/// the method finds wanting in the artifact as it now stands. `last` is what it is asked for.
fn critique(
    expert: &Expert,
    applied: usize,
    rejected: &[Rejection],
    found: &[Finding],
    last: &str,
) -> String {
    let work = expert.noun();
    let mut out = format!("Checked against the {work}: {applied} edit(s) applied.\n");
    if !rejected.is_empty() {
        out.push_str("Refused:\n");
    }
    for refused in rejected.iter().take(NAMED) {
        let op = serde_json::to_string(&refused.op).unwrap_or_default();
        let _ = writeln!(out, "- {op}: {}", refused.reason);
    }
    if !found.is_empty() {
        let _ = writeln!(
            out,
            "The {work} as it now stands is wanting. Mend what the method would mend, and leave alone what is true to what was said:"
        );
    }
    for finding in found {
        let _ = writeln!(out, "- {}", finding.note());
    }
    out.push_str(last);
    out
}

/// A finding as a turn remembers having said it.
fn key(finding: &Finding) -> (&'static str, Vec<String>) {
    (finding.strain, finding.nodes.clone())
}

/// What the user's knowledge base holds on one turn's work, as a section of its brief; empty
/// when they keep no notes. The work is about its title and what the user asks for most of
/// all, then the thoughts read now, then what it holds already and what was last built in.
fn knowledge(
    job: &Job,
    artifact: &Artifact,
    new: &[(u64, &str)],
    recent: &[(u64, &str)],
) -> String {
    let Some(library) = job.library() else {
        return String::new();
    };
    let mut about: Vec<(f32, &str)> = vec![(3.0, artifact.title.as_str())];
    about.extend(job.instruction.map(|instruction| (3.0, instruction)));
    about.extend(new.iter().map(|(_, words)| (2.0, *words)));
    about.extend(artifact.nodes.iter().map(|node| (1.0, node.label.as_str())));
    about.extend(recent.iter().map(|(_, words)| (1.0, *words)));
    crate::agent::brief::levels(library, &about, &job.expert.noun())
}
/// What a turn is doing when it opens notes, for the user to read.
fn consulting(library: &Library, opened: &[String]) -> Option<String> {
    match opened {
        [] => None,
        [id] => {
            let title = library
                .get(id)
                .map_or(id.as_str(), |note| note.title.as_str());
            Some(format!("Reading your note \"{title}\""))
        }
        more => Some(format!("Reading {} of your notes", more.len())),
    }
}

/// One part's turn. The model is asked, its edits are tried, and what was refused or is
/// found wanting goes back to it, for [`CALLS`] calls at most. `found` is what its brief
/// already said the method finds wanting, or `None` while more of the conversation is to
/// come: what is missing may yet be said. Gives the edits that took effect, the expert's
/// account of the part, and whether it took the user's instruction for a standing one.
///
/// A turn that is shown the knowledge base may first ask to open notes, [`CONSULTS`] times at
/// most. What it then builds may follow those notes and no others: `shown` is completed with
/// them for each answer.
fn turn(
    job: &Job,
    artifact: &mut Artifact,
    brief: String,
    shown: &Shown,
    found: Option<&[Finding]>,
    ask: Ask<'_>,
    report: &mut dyn FnMut(Progress) -> Result<(), String>,
) -> Result<(Vec<Op>, String, bool), String> {
    let expert = job.expert;
    let library = job.library();
    let system = prompt::system(expert, shown.user, library.is_some());
    let mut messages = vec![
        Message::new(Role::System, system),
        Message::new(Role::User, brief),
    ];
    // A finding is said once in a turn: one the expert leaves alone it has answered for.
    let mut told: Vec<_> = found.into_iter().flatten().map(key).collect();
    let (mut ops, mut note, mut remember) = (vec![], String::new(), false);
    let (mut heard, mut garbled) = (false, false);
    let (mut calls, mut consults, mut opened) = (0, 0, BTreeSet::new());
    while calls < CALLS {
        let raw = match ask(messages.clone()) {
            Ok(raw) => raw,
            // A failed correction costs nothing: what already held is still good.
            Err(_) if heard => break,
            Err(error) => return Err(error),
        };
        // An answer that asks to read is no answer yet: nothing in it is applied, and the
        // turn is asked again with the notes in hand.
        let wanted = match library {
            Some(_) if consults < CONSULTS => crate::ask::wire::open(&raw),
            _ => vec![],
        };
        if let (Some(library), false) = (library, wanted.is_empty()) {
            consults += 1;
            let (notes, read) = library.open(&wanted, &mut opened);
            if let Some(doing) = consulting(library, &read) {
                report(Progress::Doing(doing))?;
            }
            let last = match consults < CONSULTS {
                true => crate::agent::prompt::OPENED,
                false => crate::agent::prompt::OPENED_LAST,
            };
            messages.push(Message::new(Role::Assistant, raw));
            messages.push(Message::new(Role::User, format!("OPENED\n{notes}{last}")));
            continue;
        }
        calls += 1;
        let shown = &Shown {
            notes: library.map(|_| &opened),
            ..*shown
        };
        let Some(reply) = wire::read(&raw, expert, artifact, shown) else {
            // A garbled first answer is asked for once more.
            if heard || std::mem::replace(&mut garbled, true) {
                break;
            }
            continue;
        };
        // A turn on the user's instruction answers them, so its last word is its account of
        // everything it did.
        let first = !std::mem::replace(&mut heard, true);
        if first || (shown.user && !reply.aim.is_empty()) {
            note = reply.aim;
        }
        remember |= reply.remember;
        // One part is one event, and an event holds no more edits than a replay takes. What
        // the user's turn sets is kept by an edit of its own: at most one more for each.
        let room = match shown.user {
            true => (artifact::MAX_OPS - ops.len()) / 2,
            false => artifact::MAX_OPS - ops.len(),
        };
        let tried = reply.ops.len().min(room);
        let outcome = apply(expert, artifact, &reply.ops[..tried], shown);
        // The edits that keep what the user's turn set are not the expert's, and not counted.
        let applied = match shown.user {
            true => tried - outcome.rejected.len(),
            false => outcome.ops.len(),
        };
        *artifact = outcome.artifact;
        ops.extend(outcome.ops);
        let fresh: Vec<Finding> = match found {
            Some(_) => findings(expert, artifact, job.session),
            None => vec![],
        };
        let fresh: Vec<Finding> = fresh
            .into_iter()
            .filter(|f| !told.contains(&key(f)))
            .collect();
        let done = outcome.rejected.is_empty() && fresh.is_empty();
        if done || calls == CALLS || ops.len() >= artifact::MAX_OPS {
            break;
        }
        told.extend(fresh.iter().map(key));
        let last = match shown.user {
            true => prompt::REDIRECT,
            false => crate::agent::prompt::REPAIR,
        };
        messages.push(Message::new(Role::Assistant, raw));
        messages.push(Message::new(
            Role::User,
            critique(expert, applied, &outcome.rejected, &fresh, last),
        ));
    }
    if !heard {
        return Err(format!("{} returned an unreadable answer", expert.who()));
    }
    Ok((ops, note, remember))
}

/// What a turn that answers a review reads again: the recent thoughts, and with them those
/// the review cites and those the nodes it is about rest on, oldest first. A remark says a
/// node is not what was said, and the expert must have what was said in front of it.
fn pointed<'a>(
    said: &BTreeMap<u64, &'a str>,
    artifact: &Artifact,
    review: &[Remark],
    recent: Vec<(u64, &'a str)>,
    first: u64,
) -> Vec<(u64, &'a str)> {
    let about = review.iter().flat_map(|remark| &remark.about);
    let rests = about
        .filter_map(|id| artifact.node(id))
        .flat_map(|node| &node.cites);
    let cited = review.iter().flat_map(|remark| &remark.cites).chain(rests);
    let cited: BTreeSet<u64> = cited.copied().filter(|id| *id < first).collect();
    let mut read: BTreeMap<u64, &str> = recent.into_iter().collect();
    for id in cited.into_iter().take(POINTED) {
        if let Some(words) = said.get(&id) {
            read.insert(id, words);
        }
    }
    read.into_iter().collect()
}

/// The last thoughts an artifact has built in before `first`, oldest first.
fn recent<'a>(said: &BTreeMap<u64, &'a str>, first: u64) -> Vec<(u64, &'a str)> {
    let before = said.range(..first).rev().take(RECENT);
    let mut recent: Vec<(u64, &str)> = before.map(|(id, words)| (*id, *words)).collect();
    recent.reverse();
    recent
}

/// The user's instruction, carried out: one turn over the artifact as it stands. Nothing new
/// is read, so it has read as far as before; what the turn sets is kept (`super::apply`), and
/// the instruction joins the standing guidance.
fn direct(
    job: &Job,
    instruction: &str,
    ask: Ask<'_>,
    report: &mut dyn FnMut(Progress) -> Result<(), String>,
) -> Result<Artifact, String> {
    let expert = job.expert;
    let work = expert.noun();
    let Some(current) = job.current else {
        return Err(format!("There is no {work} to change yet"));
    };
    let instruction = artifact::direction(instruction)?;
    report(Progress::Doing(format!("Changing the {work} as you asked")))?;
    // A turn reads who said each thought with its words, where the session names them.
    let voiced = voiced(job.session);
    let said = borrowed(&voiced);
    let recent = recent(&said, current.seen);
    let reading = brief::Reading {
        new: &[],
        recent: &recent,
        later: 0,
        instruction: Some(instruction),
        knowledge: &knowledge(job, current, &[], &recent),
        alongside: &brief::alongside(expert, &beside(job)),
        review: &[],
    };
    let brief = brief::write(expert, current, &[], job.calendar, &reading);
    let shown = Shown {
        said: &said,
        upto: current.seen,
        user: true,
        notes: None,
    };
    // Any turn ends the review that stood (`ArtifactEvent::reduce`), so it works without one.
    let mut artifact = Artifact {
        remarks: vec![],
        ..current.clone()
    };
    let (ops, note, remember) = turn(job, &mut artifact, brief, &shown, None, ask, report)?;
    let part = Part {
        ops,
        seen: current.seen,
        note,
        instruction: Some(instruction.into()),
        remember,
    };
    // What stands now is what the journal will replay: the event's own reading of the turn.
    let next = match part.records() {
        true => part.event(expert).reduce(Some(current))?,
        false => None,
    };
    report(Progress::Built(part))?;
    Ok(next.unwrap_or_else(|| current.clone()))
}

/// Builds an expert's artifact from what was said since it last read, a part at a time, and
/// gives the artifact as it then stands. With nothing new to read it mends what its checks
/// find and what the last review found, and with nothing to mend it does nothing.
///
/// A review that stands (`Artifact::remarks`) is shown to the last part's turn, which answers
/// for it: the part is recorded even when it changes nothing, and that ends the review.
///
/// Each finished part is handed to `report`, which journals it; when that fails, or a part's
/// turn does, the build stops there and the parts already reported stand.
pub fn build(
    job: &Job,
    ask: Ask<'_>,
    report: &mut dyn FnMut(Progress) -> Result<(), String>,
) -> Result<Artifact, String> {
    let expert = job.expert;
    if let Some(other) = job.current.filter(|current| current.expert != expert.id) {
        return Err(format!("This artifact is kept by {}", other.expert));
    }
    if let Some(instruction) = job.instruction {
        return direct(job, instruction, ask, report);
    }
    // A turn reads who said each thought with its words, where the session names them.
    let voiced = voiced(job.session);
    let said = borrowed(&voiced);
    let mut artifact = job.current.cloned().unwrap_or_else(|| Artifact {
        expert: expert.id.into(),
        ..Default::default()
    });
    let review = std::mem::take(&mut artifact.remarks);
    let unread = said.range(artifact.seen..);
    let new: Vec<(u64, &str)> = unread.map(|(id, words)| (*id, *words)).collect();
    let mut parts = cut(&new, job.part);
    if parts.is_empty() {
        if job.current.is_none() {
            return Err("Nothing has been said yet".into());
        }
        if review.is_empty() && findings(expert, &artifact, job.session).is_empty() {
            return Ok(artifact);
        }
        // Nothing new was said, and something is wanting: one turn that reads nothing.
        parts.push(&[]);
    }
    let alongside = brief::alongside(expert, &beside(job));
    let (total, mut read) = (parts.len(), 0);
    for (index, part) in parts.into_iter().enumerate() {
        report(Progress::Doing(match (part.is_empty(), total) {
            (true, _) => format!("Checking the {}", expert.noun()),
            (false, 1) => "Reading what was said".into(),
            (false, _) => format!("Reading part {} of {total}", index + 1),
        }))?;
        read += part.len();
        let later = new.len() - read;
        let first = part.first().map_or(artifact.seen, |(id, _)| *id);
        let upto = part.last().map_or(artifact.seen, |(id, _)| id + 1);
        // The checks and the review wait for the last part: until then, what is missing may
        // yet be said.
        let found = (later == 0).then(|| findings(expert, &artifact, job.session));
        let review: &[Remark] = if later == 0 { &review } else { &[] };
        let recent = pointed(&said, &artifact, review, recent(&said, first), first);
        let reading = brief::Reading {
            new: part,
            recent: &recent,
            later,
            instruction: None,
            knowledge: &knowledge(job, &artifact, part, &recent),
            alongside: &alongside,
            review,
        };
        let told = found.as_deref().unwrap_or_default();
        let brief = brief::write(expert, &artifact, told, job.calendar, &reading);
        let shown = Shown {
            said: &said,
            upto,
            user: false,
            notes: None,
        };
        let (ops, note, _) = turn(
            job,
            &mut artifact,
            brief,
            &shown,
            found.as_deref(),
            &mut *ask,
            &mut *report,
        )?;
        artifact.seen = upto;
        // A part that came to nothing is still recorded, so that it is not read again, and
        // so is a turn that answered a review: the review is then over.
        if !part.is_empty() || !ops.is_empty() || !review.is_empty() {
            let (seen, built) = (upto, Part::default());
            report(Progress::Built(Part {
                ops,
                seen,
                note,
                ..built
            }))?;
        }
    }
    Ok(artifact)
}

/// The request that asks a model for one answer in an expert's format: the build model and its
/// effort, from `CloudConfig`. An answer is long and thought about, so throughput is what the
/// provider is chosen for. `informed` is the job's ([`Job::informed`]): a turn that is shown
/// the knowledge base answers in a format that can ask to open notes.
pub fn request(
    expert: &Expert,
    directed: bool,
    informed: bool,
    model: &str,
    effort: &str,
    messages: Vec<Message>,
) -> Result<ChatCompletionRequest, String> {
    let schema = prompt::schema(expert, directed, informed);
    crate::ask::structured(
        model,
        effort,
        "throughput",
        "build",
        schema,
        messages,
        BUDGET,
    )
}
/// A failed call in this expert's name. The call is the kit's (`crate::ask::call`), which speaks in
/// the map agent's name.
pub fn reword(expert: &Expert, error: &str) -> String {
    error
        .replace("The map agent", &expert.who())
        .replace("your map is safe", "nothing was lost")
}
