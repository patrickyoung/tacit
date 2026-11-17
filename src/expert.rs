//! Experts turn the conversation into artifacts: a plan, a process, a document. An expert is
//! a definition ([`Expert`]), not an agent: the vocabulary of what it makes, its method in
//! words, its checks, and the views that draw the result. One loop ([`turn`]) works for all
//! of them: brief → model → edits → checks → corrections.
//!
//! A method's rules live here and hold in a live turn only. `crate::artifact` checks
//! structure, also at replay; what a kind means is checked when an expert proposes an edit
//! and never again, so a vocabulary can change without breaking a saved session.
//!
//! Models propose, code decides: an edit lands if the structure takes it and the method
//! permits it, and a refused one goes back to the expert with the reason.
//!
//! The user outranks the method. A turn made on their instruction may change anything, and
//! what it sets is kept: an expert's own turns then leave those parts as they are.
use crate::artifact::{self, Artifact, Link, Node, Op};
use crate::model::Session;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub mod architect;
pub mod brief;
pub mod canvas;
pub mod cause;
pub mod critic;
pub mod day;
pub mod decision;
pub mod increment;
pub mod map;
pub mod minutes;
pub mod okrs;
pub mod planner;
pub mod prfaq;
pub mod process;
pub mod prompt;
pub mod retro;
pub mod risks;
pub mod roadmap;
pub mod swot;
pub mod turn;
pub mod wire;
pub mod worker;
pub mod writer;

pub use day::Calendar;
pub use turn::{Job, Part, Progress, build};

/// How one kind of artifact is made and drawn. A value, compiled in.
pub struct Expert {
    /// Names the expert in the journal: `planner`.
    pub id: &'static str,
    /// Names what it makes in the session: `plan`.
    pub artifact: &'static str,
    /// What the app calls that: `Plan`.
    pub name: &'static str,
    /// What it is for, in a line for whoever chooses what to make.
    pub says: &'static str,
    /// The version of this definition, journaled with every build for the record.
    pub method: u32,
    pub kinds: &'static [Kind],
    pub links: &'static [LinkKind],
    /// The method in words: what the expert listens for and how it works. The vocabulary,
    /// the listening rules and the answer format are added to it (`prompt::system`).
    pub builder: &'static str,
    /// The method's own rule for building on the user's notes, in a sentence for the expert.
    /// A note gives every expert the shape of the work (`prompt::system`); what of the
    /// vocabulary a note may fill in, and what only the speakers can say, differs.
    pub grounding: &'static str,
    /// What the method finds wanting in an artifact, said as data.
    pub rules: &'static [Rule],
    /// What it finds wanting that a rule cannot say. Its findings follow the rules'.
    pub checks: fn(&Artifact, &Session) -> Vec<Finding>,
    /// Who signs the artifact off where the method has them say how sure they are: a kind,
    /// and the attribute each holds that in as a whole number. It is kept with the agreement.
    pub signs: Option<(&'static str, &'static str)>,
    /// Its outputs: a layout family, and what of the vocabulary fills it.
    pub views: &'static [View],
    /// What it shows of itself where no model is asked.
    pub demo: Demo,
}
/// What an expert shows of itself with no model asked: a made-up talk and what it made of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Demo {
    /// The scene's name on the command line: `roadmap`.
    pub scene: &'static str,
    /// `{"title", "talk": [[words, concept]], "ops": […], "note", "spent"}`, as JSON. It may
    /// also name the `view` it is read in and the node that is `picked` ([`Made`]).
    pub made: &'static str,
}
/// A demo as its JSON holds it. The talk follows the conversation every scene starts from, so
/// its first line is thought 14, and an edit cites the lines by those numbers.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Made {
    /// What the talk turned to: the topic its lines are set aside under.
    pub title: String,
    /// What was said, a thought to a line.
    pub talk: Vec<Line>,
    /// What the expert made of it, as the edits of one turn.
    pub ops: Vec<Op>,
    /// What the expert says it did.
    pub note: String,
    /// What it says that cost: "1 model call and 2710 tokens, $0.0059".
    pub spent: String,
    /// The output it is read in, by name, where that is not the expert's first.
    #[serde(default)]
    pub view: Option<String>,
    /// The node whose words are shown.
    #[serde(default)]
    pub picked: Option<String>,
}
/// One line of a demo's talk, as `[words, concept]`: what was said and what the map calls it.
/// A third names the branch of the map it lies on, where it is of the map's own subject.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub words: String,
    pub concept: String,
    #[serde(default)]
    pub branch: Option<String>,
}
impl Demo {
    /// The demo as data, or why its JSON does not read as one.
    pub fn read(&self) -> Result<Made, String> {
        serde_json::from_str(self.made).map_err(|error| error.to_string())
    }
}
/// Something the method finds wanting, as data: what every node of some kinds must have, or
/// how many of them there may be. What that cannot say is a function (`Expert::checks`).
pub struct Rule {
    /// What kind of trouble: `no_owner`.
    pub strain: &'static str,
    /// The kinds it is held to.
    pub kinds: &'static [&'static str],
    pub wants: Wants,
    /// Whether a question lets it pass: one about the node or, where the rule wants at least
    /// one node (`Wants::Any`), any question at all. A question is the expert asking for what
    /// lacks, so it never excuses too many (`Wants::One`, `Wants::Most`).
    pub asked: bool,
    /// What it says of the nodes it names, or of the artifact where it names none.
    pub says: &'static str,
    pub advice: &'static str,
    /// The nodes it is held to, where that is not all of its kinds: each pair names an
    /// attribute and the values that put a node under the rule. A node must meet every pair.
    pub only: &'static [(&'static str, &'static [&'static str])],
}
impl Rule {
    /// What a rule starts from: it is held to every node of its kinds. A rule says its strain,
    /// its kinds, what it wants and its two sentences, and ends with `..Rule::BASE`.
    pub const BASE: Rule = Rule {
        strain: "",
        kinds: &[],
        wants: Wants::Any,
        asked: false,
        says: "",
        advice: "",
        only: &[],
    };
}
/// What a rule holds its kinds to. Where it counts, `usize::MAX` is no upper bound, and a
/// definition that would say "too few" and "too many" in different words writes two rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wants {
    /// Each holds this attribute.
    Attr(&'static str),
    /// Each sits under something.
    Parent,
    /// Each has at least this many nodes straight under it.
    Holds(usize),
    /// A link of this kind runs from each.
    From(&'static str),
    /// A link of this kind runs to each.
    To(&'static str),
    /// There is at least one, in an artifact that holds anything.
    Any,
    /// There is no more than one.
    One,
    /// There are no more than this many.
    Most(usize),
    /// Each has text under it.
    Body,
    /// Each has, straight under it, between `least` and `most` nodes of the kinds in `of`:
    /// of any kind, where it names none.
    Under {
        of: &'static [&'static str],
        least: usize,
        most: usize,
    },
    /// Between `least` and `most` links of the kinds in `links` run from each, or to each.
    Ties {
        links: &'static [&'static str],
        to: bool,
        least: usize,
        most: usize,
    },
}
/// A kind of node.
pub struct Kind {
    pub name: &'static str,
    /// What it is, in a sentence for the expert.
    pub says: &'static str,
    /// The kinds it may sit under.
    pub under: &'static [&'static str],
    /// Whether it may sit at the top of the tree.
    pub top: bool,
    pub attrs: &'static [Attr],
    /// Whether it must rest on something said. A grouping of the expert's own need not.
    pub cites: bool,
}
pub struct Attr {
    pub name: &'static str,
    /// What it holds, in a few words for the expert.
    pub says: &'static str,
    pub reads: Reads,
}
/// How an attribute's value reads. Values are text in the journal; this is what a live turn
/// holds them to, so that a view can place most of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reads {
    Text,
    /// A real calendar day: `2026-12-04`.
    Day,
    /// `low`, `medium` or `high`.
    Level,
    /// A number and a unit: `3 days`, `2-3 weeks`.
    Span,
    /// A whole number: `8`.
    Count,
    /// One of the words it names: `owned`.
    One(&'static [&'static str]),
}
/// A kind of link.
pub struct LinkKind {
    pub name: &'static str,
    /// What it means and which way it runs, in a sentence for the expert.
    pub says: &'static str,
    /// The kinds it may run from, and to.
    pub from: &'static [&'static str],
    pub to: &'static [&'static str],
    /// Whether following it may lead back to where it began.
    pub loops: bool,
}
/// One output of an expert: view code is written once for each family, and a definition
/// only says what fills it.
pub struct View {
    pub name: &'static str,
    pub family: Family,
}
pub enum Family {
    /// The tree, indented.
    Outline,
    /// Nodes of the kinds in `rows`, an attribute to a column.
    Table {
        rows: &'static [&'static str],
        columns: &'static [&'static str],
    },
    /// Nodes of the kinds in `rows` on a time axis, from the day in one attribute to the day
    /// in another, with the links of one kind as arrows. Such a link runs from the node that
    /// waits to the one it waits for.
    Timeline {
        rows: &'static [&'static str],
        start: &'static str,
        end: &'static str,
        arrows: &'static str,
    },
    /// Nodes of the kinds in `boxes` as boxes, with the links of one kind as arrows. Such a
    /// link runs from a node to what follows it.
    Graph {
        boxes: &'static [&'static str],
        arrows: &'static str,
    },
    /// Nodes as cards in the named cells of a grid: a cell holds the nodes of its kinds.
    Board { cells: &'static [Cell] },
    /// A lane for each node of the kinds in `lanes`, and in it what sits under that node of
    /// the kinds in `cards`, as cards.
    Lanes {
        lanes: &'static [&'static str],
        cards: &'static [&'static str],
    },
    /// A fishbone: the node of the kind `head` is what is explained, each node of the kind
    /// `bones` is a bone off the spine, and what sits under one of the kind `causes` lies
    /// along it.
    Fishbone {
        head: &'static str,
        bones: &'static str,
        causes: &'static str,
    },
    /// A matrix: a line across for each row and a line down for each column, as its grid
    /// finds them, and each card where its row and its column meet.
    Matrix(Grid),
    /// The tree as a document: a node is a heading, with its text under it.
    Document,
    /// A grid of links: a row for each node of the kinds in `rows`, a column for each node of
    /// the kinds in `columns`, and in a cell a mark for each kind of link in `marks` that runs
    /// from the row's node to the column's, written as its letter: `(link, letter)`.
    Cross {
        rows: &'static [&'static str],
        columns: &'static [&'static str],
        marks: &'static [(&'static str, &'static str)],
    },
}
/// How a card finds its line on one side of a matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// The nearest node above the card that is of these kinds: a line for each such node.
    Above(&'static [&'static str]),
    /// The node of these kinds that a link of this kind leads the card to: the last, of several.
    /// A line for each node of those kinds.
    Led {
        by: &'static str,
        to: &'static [&'static str],
    },
    /// The card's own kind: a line for each kind of card, in the order the grid names them.
    Kind,
    /// What one attribute of the card holds: a line for each word it may hold, in their
    /// order, or the other way about where `down`.
    Holds { attr: &'static str, down: bool },
}
/// What fills a matrix: how a card finds its row and its column, the kinds of its cards, the
/// links drawn between cards, what a cell adds up, and what heads a run of columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub rows: Axis,
    pub columns: Axis,
    pub cards: &'static [&'static str],
    /// The links drawn between cards. Such a link runs from the card that waits to the one
    /// it waits for.
    pub arrows: Option<&'static str>,
    /// Where it names one, each cell says what one attribute of its cards comes to, against
    /// what another attribute of its row allows: both are whole numbers. Its rows are nodes.
    pub load: Option<(&'static str, &'static str)>,
    /// Where the columns are nodes, the kinds whose nodes head a run of them: a column's group
    /// is the nearest node above it of these kinds.
    pub groups: &'static [&'static str],
}
impl Grid {
    /// What a grid starts from: one says what it has, and `..Grid::BASE` says the rest.
    pub const BASE: Grid = Grid {
        rows: Axis::Kind,
        columns: Axis::Kind,
        cards: &[],
        arrows: None,
        load: None,
        groups: &[],
    };
}
impl Axis {
    /// What its lines are of, as a heading names them: the kinds of their nodes, the
    /// attribute, or the kind of a card.
    pub fn names(&self) -> &[&'static str] {
        match self {
            Self::Above(kinds) | Self::Led { to: kinds, .. } => kinds,
            Self::Kind => &["kind"],
            Self::Holds { attr, .. } => std::slice::from_ref(attr),
        }
    }
}
/// One cell of a board: what it is called, the kinds it holds, and where it lies on the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub title: &'static str,
    pub kinds: &'static [&'static str],
    /// Its column and row, counted from 0.
    pub at: (u8, u8),
    /// How many columns and rows it takes.
    pub size: (u8, u8),
}

/// Something the method finds wanting, said to the expert in its brief.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    /// What kind of trouble: `no_owner`.
    pub strain: &'static str,
    /// The nodes it is about.
    pub nodes: Vec<String>,
    pub fact: String,
    pub advice: &'static str,
}
impl Finding {
    pub fn note(&self) -> String {
        format!("{} {}", self.fact, self.advice)
    }
}
/// One finding about every node a check names, and none when it names none.
fn finding(
    strain: &'static str,
    nodes: Vec<String>,
    says: &str,
    advice: &'static str,
) -> Option<Finding> {
    let fact = format!("{says}: {}.", nodes.join(", "));
    (!nodes.is_empty()).then_some(Finding {
        strain,
        nodes,
        fact,
        advice,
    })
}
/// The nodes of one kind, for a check.
fn of<'a>(artifact: &'a Artifact, kind: &'static str) -> impl Iterator<Item = &'a Node> + 'a {
    artifact.nodes.iter().filter(move |node| node.kind == kind)
}
/// Whether a question asks about this node. That is read from what the question is about,
/// never from its words: the talk may be in any language.
fn asked(artifact: &Artifact, node: &Node) -> bool {
    let questions = &artifact.questions;
    questions
        .iter()
        .any(|question| question.about.contains(&node.id))
}
/// A finding about the whole artifact, where a check finds something missing from it.
fn lacking(strain: &'static str, lacks: bool, says: &str, advice: &'static str) -> Option<Finding> {
    lacks.then(|| Finding {
        strain,
        nodes: vec![],
        fact: format!("{says}."),
        advice,
    })
}
/// The nodes a check names, as a finding names them.
fn ids<'a>(nodes: impl Iterator<Item = &'a Node>) -> Vec<String> {
    nodes.map(|node| node.id.clone()).collect()
}
/// The cards of a matrix that lie in a column before what they wait for, where no question
/// asks about either of the two.
fn ahead(artifact: &Artifact, board: &crate::output::Matrix) -> Vec<String> {
    let open = |node: &Node| !asked(artifact, node);
    let mut early: Vec<String> = vec![];
    for thread in board.threads.iter().filter(|thread| thread.early) {
        if open(thread.to) && open(thread.from) && !early.contains(&thread.to.id) {
            early.push(thread.to.id.clone());
        }
    }
    early
}
/// The checks of a definition whose rules say all of it.
fn none(_artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    vec![]
}
impl Rule {
    /// What the rule finds wanting in an artifact.
    fn find(&self, artifact: &Artifact) -> Option<Finding> {
        // A rule for some values of an attribute passes every node that holds another.
        let meant = |node: &Node| {
            let holds = |(attr, values): &(&str, &[&str])| {
                let held = node.attrs.get(*attr);
                held.is_some_and(|value| values.contains(&value.as_str()))
            };
            self.only.iter().all(holds)
        };
        let held = |node: &&Node| self.kinds.contains(&node.kind.as_str()) && meant(node);
        let held = || artifact.nodes.iter().filter(held);
        let under = |node: &Node, of: &[&str]| {
            let counted = |child: &&Node| of.is_empty() || of.contains(&child.kind.as_str());
            artifact.children(Some(&node.id)).filter(counted).count()
        };
        let tied = |node: &Node, links: &[&str], to: bool| {
            let end = |link: &Link| if to { &link.to } else { &link.from } == &node.id;
            let named = |link: &&Link| links.contains(&link.kind.as_str()) && end(link);
            artifact.links.iter().filter(named).count()
        };
        let linked = |kind: &str, node: &Node, to: bool| {
            let mut links = artifact.links.iter().filter(|link| link.kind == kind);
            links.any(|link| *if to { &link.to } else { &link.from } == node.id)
        };
        let has = |node: &Node| match self.wants {
            Wants::Attr(name) => node.attrs.contains_key(name),
            Wants::Parent => node.parent.is_some(),
            Wants::Holds(least) => artifact.children(Some(&node.id)).count() >= least,
            Wants::From(kind) => linked(kind, node, false),
            Wants::To(kind) => linked(kind, node, true),
            Wants::Body => !node.body.trim().is_empty(),
            Wants::Under { of, least, most } => (least..=most).contains(&under(node, of)),
            Wants::Ties {
                links,
                to,
                least,
                most,
            } => (least..=most).contains(&tied(node, links, to)),
            Wants::Any | Wants::One | Wants::Most(_) => true,
        };
        match self.wants {
            Wants::Any => {
                let quiet = self.asked && !artifact.questions.is_empty();
                let lacks = !artifact.nodes.is_empty() && held().next().is_none() && !quiet;
                lacking(self.strain, lacks, self.says, self.advice)
            }
            Wants::One => finding(self.strain, ids(held().skip(1)), self.says, self.advice),
            Wants::Most(most) => {
                finding(self.strain, ids(held().skip(most)), self.says, self.advice)
            }
            _ => {
                let passed = |node: &Node| self.asked && asked(artifact, node);
                let short = held().filter(|node| !has(node) && !passed(node));
                finding(self.strain, ids(short), self.says, self.advice)
            }
        }
    }
}

/// A whole number as an attribute holds it: digits and nothing else.
pub fn count(value: &str) -> Option<u32> {
    let digits = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
    digits.then(|| value.parse().ok()).flatten()
}

/// Every expert there is.
pub static ALL: &[&Expert] = &[
    &planner::PLANNER,
    &increment::INCREMENT,
    &okrs::OKRS,
    &roadmap::ROADMAP,
    &process::DESIGNER,
    &minutes::MINUTES,
    &decision::DECISION,
    &swot::SWOT,
    &canvas::CANVAS,
    &retro::RETRO,
    &cause::CAUSE,
    &architect::ARCHITECT,
    &writer::WRITER,
    &prfaq::PRFAQ,
    &risks::RISKS,
];
pub fn find(id: &str) -> Option<&'static Expert> {
    ALL.iter().copied().find(|expert| expert.id == id)
}
/// The expert that keeps the artifact of this name.
pub fn keeper(artifact: &str) -> Option<&'static Expert> {
    ALL.iter()
        .copied()
        .find(|expert| expert.artifact == artifact)
}

/// "a task", "an owner".
fn a(word: &str) -> String {
    let an = word.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {word}", if an { "an" } else { "a" })
}
/// "A task", where a sentence begins with it.
fn one(word: &str) -> String {
    let an = word.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {word}", if an { "An" } else { "A" })
}
fn join(words: Vec<String>, last: &str) -> String {
    match words.split_last() {
        None => String::new(),
        Some((only, [])) => only.clone(),
        Some((end, rest)) => format!("{} {last} {end}", rest.join(", ")),
    }
}
/// "a goal, a phase or a task".
fn either(words: &[&str]) -> String {
    join(words.iter().map(|word| a(word)).collect(), "or")
}
/// "goal, phase and task".
fn all<'a>(words: impl Iterator<Item = &'a str>) -> String {
    join(words.map(str::to_owned).collect(), "and")
}

impl Reads {
    /// How such a value is written, for the expert.
    pub fn form(self) -> String {
        match self {
            Self::Text => "text".into(),
            Self::Day => "a day, written year-month-day as 2025-01-31".into(),
            Self::Level => "low, medium or high".into(),
            Self::Span => "a number and a unit, as 3 days or 2-3 weeks".into(),
            Self::Count => "a whole number, as 8".into(),
            Self::One(words) => join(words.iter().map(|word| (*word).to_owned()).collect(), "or"),
        }
    }
    /// The few words such a value may be, in their order: none, where it may be any.
    pub fn words(self) -> &'static [&'static str] {
        match self {
            Self::Level => &["low", "medium", "high"],
            Self::One(words) => words,
            _ => &[],
        }
    }
    pub fn reads(self, value: &str) -> bool {
        match self {
            Self::Text => true,
            Self::Day => day::of(value).is_some(),
            Self::Level => matches!(value, "low" | "medium" | "high"),
            Self::Span => day::span(value),
            Self::Count => count(value).is_some(),
            Self::One(words) => words.contains(&value),
        }
    }
}
impl Kind {
    /// Where it sits, in words: "at the top, or under a goal or a phase".
    fn place(&self) -> String {
        match (self.top, self.under) {
            (true, []) => "at the top".into(),
            (true, under) => format!("at the top, or under {}", either(under)),
            (false, under) => format!("under {}", either(under)),
        }
    }
    pub fn attr(&self, name: &str) -> Option<&Attr> {
        self.attrs.iter().find(|attr| attr.name == name)
    }
    /// Whether a node of this kind may hold this value under this name.
    fn holds(&self, name: &str, value: &str) -> Result<(), String> {
        let Some(attr) = self.attr(name) else {
            let has = match self.attrs {
                [] => "no attributes".to_owned(),
                attrs => all(attrs.iter().map(|attr| attr.name)),
            };
            return Err(format!(
                "{} has no attribute {name}: it has {has}. Leave {name} out, or clear it with an empty value",
                one(self.name)
            ));
        };
        if !attr.reads.reads(value) {
            return Err(format!(
                "{name} is {}, and {value:?} is not. When nothing said fixes one, leave it out and keep the words in the text",
                attr.reads.form()
            ));
        }
        Ok(())
    }
}
impl Expert {
    /// What a definition starts from: one says what it has, and `..Expert::BASE` says the
    /// rest. A part every expert needs is empty here, and `check` refuses it empty.
    pub const BASE: Expert = Expert {
        id: "",
        artifact: "",
        name: "",
        says: "",
        method: 1,
        kinds: &[],
        links: &[],
        builder: "",
        grounding: "",
        rules: &[],
        checks: none,
        signs: None,
        views: &[],
        demo: Demo {
            scene: "",
            made: "",
        },
    };
    /// "The planner", as its errors name it.
    pub fn who(&self) -> String {
        format!("The {}", self.id.replace('-', " "))
    }
    /// What it builds, as a sentence names it: "plan", "lean canvas", and "SWOT" and "PI plan",
    /// where a word spelled in capitals stays so wherever it stands.
    pub fn noun(&self) -> String {
        let word = |word: &str| match word.chars().any(char::is_lowercase) {
            true => word.to_lowercase(),
            false => word.to_owned(),
        };
        let words: Vec<String> = self.name.split(' ').map(word).collect();
        words.join(" ")
    }
    pub fn kind(&self, name: &str) -> Option<&Kind> {
        self.kinds.iter().find(|kind| kind.name == name)
    }
    fn known(&self, name: &str) -> Result<&Kind, String> {
        self.kind(name).ok_or_else(|| {
            let kinds = all(self.kinds.iter().map(|kind| kind.name));
            format!("There is no kind {name}; the kinds are {kinds}")
        })
    }
    /// Whether a node is of a kind there is, and sits where that kind may.
    fn sits<'a>(&'a self, artifact: &Artifact, node: &Node) -> Result<&'a Kind, String> {
        let kind = self.known(&node.kind)?;
        let parent = node.parent.as_deref().and_then(|id| artifact.node(id));
        match parent {
            None if kind.top => Ok(kind),
            None => Err(format!(
                "{} sits {}, not at the top",
                one(kind.name),
                kind.place()
            )),
            Some(parent) if kind.under.contains(&parent.kind.as_str()) => Ok(kind),
            Some(parent) => Err(format!(
                "{} cannot sit under {} ({}); it sits {}",
                one(kind.name),
                a(&parent.kind),
                parent.id,
                kind.place()
            )),
        }
    }
    /// Whether a link is of a kind there is, between kinds it may join, and closes no loop it
    /// may not.
    fn joins(&self, artifact: &Artifact, link: &Link) -> Result<(), String> {
        let Some(kind) = self.links.iter().find(|kind| kind.name == link.kind) else {
            let links = all(self.links.iter().map(|kind| kind.name));
            return Err(match self.links {
                [] => format!("{} has no links", one(&self.noun())),
                _ => format!("There is no link {}; the links are {links}", link.kind),
            });
        };
        for (end, id, may) in [("from", &link.from, kind.from), ("to", &link.to, kind.to)] {
            let Some(node) = artifact.node(id) else {
                continue;
            };
            if !may.contains(&node.kind.as_str()) {
                return Err(format!(
                    "{} runs {end} {}, and {id} is {}",
                    kind.name,
                    either(may),
                    a(&node.kind)
                ));
            }
        }
        if !kind.loops && leads(artifact, kind.name, &link.to, &link.from) {
            return Err(format!(
                "{} already leads to {} by {}, so this link would close a loop",
                link.to, link.from, kind.name
            ));
        }
        Ok(())
    }
    /// Whether its demo is one it would have made: a talk, and edits of which it refuses none.
    /// What an edit cites is taken as said: which thoughts a scene holds is the scene's to
    /// know, and a test of the window holds every demo to its talk.
    fn shows(&self) -> Result<(), String> {
        let id = self.id;
        if self.demo.scene.is_empty() || self.demo.made.trim().is_empty() {
            return Err(format!("The expert {id} has no demo"));
        }
        artifact::slug("Scene", self.demo.scene)?;
        let made = self.demo.read();
        let made =
            made.map_err(|error| format!("The demo of the expert {id} is not one: {error}"))?;
        let said = [
            ("title", &made.title),
            ("note", &made.note),
            ("line of what it spent", &made.spent),
        ];
        if let Some((part, _)) = said.iter().find(|(_, text)| text.trim().is_empty()) {
            return Err(format!("The demo of the expert {id} has no {part}"));
        }
        let unsaid = |line: &Line| line.words.trim().is_empty() || line.concept.trim().is_empty();
        if made.talk.is_empty() || made.talk.iter().any(unsaid) {
            return Err(format!(
                "The demo of the expert {id} has a talk with nothing said"
            ));
        }
        let cited: BTreeMap<u64, &str> = made
            .ops
            .iter()
            .flat_map(|op| match op {
                Op::Add(node) => node.cites.as_slice(),
                Op::Edit { cites, .. } => cites.as_deref().unwrap_or_default(),
                Op::Ask(question) => question.cites.as_slice(),
                _ => &[],
            })
            .map(|id| (*id, ""))
            .collect();
        let shown = Shown {
            said: &cited,
            upto: u64::MAX,
            user: false,
            notes: None,
        };
        let blank = Artifact {
            expert: id.into(),
            ..Default::default()
        };
        let outcome = apply(self, &blank, &made.ops, &shown);
        if let Some(refused) = outcome.rejected.first() {
            return Err(format!(
                "The expert {id} refuses an edit of its own demo: {}",
                refused.reason
            ));
        }
        if outcome.ops.len() != made.ops.len() {
            return Err(format!(
                "The demo of the expert {id} holds an edit that changes nothing"
            ));
        }
        if outcome.artifact.nodes.is_empty() {
            return Err(format!("The demo of the expert {id} makes nothing"));
        }
        if let Some(view) = &made.view
            && !self.views.iter().any(|each| each.name == view)
        {
            return Err(format!(
                "The demo of the expert {id} is read in {view}, which it has not"
            ));
        }
        if let Some(picked) = &made.picked
            && outcome.artifact.node(picked).is_none()
        {
            return Err(format!(
                "The demo of the expert {id} picks {picked}, which it does not make"
            ));
        }
        Ok(())
    }
    /// Whether a grid binds what this definition has: kinds and links it defines, a way for a
    /// card to find a line on each side, and what a cell adds up counted where it is held.
    fn lay(&self, view: &str, grid: &Grid) -> Result<(), String> {
        let Grid {
            rows,
            columns,
            cards,
            arrows,
            load,
            groups,
        } = grid;
        let mut kinds = cards.iter().chain(*groups);
        kinds.try_for_each(|name| self.known(name).map(|_| ()))?;
        let link = |name: &str| {
            let known = self.links.iter().any(|link| link.name == name);
            known
                .then_some(())
                .ok_or(format!("There is no link {name}"))
        };
        let among = |ends: &[&str], kinds: &[&str]| ends.iter().any(|end| kinds.contains(end));
        // A link of this kind runs from a card to a node of those kinds.
        let joins = |name: &str, to: &[&str]| {
            let mut named = self.links.iter().filter(|link| link.name == name);
            named.any(|link| among(link.from, cards) && among(link.to, to))
        };
        for (axis, side) in [(rows, "row"), (columns, "column")] {
            match axis {
                Axis::Above(kinds) => {
                    kinds
                        .iter()
                        .try_for_each(|name| self.known(name).map(|_| ()))?;
                }
                Axis::Led { by, to } => {
                    to.iter()
                        .try_for_each(|name| self.known(name).map(|_| ()))?;
                    link(by)?;
                    if !joins(by, to) {
                        return Err(format!("The link {by} leads no card to a {side}"));
                    }
                }
                Axis::Kind => {}
                Axis::Holds { attr, .. } => {
                    for card in *cards {
                        let held = self.known(card)?.attr(attr);
                        let Some(held) = held else {
                            return Err(format!("In {view}, {} holds no {attr}", a(card)));
                        };
                        // A line for each word it may hold: so it holds one of a few.
                        if held.reads.words().is_empty() {
                            return Err(format!(
                                "In {view}, {attr} is neither a level nor one of a few words"
                            ));
                        }
                    }
                }
            }
        }
        let nodes = matches!(columns, Axis::Above(_) | Axis::Led { .. });
        if !groups.is_empty() && !nodes {
            return Err(format!(
                "In {view}, columns that are not nodes are headed by nothing"
            ));
        }
        if (rows, columns) == (&Axis::Kind, &Axis::Kind) {
            return Err(format!(
                "In {view}, the rows and the columns are both kinds"
            ));
        }
        if let Some((sums, limit)) = load {
            // What a cell adds up, and what it is held against, are counted on nodes.
            let Axis::Above(heads) = rows else {
                return Err(format!(
                    "In {view}, a cell is held against a row that is not a node"
                ));
            };
            let counted = |kinds: &[&str], name: &str| {
                let held = |kind: &&Kind| kinds.contains(&kind.name);
                let mut attrs = self.kinds.iter().filter(held).flat_map(|kind| kind.attrs);
                attrs.any(|attr| attr.name == name && attr.reads == Reads::Count)
            };
            if !counted(cards, sums) {
                return Err(format!("No card holds {sums} as a whole number"));
            }
            if !counted(heads, limit) {
                return Err(format!("No row holds {limit} as a whole number"));
            }
        }
        if let Some(arrows) = arrows {
            link(arrows)?;
            if !joins(arrows, cards) {
                return Err(format!("The link {arrows} joins no two cards"));
            }
        }
        Ok(())
    }
    /// A definition is data, and this is its type check: every word it uses is one it
    /// defines, spelled as the journal spells words.
    pub fn check(&self) -> Result<(), String> {
        let word = |word: &str| {
            let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
            if word.is_empty() || word.len() > 40 || !word.bytes().all(plain) {
                return Err(format!("{word:?} is not one lowercase word"));
            }
            Ok(())
        };
        artifact::slug("Expert", self.id)?;
        artifact::slug("Artifact", self.artifact)?;
        // A definition that starts from the base says every part an expert is known by.
        let said = [
            ("name", self.name),
            ("line of what it is for", self.says),
            ("method", self.builder),
            ("rule for notes", self.grounding),
        ];
        if let Some((part, _)) = said.iter().find(|(_, text)| text.trim().is_empty()) {
            return Err(format!("The expert {} has no {part}", self.id));
        }
        let kind = |name: &str| self.known(name).map(|_| ());
        let attr = |name: &str| {
            let held = self.kinds.iter().any(|kind| kind.attr(name).is_some());
            held.then_some(())
                .ok_or(format!("No kind has the attribute {name}"))
        };
        let link = |name: &str| {
            let known = self.links.iter().any(|link| link.name == name);
            known
                .then_some(())
                .ok_or(format!("There is no link {name}"))
        };
        // An axis of days places by what reads as a day, in every kind that holds it.
        let day = |name: &str| {
            attr(name)?;
            let mut held = self.kinds.iter().filter_map(|kind| kind.attr(name));
            held.all(|attr| attr.reads == Reads::Day)
                .then_some(())
                .ok_or(format!("The attribute {name} does not read as a day"))
        };
        let mut named = BTreeSet::new();
        for each in self.kinds {
            word(each.name)?;
            if !named.insert(each.name) {
                return Err(format!("The kind {} is defined twice", each.name));
            }
            if !each.top && each.under.is_empty() {
                return Err(format!("The kind {} can sit nowhere", each.name));
            }
            each.under.iter().try_for_each(|name| kind(name))?;
            for attr in each.attrs {
                word(attr.name)?;
                // What the user decided is kept by name and told by name, a node's own parts
                // among its attributes, so a name means one thing.
                let own = |part: &&str| *part == attr.name || wording(part) == attr.name;
                if artifact::OWN.iter().any(own) {
                    return Err(format!(
                        "{} names a part of every node, so no attribute can",
                        attr.name
                    ));
                }
            }
        }
        for each in self.links {
            word(each.name)?;
            // A graph that names `parent` draws where nodes sit, so no link may be called so.
            if each.name == artifact::PARENT {
                return Err(format!(
                    "{} names a part of every node, so no link can",
                    each.name
                ));
            }
            let ends = each.from.iter().chain(each.to);
            ends.copied().try_for_each(kind)?;
        }
        for view in self.views {
            match &view.family {
                Family::Outline => {}
                Family::Table { rows, columns } => {
                    rows.iter().copied().try_for_each(kind)?;
                    columns.iter().copied().try_for_each(attr)?;
                }
                Family::Timeline {
                    rows,
                    start,
                    end,
                    arrows,
                } => {
                    rows.iter().copied().try_for_each(kind)?;
                    day(start)?;
                    day(end)?;
                    link(arrows)?;
                }
                Family::Graph { boxes, arrows } if *arrows == artifact::PARENT => {
                    boxes.iter().copied().try_for_each(kind)?;
                    // A tree leads each box from the nearest box it sits under, however far
                    // up: some box must be able to come to sit under another.
                    let reaches = |name: &str| {
                        let (mut at, mut seen) = (vec![name], BTreeSet::new());
                        while let Some(name) = at.pop() {
                            let Some(found) = self.kind(name).filter(|_| seen.insert(name)) else {
                                continue;
                            };
                            if found.under.iter().any(|under| boxes.contains(under)) {
                                return true;
                            }
                            at.extend(found.under);
                        }
                        false
                    };
                    if !boxes.iter().any(|name| reaches(name)) {
                        return Err(format!("In {}, no box can sit under another", view.name));
                    }
                }
                Family::Graph { boxes, arrows } => {
                    boxes.iter().copied().try_for_each(kind)?;
                    link(arrows)?;
                    // An arrow is drawn from one box to another.
                    let boxed = |ends: &[&str]| ends.iter().any(|end| boxes.contains(end));
                    let mut drawn = self.links.iter().filter(|link| link.name == *arrows);
                    if !drawn.any(|link| boxed(link.from) && boxed(link.to)) {
                        return Err(format!("The link {arrows} joins no two boxes"));
                    }
                }
                Family::Board { cells } => {
                    for cell in *cells {
                        cell.kinds.iter().copied().try_for_each(kind)?;
                    }
                    // A board is drawn by cutting it into rows and columns.
                    if crate::output::tiles(cells).is_none() {
                        return Err(format!(
                            "The cells of {} cannot be cut into rows and columns",
                            view.name
                        ));
                    }
                }
                Family::Lanes { lanes, cards } => {
                    lanes.iter().copied().try_for_each(kind)?;
                    cards.iter().copied().try_for_each(kind)?;
                    // A card lies in the lane it sits under.
                    let sits = |card: &&str| {
                        let under = self.kind(card).map_or(&[][..], |kind| kind.under);
                        under.iter().any(|lane| lanes.contains(lane))
                    };
                    if !cards.iter().any(sits) {
                        return Err(format!("No card of {} sits under a lane", view.name));
                    }
                }
                Family::Fishbone {
                    head,
                    bones,
                    causes,
                } => {
                    [*head, *bones, *causes].into_iter().try_for_each(kind)?;
                    let under = |name: &str| self.kind(name).map_or(&[][..], |kind| kind.under);
                    if !under(bones).contains(head) || !under(causes).contains(bones) {
                        return Err(format!(
                            "In {}, {} sits under {head} and {} under {bones}",
                            view.name,
                            a(bones),
                            a(causes)
                        ));
                    }
                }
                Family::Matrix(grid) => self.lay(view.name, grid)?,
                Family::Document => {}
                Family::Cross {
                    rows,
                    columns,
                    marks,
                } => {
                    rows.iter().copied().try_for_each(kind)?;
                    columns.iter().copied().try_for_each(kind)?;
                    let name = view.name;
                    if marks.is_empty() {
                        return Err(format!("In {name}, nothing marks a cell"));
                    }
                    let (mut linked, mut written) = (BTreeSet::new(), BTreeSet::new());
                    for (each, letter) in *marks {
                        link(each)?;
                        // A mark is drawn where a link runs from a row's node to a column's.
                        let among = |ends: &[&str], kinds: &[&str]| {
                            ends.iter().any(|end| kinds.contains(end))
                        };
                        let named = self.links.iter().filter(|link| link.name == *each);
                        let mut runs = named.filter(|link| among(link.from, rows));
                        if !runs.any(|link| among(link.to, columns)) {
                            return Err(format!(
                                "In {name}, the link {each} runs from no row to a column"
                            ));
                        }
                        if letter.trim().is_empty() {
                            return Err(format!("In {name}, the mark of {each} has no letter"));
                        }
                        if !linked.insert(each) {
                            return Err(format!("In {name}, {each} is marked twice"));
                        }
                        // A reader tells the marks apart by their letters.
                        if !written.insert(letter) {
                            return Err(format!("In {name}, two marks are written {letter}"));
                        }
                    }
                }
            }
        }
        if let Some((signer, sure)) = self.signs {
            let counted = |attr: &&Attr| attr.name == sure && matches!(attr.reads, Reads::Count);
            if !self.known(signer)?.attrs.iter().any(|attr| counted(&attr)) {
                return Err(format!("No {signer} holds {sure} as a whole number"));
            }
        }
        // A rule is held to kinds that could meet it.
        let mut strains = BTreeSet::new();
        for rule in self.rules {
            word(rule.strain)?;
            if !strains.insert(rule.strain) {
                return Err(format!("The rule {} is given twice", rule.strain));
            }
            if rule.kinds.is_empty() || rule.says.is_empty() || rule.advice.is_empty() {
                return Err(format!("The rule {} leaves a part out", rule.strain));
            }
            for name in rule.kinds {
                let held = self.known(name)?;
                let under = |kind: &Kind| kind.under.contains(name);
                // A link of the kind a rule names can run from, or to, each kind it is held to.
                let ends = |named: &str, to: bool| {
                    let end = |link: &LinkKind| if to { link.to } else { link.from };
                    let mut links = self.links.iter().filter(|link| link.name == named);
                    links.any(|link| end(link).contains(name))
                };
                // A count is held between two bounds that say something.
                let bounded = |least: usize, most: usize| {
                    least <= most && !(least == 0 && most == usize::MAX)
                };
                let met = match rule.wants {
                    Wants::Attr(attr) => held.attr(attr).is_some(),
                    Wants::Parent => !held.under.is_empty(),
                    Wants::Holds(least) => least > 0 && self.kinds.iter().any(under),
                    Wants::From(named) => ends(named, false),
                    Wants::To(named) => ends(named, true),
                    Wants::Any | Wants::One | Wants::Body => true,
                    Wants::Most(most) => most > 0,
                    Wants::Under { of, least, most } => {
                        let sits = |kind: &&str| {
                            let kind = self.kinds.iter().find(|each| each.name == *kind);
                            kind.is_some_and(under)
                        };
                        let some = if of.is_empty() {
                            self.kinds.iter().any(under)
                        } else {
                            of.iter().all(sits)
                        };
                        some && bounded(least, most)
                    }
                    Wants::Ties {
                        links,
                        to,
                        least,
                        most,
                    } => {
                        let run = !links.is_empty() && links.iter().all(|link| ends(link, to));
                        run && bounded(least, most)
                    }
                };
                if !met {
                    return Err(format!("No {name} could meet the rule {}", rule.strain));
                }
                // A rule for some values names values its kinds can hold.
                for (attr, values) in rule.only {
                    let reads = held.attr(attr).map(|attr| attr.reads);
                    let fits = |value: &&str| reads.is_some_and(|reads| reads.reads(value));
                    if let Some(value) = values.iter().find(|value| !fits(value)) {
                        let strain = rule.strain;
                        return Err(format!(
                            "The rule {strain} is held to {attr} {value}, which no {name} can hold"
                        ));
                    }
                    if values.is_empty() {
                        return Err(format!("The rule {} leaves a part out", rule.strain));
                    }
                }
            }
        }
        // A word an attribute may hold is spelled as the journal spells words.
        for attr in self.kinds.iter().flat_map(|kind| kind.attrs) {
            if let Reads::One(words) = attr.reads {
                if words.is_empty() {
                    return Err(format!("The attribute {} may hold nothing", attr.name));
                }
                words.iter().copied().try_for_each(word)?;
            }
        }
        self.shows()
    }
}

/// The line an agreement is kept with: how sure those who sign were, where the method has
/// them say so, and what was still open when the user agreed. Nothing, where all was settled
/// and nobody signs.
pub fn signed(expert: &Expert, artifact: &Artifact, session: &Session) -> String {
    let mut says = vec![];
    if let Some((signer, sure)) = expert.signs {
        let vote = |node: &Node| Some(format!("{} {}", node.label, node.attrs.get(sure)?));
        let votes: Vec<String> = of(artifact, signer).filter_map(vote).collect();
        if !votes.is_empty() {
            let mut sure = sure.to_owned();
            sure[..1].make_ascii_uppercase();
            says.push(format!("{sure}: {}.", votes.join(", ")));
        }
    }
    let count = |many: usize, one: &str, more: &str| match many {
        0 => None,
        1 => Some(format!("1 {one}")),
        many => Some(format!("{many} {more}")),
    };
    let wants = findings(expert, artifact, session).len() + artifact.remarks.len();
    let open = [
        count(artifact.questions.len(), "open question", "open questions"),
        count(wants, "thing to mend", "things to mend"),
    ];
    let open: Vec<String> = open.into_iter().flatten().collect();
    if !open.is_empty() {
        says.push(format!("Agreed with {}.", open.join(" and ")));
    }
    says.join(" ").chars().take(artifact::MAX_SIGNED).collect()
}

/// Whether links of one kind lead from one node to another, however many steps away.
pub fn leads(artifact: &Artifact, kind: &str, from: &str, to: &str) -> bool {
    let (mut reached, mut waiting) = (BTreeSet::from([from]), vec![from]);
    while let Some(at) = waiting.pop() {
        let on = artifact.links.iter();
        for link in on.filter(|link| link.kind == kind && link.from == at) {
            if link.to == to {
                return true;
            }
            if reached.insert(&link.to) {
                waiting.push(&link.to);
            }
        }
    }
    false
}

/// Everything said and still standing, by the number it was said under, which is also the
/// order it was said in. This is what an expert reads and what a node may cite. A thought the
/// map combined from several keeps each one's words under its own number, so words folded
/// into an older thought after a build are still new to the next one.
pub fn said(session: &Session) -> BTreeMap<u64, &str> {
    let mut said = BTreeMap::new();
    let parked = session.parked.iter().map(|parked| &parked.thought);
    for thought in session.thoughts.iter().chain(parked) {
        let parts: Option<Vec<(u64, &str)>> = thought
            .evidence
            .iter()
            .map(|key| {
                let id = key.strip_prefix("thought-")?.parse().ok()?;
                Some((id, session.sources.get(key)?.as_str()))
            })
            .collect();
        match parts {
            Some(parts) if !parts.is_empty() => said.extend(parts),
            // Its sources are named some other way, as an older session's are: read it whole.
            _ => {
                said.insert(thought.id, thought.text.as_str());
            }
        }
    }
    said
}
/// What [`said`] gives, as a brief shows it: the speaker's name before the words, where a
/// thought has one. With nobody named it is [`said`], word for word. Words the map folded into
/// another thought are their own speaker's, where the session still knows who that was.
pub fn voiced(session: &Session) -> BTreeMap<u64, Cow<'_, str>> {
    let parked = session.parked.iter().map(|parked| &parked.thought);
    let retired = session.retired.iter().map(|retired| &retired.thought);
    let standing = session.thoughts.iter().chain(parked);
    let mut who: BTreeMap<u64, &str> = BTreeMap::new();
    // A thought that stands speaks for itself; one that was folded away is asked last.
    for thought in retired.chain(standing) {
        match thought.speaker.as_deref() {
            Some(speaker) => who.insert(thought.id, speaker),
            None => who.remove(&thought.id),
        };
    }
    let mut voiced = BTreeMap::new();
    for (id, words) in said(session) {
        let words = match who.get(&id) {
            Some(speaker) => Cow::Owned(format!("{speaker}: {words}")),
            None => Cow::Borrowed(words),
        };
        voiced.insert(id, words);
    }
    voiced
}
/// What [`voiced`] gave, as the words a brief is written from.
pub fn borrowed<'a>(voiced: &'a BTreeMap<u64, Cow<'_, str>>) -> BTreeMap<u64, &'a str> {
    let words = voiced.iter().map(|(id, words)| (*id, words.as_ref()));
    words.collect()
}
/// Whether something was said that an artifact which has read up to `seen` has not. Not
/// `next_id > seen`: an undone capture leaves `next_id` raised with nothing new to read.
pub fn behind(session: &Session, seen: u64) -> bool {
    said(session).range(seen..).next().is_some()
}
/// The nodes left resting on nothing: each cites what was said, and none of it still stands.
pub fn adrift<'a>(
    artifact: &'a Artifact,
    said: &'a BTreeMap<u64, &str>,
) -> impl Iterator<Item = &'a Node> {
    let stands = |node: &&Node| node.cites.iter().any(|id| said.contains_key(id));
    let cited = artifact.nodes.iter().filter(|node| !node.cites.is_empty());
    cited.filter(move |node| !stands(node))
}
/// Whether an update has something to do: something was said that the artifact has not read,
/// or what a node rested on was removed from the conversation.
pub fn stale(artifact: &Artifact, session: &Session) -> bool {
    let said = said(session);
    said.range(artifact.seen..).next().is_some() || adrift(artifact, &said).next().is_some()
}

/// What a turn is held to: what was said and still stands, as far as it has been shown, on
/// whose word the turn is made, and what it has read of the user's knowledge base.
#[derive(Clone, Copy)]
pub struct Shown<'a> {
    pub said: &'a BTreeMap<u64, &'a str>,
    /// Thoughts from this number on have not been shown yet.
    pub upto: u64,
    /// The turn carries out the user's own instruction. It may change what they decided
    /// before, and what it adds may rest on their word alone.
    pub user: bool,
    /// The notes this turn has read in full, by id: an item follows only those. `None` when
    /// the user keeps no notes, and the turn is then told nothing of following.
    pub notes: Option<&'a BTreeSet<String>>,
}
impl Shown<'_> {
    fn follow(&self, id: &str) -> Result<(), String> {
        if self.notes.is_some_and(|opened| opened.contains(id)) {
            return Ok(());
        }
        Err(format!(
            "You have not read the note [{id}]; follow only a note you opened with OPEN"
        ))
    }
    fn cite(&self, id: u64) -> Result<(), String> {
        if !self.said.contains_key(&id) {
            return Err(format!(
                "#{id} is not a thought in this conversation; cite only thoughts you were shown"
            ));
        }
        if id >= self.upto {
            return Err(format!(
                "You were not shown #{id}; cite only thoughts you were shown"
            ));
        }
        Ok(())
    }
}

/// A part of a node as an expert is told of it: its answers call the body `text`.
pub fn wording(part: &str) -> &str {
    match part {
        artifact::BODY => "text",
        artifact::PARENT => "place",
        part => part,
    }
}
/// What the user decided about a node, in those words: the node's own parts, then its
/// attributes.
pub fn kept(node: &Node) -> Vec<&str> {
    let own = artifact::OWN.into_iter();
    let own = own.filter(|part| node.kept.contains(*part));
    let attrs = node.kept.iter().map(String::as_str);
    let attrs = attrs.filter(|part| !artifact::OWN.contains(part));
    own.chain(attrs).map(wording).collect()
}
const USERS: &str = "Only the user decides what is kept";
/// What the user decided stays as they left it through an expert's own turn: such a node is
/// not taken out, and each part they decided keeps what it held.
fn decided(before: &Artifact, after: &Artifact) -> Result<(), String> {
    let mut kept = before.nodes.iter().filter(|node| !node.kept.is_empty());
    let Some(first) = kept.next() else {
        return Ok(());
    };
    let ask = "ask a question instead when what was said since goes against it";
    let now: BTreeMap<&str, &Node> = after.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    for old in [first].into_iter().chain(kept) {
        let id = &old.id;
        let Some(node) = now.get(id.as_str()) else {
            return Err(format!("The user decided {id}, so it stays: {ask}"));
        };
        if node.kept != old.kept {
            return Err(USERS.into());
        }
        if let Some(part) = old
            .kept
            .iter()
            .find(|part| old.part(part) != node.part(part))
        {
            let part = wording(part);
            return Err(format!(
                "The user decided the {part} of {id}, so it stays as it is: {ask}"
            ));
        }
    }
    Ok(())
}

/// The method's say on one edit, given the artifact before it and after. The step has
/// already checked the structure. Only what the edit brings is held to the rules, so a node
/// from an older version of the method can still be reworded.
fn permit(
    expert: &Expert,
    before: &Artifact,
    after: &Artifact,
    op: &Op,
    shown: &Shown,
) -> Result<(), String> {
    if !shown.user {
        decided(before, after)?;
    }
    // A node of a kind that must rest on something rests on what was said, or has its place
    // from a note the user filed.
    let rests = |kind: &Kind, node: &Node| {
        if !kind.cites || shown.user || !node.cites.is_empty() || !node.follows.is_empty() {
            return Ok(());
        }
        let (kind, id) = (one(kind.name), &node.id);
        Err(match shown.notes {
            Some(_) => format!(
                "{kind} rests on what was said or on a note: cite the thoughts {id} comes from, follow the note you opened that calls for it, or ask a question instead"
            ),
            None => format!(
                "{kind} rests on what was said: cite the thoughts {id} comes from, or ask a question instead"
            ),
        })
    };
    match op {
        Op::Add(node) => {
            if !node.kept.is_empty() && !shown.user {
                return Err(USERS.into());
            }
            let kind = expert.sits(after, node)?;
            for (name, value) in &node.attrs {
                kind.holds(name, value)?;
            }
            rests(kind, node)?;
            node.cites.iter().try_for_each(|id| shown.cite(*id))?;
            node.follows.iter().try_for_each(|id| shown.follow(id))
        }
        Op::Edit {
            id,
            kind: changed,
            attrs,
            cites,
            follows,
            ..
        } => {
            let (Some(old), Some(node)) = (before.node(id), after.node(id)) else {
                return Ok(());
            };
            let kind = expert.known(&node.kind)?;
            if changed.is_some() {
                // What it holds and what hangs from it must suit what it has become.
                expert.sits(after, node)?;
                for (name, value) in &node.attrs {
                    kind.holds(name, value)?;
                }
                for child in after.children(Some(id)) {
                    expert.sits(after, child)?;
                }
            }
            for name in attrs.keys() {
                // An attribute that was cleared is no longer there to judge.
                if let Some(value) = node.attrs.get(name) {
                    kind.holds(name, value)?;
                }
            }
            if changed.is_some() || cites.is_some() || follows.is_some() {
                rests(kind, node)?;
            }
            let new = node.cites.iter().filter(|id| !old.cites.contains(id));
            new.copied().try_for_each(|id| shown.cite(id))?;
            let new = node.follows.iter().filter(|id| !old.follows.contains(id));
            new.map(String::as_str).try_for_each(|id| shown.follow(id))
        }
        Op::Move { id, .. } => match after.node(id) {
            Some(node) => expert.sits(after, node).map(|_| ()),
            None => Ok(()),
        },
        Op::Link(link) => expert.joins(after, link),
        Op::Ask(question) => {
            let old = before.questions.iter().find(|q| q.id == question.id);
            let held = |id: &u64| old.is_some_and(|q| q.cites.contains(id));
            let new = question.cites.iter().filter(|id| !held(id));
            new.copied().try_for_each(|id| shown.cite(id))?;
            let held = |id: &&String| old.is_some_and(|q| q.follows.contains(id));
            let new = question.follows.iter().filter(|id| !held(id));
            new.map(String::as_str).try_for_each(|id| shown.follow(id))
        }
        Op::Keep { .. } | Op::Release { .. } if !shown.user => Err(USERS.into()),
        Op::Order { .. }
        | Op::Remove { .. }
        | Op::Unlink { .. }
        | Op::Settle { .. }
        | Op::Title { .. }
        | Op::Keep { .. }
        | Op::Release { .. } => Ok(()),
    }
}

/// An edit an expert proposed that did not land, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Rejection {
    pub op: Op,
    pub reason: String,
}
/// What a turn's edits came to.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub artifact: Artifact,
    /// The edits that took effect, in order. Journal exactly these.
    pub ops: Vec<Op>,
    pub rejected: Vec<Rejection>,
}
/// The nodes an edit points at.
fn names(op: &Op) -> Vec<&String> {
    match op {
        Op::Add(node) => node.parent.iter().collect(),
        Op::Edit { id, .. } | Op::Remove { id } | Op::Keep { id, .. } | Op::Release { id } => {
            vec![id]
        }
        Op::Move { id, parent } => parent.iter().chain([id]).collect(),
        Op::Link(link) => vec![&link.from, &link.to],
        Op::Unlink { from, to, .. } => vec![from, to],
        Op::Ask(question) => question.about.iter().collect(),
        Op::Order { .. } | Op::Settle { .. } | Op::Title { .. } => vec![],
    }
}
/// The parts of a node an edit sets, whether or not they held the same before.
fn sets(op: &Op) -> Option<(&String, BTreeSet<String>)> {
    match op {
        Op::Add(node) => Some((&node.id, node.parts())),
        Op::Edit {
            id,
            kind,
            label,
            body,
            attrs,
            ..
        } => {
            let own = [
                (kind, artifact::KIND),
                (label, artifact::LABEL),
                (body, artifact::BODY),
            ];
            let own = own.into_iter().filter(|(set, _)| set.is_some());
            let own = own.map(|(_, part)| part.to_owned());
            Some((id, own.chain(attrs.keys().cloned()).collect()))
        }
        Op::Move { id, .. } => Some((id, BTreeSet::from([artifact::PARENT.to_owned()]))),
        _ => None,
    }
}
/// Lenient application for a live turn. Each edit is tried by itself on a copy: it lands if
/// the structure takes it and the method permits it, one that changes nothing is dropped, and
/// a refusal comes back with its reason for the expert to act on.
///
/// What a turn sets on the user's instruction is theirs from then on, so such a turn ends
/// with the edits that keep it. A node they released in the same breath is left free.
pub fn apply(expert: &Expert, current: &Artifact, ops: &[Op], shown: &Shown) -> Outcome {
    let mut work = current.clone();
    let mut set = BTreeMap::<&String, BTreeSet<String>>::new();
    // The nodes the user handed back in this turn, whether or not anything of them was kept.
    let mut freed = BTreeSet::<&String>::new();
    let (mut applied, mut rejected) = (Vec::<usize>::new(), Vec::<(usize, String)>::new());
    // The nodes this turn took out. A further edit to one of them is spent, not wrong.
    let mut gone = BTreeSet::<String>::new();
    let mut queue: Vec<usize> = (0..ops.len().min(artifact::MAX_OPS)).collect();
    // An edit can depend on a later one, so whatever was refused is tried again for as long
    // as the pass before it changed the artifact.
    loop {
        let before = applied.len();
        rejected.clear();
        for &index in &queue {
            let op = &ops[index];
            let mut trial = work.clone();
            let result = artifact::step(&mut trial, op)
                .and_then(|()| trial.validate())
                .and_then(|()| permit(expert, &work, &trial, op, shown));
            if result.is_ok() && shown.user {
                if let Some((id, parts)) = sets(op) {
                    set.entry(id).or_default().extend(parts);
                }
                if let Op::Release { id } = op {
                    freed.insert(id);
                }
            }
            match result {
                Ok(()) if trial == work => {}
                Ok(()) => {
                    let left = work.nodes.iter().filter(|n| trial.node(&n.id).is_none());
                    gone.extend(left.map(|n| n.id.clone()));
                    work = trial;
                    applied.push(index);
                }
                Err(_) if names(op).into_iter().any(|id| gone.contains(id)) => {}
                Err(reason) => rejected.push((index, reason)),
            }
        }
        if rejected.is_empty() || applied.len() == before {
            break;
        }
        queue = rejected.iter().map(|(index, _)| *index).collect();
    }
    let rejected = rejected.into_iter().map(|(index, reason)| Rejection {
        op: ops[index].clone(),
        reason,
    });
    let rejected = rejected.collect();
    let mut ops: Vec<Op> = applied.iter().map(|index| ops[*index].clone()).collect();
    let mut keeps = vec![];
    for (id, parts) in set {
        let Some(node) = work.node(id).filter(|_| !freed.contains(id)) else {
            continue;
        };
        let parts = &parts - &node.kept;
        if parts.is_empty() {
            continue;
        }
        let (id, mut trial) = (id.clone(), work.clone());
        let keep = Op::Keep { id, parts };
        let kept = artifact::step(&mut trial, &keep).and_then(|()| trial.validate());
        if kept.is_ok() {
            work = trial;
            keeps.push(keep);
        }
    }
    ops.extend(keeps);
    Outcome {
        artifact: work,
        ops,
        rejected,
    }
}

/// What stands in the way of a good artifact: what every artifact is checked for, then the
/// expert's own checks.
pub fn findings(expert: &Expert, artifact: &Artifact, session: &Session) -> Vec<Finding> {
    let said = said(session);
    // A node still rests on something for as long as one thought it cites stands.
    let adrift: Vec<String> = adrift(artifact, &said).map(|n| n.id.clone()).collect();
    let mut found = vec![];
    if !adrift.is_empty() {
        found.push(Finding {
            strain: "gone",
            fact: format!(
                "What these rested on was removed from the conversation: {}.",
                adrift.join(", ")
            ),
            nodes: adrift,
            advice: "Cite what else each rests on, or remove it if nothing does.",
        });
    }
    found.extend(expert.rules.iter().filter_map(|rule| rule.find(artifact)));
    found.extend((expert.checks)(artifact, session));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_definition_uses_only_words_it_defines() {
        for expert in ALL {
            expert.check().unwrap();
            assert_eq!(find(expert.id).map(|e| e.id), Some(expert.id));
            assert_eq!(keeper(expert.artifact).map(|e| e.id), Some(expert.id));
        }
    }
    #[test]
    fn every_expert_shows_a_demo_its_own_rules_accept() {
        let mut scenes = BTreeSet::new();
        for expert in ALL {
            let made = expert.demo.read().unwrap();
            assert!(scenes.insert(expert.demo.scene), "{}", expert.demo.scene);
            assert!(made.ops.len() > 5, "{}", expert.id);
        }
        let shows = |made: &'static str| {
            let scene = "roadmap";
            Expert {
                demo: Demo { scene, made },
                ..roadmap::ROADMAP
            }
            .check()
        };
        let with = |from: &str, to: &str| {
            let made = roadmap::ROADMAP.demo.made;
            assert!(made.contains(from), "{from}");
            shows(made.replacen(from, to, 1).leak())
        };
        assert_eq!(with("", ""), Ok(()));
        let none = "The expert roadmapper has no demo";
        assert_eq!(shows(" "), Err(none.into()));
        let empty = Demo {
            scene: "",
            ..roadmap::ROADMAP.demo
        };
        let unnamed = Expert {
            demo: empty,
            ..roadmap::ROADMAP
        };
        assert_eq!(unnamed.check(), Err(none.into()));
        let broken = shows("{\"title\": \"Where invoicing goes\"}").unwrap_err();
        assert!(
            broken.starts_with("The demo of the expert roadmapper is not one: missing field"),
            "{broken}"
        );
        // A part it does not know is not read past.
        let unknown = with("\"note\"", "\"was\": \"\", \"note\"").unwrap_err();
        assert!(
            unknown.starts_with("The demo of the expert roadmapper is not one: unknown field"),
            "{unknown}"
        );
        let silent = "The demo of the expert roadmapper has no note";
        let note = "Laid out three outcomes, eleven capabilities over three horizons and what was \
            ruled out.";
        assert_eq!(with(note, " "), Err(silent.into()));
        let unsaid = "The demo of the expert roadmapper has a talk with nothing said";
        assert_eq!(with("\"Three horizons\"", "\"\""), Err(unsaid.into()));
        // An edit the method refuses: a kind it has not, a place it may not sit, a link it
        // may not join.
        let kind = "The expert roadmapper refuses an edit of its own demo: There is no kind \
            feature; the kinds are horizon, outcome, capability and exclusion";
        assert_eq!(
            with("\"kind\": \"exclusion\"", "\"kind\": \"feature\""),
            Err(kind.into())
        );
        let refused = with("\"to\": \"now\"", "\"to\": \"payroll\"").unwrap_err();
        assert!(
            refused.starts_with("The expert roadmapper refuses an edit"),
            "{refused}"
        );
        let twice = "The demo of the expert roadmapper holds an edit that changes nothing";
        let title = "{\"op\": \"title\", \"title\": \"Where invoicing goes\"},";
        assert_eq!(with(title, &format!("{title}{title}")), Err(twice.into()));
        let view = "The demo of the expert roadmapper is read in Flow, which it has not";
        assert_eq!(
            with("\"note\"", "\"view\": \"Flow\", \"note\""),
            Err(view.into())
        );
        let picked = "The demo of the expert roadmapper picks payrol, which it does not make";
        assert_eq!(
            with("\"note\"", "\"picked\": \"payrol\", \"note\""),
            Err(picked.into())
        );
        assert_eq!(
            with("\"note\"", "\"picked\": \"payroll\", \"note\""),
            Ok(())
        );
    }
    #[test]
    fn a_timeline_is_bound_to_attributes_that_read_as_days() {
        let bound = |start, end| {
            let family = Family::Timeline {
                rows: &["task"],
                start,
                end,
                arrows: "depends_on",
            };
            let name = "Timeline";
            let views = Box::leak(Box::new([View { name, family }]));
            Expert {
                views,
                ..planner::PLANNER
            }
            .check()
        };
        assert_eq!(bound("start", "due"), Ok(()));
        let owner = "The attribute owner does not read as a day";
        assert_eq!(bound("owner", "due"), Err(owner.into()));
        let effort = "The attribute effort does not read as a day";
        assert_eq!(bound("start", "effort"), Err(effort.into()));
        let finish = "No kind has the attribute finish";
        assert_eq!(bound("start", "finish"), Err(finish.into()));
    }
    #[test]
    fn a_graph_is_bound_to_a_link_that_joins_its_boxes() {
        let bound = |boxes, arrows| {
            let family = Family::Graph { boxes, arrows };
            let name = "Flow";
            let views = Box::leak(Box::new([View { name, family }]));
            Expert {
                views,
                ..process::DESIGNER
            }
            .check()
        };
        assert_eq!(bound(&["step", "decision"], "then"), Ok(()));
        let kind =
            "There is no kind task; the kinds are trigger, stage, step, decision and outcome";
        assert_eq!(bound(&["step", "task"], "then"), Err(kind.into()));
        let link = "There is no link depends_on";
        assert_eq!(bound(&["step"], "depends_on"), Err(link.into()));
        // A trigger only leads on and an outcome is only led to: no arrow could be drawn.
        let ends = "The link then joins no two boxes";
        assert_eq!(bound(&["trigger"], "then"), Err(ends.into()));
        assert_eq!(bound(&["outcome", "stage"], "then"), Err(ends.into()));
    }
    #[test]
    fn a_tree_is_bound_to_boxes_that_can_sit_under_one_another() {
        let bound = |boxes| {
            let family = Family::Graph {
                boxes,
                arrows: artifact::PARENT,
            };
            let name = "Tree";
            let views = Box::leak(Box::new([View { name, family }]));
            Expert {
                views,
                ..okrs::OKRS
            }
            .check()
        };
        // The goal setter has no link at all: a tree asks for none.
        assert!(okrs::OKRS.links.is_empty());
        assert_eq!(bound(&["objective", "key_result", "initiative"]), Ok(()));
        // An initiative sits under an objective by way of a key result that is not drawn.
        assert_eq!(bound(&["objective", "initiative"]), Ok(()));
        let alone = "In Tree, no box can sit under another";
        assert_eq!(bound(&["objective"]), Err(alone.into()));
        let kind = "There is no kind task; the kinds are objective, key_result and initiative";
        assert_eq!(bound(&["objective", "task"]), Err(kind.into()));
    }
    #[test]
    fn a_matrix_is_bound_to_axes_on_which_a_card_can_find_a_line() {
        let laid = |expert: &Expert, grid: Grid| {
            let family = Family::Matrix(grid);
            let name = "Board";
            let views = Box::leak(Box::new([View { name, family }]));
            Expert { views, ..*expert }.check()
        };
        let board = Grid {
            rows: Axis::Above(&["team"]),
            columns: Axis::Led {
                by: "lands_in",
                to: &["iteration"],
            },
            cards: &["feature", "milestone"],
            arrows: Some("depends_on"),
            load: Some(("size", "capacity")),
            ..Grid::BASE
        };
        let planned = |grid: Grid| laid(&increment::INCREMENT, grid);
        assert_eq!(planned(board), Ok(()));
        let squad = "There is no kind squad; the kinds are team, iteration, objective, feature, \
            milestone and risk";
        let rows = Axis::Above(&["squad"]);
        assert_eq!(planned(Grid { rows, ..board }), Err(squad.into()));
        let lands = |by, to| Axis::Led { by, to };
        let unknown = "There is no link lands_on";
        let columns = lands("lands_on", &["iteration"]);
        assert_eq!(planned(Grid { columns, ..board }), Err(unknown.into()));
        // A link that leads no card to the kinds of the line.
        let none = "The link depends_on leads no card to a column";
        let columns = lands("depends_on", &["iteration"]);
        assert_eq!(planned(Grid { columns, ..board }), Err(none.into()));
        let none = "The link lands_in leads no card to a row";
        let rows = lands("lands_in", &["team"]);
        let led = Grid {
            rows,
            load: None,
            ..board
        };
        assert_eq!(planned(led), Err(none.into()));
        // A kind to a line on both sides says nothing.
        let kinds = Grid {
            rows: Axis::Kind,
            columns: Axis::Kind,
            load: None,
            ..board
        };
        let both = "In Board, the rows and the columns are both kinds";
        assert_eq!(planned(kinds), Err(both.into()));
        // A cell is held against what a row that is a node allows.
        let held = "In Board, a cell is held against a row that is not a node";
        let rows = Axis::Kind;
        assert_eq!(planned(Grid { rows, ..board }), Err(held.into()));

        // What an attribute holds: every card holds it, as one of a few words.
        let heat = Grid {
            rows: Axis::Holds {
                attr: "impact",
                down: true,
            },
            columns: Axis::Holds {
                attr: "likelihood",
                down: false,
            },
            cards: &["risk"],
            ..Grid::BASE
        };
        let risks = |grid: Grid| laid(&risks::RISKS, grid);
        assert_eq!(risks(heat), Ok(()));
        let cards = &["risk", "action"];
        let lacks = "In Board, an action holds no impact";
        assert_eq!(risks(Grid { cards, ..heat }), Err(lacks.into()));
        let owner = Axis::Holds {
            attr: "owner",
            down: false,
        };
        let any = "In Board, owner is neither a level nor one of a few words";
        assert_eq!(
            risks(Grid {
                rows: owner,
                ..heat
            }),
            Err(any.into())
        );
        // A response is one of four words, so it may be a line.
        let response = Axis::Holds {
            attr: "response",
            down: false,
        };
        assert_eq!(
            risks(Grid {
                columns: response,
                ..heat
            }),
            Ok(())
        );
        // A run of columns is headed by a node, so only columns that are nodes have runs.
        let groups = &["team"];
        let objectives = Grid {
            columns: Axis::Above(&["objective"]),
            groups,
            load: None,
            ..board
        };
        assert_eq!(planned(objectives), Ok(()));
        let words = "In Board, columns that are not nodes are headed by nothing";
        let columns = Axis::Kind;
        let rows = Axis::Above(&["team"]);
        let kinds = Grid {
            rows,
            columns,
            groups,
            load: None,
            ..board
        };
        assert_eq!(planned(kinds), Err(words.into()));
        let groups = &["squad"];
        assert_eq!(planned(Grid { groups, ..board }), Err(squad.into()));
    }
    #[test]
    fn a_grid_of_links_is_bound_to_links_that_run_from_a_row_to_a_column() {
        type Marks = &'static [(&'static str, &'static str)];
        let crossed = |expert: &Expert, rows, columns, marks: Marks| {
            let family = Family::Cross {
                rows,
                columns,
                marks,
            };
            let name = "Grid";
            let views = Box::leak(Box::new([View { name, family }]));
            Expert { views, ..*expert }.check()
        };
        let parts = |rows, columns, marks| crossed(&architect::ARCHITECT, rows, columns, marks);
        let callers: &[&str] = &["component", "external"];
        let called: &[&str] = &["component", "store"];
        assert_eq!(parts(callers, called, &[("uses", "U")]), Ok(()));
        let kind = "There is no kind service; the kinds are system, component, store, external \
            and constraint";
        assert_eq!(
            parts(&["service"], called, &[("uses", "U")]),
            Err(kind.into())
        );
        assert_eq!(
            parts(callers, &["service"], &[("uses", "U")]),
            Err(kind.into())
        );
        let unknown = "There is no link calls";
        assert_eq!(
            parts(callers, called, &[("calls", "C")]),
            Err(unknown.into())
        );
        // Nothing uses anything from a store, and nothing uses a constraint.
        let never = "In Grid, the link uses runs from no row to a column";
        assert_eq!(
            parts(&["store"], called, &[("uses", "U")]),
            Err(never.into())
        );
        assert_eq!(
            parts(callers, &["constraint"], &[("uses", "U")]),
            Err(never.into())
        );
        let none = "In Grid, nothing marks a cell";
        assert_eq!(parts(callers, called, &[]), Err(none.into()));
        // A mark is told apart by its letter, so no two share one.
        let planned = |marks| {
            let rows: &[&str] = &["feature"];
            let columns: &[&str] = &["feature", "iteration"];
            crossed(&increment::INCREMENT, rows, columns, marks)
        };
        assert_eq!(planned(&[("lands_in", "L"), ("depends_on", "D")]), Ok(()));
        let twice = "In Grid, two marks are written L";
        assert_eq!(
            planned(&[("lands_in", "L"), ("depends_on", "L")]),
            Err(twice.into())
        );
        let again = "In Grid, lands_in is marked twice";
        assert_eq!(
            planned(&[("lands_in", "L"), ("lands_in", "M")]),
            Err(again.into())
        );
        let blank = "In Grid, the mark of lands_in has no letter";
        assert_eq!(planned(&[("lands_in", " ")]), Err(blank.into()));
    }
    #[test]
    fn no_link_is_named_as_the_place_a_node_sits() {
        let placed = LinkKind {
            name: artifact::PARENT,
            says: "The first sits under the second.",
            from: &["capability"],
            to: &["horizon"],
            loops: false,
        };
        let copy = |link: &LinkKind| LinkKind { ..*link };
        let mut links: Vec<LinkKind> = roadmap::ROADMAP.links.iter().map(copy).collect();
        links.push(placed);
        let named = Expert {
            links: links.leak(),
            ..roadmap::ROADMAP
        };
        let parent = "parent names a part of every node, so no link can";
        assert_eq!(named.check(), Err(parent.into()));
    }
    #[test]
    fn a_rule_is_held_to_kinds_that_could_meet_it() {
        let rule = |strain, kinds, wants| Rule {
            strain,
            kinds,
            wants,
            asked: true,
            says: "These lack it",
            advice: "Give it.",
            ..Rule::BASE
        };
        let held = |rules: Vec<Rule>| {
            Expert {
                rules: Vec::leak(rules),
                ..roadmap::ROADMAP
            }
            .check()
        };
        let ruled = |kinds, wants| held(vec![rule("lacks", kinds, wants)]);
        let able: &[&str] = &["capability"];
        let outcome: &[&str] = &["outcome"];
        for wants in [
            Wants::Attr("serves"),
            Wants::Parent,
            Wants::From("planned_for"),
            Wants::To("depends_on"),
            Wants::Any,
            Wants::One,
        ] {
            assert_eq!(ruled(able, wants), Ok(()), "{wants:?}");
        }
        assert_eq!(ruled(outcome, Wants::Holds(1)), Ok(()));
        let (none, all) = (0, usize::MAX);
        let under = |of, least, most| Wants::Under { of, least, most };
        let ties = |links, to, least, most| Wants::Ties {
            links,
            to,
            least,
            most,
        };
        let planned: &[&str] = &["planned_for"];
        assert_eq!(ruled(outcome, under(able, 1, all)), Ok(()));
        assert_eq!(ruled(outcome, under(&[], none, 5)), Ok(()));
        assert_eq!(ruled(able, ties(planned, false, 1, 1)), Ok(()));
        assert_eq!(ruled(able, Wants::Body), Ok(()));
        assert_eq!(ruled(able, Wants::Most(3)), Ok(()));
        // No horizon sits under an outcome, no plan runs to a capability, and a count is held
        // between two bounds that say something.
        let never = |kind: &str| Err(format!("No {kind} could meet the rule lacks"));
        assert_eq!(
            ruled(outcome, under(&["horizon"], 1, all)),
            never("outcome")
        );
        assert_eq!(ruled(outcome, under(able, none, all)), never("outcome"));
        assert_eq!(ruled(outcome, under(able, 3, 2)), never("outcome"));
        assert_eq!(
            ruled(able, ties(planned, true, 1, all)),
            never("capability")
        );
        assert_eq!(ruled(able, ties(&[], false, 1, all)), never("capability"));
        assert_eq!(ruled(able, Wants::Most(0)), never("capability"));
        // A capability has no measure, nothing sits under it and no plan runs to it; an outcome
        // sits under nothing and is planned for nothing; and nothing is short of holding none.
        let never = |kind: &str| Err(format!("No {kind} could meet the rule lacks"));
        assert_eq!(ruled(able, Wants::Attr("measure")), never("capability"));
        assert_eq!(ruled(able, Wants::Holds(1)), never("capability"));
        assert_eq!(ruled(able, Wants::To("planned_for")), never("capability"));
        assert_eq!(ruled(outcome, Wants::Parent), never("outcome"));
        assert_eq!(ruled(outcome, Wants::From("planned_for")), never("outcome"));
        assert_eq!(ruled(outcome, Wants::Holds(0)), never("outcome"));
        let kind =
            "There is no kind task; the kinds are horizon, outcome, capability and exclusion";
        assert_eq!(ruled(&["task"], Wants::Any), Err(kind.into()));
        let twice = vec![
            rule("lacks", able, Wants::Parent),
            rule("lacks", outcome, Wants::Any),
        ];
        assert_eq!(held(twice), Err("The rule lacks is given twice".into()));
        let part = Err("The rule lacks leaves a part out".into());
        assert_eq!(ruled(&[], Wants::Any), part);
        let unsaid = Rule {
            advice: "",
            ..rule("lacks", able, Wants::Parent)
        };
        assert_eq!(held(vec![unsaid]), part);
        assert!(held(vec![rule("lacks it", able, Wants::Parent)]).is_err());
    }
    #[test]
    fn a_rule_is_held_only_to_values_its_attribute_can_read() {
        let held = |only| {
            let rule = Rule {
                strain: "unsure",
                kinds: &["capability"],
                wants: Wants::Attr("serves"),
                says: "These are a guess and serve nothing",
                advice: "Say what each serves.",
                only,
                ..Rule::BASE
            };
            Expert {
                rules: Vec::leak(vec![rule]),
                ..roadmap::ROADMAP
            }
            .check()
        };
        assert_eq!(held(&[("confidence", &["low", "medium"])]), Ok(()));
        let never = |what: &str| {
            let said = format!("The rule unsure is held to {what}, which no capability can hold");
            Err(said)
        };
        assert_eq!(
            held(&[("confidence", &["maybe"])]),
            never("confidence maybe")
        );
        assert_eq!(held(&[("measure", &["low"])]), never("measure low"));
        let part = Err("The rule unsure leaves a part out".into());
        assert_eq!(held(&[("confidence", &[])]), part);
    }
    /// A small tree for the rules to be tried on: two outcomes, the first with two capabilities
    /// under it, one of them written out and a guess, and a plan for one.
    fn tried() -> Artifact {
        let node = |id: &str, kind: &str, parent: Option<&str>| Node {
            id: id.into(),
            kind: kind.into(),
            label: id.into(),
            parent: parent.map(Into::into),
            ..Node::default()
        };
        let mut pay = node("pay", "capability", Some("faster"));
        pay.body = "Clients pay by card from the email.".into();
        pay.attrs.insert("confidence".into(), "low".into());
        let mut chase = node("chase", "capability", Some("faster"));
        chase.attrs.insert("confidence".into(), "high".into());
        let planned = |from: &str| Link {
            from: from.into(),
            to: "now".into(),
            kind: "planned_for".into(),
            ..Link::default()
        };
        Artifact {
            nodes: vec![
                node("now", "horizon", None),
                node("faster", "outcome", None),
                node("easier", "outcome", None),
                pay,
                chase,
            ],
            links: vec![planned("pay"), planned("pay")],
            ..Artifact::default()
        }
    }
    /// What a rule of this want finds in the tree, by the nodes it names.
    fn found(kinds: &'static [&'static str], wants: Wants, only: &'static [Only]) -> Vec<String> {
        let rule = Rule {
            strain: "tried",
            kinds,
            wants,
            says: "These",
            advice: "Mend them.",
            only,
            ..Rule::BASE
        };
        let found = rule.find(&tried());
        found.map(|finding| finding.nodes).unwrap_or_default()
    }
    type Only = (&'static str, &'static [&'static str]);
    #[test]
    fn a_rule_counts_what_sits_under_a_node_what_is_tied_to_it_and_how_many_there_are() {
        let (able, outcome): (&[&str], &[&str]) = (&["capability"], &["outcome"]);
        let all = usize::MAX;
        let under = |of, least, most| Wants::Under { of, least, most };
        assert_eq!(found(outcome, under(able, 1, all), &[]), ["easier"]);
        assert_eq!(found(outcome, under(able, 0, 1), &[]), ["faster"]);
        // No horizon sits under an outcome, and something of any kind sits under one of them.
        assert_eq!(found(outcome, under(&["horizon"], 1, all), &[]).len(), 2);
        assert_eq!(found(outcome, under(&[], 1, all), &[]), ["easier"]);
        let ties = |least, most| Wants::Ties {
            links: &["planned_for"],
            to: false,
            least,
            most,
        };
        assert_eq!(found(able, ties(1, all), &[]), ["chase"]);
        assert_eq!(found(able, ties(1, 1), &[]), ["pay", "chase"]);
        let led = Wants::Ties {
            links: &["planned_for"],
            to: true,
            least: 0,
            most: 1,
        };
        assert_eq!(found(&["horizon"], led, &[]), ["now"]);
        assert_eq!(found(able, Wants::Body, &[]), ["chase"]);
        assert_eq!(found(able, Wants::Most(1), &[]), ["chase"]);
        assert!(found(able, Wants::Most(2), &[]).is_empty());
    }
    #[test]
    fn a_rule_held_to_some_values_passes_the_other_nodes() {
        let able: &[&str] = &["capability"];
        assert_eq!(found(able, Wants::Attr("why"), &[]), ["pay", "chase"]);
        let low: &[Only] = &[("confidence", &["low"])];
        assert_eq!(found(able, Wants::Attr("why"), low), ["pay"]);
        // A node that does not hold the attribute at all is not under the rule either.
        let sized: &[Only] = &[("confidence", &["low", "high"]), ("why", &["x"])];
        assert!(found(able, Wants::Attr("serves"), sized).is_empty());
    }
    #[test]
    fn a_definition_says_every_part_an_expert_is_known_by() {
        let method = Expert {
            builder: " ",
            ..roadmap::ROADMAP
        };
        let lacks = "The expert roadmapper has no method";
        assert_eq!(method.check(), Err(lacks.into()));
        let notes = Expert {
            grounding: "",
            ..roadmap::ROADMAP
        };
        let lacks = "The expert roadmapper has no rule for notes";
        assert_eq!(notes.check(), Err(lacks.into()));
        assert!(Expert::BASE.check().is_err());
    }
    #[test]
    fn no_attribute_is_named_like_a_part_every_node_has() {
        let named = |name| {
            let says = "what it is called";
            let reads = Reads::Text;
            let attrs = Box::leak(Box::new([Attr { name, says, reads }]));
            let kinds = Box::leak(Box::new([Kind {
                name: "goal",
                says: "The outcome the plan is for.",
                under: &[],
                top: true,
                attrs,
                cites: true,
            }]));
            // Goals alone: the planner's own demo holds tasks, which this vocabulary has not.
            let made = r#"{"title": "The week", "talk": [["We want the week back.", "The week"]],
                "ops": [{"op": "add", "id": "week", "kind": "goal", "label": "The week back",
                    "cites": [14]}],
                "note": "Set the goal down.", "spent": "1 model call"}"#;
            let scene = "plan";
            Expert {
                kinds,
                links: &[],
                views: &[],
                rules: &[],
                demo: Demo { scene, made },
                ..planner::PLANNER
            }
            .check()
        };
        assert_eq!(named("owner"), Ok(()));
        // Its own parts, and the words they are told to the user in.
        for part in ["kind", "label", "body", "parent", "text", "place"] {
            let taken = format!("{part} names a part of every node, so no attribute can");
            assert_eq!(named(part), Err(taken));
        }
    }
    #[test]
    fn lists_read_as_they_are_spoken() {
        assert_eq!(either(&["goal"]), "a goal");
        assert_eq!(either(&["goal", "epic"]), "a goal or an epic");
        assert_eq!(
            either(&["goal", "phase", "task"]),
            "a goal, a phase or a task"
        );
        assert_eq!(all(["owner", "due"].into_iter()), "owner and due");
        assert_eq!(all([].into_iter()), "");
    }
}
