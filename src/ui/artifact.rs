//! An artifact on screen: what an expert built from the conversation, read in the place the
//! map has.
//!
//! Nothing is built until someone asks. The expert then reads what it has not read yet, off
//! the UI thread ([`tacit::expert::worker`]), and each part it finishes is journaled before
//! it is shown, so a build that stops halfway keeps what it finished. A node shows the words
//! it rests on, and what nobody said stands at the top as a question. Undo here takes back a
//! build and leaves the map alone, as the map's undo leaves the artifact alone.
//!
//! While an artifact is read, what the user tells the composer to change goes to its expert,
//! as it goes to the map agent over the map. That is one turn of the same worker, journaled
//! and taken back like a build, and what it sets is marked as decided: an update leaves it be.
//!
//! One artifact is read several ways: as its outline, as a table, on a timeline, as a graph of
//! boxes and arrows, as cards on a board, in lanes or along a fishbone, as a document. Each is
//! drawn from what [`tacit::output`] lays out, by code that knows a
//! family of layout and no expert, and asks no model. The view that is showing can be saved
//! as a file.
use super::*;
use kit::Icon;
use room::{MEASURE, count, heading, reading};
use rune::Span;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tacit::artifact::{Artifact, ArtifactEvent, Link, Node, Question, Remark};
use tacit::expert::{self, Calendar, Expert, Family, Reads, View, day, worker};
use tacit::knowledge::Library;
use tacit::output::{self, Format, Place, titled, words};
use tacit::timeline::{Event, Projection};

mod board;
mod catalogue;
mod review;
mod scenes;
pub use scenes::{MADE, Scene};

pub(super) use catalogue::view as catalogue;

/// How many builds of one artifact can be taken back.
const UNDO: usize = 100;
/// How far each level of the outline steps in.
const INDENT: f32 = 22.0;
/// How far the tabs stand from the edge of the stage, over the map and over an artifact alike.
pub(super) const INSET: f32 = 12.0;
/// How far down the stage the tabs reach.
pub(super) const TABS: f32 = INSET + 40.0;
/// One ink for each kind of node, in the order its expert lists the kinds.
const INKS: [Color; 7] = [GREEN, BLUE, MUTED, GOLD, RED, VIOLET, TEAL];
/// The widest a timeline is drawn. A table keeps to the measure that text is read at.
const CHART: f32 = 980.0;
/// The room between the cells of a row.
const GUTTER: f32 = 12.0;
/// How wide the review is where it stands beside what is read.
const ASIDE: f32 = 340.0;
/// Whether the page, as it was last laid out, has a column to spare for the review.
fn roomy() -> bool {
    let wide = rune::memo::layout_size("artifact-page").map(|size| size[0] - 8.0);
    wide.is_some_and(|wide| wide >= MEASURE + ASIDE + 2.0 * GUTTER)
}
/// How tall a row of a timeline is.
const LANE: f32 = 40.0;
/// How thick a bar is, and how wide and tall a marker.
const BAR: f32 = 12.0;
/// How far an arrow runs straight out of a row and straight into one.
const STUB: f32 = 7.0;
/// How tall a box of a graph stands: two lines of its name over one of what is known of it.
const BOX: f32 = 62.0;
/// The room between two ranks of a graph, where its arrows run.
const STREET: f32 = 40.0;
/// The room an arrow that runs back up takes beside a graph.
const CHANNEL: f32 = 14.0;

/// A build under way.
struct Building {
    job: u64,
    expert: &'static Expert,
    /// What the expert is doing now.
    doing: String,
    /// How many parts it has finished. Each one is in the journal.
    parts: usize,
    /// What the user asked for, when the build is their instruction carried out.
    asked: Option<String>,
    stop: Arc<AtomicBool>,
}
impl Drop for Building {
    /// Forgetting a build ends it: nothing more is asked of the model.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The artifacts as the app holds them: the one being read and the build in hand.
#[derive(Default)]
pub(super) struct Desk {
    /// The expert whose artifact is read in place of the map.
    pub(super) open: Option<&'static Expert>,
    building: Option<Building>,
    /// A build asked for while something said was still being split into thoughts.
    waiting: Option<&'static Expert>,
    /// Why the last build of each artifact stopped short. Each keeps its own: what went
    /// wrong for one expert is not said on another's page.
    failure: BTreeMap<&'static str, String>,
    /// What the last build of each artifact spent.
    spent: BTreeMap<&'static str, String>,
    /// What came of the last thing the user asked of the artifact being read, as the
    /// composer says it.
    pub(super) told: String,
    /// The recording of an instruction and what it was begun over: an artifact, or with none
    /// the map. What is spoken is for what was read when the microphone opened.
    pub(super) spoken: Option<(String, Option<&'static Expert>)>,
    /// Each artifact as it stood before each build: one undo takes back one build.
    before: BTreeMap<&'static str, Vec<Option<Arc<Artifact>>>>,
    /// The node whose sources are shown.
    pub(super) picked: Option<String>,
    /// Which of its expert's views each artifact is read in. This is the app's to remember
    /// and no part of the artifact: nothing is journaled when it changes.
    views: BTreeMap<&'static str, usize>,
    /// The page of what could be made is on the stage, in place of the map.
    making: bool,
    /// Whether each artifact's review is open, where the user chose. Where they did not, it
    /// is open on a page with room for it beside what is read.
    reviews: BTreeMap<&'static str, bool>,
    /// Each artifact as a second reader last found no fault in it. It says so for as long
    /// as the artifact stands as it was read.
    checked: BTreeMap<&'static str, Arc<Artifact>>,
    next: u64,
}
impl Desk {
    /// The expert at work: building now, or waiting to.
    pub(super) fn busy(&self) -> Option<&'static Expert> {
        let building = self.building.as_ref().map(|building| building.expert);
        building.or(self.waiting)
    }
    /// True while an expert carries out what the user asked of its artifact.
    pub(super) fn directed(&self) -> bool {
        let asked = |building: &Building| building.asked.is_some();
        self.building.as_ref().is_some_and(asked)
    }
    /// Whether this is the expert at work.
    fn works(&self, expert: &Expert) -> bool {
        self.busy().is_some_and(|busy| busy.id == expert.id)
    }
    /// Why the last build of this expert's artifact stopped short. Empty when it did not.
    fn failure(&self, expert: &Expert) -> &str {
        self.failure.get(expert.artifact).map_or("", String::as_str)
    }
    /// What the last build of this expert's artifact spent.
    fn spent(&self, expert: &Expert) -> &str {
        self.spent.get(expert.artifact).map_or("", String::as_str)
    }
    /// Whether a second reader found no fault in this artifact as it stands.
    fn checked(&self, expert: &Expert, artifact: &Artifact) -> bool {
        let read = self.checked.get(expert.artifact);
        read.is_some_and(|read| **read == *artifact)
    }
}

/// What came of an instruction, in a line: the expert's own account of it, or else what kind
/// of change it was.
fn told(expert: &Expert, part: &expert::Part) -> String {
    let name = expert.noun();
    match (part.note.trim(), part.ops.is_empty(), part.remember) {
        ("", false, _) => format!("Guidance applied to the {name}"),
        ("", true, true) => format!("Noted for how the {name} is kept from now on"),
        ("", true, false) => format!("Nothing in the {name} needed to change"),
        (note, ..) => note.to_owned(),
    }
}

impl State {
    /// What an expert has built so far.
    pub(super) fn artifact(&self, expert: &Expert) -> Option<&Arc<Artifact>> {
        self.projection.artifacts.get(expert.artifact)
    }
    /// The expert whose artifact is on screen in place of the map.
    pub(super) fn reading_artifact(&self) -> Option<&'static Expert> {
        self.desk.open.filter(|_| self.replay.is_none())
    }
    /// Reading changes nothing, so a session that cannot be edited can still be read.
    pub(super) fn open_artifact(&mut self, expert: &'static Expert) {
        if self.replay.is_some() {
            return;
        }
        if !self.desk.open.is_some_and(|open| open.id == expert.id) {
            self.desk.picked = None;
            self.desk.told.clear();
        }
        self.sessions_open = false;
        self.room.open = false;
        self.story = false;
        self.desk.making = false;
        self.desk.open = Some(expert);
    }
    pub(super) fn close_artifact(&mut self) {
        self.desk.open = None;
        self.desk.picked = None;
        self.desk.making = false;
    }
    /// Shows the words a node rests on, or puts them away again.
    pub(super) fn pick(&mut self, id: &str) {
        self.desk.picked = match self.desk.picked.as_deref() == Some(id) {
            true => None,
            false => Some(id.to_owned()),
        };
    }
    /// Reads the artifact on screen another way. No model is asked: a view is drawn from what
    /// is already built.
    pub(super) fn show_output(&mut self, index: usize) {
        let Some(expert) = self.desk.open else {
            return;
        };
        let Some(view) = expert.views.get(index) else {
            return;
        };
        self.desk.views.insert(expert.artifact, index);
        // The node whose sources are shown stays picked where the new view lists it too.
        let picked = self.desk.picked.as_deref();
        let node = picked.and_then(|id| self.artifact(expert)?.node(id));
        if !node.is_some_and(|node| lists(&view.family, &node.kind)) {
            self.desk.picked = None;
        }
    }
    /// One step back: away from a node's sources, then out to the map.
    pub(super) fn artifact_back(&mut self) {
        if self.desk.picked.take().is_none() {
            self.close_artifact();
        }
    }
    /// An expert needs OpenRouter to read with and a session it can write to.
    pub(super) fn can_build(&self) -> bool {
        self.builder.is_some() && !self.read_only && self.replay.is_none()
    }
    /// Asks an expert to build its artifact, or to bring it up to date, and opens it.
    pub(super) fn build(&mut self, expert: &'static Expert) {
        if !self.can_build() || self.desk.busy().is_some() {
            return;
        }
        self.open_artifact(expert);
        self.desk.failure.remove(expert.artifact);
        self.desk.told.clear();
        // What was just said is still being split into thoughts, and the build reads it too.
        if self.pending_recordings.is_empty() {
            self.begin(expert, None, false);
        } else {
            self.desk.waiting = Some(expert);
        }
    }
    /// Asks a second reader to check an expert's artifact, as it stands, against what was
    /// said. Nothing is built: what the reader finds is journaled as the artifact's review.
    pub(super) fn check(&mut self, expert: &'static Expert) {
        let holds = |artifact: &Arc<Artifact>| !artifact.nodes.is_empty();
        if !self.can_build() || self.desk.busy().is_some() {
            return;
        }
        if self.artifact(expert).is_some_and(holds) {
            self.desk.failure.remove(expert.artifact);
            self.begin(expert, None, true);
        }
    }
    /// Puts away what the last review found, unmended. The artifact is left as it is.
    pub(super) fn dismiss_review(&mut self, expert: &'static Expert) {
        let reviewed = |artifact: &Arc<Artifact>| !artifact.remarks.is_empty();
        if self.read_only || self.replay.is_some() || self.desk.busy().is_some() {
            return;
        }
        if self.artifact(expert).is_some_and(reviewed) {
            self.reviewed(expert, vec![]);
        }
    }
    /// Journals the user's word that the artifact stands as agreed, with how it stood, or
    /// (`agreed` false) that it is open again. No model is asked.
    pub(super) fn agree(&mut self, expert: &'static Expert, agreed: bool) {
        if self.read_only || self.replay.is_some() || self.desk.busy().is_some() {
            return;
        }
        let Some(current) = self.artifact(expert).cloned() else {
            return;
        };
        let note = match agreed {
            true => expert::signed(expert, &current, &self.projection.session),
            false => String::new(),
        };
        let change = ArtifactEvent::Agreed {
            expert: expert.id.into(),
            agreed,
            note,
        };
        if change.reduce(Some(&current)).is_ok() {
            let artifact = expert.artifact.into();
            let _ = self.dispatch(Event::ArtifactChanged { artifact, change });
        }
    }
    /// Journals what a review found as the artifact's review. One that found nothing is
    /// journaled only where it takes the place of one that did; the app remembers the rest.
    fn reviewed(&mut self, expert: &'static Expert, remarks: Vec<Remark>) {
        let Some(current) = self.artifact(expert).cloned() else {
            return;
        };
        if remarks.is_empty() && current.remarks.is_empty() {
            self.desk.checked.insert(expert.artifact, current);
            return;
        }
        self.desk.checked.remove(expert.artifact);
        let change = ArtifactEvent::Reviewed {
            expert: expert.id.into(),
            remarks,
        };
        // A review of what has since changed is dropped: it is an opinion of something else.
        if change.reduce(Some(&current)).is_ok() {
            let artifact = expert.artifact.into();
            let _ = self.dispatch(Event::ArtifactChanged { artifact, change });
        }
    }
    /// Starts the build that waited for what was said to be split. True when the wait is over.
    pub(super) fn start_waiting_build(&mut self) -> bool {
        if !self.pending_recordings.is_empty() {
            return false;
        }
        let Some(expert) = self.desk.waiting.take() else {
            return false;
        };
        self.begin(expert, None, false);
        true
    }
    /// What the composer's guidance is for, in a word: the artifact being read, or the map.
    pub(super) fn directs(&self) -> String {
        let name = |expert: &Expert| expert.noun();
        self.reading_artifact()
            .map_or_else(|| "map".to_owned(), name)
    }
    /// What the composer says under its field while it directs an artifact.
    pub(super) fn guidance(&self, expert: &Expert) -> String {
        let name = expert.noun();
        if !self.can_build() {
            let lacks = "guidance needs OpenRouter. You can still capture ideas in Brainstorm.";
            return format!("{} {lacks}", expert.name);
        }
        if !self.desk.told.is_empty() {
            return self.desk.told.clone();
        }
        // One build runs at a time, whichever expert's: what is typed meanwhile is not sent.
        if let Some(busy) = self.desk.busy() {
            let built = busy.noun();
            return format!("The {built} is being built. Say what to change when it is done.");
        }
        match self.artifact(expert) {
            Some(_) => {
                format!("Say what to change in the {name}. What you decide stays as you put it.")
            }
            None => format!("Create the {name} first, then say what to change."),
        }
    }
    /// Carries out what a recording of an instruction said, unless what it was begun over is
    /// no longer what is read: then the words wait in the composer for the user to send.
    pub(super) fn submit_spoken(&mut self, recording: &str) {
        let over = |expert: Option<&'static Expert>| expert.map(|expert| expert.artifact);
        let now = self.reading_artifact();
        let begun = self.desk.spoken.take().filter(|(id, _)| id == recording);
        match begun {
            Some((_, then)) if over(then) != over(now) => {
                let name = |expert: &Expert| expert.noun();
                let work = then.map_or_else(|| "map".to_owned(), name);
                let kept = format!("That was said over the {work}; your instruction is kept here");
                match now {
                    Some(_) => self.desk.told = kept,
                    None => self.direction_status = kept,
                }
            }
            _ => self.submit_direction(),
        }
    }
    /// Asks the expert to change its artifact as the user says. Nothing new is read for it,
    /// so it does not wait for what was just said. An instruction that cannot be carried out
    /// now stays in the composer.
    pub(super) fn direct_artifact(&mut self, expert: &'static Expert, instruction: String) {
        if self.read_only || self.replay.is_some() {
            return;
        }
        let name = expert.noun();
        let kept = "your instruction is kept here";
        self.desk.told = if self.builder.is_none() {
            format!("Changing the {name} needs OpenRouter; {kept}")
        } else if let Some(busy) = self.desk.busy() {
            let built = busy.noun();
            format!("The {built} is still being built; {kept}")
        } else if self.artifact(expert).is_none() {
            format!("There is no {name} to change yet; {kept}")
        } else {
            self.desk.failure.remove(expert.artifact);
            self.begin(expert, Some(instruction), false);
            match self.desk.directed() {
                true => format!("Applying your guidance to the {name}…"),
                false => format!("{} has stopped; {kept}", expert.who()),
            }
        };
    }
    /// Hands the expert the conversation and its artifact as they stand now, and with
    /// `instruction` what the user asks of the artifact. With `check` nothing is built: the
    /// artifact is read against what was said.
    fn begin(&mut self, expert: &'static Expert, instruction: Option<String>, check: bool) {
        if !self.can_build() || self.desk.building.is_some() {
            return;
        }
        let job = self.desk.next;
        self.desk.next += 1;
        let stop = Arc::new(AtomicBool::new(false));
        let current = self.artifact(expert).cloned();
        let made = self.projection.artifacts.values();
        let others = made.filter(|made| made.expert != expert.id).cloned();
        let request = worker::Request {
            job,
            expert,
            session: self.projection.session.clone(),
            current: current.clone(),
            calendar: self.calendar(),
            instruction: instruction.clone(),
            knowledge: self.library.clone(),
            others: others.collect(),
            check,
            stop: stop.clone(),
        };
        let sent = |worker: &worker::Worker| worker.send.send(request).is_ok();
        if !self.builder.as_ref().is_some_and(sent) {
            self.builder = None;
            let stopped = format!("{} has stopped", expert.who());
            self.desk.failure.insert(expert.artifact, stopped);
            return;
        }
        // One undo takes back the whole build, however many parts it is journaled in.
        let taken = self.desk.before.entry(expert.artifact).or_default();
        taken.push(current);
        if taken.len() > UNDO {
            taken.remove(0);
        }
        self.desk.building = Some(Building {
            job,
            expert,
            doing: String::new(),
            parts: 0,
            asked: instruction,
            stop,
        });
    }
    pub(super) fn receive_build(&mut self, response: worker::Response) {
        // A build that was since forgotten has nobody waiting for what it finished.
        let building = self.desk.building.as_mut();
        let Some(building) = building.filter(|building| building.job == response.job) else {
            return;
        };
        let expert = building.expert;
        match response.outcome {
            worker::Outcome::Doing(doing) => building.doing = doing,
            worker::Outcome::Built(part) => {
                // An instruction that changed nothing, and is not one to remember, leaves no
                // record: what came of it is only said.
                let records = part.records();
                let change = part.event(expert);
                // A part that no longer fits is refused without disabling a healthy journal.
                let current = self.artifact(expert).map(|artifact| &**artifact);
                let kept = match records {
                    true => change.reduce(current).and_then(|_| {
                        let artifact = expert.artifact.into();
                        self.dispatch(Event::ArtifactChanged { artifact, change })
                    }),
                    false => Ok(()),
                };
                match kept {
                    Ok(()) => {
                        if records && let Some(building) = &mut self.desk.building {
                            building.parts += 1;
                        }
                        if let Some(instruction) = &part.instruction {
                            // What came of it is said where its artifact is read. Under
                            // another's, the composer speaks of that one.
                            let read = self.reading_artifact();
                            if read.is_some_and(|open| open.id == expert.id) {
                                self.desk.told = told(expert, &part);
                            }
                            // Carried out, it no longer waits in the composer.
                            if records && self.direction_draft.text.trim() == instruction {
                                self.direction_draft = TextEdit::new("");
                            }
                        }
                    }
                    Err(error) => {
                        let name = expert.noun();
                        let failure = format!("The {name} refused a change · {error}");
                        self.end_build(Some(failure), String::new());
                    }
                }
            }
            worker::Outcome::Reviewed(remarks) => self.reviewed(expert, remarks),
            worker::Outcome::Done { failure, spent } => self.end_build(failure, spent),
        }
    }
    /// The build in hand is over. `failure` says why it stopped short, if it did.
    fn end_build(&mut self, failure: Option<String>, spent: String) {
        let Some(building) = self.desk.building.take() else {
            return;
        };
        // A build that changed nothing leaves nothing to take back.
        if building.parts == 0
            && let Some(taken) = self.desk.before.get_mut(building.expert.artifact)
        {
            taken.pop();
        }
        let expert = building.expert;
        let read = self.reading_artifact();
        if building.asked.is_none() {
            // What the composer said while this was being built no longer holds.
            self.desk.told.clear();
        } else if failure.is_some() && building.parts == 0 {
            let name = expert.noun();
            self.desk.told = format!("The {name} was not changed; your instruction is kept here");
        } else if !read.is_some_and(|open| open.id == expert.id) {
            // Nor does it once an instruction was carried out behind another page.
            self.desk.told.clear();
        }
        // Each artifact keeps what its own last build came to.
        self.desk.spent.insert(expert.artifact, spent);
        let failure = failure.unwrap_or_default();
        self.desk.failure.insert(expert.artifact, failure);
    }
    /// Whether a build of this artifact can be taken back now.
    pub(super) fn can_undo_artifact(&self, expert: &Expert) -> bool {
        let taken = self.desk.before.get(expert.artifact);
        !self.read_only && self.desk.building.is_none() && taken.is_some_and(|t| !t.is_empty())
    }
    /// Takes back the last build of the artifact on screen. The map is left alone.
    pub(super) fn undo_artifact(&mut self) {
        let Some(expert) = self.reading_artifact() else {
            return;
        };
        if !self.can_undo_artifact(expert) {
            return;
        }
        let taken = self.desk.before.get_mut(expert.artifact);
        let Some(previous) = taken.and_then(Vec::pop) else {
            return;
        };
        let change = ArtifactEvent::Restored {
            artifact: previous.as_deref().cloned().map(Box::new),
            reason: "undo".into(),
        };
        let artifact = expert.artifact.into();
        if self
            .dispatch(Event::ArtifactChanged { artifact, change })
            .is_err()
        {
            return;
        }
        self.desk.picked = None;
        self.desk.failure.remove(expert.artifact);
        self.desk.spent.remove(expert.artifact);
        self.desk.told.clear();
        // With its first build taken back there is nothing left to read.
        if previous.is_none() {
            self.close_artifact();
        }
    }
    /// Asks where to save the view that is showing, as the file its family prints. Saving
    /// changes nothing in the session, so it is offered wherever an artifact is read.
    pub(super) fn choose_artifact_file(&mut self, tx: &mut Tx) {
        let Some(expert) = self.reading_artifact() else {
            return;
        };
        let (Some(artifact), Some((index, view))) = (self.artifact(expert), showing(self, expert))
        else {
            return;
        };
        let format = Format::of(&view.family);
        let named = |c: &char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_');
        let title: String = artifact.title.chars().filter(named).take(64).collect();
        let title = match title.trim() {
            "" => expert.name,
            title => title,
        };
        let file_name = match format {
            // Markdown prints the whole artifact, CSV the rows of one view.
            Format::Markdown => format!("{title}.md"),
            Format::Csv => format!("{title} - {}.csv", view.name),
        };
        let options = rune::FileDialogOptions {
            title: format!("Save the {}", expert.noun()),
            file_name: Some(file_name),
            ..Default::default()
        }
        .filter(format.name(), &[format.extension()]);
        tx.save_file(options, move |s: &mut State, result, _| match result {
            Ok(Some(path)) => s.export_artifact_to(expert, index, path),
            Ok(None) => {}
            Err(error) => s.status = format!("Cannot choose where to save: {error}"),
        });
    }
    /// Prints one view of the artifact as it stands now, into the file the user chose. The
    /// save dialog has already asked before taking the place of a file that was there.
    fn export_artifact_to(&mut self, expert: &'static Expert, index: usize, mut path: PathBuf) {
        let (Some(artifact), Some(view)) = (self.artifact(expert), expert.views.get(index)) else {
            self.status = format!("There is no {} to save", expert.noun());
            return;
        };
        let format = Format::of(&view.family);
        if path.extension().is_none() {
            path.set_extension(format.extension());
        }
        let mut printed = output::print(expert, artifact, view, self.library.as_deref());
        if format == Format::Csv {
            // With this mark at its start, a spreadsheet reads the file as UTF-8.
            printed.insert(0, '\u{feff}');
        }
        let name = path.file_name().unwrap_or(path.as_os_str());
        let name = name.to_string_lossy().into_owned();
        self.status = match write_whole(&path, printed.as_bytes()) {
            Ok(()) => format!("Saved {name}"),
            Err(error) => format!("Could not save {name}: {error}"),
        };
    }
    /// Today, and the day each thought was said on, as far as the journal knows. Experts
    /// never look at a clock: this is where they are told the day.
    fn calendar(&self) -> Calendar {
        let mut calendar = Calendar {
            today: Some(day::here(tacit::timeline::unix_ms())),
            ..Default::default()
        };
        let Some(journal) = &self.journal else {
            return calendar;
        };
        for entry in &journal.entries {
            for event in entry.event.leaves() {
                if let Event::SessionChanged {
                    change: SessionEvent::Captured { thought },
                } = event
                {
                    let said = day::here(journal.origin_unix_ms + entry.at_ms);
                    calendar.said.insert(thought.id, said);
                }
            }
        }
        // What a recording was split into was said when the thought numbered before it was.
        let mut at = None;
        for id in expert::said(&self.projection.session).into_keys() {
            at = calendar.said.get(&id).copied().or(at);
            if let Some(day) = at {
                calendar.said.insert(id, day);
            }
        }
        calendar
    }
    /// The map of a conversation that has a plan, which is one tab away.
    pub fn planned_demo() -> Self {
        let mut s = Self::plan_demo();
        s.close_artifact();
        s
    }
    /// The same plan, read in another of its views.
    pub fn plan_view_demo(view: &str) -> Self {
        let mut s = Self::plan_demo();
        let expert = &expert::planner::PLANNER;
        let named = |each: &View| each.name == view;
        let index = expert.views.iter().position(named).unwrap_or(0);
        s.desk.views.insert(expert.artifact, index);
        s
    }
    /// The plan after the user changed it in their own words: what they decided is marked,
    /// and the composer says what came of it.
    pub fn directed_demo() -> Self {
        let mut s = Self::plan_demo();
        let expert = &expert::planner::PLANNER;
        let plan = s.artifact(expert).expect("scene plan").clone();
        let ops = serde_json::json!([
            {"op": "edit", "id": "one-owner", "attrs": {"owner": "Priya", "due": "2026-11-27"}},
        ]);
        let ops: Vec<tacit::artifact::Op> = serde_json::from_value(ops).expect("scene change");
        let said = expert::said(&s.projection.session);
        let shown = expert::Shown {
            said: &said,
            upto: plan.seen,
            user: true,
            notes: None,
        };
        let part = expert::Part {
            ops: expert::apply(expert, &plan, &ops, &shown).ops,
            seen: plan.seen,
            note: "Priya now names the owners, a week later than Dana would have.".into(),
            instruction: Some(
                "Priya names the owners instead, and give her until the 27th.".into(),
            ),
            remember: false,
        };
        let event = Event::ArtifactChanged {
            artifact: expert.artifact.into(),
            change: part.event(expert),
        };
        s.projection.apply(&event).expect("scene change");
        s.direction_mode = true;
        s.desk.told = part.note;
        s
    }
    /// The plan after a second reader checked it against what was said: what they found
    /// stands in the review, where the planner can be asked to mend it.
    pub fn reviewed_demo() -> Self {
        let mut s = Self::plan_demo();
        let expert = &expert::planner::PLANNER;
        let remarks = serde_json::json!([
            {"strain": "unsaid", "about": ["left-out"], "cites": [3, 5],
                "text": "Nobody said fewer people would be invited. What was said is that people need to feel included, and that everyone is invited just in case."},
            {"strain": "overstated", "about": ["hosting"], "cites": [9],
                "text": "Bringing hosting costs down is built as a goal. All that was said is that they have doubled, and that unused servers should be audited."},
        ]);
        let event = Event::ArtifactChanged {
            artifact: expert.artifact.into(),
            change: ArtifactEvent::Reviewed {
                expert: expert.id.into(),
                remarks: serde_json::from_value(remarks).expect("scene remarks"),
            },
        };
        s.projection.apply(&event).expect("scene review");
        s.desk.picked = Some("left-out".into());
        s
    }
    /// A plan built from the mapped conversation, with the words one task rests on shown.
    pub fn plan_demo() -> Self {
        let mut s = Self::mapped_demo();
        s.selected = None;
        let session = &mut s.projection.session;
        for text in [
            "Dana will name the owners, by the end of next week.",
            "Sam can run the server audit, it is about two days of work.",
            "We can't start collecting updates until the owners are named, then it runs for the two weeks after.",
        ] {
            session.add(text);
        }
        let ops = serde_json::json!([
            {"op": "place", "thought": 14, "branch": "ownership",
                "concept": "Dana names the owners", "role": "Possibility"},
            {"op": "park", "thought": 15, "kind": "off_topic", "topic": "Hosting costs",
                "concept": "Sam runs the audit",
                "reason": "A different subject from how the team meets and decides."},
            {"op": "place", "thought": 16, "branch": "preparation",
                "concept": "Owners before updates", "role": "Possibility"},
        ]);
        let ops: Vec<tacit::agent::Op> = serde_json::from_value(ops).expect("scene edits");
        *session = tacit::agent::replay(session, &ops).expect("scene map");
        s.art = Garden::settled(&s.projection.session);

        let ops = serde_json::json!([
            {"op": "title", "title": "Giving the week back"},
            {"op": "add", "id": "fewer-meetings", "kind": "goal",
                "label": "Give meeting time back to the work",
                "body": "Meetings take more of the week than they give back.", "cites": [1, 7]},
            {"op": "add", "id": "one-owner", "kind": "task",
                "label": "Name one owner for each decision",
                "attrs": {"owner": "Dana", "due": "2026-11-20"},
                "parent": "fewer-meetings", "cites": [2, 4, 11, 14]},
            {"op": "add", "id": "gather-input", "kind": "task",
                "label": "Collect updates and input before each meeting",
                "attrs": {"start": "2026-11-23", "due": "2026-12-04"},
                "parent": "fewer-meetings", "cites": [6, 8, 16]},
            {"op": "add", "id": "left-out", "kind": "risk",
                "label": "People feel left out when fewer are invited",
                "parent": "fewer-meetings", "cites": [3, 5]},
            {"op": "add", "id": "hosting", "kind": "goal",
                "label": "Bring hosting costs back down", "cites": [9]},
            {"op": "add", "id": "audit-servers", "kind": "task", "label": "Audit unused servers",
                "attrs": {"owner": "Sam", "effort": "2 days"},
                "parent": "hosting", "cites": [10, 15]},
            {"op": "link", "from": "gather-input", "to": "one-owner", "kind": "depends_on",
                "label": "Owners named first"},
            {"op": "ask", "id": "audit-when", "about": ["audit-servers"],
                "text": "By when should the unused servers be audited?", "cites": [10, 15]},
            {"op": "ask", "id": "who-collects", "about": ["gather-input"],
                "text": "Who collects the updates before each meeting?", "cites": [6, 8]},
            {"op": "ask", "id": "hybrid-days", "about": ["fewer-meetings"],
                "text": "Do hybrid days change how the team should meet?", "cites": [12]},
        ]);
        let note = "Planned how the team gets its week back, and the hosting audit.";
        let spent = "1 model call and 3620 tokens, $0.0081";
        s.made(&expert::planner::PLANNER, ops, note, spent);
        s.desk.picked = Some("one-owner".into());
        s
    }
    /// A process built from the same conversation once the talk turned to how an expense
    /// claim is paid, read as its flow, with the words one step rests on shown.
    pub fn process_demo() -> Self {
        let mut s = Self::mapped_demo();
        s.selected = None;
        let session = &mut s.projection.session;
        let mut ops = vec![];
        for (text, concept) in [
            (
                "When a claim comes in, the finance clerk checks the receipts against the ledger, it takes about ten minutes.",
                "Clerk checks the receipts",
            ),
            (
                "If the receipts are not complete, the clerk sends the claim back and checks it again when it returns.",
                "Incomplete claims go back",
            ),
            (
                "Anything over 500 has to be signed off by the line manager before we pay it.",
                "Manager signs over 500",
            ),
            ("Under 500 we just pay it.", "Small claims are paid"),
            (
                "Payments go out with the Friday run, and then the claim is paid.",
                "Friday payment run",
            ),
            (
                "Somebody files the receipts afterwards, I am not sure who.",
                "Receipts are filed",
            ),
        ] {
            ops.push(serde_json::json!({"op": "park", "thought": session.next_id,
                "kind": "off_topic", "topic": "Expense claims", "concept": concept,
                "reason": "A different subject from how the team meets and decides."}));
            session.add(text);
        }
        let ops: Vec<tacit::agent::Op> = serde_json::from_value(ops.into()).expect("scene edits");
        *session = tacit::agent::replay(session, &ops).expect("scene map");
        s.art = Garden::settled(&s.projection.session);

        let expert = &expert::process::DESIGNER;
        let ops = serde_json::json!([
            {"op": "title", "title": "Paying an expense claim"},
            {"op": "add", "id": "claim-in", "kind": "trigger", "label": "A claim comes in",
                "cites": [14]},
            {"op": "add", "id": "checking", "kind": "stage", "label": "Checking the claim"},
            {"op": "add", "id": "check-receipts", "kind": "step",
                "label": "Check the receipts against the ledger",
                "attrs": {"role": "Finance clerk", "tool": "Ledger", "takes": "10 minutes"},
                "parent": "checking", "cites": [14]},
            {"op": "add", "id": "complete", "kind": "decision",
                "label": "Are the receipts complete?", "parent": "checking", "cites": [15]},
            {"op": "add", "id": "send-back", "kind": "step", "label": "Send the claim back",
                "attrs": {"role": "Finance clerk"}, "parent": "checking", "cites": [15]},
            {"op": "add", "id": "over-500", "kind": "decision",
                "label": "Is the claim over 500?", "cites": [16, 17]},
            {"op": "add", "id": "sign-off", "kind": "step", "label": "Sign the claim off",
                "attrs": {"role": "Line manager"}, "cites": [16]},
            {"op": "add", "id": "pay", "kind": "step",
                "label": "Pay the claim with the Friday run", "cites": [17, 18]},
            {"op": "add", "id": "paid", "kind": "outcome", "label": "The claim is paid",
                "cites": [18]},
            {"op": "add", "id": "file", "kind": "step", "label": "File the receipts",
                "cites": [19]},
            {"op": "link", "from": "claim-in", "to": "check-receipts", "kind": "then"},
            {"op": "link", "from": "check-receipts", "to": "complete", "kind": "then"},
            {"op": "link", "from": "complete", "to": "send-back", "kind": "then", "label": "no"},
            {"op": "link", "from": "complete", "to": "over-500", "kind": "then", "label": "yes"},
            {"op": "link", "from": "send-back", "to": "check-receipts", "kind": "then"},
            {"op": "link", "from": "over-500", "to": "sign-off", "kind": "then", "label": "yes"},
            {"op": "link", "from": "over-500", "to": "pay", "kind": "then", "label": "no"},
            {"op": "link", "from": "sign-off", "to": "pay", "kind": "then"},
            {"op": "link", "from": "pay", "to": "paid", "kind": "then"},
            {"op": "ask", "id": "who-pays", "about": ["pay"],
                "text": "Who makes the payment in the Friday run?", "cites": [18]},
            {"op": "ask", "id": "filing", "about": ["file"],
                "text": "Who files the receipts, and at what point?", "cites": [19]},
        ]);
        let note = "Set out how an expense claim is checked, signed off and paid.";
        s.made(expert, ops, note, "1 model call and 3410 tokens, $0.0077");
        let flow = expert.views.iter().position(|view| view.name == "Flow");
        s.desk.views.insert(expert.artifact, flow.unwrap_or(0));
        s.desk.picked = Some("check-receipts".into());
        s
    }
    /// A scene's artifact: these edits, as the one part `expert` built from the whole
    /// conversation for what it says it `spent`, with its page open.
    fn made(&mut self, expert: &'static Expert, ops: serde_json::Value, note: &str, spent: &str) {
        let ops: Vec<tacit::artifact::Op> = serde_json::from_value(ops).expect("scene edits");
        let said = expert::said(&self.projection.session);
        let seen = self.projection.session.next_id;
        let shown = expert::Shown {
            said: &said,
            upto: seen,
            user: false,
            notes: None,
        };
        // A later turn starts from what the expert built before.
        let blank = Artifact {
            expert: expert.id.into(),
            ..Default::default()
        };
        let current = self.artifact(expert).map_or(blank, |made| (**made).clone());
        let part = expert::Part {
            ops: expert::apply(expert, &current, &ops, &shown).ops,
            seen,
            note: note.into(),
            ..Default::default()
        };
        let event = Event::ArtifactChanged {
            artifact: expert.artifact.into(),
            change: part.event(expert),
        };
        self.projection.apply(&event).expect("scene artifact");
        self.desk.spent.insert(expert.artifact, spent.into());
        self.desk.open = Some(expert);
    }
}

/// What could be asked of an expert now: a first build, or (`true`) an update of what it built
/// with what has been said since. Nothing is asked while a build runs, or of a session that
/// cannot be written to.
fn asking(s: &State, expert: &'static Expert) -> Option<bool> {
    if !s.can_build() || s.desk.busy().is_some() {
        return None;
    }
    let session = &s.projection.session;
    match s.artifact(expert) {
        // Nothing said: nothing to build from.
        None => (!session.thoughts.is_empty() || !session.parked.is_empty()).then_some(false),
        Some(artifact) => expert::stale(artifact, session).then_some(true),
    }
}

/// The ask as a tool. Nothing is sent to a model until it is pressed.
fn ask(s: &State, expert: &'static Expert) -> Option<El> {
    let (name, who) = (expert.noun(), expert.who());
    let (title, help) = match asking(s, expert)? {
        false => (
            format!("Create {name}"),
            format!(
                "{who} reads what was said and builds a {name} from it. What was said goes to the model."
            ),
        ),
        true => (
            format!("Update {name}"),
            format!(
                "{who} brings the {name} up to date with the conversation. What was said since goes to the model."
            ),
        ),
    };
    let key = format!("build-{}", expert.artifact);
    Some(kit::tool(Some(Icon::Spark), &title, &key, move |s| s.build(expert)).help(help))
}

/// Whether an expert has a tab of its own: something it built to read, or its build to watch.
fn tabbed(s: &State, expert: &'static Expert) -> bool {
    let is = |other: Option<&Expert>| other.is_some_and(|other| other.id == expert.id);
    is(s.reading_artifact()) || is(s.desk.busy()) || s.artifact(expert).is_some()
}

/// Whether there is anything beside the map to read or to ask for, and so whether the tabs
/// stand on the stage.
pub(super) fn offered(s: &State) -> bool {
    let any = |expert: &&'static Expert| tabbed(s, expert);
    s.replay.is_none() && (expert::ALL.iter().any(any) || makes(s))
}

/// Whether there is anything an expert could make: something was said. The page of what
/// could be made is offered even where nothing can be built, and says why not.
fn makes(s: &State) -> bool {
    let session = &s.projection.session;
    let said = !session.thoughts.is_empty() || !session.parked.is_empty();
    s.replay.is_none() && (s.making() || said)
}

/// Which reading of the conversation the stage shows: the map, or what an expert built from
/// it. It rests on the stage and not in the header, which has no room to give, so each thing
/// built is one more tab, and the last opens the page of what could be made.
pub(super) fn switcher(s: &State) -> Option<El> {
    if !offered(s) {
        return None;
    }
    let (open, making) = (s.reading_artifact(), s.making());
    let mapped = open.is_none() && !making;
    let mut tabs = row()
        .key("artifacts")
        .role("tablist")
        .label("What the conversation is read as")
        .focus_group()
        .center_y()
        .gap(2.0)
        .padding(3.0)
        .radius(20.0)
        // Opaque, so that ideas passing beneath it on the map do not show through.
        .fill(kit::tint(INK, 0.07))
        .shadow(1.0, 2.0, INK.alpha(0.05))
        .shadow(6.0, 18.0, INK.alpha(0.07))
        .child(
            kit::segment("Map", "view-map", mapped, State::close_artifact)
                .role("tab")
                .focus_selected(mapped),
        );
    for &expert in expert::ALL {
        if !tabbed(s, expert) {
            continue;
        }
        let active = open.is_some_and(|open| open.id == expert.id);
        let key = format!("view-{}", expert.artifact);
        let mut tab = kit::segment(expert.name, &key, active, move |s| s.open_artifact(expert))
            .role("tab")
            .focus_selected(active);
        if s.desk.works(expert) {
            // The build goes on while the map is read. This says so, and is the way to watch it.
            let about = expert.noun();
            tab = tab
                .gap(7.0)
                .child(kit::pulse(GOLD).key("artifact-progress"))
                .help(format!("{} is working on the {about}", expert.who()));
        }
        tabs = tabs.child(tab);
    }
    if makes(s) {
        let make = kit::segment("Make…", "make", making, State::open_catalogue)
            .role("tab")
            .focus_selected(making)
            .help("Everything this conversation could become: plans, boards, diagrams, documents");
        tabs = tabs.child(make);
    }
    Some(tabs)
}

/// What the page is drawn from.
struct Page<'a> {
    expert: &'a Expert,
    artifact: &'a Artifact,
    /// What was said and still stands, by the number it was said under.
    said: BTreeMap<u64, &'a str>,
    /// Where the words of removed thoughts are still kept.
    projection: &'a Projection,
    /// The user's notes, for naming the ones the artifact follows.
    library: Option<&'a Library>,
    picked: Option<&'a str>,
    /// The room the widest kind's name takes, so that labels start in one line.
    mark: f32,
    /// How wide the page was last laid out. A table and a timeline fit themselves to it.
    width: f32,
}

/// The view an artifact is read in: the one last chosen, or its expert's first.
fn showing(s: &State, expert: &Expert) -> Option<(usize, &'static View)> {
    let chosen = s.desk.views.get(expert.artifact).copied().unwrap_or(0);
    let index = if chosen < expert.views.len() {
        chosen
    } else {
        0
    };
    Some((index, expert.views.get(index)?))
}
/// Whether a view of this family shows a node of this kind as a row of its own.
fn lists(family: &Family, kind: &str) -> bool {
    match family {
        Family::Outline => true,
        Family::Table { rows, .. } | Family::Timeline { rows, .. } => rows.contains(&kind),
        Family::Graph { boxes, .. } => boxes.contains(&kind),
        Family::Board { cells } => cells.iter().any(|cell| cell.kinds.contains(&kind)),
        Family::Lanes { lanes, cards } => lanes.contains(&kind) || cards.contains(&kind),
        Family::Fishbone {
            head,
            bones,
            causes,
        } => [*head, *bones, *causes].contains(&kind),
        Family::Matrix {
            rows,
            columns,
            cards,
            ..
        } => [rows, columns, cards]
            .iter()
            .any(|kinds| kinds.contains(&kind)),
        Family::Document => true,
    }
}
/// Writes a file whole or not at all: beside where it goes first, then moved into place,
/// where it takes the place of what was there.
fn write_whole(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let beside = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let write = || {
        let mut file = std::fs::File::create(&beside)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&beside, path)
    };
    let written = write();
    if written.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    written
}

/// The ink of a kind of node.
fn hue(expert: &Expert, kind: &str) -> Color {
    let at = expert.kinds.iter().position(|each| each.name == kind);
    INKS[at.unwrap_or(0) % INKS.len()]
}
/// A value as a reader meets it: a day reads "4 Dec 2026", anything else as it is written.
fn value(reads: Option<Reads>, written: &str) -> String {
    let day = day::of(written).filter(|_| reads == Some(Reads::Day));
    day.map_or_else(|| written.to_owned(), |day| day::short(day, None))
}
/// What a second reader found in one node.
fn found<'a>(artifact: &'a Artifact, node: &'a Node) -> impl Iterator<Item = &'a Remark> {
    let about = |remark: &&Remark| remark.about.contains(&node.id);
    artifact.remarks.iter().filter(about)
}
/// The questions that ask about one node.
fn asked<'a>(artifact: &'a Artifact, node: &'a Node) -> impl Iterator<Item = &'a Question> {
    let about = |question: &&Question| question.about.contains(&node.id);
    artifact.questions.iter().filter(about)
}

/// What this expert is doing, and why its last build stopped short. What another is doing
/// is said on that one's page, and by its tab.
fn status(s: &State, expert: &Expert, mut page: El) -> El {
    if s.desk.works(expert) {
        let doing = match &s.desk.building {
            Some(building) if !building.doing.is_empty() => building.doing.clone(),
            // Until the expert says what it is doing, it is doing what it was asked.
            Some(Building { asked: Some(_), .. }) => {
                format!("Changing the {} as you asked", expert.noun())
            }
            Some(_) => "Reading what was said".to_owned(),
            None => "Hearing the last of what was said".to_owned(),
        };
        page = page.child(kit::progress(format!("{doing}…"), "artifact-doing").mt(6.0));
    }
    let failure = s.desk.failure(expert);
    if !failure.is_empty() {
        page = page.child(
            row()
                .key("artifact-failure")
                .mt(8.0)
                .ml(12.0)
                .px(14.0)
                .py(8.0)
                .radius(16.0)
                .max_w(MEASURE)
                .fill(GOLD.alpha(0.09))
                .child(
                    label(failure, 12.5, INK)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap_anywhere(),
                ),
        );
    }
    page
}

/// The words once said under this number, where they are kept: a removed thought's are.
fn kept(projection: &Projection, id: u64) -> Option<&String> {
    let key = format!("thought-{id}");
    let sources = &projection.session.sources;
    sources
        .get(&key)
        .or_else(|| projection.source_words.get(&key))
}

/// The notes something follows, each named as the user filed it: by its title. A note they
/// no longer keep is named as it was followed.
fn followed(library: Option<&Library>, follows: &[String]) -> Vec<String> {
    let named = |id: &String| match library.map(|library| library.get(id)) {
        Some(Some(note)) => format!("“{}”", note.title),
        Some(None) => format!("[{id}], which you no longer keep"),
        None => format!("[{id}]"),
    };
    follows.iter().map(named).collect()
}

/// The words a node rests on, each under the number it was said with, the notes of the user's
/// it follows, and what is still asked about it.
fn sources(page: &Page, node: &Node) -> El {
    let mut sources = col()
        .key(format!("sources-{}", node.id))
        .gap(4.0)
        .mt(5.0)
        .px(12.0)
        .py(9.0)
        .radius(12.0)
        .fill(kit::wash(1.0));
    for id in &node.cites {
        // Words that were removed after the build are still shown, as what it read then.
        let gone = || match kept(page.projection, *id) {
            Some(words) => format!("#{id} “{words}” · since removed"),
            None => format!("#{id} · since removed"),
        };
        sources = sources.child(match page.said.get(id) {
            Some(words) => label(format!("#{id} “{words}”"), 12.5, INK).wrap_anywhere(),
            None => label(gone(), 12.5, RED).wrap_anywhere(),
        });
    }
    for note in followed(page.library, &node.follows) {
        let follows = format!("Follows your note {note}");
        sources = sources.child(label(follows, 12.5, BLUE).wrap_anywhere());
    }
    let decided = expert::kept(node);
    if node.cites.is_empty() {
        let kind = page.expert.kind(&node.kind);
        let rests = match kind.is_none_or(|kind| kind.cites) {
            // What a note of the user's calls for, or the user decided, needs nobody to have
            // said it.
            _ if !node.follows.is_empty() => "Nobody said this: your notes call for it.".into(),
            true if !decided.is_empty() => "Nothing that was said backs this.".into(),
            true => format!(
                "Nothing that was said backs this. {} assumed it.",
                page.expert.who()
            ),
            false => "This gathers what is under it.".into(),
        };
        sources = sources.child(label(rests, 12.5, MUTED));
    }
    if !decided.is_empty() {
        let parts: Vec<String> = decided.into_iter().map(words).collect();
        let parts = parts.join(", ");
        let line = format!("Decided by you: {parts}. An update leaves that as it is.");
        sources = sources.child(label(line, 12.5, GREEN).wrap_anywhere());
    }
    for question in asked(page.artifact, node) {
        let question = format!("? {}", question.text);
        sources = sources.child(label(question, 12.5, GOLD).wrap_anywhere());
    }
    for remark in found(page.artifact, node) {
        let remark = format!("≠ {}", remark.text);
        sources = sources.child(label(remark, 12.5, GOLD).wrap_anywhere());
    }
    sources
}

/// What is remarked about a node, each in a word or two and in its ink: that it changed after
/// the artifact was agreed, that the user decided something of it, that nobody said it, or
/// that a note of theirs calls for it, that what backed it is gone, how much is still asked
/// about it, and that a second reader found fault with it.
fn remarks(page: &Page, node: &Node) -> Vec<(String, Color)> {
    let mut remarks = vec![];
    let agreed = page.artifact.agreed.as_ref();
    if agreed.is_some_and(|agreed| agreed.changed.contains(&node.id)) {
        remarks.push(("changed since".to_owned(), GOLD));
    }
    let decided = !node.kept.is_empty();
    if decided {
        remarks.push(("decided".to_owned(), GREEN));
    }
    if node.cites.is_empty() {
        // Nobody said it: the expert put it there, unless a note of the user's calls for it
        // or the user has since made it theirs.
        let kind = page.expert.kind(&node.kind);
        if !node.follows.is_empty() {
            remarks.push(("from a note".to_owned(), BLUE));
        } else if !decided && kind.is_none_or(|kind| kind.cites) {
            remarks.push(("assumed".to_owned(), GOLD));
        }
    } else if !node.cites.iter().any(|id| page.said.contains_key(id)) {
        remarks.push(("source removed".to_owned(), RED));
    }
    let questions = asked(page.artifact, node).count();
    if questions > 0 {
        remarks.push((count(questions, "question"), GOLD));
    }
    if found(page.artifact, node).next().is_some() {
        remarks.push(("to mend".to_owned(), GOLD));
    }
    remarks
}
/// The same, to stand beside a node's name.
fn marks(page: &Page, node: &Node) -> Vec<El> {
    let remarks = remarks(page, node).into_iter();
    let mark = |(remark, ink)| kit::caption(remark, 12.0, 600.0, ink);
    remarks.map(mark).collect()
}

/// A node as something to press, in whichever view lists it: pressing it shows the words it
/// rests on.
fn entry(key: String, node: &Node, shell: El) -> El {
    let id = node.id.clone();
    shell
        .key(key)
        .role("button")
        .label(node.label.as_str())
        .focusable(true)
        .radius(12.0)
        .hover(kit::wash(1.4))
        .on_press(move |s: &mut State| s.pick(&id))
}

/// What a node holds, each as a reader meets it: "owner Dana", "due 4 Dec 2026".
fn facts(page: &Page, node: &Node) -> Vec<String> {
    let kind = page.expert.kind(&node.kind);
    let listed = kind.map_or(&[][..], |kind| kind.attrs);
    let mut facts = vec![];
    for attr in listed {
        if let Some(written) = node.attrs.get(attr.name) {
            let value = value(Some(attr.reads), written);
            facts.push(format!("{} {value}", words(attr.name)));
        }
    }
    // A journal may hold what this method never named. It is shown as it is written.
    for (name, value) in &node.attrs {
        if !listed.iter().any(|attr| attr.name == name) {
            facts.push(format!("{} {value}", words(name)));
        }
    }
    facts
}
/// What a node is linked to, a line to a link.
fn linked(artifact: &Artifact, node: &Node) -> Vec<String> {
    let line = |link: &Link| {
        let to = artifact.node(&link.to).map_or(&link.to, |to| &to.label);
        let line = format!("{} {to}", words(&link.kind));
        match link.label.is_empty() {
            true => line,
            false => format!("{line} · {}", link.label),
        }
    };
    let from = artifact.links.iter().filter(|link| link.from == node.id);
    from.map(line).collect()
}

/// One node of the outline: its kind, what it says and what is known about it. `why` is what
/// a view has to say of it, such as why it has no place on a timeline.
fn node(page: &Page, depth: usize, node: &Node, why: Option<&str>) -> El {
    let Page {
        expert, artifact, ..
    } = page;
    let ink = hue(expert, &node.kind);
    let name = row()
        .gap(8.0)
        .child(kit::caption(titled(&node.kind), 12.0, 600.0, ink).min_w(page.mark))
        .child(
            text(&node.label)
                .font(TextStyle::new(13.5, 600.0))
                .color(INK)
                .wrap_anywhere()
                .grow(1.0)
                .min_w(0.0),
        )
        .children(marks(page, node));
    let shell = col()
        .max_w(MEASURE)
        .ml(depth as f32 * INDENT)
        .gap(3.0)
        .px(12.0)
        .py(7.0);
    let mut entry = entry(format!("node-{}", node.id), node, shell).child(name);
    let facts = facts(page, node);
    if !facts.is_empty() {
        entry = entry.child(label(facts.join(" · "), 12.5, INK).wrap_anywhere());
    }
    if let Some(why) = why {
        entry = entry.child(label(why, 12.5, GOLD).wrap_anywhere());
    }
    if !node.body.is_empty() {
        entry = entry.child(label(&node.body, 12.5, MUTED).wrap_anywhere());
    }
    for line in linked(artifact, node) {
        entry = entry.child(label(line, 12.0, BLUE).wrap_anywhere());
    }
    if page.picked == Some(node.id.as_str()) {
        entry = entry.child(sources(page, node));
    }
    entry
}

/// One open question, what in the artifact it is about, and the note that calls for it.
fn question(
    library: Option<&Library>,
    artifact: &Artifact,
    question: &Question,
    answer: Option<El>,
) -> El {
    let mut ask = row()
        .gap(8.0)
        .child(kit::caption("?", 12.0, 600.0, GOLD))
        .child(
            text(&question.text)
                .font(TextStyle::new(13.5, 400.0))
                .color(INK)
                .wrap_anywhere()
                .grow(1.0)
                .min_w(0.0),
        );
    if let Some(answer) = answer {
        ask = ask.child(answer);
    }
    let mut entry = col()
        .key(format!("question-{}", question.id))
        .max_w(MEASURE)
        .gap(3.0)
        .px(12.0)
        .py(6.0)
        .child(ask);
    let about = question.about.iter().filter_map(|id| artifact.node(id));
    let about: Vec<&str> = about.map(|node| node.label.as_str()).collect();
    if !about.is_empty() {
        entry = entry.child(label(about.join(" · "), 12.0, MUTED).wrap_anywhere());
    }
    for note in followed(library, &question.follows) {
        let follows = format!("Called for by your note {note}");
        entry = entry.child(label(follows, 12.0, BLUE).wrap_anywhere());
    }
    entry
}

/// The artifact as its outline: each thing under what it belongs to.
fn outline(page: &Page, mut sheet: El) -> El {
    for (depth, entry) in page.artifact.outline() {
        sheet = sheet.child(node(page, depth, entry, None));
    }
    sheet
}

/// What a view says of an artifact that holds nothing it lists.
fn nothing(key: &str) -> El {
    reading("Nothing to list here yet.", 13.5, MUTED)
        .key(key)
        .pl(12.0)
        .mt(10.0)
}

/// The artifact as a table: a row for each node of some kinds, an attribute to a column.
fn table(page: &Page, listed: &output::Table, sheet: El) -> El {
    if listed.rows.is_empty() {
        return sheet.child(nothing("table-empty"));
    }
    let width = page.width.clamp(280.0, MEASURE);
    let several = listed.kinds.len() != 1;
    // The name of a row takes what the columns leave, and they leave it room to be read in.
    let columns = listed.columns.len().max(1) as f32;
    let cell = ((width - 24.0 - 150.0) / columns - GUTTER).clamp(56.0, 96.0);
    let named = match listed.kinds {
        [only] => titled(only),
        _ => "Item".into(),
    };
    let mut head = row()
        .key("table-head")
        .gap(GUTTER)
        .px(12.0)
        .pt(10.0)
        .pb(4.0)
        .child(kit::eyebrow(named, MUTED).grow(1.0).min_w(0.0));
    for column in listed.columns {
        head = head.child(kit::eyebrow(titled(column), MUTED).w(cell));
    }
    let mut table = col().key("table").max_w(width).child(head);
    for line in &listed.rows {
        let node = line.node;
        let kind = page.expert.kind(&node.kind);
        let mut name = row().gap(8.0);
        if several {
            let ink = hue(page.expert, &node.kind);
            name = name.child(kit::caption(titled(&node.kind), 12.0, 600.0, ink));
        }
        name = name
            .child(
                text(&node.label)
                    .font(TextStyle::new(13.5, 600.0))
                    .color(INK)
                    .wrap_anywhere()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .children(marks(page, node));
        let mut named = col().grow(1.0).min_w(0.0).gap(2.0).child(name);
        if let Some(under) = line.under {
            named = named.child(label(&under.label, 12.0, MUTED).wrap_anywhere());
        }
        let mut cells = row().gap(GUTTER).child(named);
        for (column, held) in listed.columns.iter().zip(&line.values) {
            let reads = kind.and_then(|kind| kind.attr(column));
            let reads = reads.map(|attr| attr.reads);
            cells = cells.child(
                match held {
                    Some(held) => label(value(reads, held), 12.5, INK).wrap_anywhere(),
                    None => label("–", 12.5, MUTED.alpha(0.6)),
                }
                .w(cell),
            );
        }
        let shell = col().gap(3.0).px(12.0).py(7.0).child(cells);
        let mut entry = entry(format!("row-{}", node.id), node, shell);
        if page.picked == Some(node.id.as_str()) {
            entry = entry.child(sources(page, node));
        }
        table = table.child(entry);
    }
    sheet.child(table)
}

/// The days a row stands on, as they read under its name: "due 20 Nov 2026", or
/// "23 Nov – 4 Dec 2026".
fn dates(place: &Place) -> String {
    match place {
        Place::Bar(first, last) if first == last => day::short(*last, None),
        Place::Bar(first, last) => {
            // The year is said once where both days are in it.
            let year = day::date(*last).0;
            let first = day::short(*first, Some(year));
            format!("{first} – {}", day::short(*last, None))
        }
        Place::Mark(day, attr) => format!("{} {}", words(attr), day::short(*day, None)),
        Place::Apart(why) => why.clone(),
    }
}

/// What is known of something, as one line: each part in its own ink and weight. It ends in
/// "…" where there is no room for all of it, and is then read whole where the pointer rests.
fn known(parts: Vec<(String, Color, f32)>) -> El {
    let (mut facts, mut inks) = (String::new(), vec![]);
    for (part, ink, weight) in parts {
        if !facts.is_empty() {
            facts.push_str("  ");
        }
        let from = facts.len();
        facts.push_str(&part);
        inks.push(Span::new(from, facts.len()).color(ink).weight(weight));
    }
    kit::caption(facts.clone(), 11.5, 400.0, MUTED)
        .spans(inks)
        .truncate()
        .help_when_truncated(facts)
}

/// The chart of a timeline: an axis of days, a lane for each row that has its days, and the
/// arrows between them. A row with a first and a last day is a bar from one through the other,
/// a row with one day is a marker on it, and an arrow runs the way time does, from what is
/// waited for to what waits.
fn chart(page: &Page, timeline: &output::Timeline, (first, last): (i64, i64)) -> El {
    let width = page.width.clamp(280.0, CHART);
    let several = timeline.kinds.len() != 1;
    // A lane keeps the edge an outline entry keeps, then holds its name and its days.
    let names = (width * 0.36).clamp(140.0, 300.0);
    let left = 12.0 + names + GUTTER;
    let track = (width - left - 12.0).max(80.0);
    // Each day is a cell of the track, so a bar that ends on a day reaches the end of it.
    let cell = track / (last - first + 1) as f32;
    let x = |day: i64| (day - first) as f32 * cell;
    // Where a row is drawn on the track: its left edge and how wide it is.
    let drawn = |place: &Place| match *place {
        Place::Bar(from, to) => {
            let wide = (x(to + 1) - x(from)).max(6.0);
            Some((x(from).min(track - wide), wide))
        }
        Place::Mark(day, _) => {
            let middle = x(day) + cell / 2.0;
            Some(((middle - BAR / 2.0).clamp(0.0, track - BAR), BAR))
        }
        Place::Apart(_) => None,
    };
    let placed = |dated: &output::Dated| dated.place.days().is_some();
    let tall = timeline.rows.iter().filter(|dated| placed(dated)).count() as f32 * LANE;

    let mut axis = el().key("timeline-axis").h(20.0);
    let mut rules = Shape::new();
    let most = (track / 64.0).floor().max(1.0) as usize;
    let mut free = 0.0;
    for tick in output::ticks(first, last, most) {
        let at = x(tick.day).round();
        rules = rules.line([at, 0.0], [at, tall], 1.0, LineCap::Butt, LINE);
        // A name begins at its line. One that would run past the end of the axis is moved back
        // to end there, and one that has no room is left out: its line still stands.
        let wide = tick.label.chars().count() as f32 * 6.5;
        let from = (at + 4.0).min(track - wide);
        if from < free {
            continue;
        }
        free = from + wide + 8.0;
        let name = kit::caption(tick.label, 11.0, 500.0, MUTED);
        axis = axis.child(name.absolute(left + from, 3.0));
    }
    // The rules lie under the lanes and the arrows over them. Both are only drawn: a press,
    // the pointer and a reader of the screen pass through them to the lane.
    let rules = canvas(rules).size(track, tall).absolute(left, 0.0).inert();
    let mut lanes = col().child(rules);
    // Where each row of the timeline is drawn: its lane, its left edge and its width.
    let mut edges = BTreeMap::new();
    for (row_at, dated) in timeline.rows.iter().enumerate() {
        let Some((from, wide)) = drawn(&dated.place) else {
            continue;
        };
        edges.insert(row_at, (edges.len(), from, wide));
        let node = dated.node;
        let ink = hue(page.expert, &node.kind);
        let mark = match dated.place {
            Place::Bar(..) => el()
                .key(format!("bar-{}", node.id))
                .size(wide, BAR)
                .radius(BAR / 2.0)
                .fill(ink),
            _ => {
                let half = BAR / 2.0;
                let diamond = vec![[half, 0.0], [BAR, half], [half, BAR], [0.0, half]];
                canvas(Shape::new().fill(diamond, ink))
                    .key(format!("mark-{}", node.id))
                    .size(BAR, BAR)
            }
        };
        // What is known of a row is one line under its name: its kind where there are
        // several, its days, and the remarks on it.
        let mut facts = vec![];
        if several {
            facts.push((titled(&node.kind), ink, 600.0));
        }
        facts.push((dates(&dated.place), MUTED, 400.0));
        let said = remarks(page, node).into_iter();
        facts.extend(said.map(|(remark, ink)| (remark, ink, 600.0)));
        let facts = known(facts);
        let name = col()
            .w(names)
            .gap(1.0)
            .child(
                text(&node.label)
                    .font(TextStyle::new(13.0, 600.0))
                    .color(INK)
                    .truncate()
                    .help_when_truncated(&node.label),
            )
            .child(facts);
        let days = el()
            .w(track)
            .h(LANE)
            .child(mark.absolute(from, (LANE - BAR) / 2.0));
        let mut lane = row()
            .h(LANE)
            .px(12.0)
            .gap(GUTTER)
            .center_y()
            .child(name)
            .child(days);
        if page.picked == Some(node.id.as_str()) {
            lane = lane.fill(kit::wash(1.0));
        }
        lanes = lanes.child(entry(format!("row-{}", node.id), node, lane));
    }
    let mut arrows = Shape::new();
    for arrow in &timeline.arrows {
        let (Some(&waited), Some(&waits)) = (edges.get(&arrow.from), edges.get(&arrow.to)) else {
            continue;
        };
        let middle = |lane: usize| (lane as f32 + 0.5) * LANE;
        let a = [waited.1 + waited.2, middle(waited.0)];
        let b = [waits.1, middle(waits.0)];
        let (out, into) = (a[0] + STUB, b[0] - STUB);
        let mut points = vec![a, [out, a[1]]];
        if into < out {
            // What waits begins before there is room to turn: the arrow goes back between
            // the lanes and comes in from the left.
            let between = a[1] + (b[1] - a[1]).signum() * LANE / 2.0;
            points.extend([[out, between], [into, between], [into, b[1]]]);
        } else {
            points.push([out, b[1]]);
        }
        points.push([b[0] - 4.0, b[1]]);
        // An arrow into a row that begins before what it waits for is over says so.
        let ink = if arrow.early { GOLD } else { MUTED };
        let head = vec![b, [b[0] - 6.0, b[1] - 3.5], [b[0] - 6.0, b[1] + 3.5]];
        arrows = arrows.stroke(points, 1.25, ink).fill(head, ink);
    }
    let arrows = canvas(arrows)
        .key("timeline-arrows")
        .size(track, tall)
        .absolute(left, 0.0)
        .inert();
    col()
        .key("timeline")
        .w(width)
        .mt(8.0)
        .child(axis)
        .child(lanes.child(arrows))
}

/// The artifact on a timeline. Under the chart it says in words what an arrow in the other
/// ink means, and lists what has no day to stand on, each with the reason, and the links the
/// chart cannot draw.
fn timeline(page: &Page, timeline: &output::Timeline, mut sheet: El) -> El {
    if timeline.rows.is_empty() {
        return sheet.child(nothing("timeline-empty"));
    }
    match timeline.span() {
        Some(span) => {
            sheet = sheet.child(chart(page, timeline, span));
            // What an arrow in the other ink says, in words.
            let early = timeline.arrows.iter().filter(|arrow| arrow.early);
            let early = early.map(|arrow| {
                let (waited, waits) =
                    (timeline.rows[arrow.from].node, timeline.rows[arrow.to].node);
                let line = format!("{} begins before {} is over", waits.label, waited.label);
                label(line, 12.5, GOLD)
                    .key(format!("early-{}-{}", waits.id, waited.id))
                    .max_w(MEASURE)
                    .px(12.0)
                    .py(2.0)
                    .wrap_anywhere()
            });
            let early: Vec<El> = early.collect();
            if !early.is_empty() {
                sheet = sheet.child(col().mt(6.0).children(early));
            }
        }
        None => {
            let none = reading("Nothing here has a day to stand on yet.", 13.5, MUTED);
            sheet = sheet.child(none.key("timeline-undated").pl(12.0).mt(10.0));
        }
    }
    let mut apart = vec![];
    for dated in &timeline.rows {
        match &dated.place {
            Place::Apart(why) => apart.push((dated.node, why.as_str())),
            // A lane cannot grow, so what a picked row rests on is read under the chart.
            _ if page.picked == Some(dated.node.id.as_str()) => {
                sheet = sheet.child(node(page, 0, dated.node, None).mt(8.0));
            }
            _ => {}
        }
    }
    // A link from a node that is listed here is said in its entry.
    let loose = timeline.loose.iter();
    let loose: Vec<_> = loose
        .filter(|link| !apart.iter().any(|(node, _)| node.id == link.from))
        .collect();
    if apart.is_empty() && loose.is_empty() {
        return sheet;
    }
    sheet = sheet.child(heading("NOT ON THE TIMELINE"));
    for (each, why) in apart {
        let entry = node(page, 0, each, Some(why));
        sheet = sheet.child(col().key(format!("apart-{}", each.id)).child(entry));
    }
    for link in loose {
        sheet = sheet.child(unjoined(page, link));
    }
    sheet
}

/// A link a view could not draw, said in words.
fn unjoined(page: &Page, link: &Link) -> El {
    let artifact = page.artifact;
    let from = artifact
        .node(&link.from)
        .map_or(&link.from, |node| &node.label);
    let to = artifact.node(&link.to).map_or(&link.to, |node| &node.label);
    let line = format!("{from} {} {to}", words(&link.kind));
    label(line, 12.5, BLUE)
        .key(format!("loose-{}-{}", link.from, link.to))
        .max_w(MEASURE)
        .px(12.0)
        .py(4.0)
        .wrap_anywhere()
}

/// The diagram of a graph: a box for each node, standing under what leads to it, and an arrow
/// for each link between two of them. An arrow leaves the foot of a box and comes down into
/// the head of the next, passing beside the boxes of every rank between. One that closes a
/// loop runs back up round the side, in a channel of its own, so no arrow crosses a box. The
/// answer an arrow is for is written on it.
fn diagram(page: &Page, graph: &output::Graph) -> El {
    let width = page.width.clamp(280.0, CHART);
    let widest = graph.ranks.iter().copied().max().unwrap_or(1).max(1);
    let last = graph.ranks.len().saturating_sub(1);
    let back = || graph.arrows.iter().filter(|arrow| arrow.back);
    let backs = back().count();
    // The page scrolls one way only, so the diagram is fitted to its width, however many boxes
    // stand side by side: a rank too wide for it is squeezed, never cut off. The arrows back
    // up share a third of the width at most, each in a lane of its own.
    let room = match backs {
        0 => 0.0,
        backs => ((backs + 1) as f32 * CHANNEL).min(width / 3.0),
    };
    let lane = room / (backs + 1) as f32;
    let pitch = ((width - room) / widest as f32).min(240.0);
    let gap = (pitch * 0.2).min(16.0);
    let (wide, span) = (pitch - gap, widest as f32 * pitch);
    // A rank stands in the middle of the widest.
    let left = |rank: usize, slot: usize| {
        (widest - graph.ranks[rank]) as f32 * pitch / 2.0 + slot as f32 * pitch
    };
    let middle = |rank: usize, slot: usize| left(rank, slot) + pitch / 2.0;
    // An arrow back up turns in the street beyond each of its ends. There is one above the
    // first rank and one below the last only where such an arrow needs it.
    let above = back().any(|arrow| graph.boxes[arrow.to].rank == 0);
    let below = back().any(|arrow| graph.boxes[arrow.from].rank == last);
    let head = if above { STREET } else { 0.0 };
    let top = |rank: usize| head + rank as f32 * (BOX + STREET);
    let tall = top(last) + BOX + if below { STREET } else { 0.0 };

    let several = graph.kinds.len() != 1;
    let mut boxes = vec![];
    for boxed in &graph.boxes {
        let node = boxed.node;
        let ink = hue(page.expert, &node.kind);
        let name = text(node.label.as_str())
            .font(TextStyle::new(12.5, 600.0))
            .color(INK)
            .max_lines(2)
            .wrap_anywhere()
            .help_when_truncated(node.label.as_str());
        // Under its name a box says what is known of it in one line: its kind where the graph
        // has several, what a node of its kind holds, and the remarks on it.
        let mut facts = vec![];
        if several {
            facts.push((titled(&node.kind), ink, 600.0));
        }
        let kind = page.expert.kind(&node.kind);
        for attr in kind.map_or(&[][..], |kind| kind.attrs) {
            if let Some(written) = node.attrs.get(attr.name) {
                facts.push((value(Some(attr.reads), written), MUTED, 400.0));
            }
        }
        let said = remarks(page, node).into_iter();
        facts.extend(said.map(|(remark, ink)| (remark, ink, 600.0)));
        let picked = page.picked == Some(node.id.as_str());
        let pad = (wide * 0.12).min(10.0);
        let shell = col().size(wide, BOX).px(pad).gap(1.0).justify_center();
        let shell = entry(format!("row-{}", node.id), node, shell)
            .child(name)
            .child(known(facts));
        let shell = kit::leaf(shell, ink, if picked { 1.0 } else { 0.0 });
        boxes.push(shell.absolute(left(boxed.rank, boxed.slot) + gap / 2.0, top(boxed.rank)));
    }

    let mut lines = Shape::new();
    let mut answers = vec![];
    // The run each answer is written on, with how wide it is and whether its arrow runs back.
    let mut runs = vec![];
    let mut turns = 0;
    for arrow in &graph.arrows {
        let (from, to) = (&graph.boxes[arrow.from], &graph.boxes[arrow.to]);
        let (leaves, enters) = (top(from.rank) + BOX, top(to.rank));
        let (mut out, mut into) = (middle(from.rank, from.slot), middle(to.rank, to.slot));
        let mut points;
        if arrow.back {
            // Round the side, each in a channel and at a height of its own, leaving and
            // arriving to the right of where the arrows down do. The layout stands a box such
            // an arrow turns at last in its rank where it can, so the run to the channel is
            // short and passes under no other box.
            let step = (10.0 + 5.0 * turns as f32).min(STREET - 8.0);
            let channel = span + lane * (turns + 1) as f32;
            (out, into) = (out + wide / 4.0, into + wide / 4.0);
            turns += 1;
            points = vec![
                [out, leaves],
                [out, leaves + step],
                [channel, leaves + step],
                [channel, enters - step],
                [into, enters - step],
            ];
        } else {
            points = vec![[out, leaves], [out, leaves + STUB]];
            for (passed, &slot) in arrow.through.iter().enumerate() {
                let rank = from.rank + 1 + passed;
                let beside = middle(rank, slot);
                points.extend([[beside, top(rank) - STUB], [beside, top(rank) + BOX + STUB]]);
            }
            points.push([into, enters - STUB]);
        }
        // The answer an arrow is for is written on it where it sets out: on the first run of
        // an arrow down, and after the first turn of one that runs back.
        if !arrow.label.is_empty() {
            let letters = arrow.label.chars().count() as f32;
            let [a, b] = [points[1], points[2]];
            // Two answers of one box set out half a pitch apart, so one is no wider than
            // that. One on an arrow back keeps to its run to the channel as well.
            let most = match arrow.back {
                true => (b[0] - a[0] - 6.0).min(pitch / 2.0 - 4.0),
                false => pitch / 2.0 - 4.0,
            };
            let w = (letters * 6.5 + 16.0).min(most).max(1.0);
            let key = format!("flow-{}-{}", from.node.id, to.node.id);
            runs.push((a, b, w, arrow.back, key, arrow.label));
        }
        // Every arrow ends straight down into the head of its box.
        points.push([into, enters - 4.0]);
        let tip = vec![
            [into, enters],
            [into - 4.5, enters - 7.5],
            [into + 4.5, enters - 7.5],
        ];
        lines = lines.stroke(points, 1.5, MUTED).fill(tip, MUTED);
    }
    // Each answer is written half way along its run, or as near to that as leaves it clear of
    // the answers already written: arrows that cross in one street would write theirs on top
    // of each other. The shortest runs are written first, having the least room to give way.
    runs.sort_by(|one, other| {
        let long = |(a, b, ..): &([f32; 2], [f32; 2], f32, bool, String, &str)| (b[0] - a[0]).abs();
        long(one).total_cmp(&long(other))
    });
    let mut written: Vec<[f32; 3]> = vec![];
    for (a, b, w, back, key, said) in runs {
        let along = |t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let clear = |[x, y]: &[f32; 2]| {
            let apart = |[ox, oy, ow]: &[f32; 3]| {
                (x - ox).abs() >= (w + ow) / 2.0 + 2.0 || (y - oy).abs() >= 17.0
            };
            written.iter().all(apart)
        };
        let [x, y] = match back {
            true => [a[0] + 6.0 + w / 2.0, a[1]],
            false => {
                let tries = [0.5, 0.35, 0.65, 0.22, 0.78, 0.12, 0.88].map(along);
                tries.iter().copied().find(clear).unwrap_or(tries[0])
            }
        };
        written.push([x, y, w]);
        let answer = kit::caption(said, 10.5, 600.0, INK.alpha(0.75))
            .truncate()
            .help_when_truncated(said);
        let answer = row()
            .key(key)
            .size(w, 16.0)
            .px((w / 4.0).min(6.0))
            .center()
            .radius(8.0)
            .fill(WHITE)
            .border(1.0, LINE)
            .child(answer);
        answers.push(answer.absolute(x - w / 2.0, y - 8.0));
    }
    let arrows = canvas(lines)
        .key("graph-arrows")
        .size(span + room, tall)
        .absolute(0.0, 0.0)
        .inert();
    col()
        .key("graph")
        .size(span + room, tall)
        .mt(8.0)
        .child(arrows)
        .children(boxes)
        .children(answers)
}

/// The artifact as a graph. Under the diagram it lists what no arrow joins to anything, with
/// the reason, and the links the diagram cannot draw.
fn graph(page: &Page, graph: &output::Graph, mut sheet: El) -> El {
    if graph.boxes.is_empty() && graph.apart.is_empty() && graph.loose.is_empty() {
        return sheet.child(nothing("graph-empty"));
    }
    if !graph.boxes.is_empty() {
        sheet = sheet.child(diagram(page, graph));
    }
    // A box cannot grow, so what a picked box rests on is read under the diagram.
    let boxes = graph.boxes.iter();
    let mut picked = boxes.filter(|boxed| page.picked == Some(boxed.node.id.as_str()));
    if let Some(boxed) = picked.next() {
        sheet = sheet.child(node(page, 0, boxed.node, None).mt(8.0));
    }
    // A link from a node that is listed here is said in its entry.
    let loose = graph.loose.iter();
    let loose: Vec<_> = loose
        .filter(|link| !graph.apart.iter().any(|node| node.id == link.from))
        .collect();
    if graph.apart.is_empty() && loose.is_empty() {
        return sheet;
    }
    sheet = sheet.child(heading("NOT IN THE DIAGRAM"));
    let why = format!("No “{}” joins it to anything here", words(graph.link));
    for each in &graph.apart {
        let entry = node(page, 0, each, Some(&why));
        sheet = sheet.child(col().key(format!("apart-{}", each.id)).child(entry));
    }
    for link in loose {
        sheet = sheet.child(unjoined(page, link));
    }
    sheet
}

/// The ways there are to read the artifact, and the way to take the one that is showing
/// away as a file.
fn outputs(expert: &Expert, shown: usize, view: &View) -> El {
    let name = expert.noun();
    // The way to save stands with the views, wherever the page ends: what it saves is the
    // one of them that is showing.
    let mut bar = row().key("outputs").center_y().gap(10.0).mt(10.0).pl(8.0);
    if expert.views.len() > 1 {
        let mut tabs = row()
            .role("tablist")
            .label(format!("How the {name} is read"))
            .focus_group()
            .center_y()
            .gap(2.0)
            .padding(3.0)
            .radius(20.0)
            .fill(kit::tint(INK, 0.07));
        for (index, each) in expert.views.iter().enumerate() {
            let key = format!("output-{index}");
            let show = move |s: &mut State| s.show_output(index);
            tabs = tabs.child(
                kit::segment(each.name, &key, index == shown, show)
                    .role("tab")
                    .focus_selected(index == shown),
            );
        }
        bar = bar.child(tabs);
    }
    let format = Format::of(&view.family);
    let help = match format {
        Format::Markdown => format!("Saves the whole {name} as a Markdown file"),
        Format::Csv => "Saves what is listed here as a CSV file, which a spreadsheet opens".into(),
    };
    let title = format!("Save {}", format.name());
    let save = kit::tool(Some(Icon::Save), &title, "export-artifact", |_| {})
        .on_press_tx(State::choose_artifact_file)
        .help(help);
    bar.child(save)
}

/// That the conversation has moved on since an artifact was built, by how much, and the way
/// to bring it up to date.
fn behind(s: &State, expert: &'static Expert, artifact: &Artifact) -> El {
    let name = expert.noun();
    let unread = expert::said(&s.projection.session);
    let says = match unread.range(artifact.seen..).count() {
        0 => format!("Some of this {name} rests on words that were since removed."),
        1 => format!("1 thing was said since this {name} was built."),
        n => format!("{n} things were said since this {name} was built."),
    };
    let mut notice = row()
        .key("artifact-behind")
        .center_y()
        .gap(8.0)
        .ml(8.0)
        .mt(8.0)
        .pl(14.0)
        .pr(4.0)
        .min_h(40.0)
        .max_w(MEASURE)
        .radius(20.0)
        .fill(kit::tint(GOLD, 0.13))
        .child(kit::dot(GOLD))
        .child(label(says, 12.5, INK).grow(1.0).min_w(0.0).wrap_anywhere());
    if let Some(update) = ask(s, expert) {
        notice = notice.child(update);
    }
    notice
}

/// Everything there is to read of one expert's artifact.
fn sheet(s: &State, expert: &'static Expert) -> El {
    let name = expert.noun();
    let mut sheet = col()
        .gap(2.0)
        .child(kit::eyebrow(expert.name.to_uppercase(), GREEN).pl(12.0));
    // Another expert's build is no business of this page.
    let working = s.desk.works(expert);
    let Some(artifact) = s.artifact(expert) else {
        if !working && s.desk.failure(expert).is_empty() {
            let none = format!("No {name} has been built yet.");
            sheet = sheet.child(reading(none, 13.5, MUTED).key("artifact-none").pl(12.0));
        }
        return status(s, expert, sheet);
    };
    let title = match artifact.title.is_empty() {
        true => expert.name,
        false => artifact.title.as_str(),
    };
    sheet = sheet.child(reading(title, 21.0, INK).key("artifact-title").pl(12.0));
    let mut summary = vec![count(artifact.nodes.len(), "item")];
    if !artifact.questions.is_empty() {
        summary.push(count(artifact.questions.len(), "open question"));
    }
    match &artifact.agreed {
        Some(agreed) if agreed.stands() => summary.push("agreed".into()),
        Some(_) => summary.push("agreed, and changed since".into()),
        None => {}
    }
    let spent = s.desk.spent(expert);
    if !spent.is_empty() {
        summary.push(spent.to_owned());
    }
    sheet = sheet.child(
        reading(summary.join(" · "), 11.5, MUTED)
            .key("artifact-summary")
            .pl(12.0)
            .mt(2.0),
    );
    if !working && expert::stale(artifact, &s.projection.session) {
        sheet = sheet.child(behind(s, expert, artifact));
    }
    sheet = status(s, expert, sheet);
    // The page as it was last laid out. Before it has been, a column to read in.
    let width = rune::memo::layout_size("artifact-page").map_or(MEASURE, |size| size[0] - 8.0);
    let (review, listed) = review::review(s, expert, artifact);
    let mut review = Some(review);
    if artifact.nodes.is_empty() {
        return sheet.children(review);
    }
    let widest = expert.kinds.iter().map(|kind| kind.name.chars().count());
    let shown = showing(s, expert);
    // A page is wider than it is tall, so an open review stands beside what it is about,
    // where the page has a column to spare. Put away, or on a narrow page, it is over what
    // is read and under the ways to read it: one line until it is asked for.
    let beside = listed && roomy();
    let column =
        |(_, view): &(usize, &View)| matches!(view.family, Family::Outline | Family::Document);
    let width = match (beside, shown.as_ref().is_none_or(column)) {
        (false, _) => width,
        (true, true) => MEASURE,
        (true, false) => width - ASIDE - 2.0 * GUTTER,
    };
    let (mut sheet, whole) = match beside {
        true => (col().gap(2.0).w(width + 8.0), Some(sheet)),
        false => (sheet, None),
    };
    let page = Page {
        expert,
        artifact,
        said: expert::said(&s.projection.session),
        projection: &s.projection,
        library: s.library.as_deref(),
        picked: s.desk.picked.as_deref(),
        mark: widest.max().unwrap_or(0) as f32 * 7.0,
        width,
    };
    let Some((shown, view)) = shown else {
        // An expert that names no view is still read, as the outline of what it built.
        let named = heading(&expert.name.to_uppercase());
        if whole.is_none() {
            sheet = sheet.children(review.take());
        }
        return aside(whole, outline(&page, sheet.child(named)), review);
    };
    sheet = sheet.child(outputs(expert, shown, view));
    if whole.is_none() {
        sheet = sheet.children(review.take());
    }
    let read = match view.family {
        Family::Outline => {
            let named = heading(&view.name.to_uppercase());
            outline(&page, sheet.child(named))
        }
        Family::Table { rows, columns } => {
            table(&page, &output::table(artifact, rows, columns), sheet)
        }
        Family::Timeline {
            rows,
            start,
            end,
            arrows,
        } => {
            let dated = output::timeline(artifact, rows, start, end, arrows);
            timeline(&page, &dated, sheet)
        }
        Family::Graph { boxes, arrows } => {
            graph(&page, &output::graph(artifact, boxes, arrows), sheet)
        }
        Family::Board { cells } => board::board(&page, &output::board(artifact, cells), sheet),
        Family::Lanes { lanes, cards } => {
            board::lanes(&page, &output::lanes(artifact, lanes, cards), cards, sheet)
        }
        Family::Fishbone {
            head,
            bones,
            causes,
        } => {
            let fish = output::fishbone(artifact, head, bones, causes);
            board::fishbone(&page, &fish, sheet)
        }
        Family::Matrix {
            rows,
            columns,
            cards,
            places,
            arrows,
            load,
        } => {
            let matrix = output::matrix(artifact, [rows, columns, cards], places, arrows);
            board::matrix(&page, &matrix, load, sheet)
        }
        Family::Document => board::document(&page, sheet),
    };
    aside(whole, read, review)
}

/// What is read, with the review beside it where the page had the room to spare.
fn aside(whole: Option<El>, read: El, review: Option<El>) -> El {
    let (Some(whole), Some(review)) = (whole, review) else {
        return read;
    };
    let both = row().items_start().gap(GUTTER).child(read);
    whole.child(both.child(review.w(ASIDE).ml(0.0)))
}

/// The artifact, in the place the map has on screen.
pub(super) fn view(s: &State) -> El {
    let Some(expert) = s.reading_artifact() else {
        return el();
    };
    let sheet = sheet(s, expert)
        .key("artifact-page")
        .grow(1.0)
        .min_h(0.0)
        // What is read lines up under the title of the first tab.
        .px(4.0)
        .pb(24.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    // The tabs stand where they float over the map, and the page scrolls beneath them.
    let mut bar = row().center_y().gap(6.0).min_h(40.0);
    if let Some(tabs) = switcher(s) {
        bar = bar.child(tabs);
    }
    bar = bar.child(el().grow(1.0));
    // An update is asked for where the page says it is behind; a first build, here.
    if let Some(ask) = ask(s, expert).filter(|_| s.artifact(expert).is_none()) {
        bar = bar.child(ask);
    }
    // The stage keeps to the room it is given, as the map does. Every view takes its width from
    // the page, so what was drawn for a wider page must not hold this one open.
    kit::stage(col().key("artifact"))
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .padding(INSET)
        .gap(10.0)
        .child(bar)
        .child(sheet)
}
