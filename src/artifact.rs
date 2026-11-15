//! What an expert makes of the conversation: a plan, a process, a document. One structure
//! holds them all: a tree of nodes, links across it, attributes and text, with every node
//! citing the thoughts it rests on and naming the notes of the user's knowledge base it
//! follows. An outline, a table and a timeline are drawings of it.
//!
//! An artifact changes only by edits ([`Op`]), journaled as [`ArtifactEvent`]s. The same pure
//! reducer is used live and at replay. No clocks, model requests, UI handles, or layout
//! decisions belong here.
//!
//! Only structure is checked here: ids, parents, what links and questions point at, and
//! generous sizes. What a kind means, what may sit under what and how an attribute reads are
//! an expert's rules (`crate::expert`). Those are checked in a live turn and never at replay,
//! so a vocabulary can change without breaking a saved session. What the user decided is
//! recorded here ([`Node::kept`]) and honoured there, for the same reason.
//!
//! Everything here is journaled, and the journal's hash check serialises each parsed event
//! again. These types therefore serialise to the same bytes for good: a field is never
//! renamed or reordered, and a new one is optional and skipped when empty.
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_OPS: usize = 400;
pub const MAX_NODES: usize = 2000;
pub const MAX_LINKS: usize = 4000;
pub const MAX_QUESTIONS: usize = 200;
/// Levels in the tree, the top one counted.
pub const MAX_DEPTH: usize = 16;
pub const MAX_TITLE: usize = 100;
pub const MAX_LABEL: usize = 200;
pub const MAX_LINK_LABEL: usize = 100;
pub const MAX_BODY: usize = 8000;
pub const MAX_ATTRS: usize = 24;
pub const MAX_VALUE: usize = 300;
pub const MAX_QUESTION: usize = 500;
/// Nodes one question may be about.
pub const MAX_ABOUT: usize = 50;
pub const MAX_CITES: usize = 200;
/// Notes one node or question may follow.
pub const MAX_FOLLOWS: usize = 20;
/// Bytes of a note's id.
pub const MAX_NOTE: usize = 200;
/// Instructions kept as standing guidance; the oldest goes first.
pub const MAX_DIRECTIONS: usize = 20;
pub const MAX_DIRECTION: usize = 8000;
/// What one review may find, and the characters of each.
pub const MAX_REMARKS: usize = 8;
pub const MAX_REMARK: usize = 300;
/// How long the line an agreement is kept with may be.
pub const MAX_SIGNED: usize = 500;
/// How many things taken out since an agreement are named: the latest.
pub const MAX_REMOVED: usize = 50;
pub const MAX_STRAIN: usize = 24;

/// The parts of a node itself that the user can decide. Any other part is an attribute.
pub const KIND: &str = "kind";
pub const LABEL: &str = "label";
pub const BODY: &str = "body";
pub const PARENT: &str = "parent";
pub const OWN: [&str; 4] = [KIND, LABEL, BODY, PARENT];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Artifact {
    /// Who keeps it: `planner`.
    pub expert: String,
    pub title: String,
    /// The tree, held flat: a node names its parent, and siblings read in the order held.
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    /// What the method needs and nobody said.
    pub questions: Vec<Question>,
    /// Thoughts with a lower id are already folded in.
    pub seen: u64,
    /// What the user asked of it, in their words and oldest first: standing guidance for
    /// every later turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub directions: Vec<String>,
    /// What a second reader found on checking it against what was said. It stands until the
    /// expert's next turn, which is shown it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remarks: Vec<Remark>,
    /// That the user agreed it, and what has changed in it since. None while it is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreed: Option<Agreement>,
}
/// The user's word that an artifact stands: a fixed point that later turns are read against.
/// It holds no copy of what was agreed, which is in the journal: so what is changed and then
/// changed back still counts as changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Agreement {
    /// What stood when it was agreed, in a line: how sure those who signed were, and what
    /// was still open.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The nodes added or changed since, by id.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub changed: BTreeSet<String>,
    /// What has been taken out since, by name and oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<String>,
}
impl Agreement {
    /// Whether anything has changed since.
    pub fn stands(&self) -> bool {
        self.changed.is_empty() && self.removed.is_empty()
    }
    /// Takes in what one turn did: the artifact `before` it and `after`. A node counts as
    /// changed when what it says does, or when a link that leads from it is made or unmade.
    fn mark(&mut self, before: &Artifact, after: &Artifact) {
        let says = |n: &Node| {
            (
                n.kind.clone(),
                n.label.clone(),
                n.body.clone(),
                n.attrs.clone(),
            )
        };
        let was: BTreeMap<&str, &Node> = before.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        let is: BTreeSet<&str> = after.nodes.iter().map(|n| n.id.as_str()).collect();
        for node in &after.nodes {
            let same = |old: &&Node| says(old) == says(node) && old.parent == node.parent;
            if !was.get(node.id.as_str()).is_some_and(same) {
                self.changed.insert(node.id.clone());
            }
        }
        for node in before.nodes.iter().filter(|n| !is.contains(n.id.as_str())) {
            self.removed.push(node.label.clone());
        }
        let made = after.links.iter().filter(|l| !before.links.contains(l));
        let unmade = before.links.iter().filter(|l| !after.links.contains(l));
        for link in made.chain(unmade) {
            self.changed.insert(link.from.clone());
        }
        self.changed.retain(|id| is.contains(id.as_str()));
        let over = self.removed.len().saturating_sub(MAX_REMOVED);
        self.removed.drain(..over);
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// A short slug, unique in the artifact. It never changes, as a branch's does not.
    pub id: String,
    /// A word from the expert's vocabulary: `task`.
    pub kind: String,
    pub label: String,
    /// Longer text: a description, a paragraph.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    /// `owner` → `Sam`. Values are text as an expert wrote it; how one reads is the expert's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attrs: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// The thoughts it rests on. A node that cites nothing is an assumption.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cites: Vec<u64>,
    /// The notes of the user's knowledge base it follows, by id: where its place in the
    /// method comes from. A note may be gone by now, as a cited thought may.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub follows: Vec<String>,
    /// What the user decided about it: `label`, `kind`, `body`, `parent`, or an attribute by
    /// name. Only their own instruction changes those again.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub kept: BTreeSet<String>,
}
/// One per pair of nodes and kind, and it has a direction.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub from: String,
    pub to: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    /// The nodes it concerns: one question can ask the same of several. None when it
    /// concerns the whole.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<String>,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cites: Vec<u64>,
    /// The notes that call for what it asks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub follows: Vec<String>,
}
/// One fault a second reader found in an artifact: a model's reading of it against the talk,
/// so it is said to the user and to the expert, and decides nothing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Remark {
    /// What kind of fault: `unsaid`.
    pub strain: String,
    /// The nodes it concerns. None when it is about something the artifact leaves out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<String>,
    pub text: String,
    /// The thoughts that show it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cites: Vec<u64>,
}

/// One edit to an artifact.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// Grow the tree: a new node, last among its parent's children. Repeating a node exactly
    /// as it stands is a no-op.
    Add(Node),
    /// Change what is named and leave the rest. An attribute given an empty value is cleared.
    Edit {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        body: Option<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        attrs: BTreeMap<String, String>,
        /// Every thought the node now rests on, in place of those it cited.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cites: Option<Vec<u64>>,
        /// Every note the node now follows, in place of those it followed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        follows: Option<Vec<String>>,
    },
    /// Hang a node, with all under it, from another parent, last among its new siblings.
    Move {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<String>,
    },
    /// Put nodes in reading order: those named take, between them, the order given, and the
    /// rest stay where they are.
    Order {
        ids: Vec<String>,
    },
    /// Take a node out with everything under it, the links that point there, and the
    /// questions about nothing else.
    Remove {
        id: String,
    },
    /// Linking the same pair again in the same way replaces the label.
    Link(Link),
    Unlink {
        from: String,
        to: String,
        kind: String,
    },
    /// Raise a question, or reword one that is open.
    Ask(Question),
    /// The question is answered or withdrawn.
    Settle {
        id: String,
    },
    Title {
        title: String,
    },
    /// The user decided these parts of a node, besides those kept before. With none named,
    /// every part it now holds.
    Keep {
        id: String,
        #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
        parts: BTreeSet<String>,
    },
    /// The node is the expert's to change again.
    Release {
        id: String,
    },
}

/// How nodes, questions, experts and artifacts are named.
pub fn slug(what: &str, id: &str) -> Result<(), String> {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    if id.is_empty() || id.len() > 60 || !id.bytes().all(plain) {
        return Err(format!(
            "{what} ID {id:?} must be a lowercase slug such as sign-lease"
        ));
    }
    Ok(())
}
/// A kind or an attribute is a word of some expert's vocabulary. Which words is theirs to say.
fn word(what: &str, word: &str) -> Result<(), String> {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-';
    if word.is_empty() || word.len() > 40 || !word.bytes().all(plain) {
        return Err(format!(
            "{what} {word:?} must be one lowercase word such as depends_on"
        ));
    }
    Ok(())
}
/// One line as it will be shown: no padding and no line breaks.
fn line(text: &str, most: usize) -> bool {
    text == text.trim() && text.chars().count() <= most && !text.contains(['\n', '\r'])
}
fn cited(what: &str, cites: &[u64]) -> Result<(), String> {
    let mut distinct = BTreeSet::new();
    if cites.len() > MAX_CITES || cites.iter().any(|id| !distinct.insert(id)) {
        return Err(format!(
            "{what} cites each thought once, and at most {MAX_CITES} of them"
        ));
    }
    Ok(())
}
/// A note is named by its id, as the knowledge base writes one: a word.
fn followed(what: &str, follows: &[String]) -> Result<(), String> {
    let word = |c: char| !c.is_whitespace() && !c.is_control();
    let named = |id: &String| !id.is_empty() && id.len() <= MAX_NOTE && id.chars().all(word);
    let mut distinct = BTreeSet::new();
    if follows.len() > MAX_FOLLOWS
        || !follows.iter().all(named)
        || follows.iter().any(|id| !distinct.insert(id))
    {
        return Err(format!(
            "{what} follows each note once, named by its id, and at most {MAX_FOLLOWS} of them"
        ));
    }
    Ok(())
}
/// What the user asked for, as it is kept: their words without the padding.
pub fn direction(text: &str) -> Result<&str, String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_DIRECTION {
        return Err(format!(
            "An instruction must be present and under {MAX_DIRECTION} characters"
        ));
    }
    Ok(text)
}
fn known(a: &Artifact, id: &str) -> Result<usize, String> {
    a.nodes
        .iter()
        .position(|n| n.id == id)
        .ok_or_else(|| format!("There is no node {id}"))
}

impl Node {
    fn check(&self) -> Result<(), String> {
        let id = &self.id;
        slug("Node", id)?;
        word("Kind", &self.kind)?;
        if self.label.is_empty() || !line(&self.label, MAX_LABEL) {
            return Err(format!(
                "Node {id} needs a label: one line of at most {MAX_LABEL} characters"
            ));
        }
        if self.body.chars().count() > MAX_BODY {
            return Err(format!(
                "The text of node {id} must be under {MAX_BODY} characters"
            ));
        }
        if self.attrs.len() > MAX_ATTRS {
            return Err(format!("Node {id} holds at most {MAX_ATTRS} attributes"));
        }
        for (key, value) in &self.attrs {
            word("Attribute", key)?;
            if value.is_empty() || !line(value, MAX_VALUE) {
                return Err(format!(
                    "Attribute {key} of node {id} must be one line of at most {MAX_VALUE} characters"
                ));
            }
        }
        if self.kept.len() > MAX_ATTRS + 4 {
            return Err(format!("Node {id} keeps more parts than a node holds"));
        }
        for part in &self.kept {
            word("Part", part)?;
        }
        cited(&format!("Node {id}"), &self.cites)?;
        followed(&format!("Node {id}"), &self.follows)
    }
    /// Every part the node now holds, by name.
    pub fn parts(&self) -> BTreeSet<String> {
        let own = [KIND, LABEL, PARENT].into_iter();
        let body = (!self.body.is_empty()).then_some(BODY);
        let own = own.chain(body).map(str::to_owned);
        own.chain(self.attrs.keys().cloned()).collect()
    }
    /// What a part holds: `None` for an attribute the node lacks and for the top of the tree.
    pub fn part(&self, part: &str) -> Option<&str> {
        match part {
            KIND => Some(&self.kind),
            LABEL => Some(&self.label),
            BODY => Some(&self.body),
            PARENT => self.parent.as_deref(),
            _ => self.attrs.get(part).map(String::as_str),
        }
    }
    /// The same node again, whatever the user has decided about it since.
    fn repeats(&self, old: &Node) -> bool {
        let held = |n: &Node| {
            let Node {
                id,
                kind,
                label,
                body,
                attrs,
                parent,
                cites,
                follows,
                kept: _,
            } = n.clone();
            (id, kind, label, body, attrs, parent, cites, follows)
        };
        held(self) == held(old)
    }
}
impl Link {
    fn check(&self) -> Result<(), String> {
        word("Link kind", &self.kind)?;
        if self.from == self.to {
            return Err(format!("Node {} cannot link to itself", self.from));
        }
        if !line(&self.label, MAX_LINK_LABEL) {
            return Err(format!(
                "A link's label is one line of at most {MAX_LINK_LABEL} characters"
            ));
        }
        Ok(())
    }
    fn joins(&self, from: &str, to: &str, kind: &str) -> bool {
        self.from == from && self.to == to && self.kind == kind
    }
}
impl Question {
    fn check(&self) -> Result<(), String> {
        let id = &self.id;
        slug("Question", id)?;
        if self.text.is_empty() || !line(&self.text, MAX_QUESTION) {
            return Err(format!(
                "Question {id} must be one line of at most {MAX_QUESTION} characters"
            ));
        }
        let mut named = BTreeSet::new();
        if self.about.len() > MAX_ABOUT || self.about.iter().any(|node| !named.insert(node)) {
            return Err(format!(
                "Question {id} names each node it is about once, and at most {MAX_ABOUT} of them"
            ));
        }
        cited(&format!("Question {id}"), &self.cites)?;
        followed(&format!("Question {id}"), &self.follows)
    }
}
impl Remark {
    fn check(&self) -> Result<(), String> {
        let named = !self.strain.is_empty() && line(&self.strain, MAX_STRAIN);
        if !named || self.text.is_empty() || !line(&self.text, MAX_REMARK) {
            return Err(format!(
                "A remark names its strain and is one line of at most {MAX_REMARK} characters"
            ));
        }
        let mut named = BTreeSet::new();
        if self.about.len() > MAX_ABOUT || self.about.iter().any(|node| !named.insert(node)) {
            return Err(format!(
                "A remark names each node it is about once, and at most {MAX_ABOUT} of them"
            ));
        }
        cited("A remark", &self.cites)
    }
}

impl Artifact {
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    /// A node's children in reading order; the top of the tree for `None`.
    pub fn children<'a>(&'a self, parent: Option<&'a str>) -> impl Iterator<Item = &'a Node> {
        self.nodes
            .iter()
            .filter(move |n| n.parent.as_deref() == parent)
    }
    /// The tree as it reads: every node with its depth, a parent before its children.
    pub fn outline(&self) -> Vec<(usize, &Node)> {
        let mut under: BTreeMap<Option<&str>, Vec<&Node>> = BTreeMap::new();
        for node in &self.nodes {
            under.entry(node.parent.as_deref()).or_default().push(node);
        }
        // The next to read is taken off the end, so siblings wait in reverse.
        let top = under.get(&None).into_iter().flatten().rev();
        let mut waiting: Vec<(usize, &Node)> = top.map(|node| (0, *node)).collect();
        let mut read = Vec::with_capacity(self.nodes.len());
        while let Some((depth, node)) = waiting.pop() {
            read.push((depth, node));
            let below = under.get(&Some(node.id.as_str())).into_iter().flatten();
            waiting.extend(below.rev().map(|node| (depth + 1, *node)));
        }
        read
    }
    /// A node and everything under it.
    fn under(&self, id: &str) -> BTreeSet<String> {
        let mut found = BTreeSet::from([id.to_string()]);
        // A child can be held before its parent, so sweep until no more join.
        loop {
            let before = found.len();
            for n in &self.nodes {
                if n.parent.as_ref().is_some_and(|p| found.contains(p)) {
                    found.insert(n.id.clone());
                }
            }
            if found.len() == before {
                return found;
            }
        }
    }
    /// How many levels deep a node sits, the top one counted. Nothing sits at none.
    fn depth<'a>(&'a self, mut at: Option<&'a str>) -> usize {
        let mut depth = 0;
        while let Some(node) = at.and_then(|id| self.node(id)) {
            depth += 1;
            if depth > MAX_DEPTH {
                break;
            }
            at = node.parent.as_deref();
        }
        depth
    }
    /// Every parent exists, and no chain of parents is longer than the tree may be deep. A
    /// loop is such a chain.
    fn tree(&self) -> Result<(), String> {
        let parent: BTreeMap<&str, Option<&str>> = self
            .nodes
            .iter()
            .map(|n| (n.id.as_str(), n.parent.as_deref()))
            .collect();
        for n in &self.nodes {
            let (mut at, mut depth) = (n.parent.as_deref(), 1);
            while let Some(id) = at {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(format!(
                        "Node {} would sit inside itself, or more than {MAX_DEPTH} levels deep",
                        n.id
                    ));
                }
                at = *parent
                    .get(id)
                    .ok_or_else(|| format!("There is no node {id} to hold {}", n.id))?;
            }
        }
        Ok(())
    }
    /// The structure every artifact keeps, whoever made it and whenever.
    pub fn validate(&self) -> Result<(), String> {
        slug("Expert", &self.expert)?;
        if !line(&self.title, MAX_TITLE) {
            return Err("A title is one short line".into());
        }
        let clean = |told: &String| direction(told).is_ok_and(|kept| kept == told);
        if self.directions.len() > MAX_DIRECTIONS || !self.directions.iter().all(clean) {
            return Err(format!(
                "An artifact keeps at most {MAX_DIRECTIONS} instructions, each as it was given"
            ));
        }
        if self.nodes.len() > MAX_NODES
            || self.links.len() > MAX_LINKS
            || self.questions.len() > MAX_QUESTIONS
        {
            return Err(format!(
                "An artifact holds at most {MAX_NODES} nodes, {MAX_LINKS} links and {MAX_QUESTIONS} questions"
            ));
        }
        let mut ids = BTreeSet::new();
        for n in &self.nodes {
            n.check()?;
            if !ids.insert(n.id.as_str()) {
                return Err(format!("Two nodes share the ID {}", n.id));
            }
        }
        self.tree()?;
        let mut joined = BTreeSet::new();
        for l in &self.links {
            l.check()?;
            for end in [&l.from, &l.to] {
                if !ids.contains(end.as_str()) {
                    return Err(format!("A link points at {end}, which is not a node"));
                }
            }
            if !joined.insert((&l.from, &l.to, &l.kind)) {
                return Err(format!(
                    "Nodes {} and {} are linked twice as {}",
                    l.from, l.to, l.kind
                ));
            }
        }
        let mut asked = BTreeSet::new();
        for q in &self.questions {
            q.check()?;
            if let Some(about) = q.about.iter().find(|n| !ids.contains(n.as_str())) {
                return Err(format!(
                    "Question {} is about {about}, which is not a node",
                    q.id
                ));
            }
            if !asked.insert(&q.id) {
                return Err(format!("Two questions share the ID {}", q.id));
            }
        }
        if self.remarks.len() > MAX_REMARKS {
            return Err(format!("A review finds at most {MAX_REMARKS} things"));
        }
        for remark in &self.remarks {
            remark.check()?;
            if let Some(about) = remark.about.iter().find(|n| !ids.contains(n.as_str())) {
                return Err(format!("A remark is about {about}, which is not a node"));
            }
        }
        if let Some(agreed) = &self.agreed {
            if !line(&agreed.note, MAX_SIGNED) {
                return Err("What an agreement is kept with is one line".into());
            }
            if let Some(gone) = agreed.changed.iter().find(|n| !ids.contains(n.as_str())) {
                return Err(format!(
                    "{gone} changed since the agreement and is not a node"
                ));
            }
            let named = |name: &String| line(name, MAX_LABEL);
            if agreed.removed.len() > MAX_REMOVED || !agreed.removed.iter().all(named) {
                return Err(format!(
                    "An agreement names at most {MAX_REMOVED} things taken out since"
                ));
            }
        }
        Ok(())
    }
}

/// What one edit does to an artifact. Pure and deterministic: this is what replays.
/// Errors are written for the expert that proposed the edit, so it can correct itself.
/// An edit that fails may leave the artifact half changed, so try it on a copy.
pub fn step(a: &mut Artifact, op: &Op) -> Result<(), String> {
    match op {
        Op::Add(node) => {
            if let Some(old) = a.node(&node.id) {
                return if node.repeats(old) {
                    Ok(())
                } else {
                    Err(format!("Node {} already exists; edit or move it", node.id))
                };
            }
            node.check()?;
            if let Some(parent) = &node.parent {
                known(a, parent)?;
            }
            if a.nodes.len() >= MAX_NODES {
                return Err(format!("An artifact holds at most {MAX_NODES} nodes"));
            }
            if a.depth(node.parent.as_deref()) >= MAX_DEPTH {
                return Err(format!(
                    "Node {} would sit more than {MAX_DEPTH} levels deep",
                    node.id
                ));
            }
            a.nodes.push(node.clone());
            Ok(())
        }
        Op::Edit {
            id,
            kind,
            label,
            body,
            attrs,
            cites,
            follows,
        } => {
            let index = known(a, id)?;
            let node = &mut a.nodes[index];
            if let Some(kind) = kind {
                node.kind.clone_from(kind);
            }
            if let Some(label) = label {
                node.label.clone_from(label);
            }
            if let Some(body) = body {
                node.body.clone_from(body);
            }
            for (key, value) in attrs {
                if value.is_empty() {
                    node.attrs.remove(key);
                } else {
                    node.attrs.insert(key.clone(), value.clone());
                }
            }
            if let Some(cites) = cites {
                node.cites.clone_from(cites);
            }
            if let Some(follows) = follows {
                node.follows.clone_from(follows);
            }
            node.check()
        }
        Op::Move { id, parent } => {
            let index = known(a, id)?;
            if a.nodes[index].parent == *parent {
                return Ok(());
            }
            if let Some(parent) = parent {
                known(a, parent)?;
                if a.under(id).contains(parent) {
                    return Err(format!(
                        "Node {parent} is {id} or sits under it; move it out first"
                    ));
                }
            }
            let mut node = a.nodes.remove(index);
            node.parent.clone_from(parent);
            a.nodes.push(node);
            a.tree()
        }
        Op::Order { ids } => {
            if ids.len() > MAX_NODES {
                return Err("An order names each node once".into());
            }
            // A node that has gone since is passed over: the order of the rest still stands.
            let seat = |id: &String| a.nodes.iter().position(|n| n.id == *id);
            let mut seats: Vec<usize> = vec![];
            for at in ids.iter().filter_map(seat) {
                if !seats.contains(&at) {
                    seats.push(at);
                }
            }
            // The seats the named nodes hold between them, refilled in the order given:
            // every other node stays where it is.
            let named: Vec<Node> = seats.iter().map(|at| a.nodes[*at].clone()).collect();
            seats.sort_unstable();
            for (seat, node) in seats.into_iter().zip(named) {
                a.nodes[seat] = node;
            }
            Ok(())
        }
        Op::Remove { id } => {
            known(a, id)?;
            let gone = a.under(id);
            a.nodes.retain(|n| !gone.contains(&n.id));
            a.links
                .retain(|l| !gone.contains(&l.from) && !gone.contains(&l.to));
            // A question goes with the last node it was about. One about the whole stays.
            a.questions.retain_mut(|q| {
                let whole = q.about.is_empty();
                q.about.retain(|n| !gone.contains(n));
                whole || !q.about.is_empty()
            });
            // What is gone is no longer something that changed: the turn's end names it as
            // taken out.
            if let Some(agreed) = &mut a.agreed {
                agreed.changed.retain(|n| !gone.contains(n));
            }
            Ok(())
        }
        Op::Link(link) => {
            link.check()?;
            known(a, &link.from)?;
            known(a, &link.to)?;
            let old = a
                .links
                .iter()
                .position(|l| l.joins(&link.from, &link.to, &link.kind));
            match old {
                Some(old) => a.links[old].label.clone_from(&link.label),
                None if a.links.len() >= MAX_LINKS => {
                    return Err(format!("An artifact holds at most {MAX_LINKS} links"));
                }
                None => a.links.push(link.clone()),
            }
            Ok(())
        }
        Op::Unlink { from, to, kind } => {
            let before = a.links.len();
            a.links.retain(|l| !l.joins(from, to, kind));
            if a.links.len() == before {
                return Err(format!("There is no {kind} link from {from} to {to}"));
            }
            Ok(())
        }
        Op::Ask(question) => {
            question.check()?;
            for about in &question.about {
                known(a, about)?;
            }
            match a.questions.iter().position(|q| q.id == question.id) {
                Some(old) => a.questions[old].clone_from(question),
                None if a.questions.len() >= MAX_QUESTIONS => {
                    return Err(format!(
                        "An artifact holds at most {MAX_QUESTIONS} open questions; settle some first"
                    ));
                }
                None => a.questions.push(question.clone()),
            }
            Ok(())
        }
        Op::Settle { id } => {
            let before = a.questions.len();
            a.questions.retain(|q| q.id != *id);
            if a.questions.len() == before {
                return Err(format!("There is no question {id}"));
            }
            Ok(())
        }
        Op::Title { title } => {
            if title.is_empty() || !line(title, MAX_TITLE) {
                return Err("A title is one short line".into());
            }
            a.title.clone_from(title);
            Ok(())
        }
        Op::Keep { id, parts } => {
            let index = known(a, id)?;
            let node = &mut a.nodes[index];
            match parts.is_empty() {
                true => node.kept.extend(node.parts()),
                false => node.kept.extend(parts.iter().cloned()),
            }
            node.check()
        }
        Op::Release { id } => {
            let index = known(a, id)?;
            a.nodes[index].kept.clear();
            Ok(())
        }
    }
}

/// Strict application for the journal: every edit applies or the whole turn is invalid.
pub fn replay(current: &Artifact, ops: &[Op]) -> Result<Artifact, String> {
    if ops.len() > MAX_OPS {
        return Err("Too many edits in one turn".into());
    }
    let mut next = current.clone();
    for op in ops {
        step(&mut next, op)?;
    }
    next.validate()?;
    Ok(next)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ArtifactEvent {
    /// One turn of an expert: an ordered list of edits that all applied, and how far into
    /// the conversation the artifact has now read. The first one creates the artifact.
    /// `method` is the version of the expert's definition, kept for the record.
    Built {
        expert: String,
        method: u32,
        ops: Vec<Op>,
        seen: u64,
        note: String,
    },
    /// Put back an earlier state: undo. `None` discards the artifact.
    Restored {
        artifact: Option<Box<Artifact>>,
        reason: String,
    },
    /// One turn made on the user's instruction: the edits that carried it out, with what they
    /// decided marked as kept. The instruction joins the standing guidance. Nothing new is
    /// read, so how far the artifact has read stays where it was. It changes an artifact that
    /// is there: only a build makes one.
    Guided {
        expert: String,
        method: u32,
        instruction: String,
        ops: Vec<Op>,
        note: String,
    },
    /// What a second reader found wanting in the artifact as it stands, in place of what one
    /// found before: nothing, when the user puts a review away. It changes an artifact that is
    /// there, and the expert's next turn, which is shown it, clears it.
    Reviewed {
        expert: String,
        remarks: Vec<Remark>,
    },
    /// The user's word that the artifact stands as it is, with a line on how it stood:
    /// agreeing again starts the count of what changed afresh. Or (`agreed` false) their
    /// word that it is open again. No model is asked, and nothing else changes.
    Agreed {
        expert: String,
        agreed: bool,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        note: String,
    },
}
/// What a turn made of an artifact, with what it changed marked against the agreement, where
/// one stands.
fn since(before: &Artifact, mut after: Artifact) -> Artifact {
    if let Some(mut agreed) = after.agreed.take() {
        agreed.mark(before, &after);
        after.agreed = Some(agreed);
    }
    after
}
/// The artifact a turn of `expert` starts from: the one it keeps, or a new one. A turn was
/// shown what the last review found and answers for it, so it starts from none.
fn kept_by<'a>(current: Option<&'a Artifact>, expert: &str) -> Result<Cow<'a, Artifact>, String> {
    match current {
        Some(a) if a.expert != expert => Err(format!("This artifact is kept by {}", a.expert)),
        Some(a) if a.remarks.is_empty() => Ok(Cow::Borrowed(a)),
        Some(a) => Ok(Cow::Owned(Artifact {
            remarks: vec![],
            ..a.clone()
        })),
        None => Ok(Cow::Owned(Artifact {
            expert: expert.into(),
            ..Default::default()
        })),
    }
}
impl ArtifactEvent {
    /// Return the new validated state, `None` once the artifact is discarded; an invalid
    /// event never partially changes its input.
    pub fn reduce(&self, current: Option<&Artifact>) -> Result<Option<Artifact>, String> {
        match self {
            Self::Built {
                expert, ops, seen, ..
            } => {
                let current = kept_by(current, expert)?;
                if *seen < current.seen {
                    return Err("A build cannot unread what an earlier one took in".into());
                }
                let mut next = since(&current, replay(&current, ops)?);
                next.seen = *seen;
                Ok(Some(next))
            }
            Self::Guided {
                expert,
                instruction,
                ops,
                ..
            } => {
                if current.is_none() {
                    return Err("There is no artifact yet for an instruction to change".into());
                }
                let current = kept_by(current, expert)?;
                if direction(instruction)? != instruction {
                    return Err("An instruction is kept as it was given, without padding".into());
                }
                let mut next = since(&current, replay(&current, ops)?);
                next.directions.push(instruction.clone());
                let over = next.directions.len().saturating_sub(MAX_DIRECTIONS);
                next.directions.drain(..over);
                Ok(Some(next))
            }
            Self::Reviewed { expert, remarks } => {
                let Some(current) = current else {
                    return Err("There is no artifact yet for a review to be of".into());
                };
                if current.expert != *expert {
                    return Err(format!("This artifact is kept by {}", current.expert));
                }
                let next = Artifact {
                    remarks: remarks.clone(),
                    ..current.clone()
                };
                next.validate()?;
                Ok(Some(next))
            }
            Self::Agreed {
                expert,
                agreed,
                note,
            } => {
                let Some(current) = current else {
                    return Err("There is no artifact yet to agree".into());
                };
                if current.expert != *expert {
                    return Err(format!("This artifact is kept by {}", current.expert));
                }
                let agreed = match agreed {
                    true if current.nodes.is_empty() => {
                        return Err("There is nothing in it yet to agree".into());
                    }
                    true => Some(Agreement {
                        note: note.clone(),
                        ..Default::default()
                    }),
                    false if current.agreed.is_none() || !note.is_empty() => {
                        return Err(
                            "Only what is agreed is opened again, and without a note".into()
                        );
                    }
                    false => None,
                };
                let next = Artifact {
                    agreed,
                    ..current.clone()
                };
                next.validate()?;
                Ok(Some(next))
            }
            Self::Restored { artifact, .. } => {
                if let Some(artifact) = artifact {
                    artifact.validate()?;
                }
                Ok(artifact.as_deref().cloned())
            }
        }
    }
}
